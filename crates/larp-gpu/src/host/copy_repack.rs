use std::sync::OnceLock;

const DEFAULT_MAX_GAP: u64 = 256;
const MAX_GAP: u64 = 4096;
pub(crate) const LARGE_COPY: u64 = 256 << 10;
/// Cap any single merged upload span below `staging::ARENA_PIECE_MOST` (4 MiB)
/// so repacked copies always suballocate from reusable 16 MiB upload arenas.
pub(crate) const MAX_PACKED_SPAN: u64 = 2 << 20;

pub(crate) fn max_gap() -> Option<u64> {
    static GAP: OnceLock<Option<u64>> = OnceLock::new();
    *GAP.get_or_init(|| {
        larp_core::switch::on("LARP_OPT_COPY_REPACK").then(|| {
            let gap = std::env::var("LARP_OPT_COPY_REPACK_MAX_GAP")
                .ok()
                .and_then(|value| value.trim().parse::<u64>().ok())
                .unwrap_or(DEFAULT_MAX_GAP)
                .min(MAX_GAP);
            tracing::info!(
                max_gap = gap,
                standalone_bytes = LARGE_COPY,
                max_packed_span = MAX_PACKED_SPAN,
                "fed heap upload repacking enabled"
            );
            gap
        })
    })
}

pub(crate) struct GapScope<'a> {
    pub(crate) base: u64,
    pub(crate) heap_end: u64,
    /// Sorted disjoint title-address ranges `[from, to)` ever owned by GPU (`cards_own`).
    pub(crate) protected: &'a [(usize, usize)],
    pub(crate) cards_own_known: bool,
}

impl GapScope<'_> {
    pub(crate) fn allows(&self, start_rel: u64, end_rel: u64) -> bool {
        if !self.cards_own_known || start_rel > end_rel {
            return false;
        }
        let Some(start) = self.base.checked_add(start_rel) else {
            return false;
        };
        let Some(end) = self.base.checked_add(end_rel) else {
            return false;
        };
        if end > self.heap_end {
            return false;
        }
        let s = start as usize;
        let e = end as usize;
        let idx = self.protected.partition_point(|&(_, b)| b <= s);
        !self.protected.get(idx).is_some_and(|&(a, _)| a < e)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct MirrorInput {
    pub(crate) index: usize,
    pub(crate) at: u64,
    pub(crate) len: u64,
    pub(crate) is_mirror: bool,
}

impl MirrorInput {
    #[inline]
    fn end(self) -> u64 {
        self.at.saturating_add(self.len)
    }

    #[inline]
    fn eligible(self) -> bool {
        self.is_mirror && self.len > 0 && self.len < LARGE_COPY
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PackedOp {
    Direct(usize),
    Mirror {
        at: u64,
        len: u64,
        saved: usize,
        gap_bytes: u64,
    },
}

#[derive(Default)]
pub(crate) struct MirrorScratch {
    pub(crate) inputs: Vec<MirrorInput>,
    pub(crate) out_ops: Vec<PackedOp>,
    pub(crate) arena_lens: Vec<u64>,
}

impl MirrorScratch {
    pub(crate) fn clear(&mut self) {
        self.inputs.clear();
        self.out_ops.clear();
        self.arena_lens.clear();
    }
}

/// Plans one disjoint barrier `run` of fed-heap entries into `scratch.out_ops`,
/// coalescing eligible `< LARGE_COPY` mirror entries when contiguous or bridged
/// by a non-`ever_cards_own` gap `<= max_gap` (up to `MAX_PACKED_SPAN` bytes).
pub(crate) fn plan_mirror_run(
    run: &[usize],
    get: impl Fn(usize) -> (u64, u64, bool),
    scope: &GapScope<'_>,
    max_gap: u64,
    scratch: &mut MirrorScratch,
) {
    scratch.inputs.clear();
    let mut sorted = true;
    let mut prev_at = 0u64;
    for &index in run {
        let (at, len, is_mirror) = get(index);
        if !scratch.inputs.is_empty() && at < prev_at {
            sorted = false;
        }
        prev_at = at;
        scratch.inputs.push(MirrorInput { index, at, len, is_mirror });
    }
    if !sorted {
        scratch.inputs.sort_unstable_by_key(|c| c.at);
    }

    let mut i = 0;
    while let Some(&first) = scratch.inputs.get(i) {
        if !first.eligible() {
            scratch.out_ops.push(PackedOp::Direct(first.index));
            i += 1;
            continue;
        }
        let mut end = first.end();
        let mut gap_bytes = 0u64;
        let mut j = i + 1;
        while let Some(&next) = scratch.inputs.get(j) {
            if !next.eligible() {
                break;
            }
            let Some(gap) = next.at.checked_sub(end) else {
                break;
            };
            let next_end = next.end();
            if next_end.saturating_sub(first.at) > MAX_PACKED_SPAN {
                break;
            }
            if gap > 0 {
                if gap > max_gap || !scope.allows(end, next.at) {
                    break;
                }
                gap_bytes += gap;
            }
            end = next_end;
            j += 1;
        }
        let saved = j - i - 1;
        let total_len = end - first.at;
        scratch.out_ops.push(PackedOp::Mirror {
            at: first.at,
            len: total_len,
            saved,
            gap_bytes,
        });
        scratch.arena_lens.push(total_len);
        i = j;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gap_scope_requires_known_cards_own_and_respects_protected_ranges() {
        let protected = [(1050, 1100), (2000, 2100)];
        let mut scope = GapScope {
            base: 1000,
            heap_end: 5000,
            protected: &protected,
            cards_own_known: false,
        };
        assert!(!scope.allows(10, 20));
        scope.cards_own_known = true;
        assert!(scope.allows(10, 50)); // [1010, 1050) touches boundary, disjoint
        assert!(scope.allows(100, 200)); // [1100, 1200)
        assert!(!scope.allows(40, 60)); // overlaps [1050, 1100)
        assert!(!scope.allows(999, 1005)); // overlaps [2000, 2100)
        assert!(!scope.allows(3900, 4001)); // past heap_end
    }

    #[test]
    fn mirror_run_packs_gaps_in_single_run_and_stops_at_large_and_protected() {
        let entries = [
            (0u64, 64u64, true),       // 0
            (200, 64, true),           // 1: gap 136 -> packed with 0
            (500, 64, true),           // 2: gap 236 -> packed with 0..1
            (1000, LARGE_COPY, false), // 3: large direct -> stops merge
            (1000 + LARGE_COPY, 64, true), // 4: direct stops merge before this
        ];
        let protected = [(10_264usize, 10_300usize)];
        let scope = GapScope {
            base: 10_000,
            heap_end: 10_000 + 2 * LARGE_COPY,
            protected: &protected,
            cards_own_known: true,
        };
        let mut scratch = MirrorScratch::default();
        // Gap 1 (264..500) hits protected [10_264, 10_300) -> splits between 1 and 2.
        plan_mirror_run(&[4, 2, 0, 1, 3], |i| entries[i], &scope, 4096, &mut scratch);
        assert_eq!(
            scratch.out_ops,
            vec![
                PackedOp::Mirror { at: 0, len: 264, saved: 1, gap_bytes: 136 },
                PackedOp::Mirror { at: 500, len: 64, saved: 0, gap_bytes: 0 },
                PackedOp::Direct(3),
                PackedOp::Mirror { at: 1000 + LARGE_COPY, len: 64, saved: 0, gap_bytes: 0 },
            ]
        );
        assert_eq!(scratch.arena_lens, vec![264, 64, 64]);
    }

    #[test]
    fn mirror_run_respects_max_packed_span_cap() {
        let half = (MAX_PACKED_SPAN / 2) + 64;
        let entries = [
            (0u64, 64u64, true),
            (half, 64u64, true),
            (MAX_PACKED_SPAN + 64, 64u64, true),
        ];
        let scope = GapScope {
            base: 1000,
            heap_end: 1000 + 4 * MAX_PACKED_SPAN,
            protected: &[],
            cards_own_known: true,
        };
        let mut scratch = MirrorScratch::default();
        // With max_gap large enough to bridge `half`, the second merge exceeds MAX_PACKED_SPAN so it splits.
        plan_mirror_run(&[0, 1, 2], |i| entries[i], &scope, half, &mut scratch);
        assert_eq!(scratch.out_ops.len(), 2);
        assert_eq!(scratch.arena_lens.len(), 2);
        assert!(scratch.arena_lens.iter().all(|&l| l <= MAX_PACKED_SPAN));
    }
}
