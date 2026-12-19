use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::core::Interface;
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use super::{COPY_CLASSES, CopyClass, CopyRef};

const SIZE_LIMITS: [u64; 5] = [256, 1024, 4096, 65536, 1048576];
const GAP_LIMITS: [u64; 3] = [64, 256, 4096];

pub(super) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| larp_core::switch::on("LARP_PROBE_COPY"))
}

pub(super) struct Stamp {
    seq: u64,
    qpc: i64,
    frame: u64,
    tid: u32,
}

impl Stamp {
    pub(super) fn now() -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(1);
        let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let frame = crate::queue::presented();
        let tid = super::thread_id();
        let mut qpc = 0;
        // SAFETY: valid output pointer on Windows.
        unsafe { QueryPerformanceCounter(&mut qpc) };
        Self {
            seq,
            qpc,
            frame,
            tid,
        }
    }
}

#[derive(Clone, Copy)]
struct HeapCopy {
    position: usize,
    dst: usize,
    src: usize,
    at: u64,
    offset: u64,
    len: u64,
}

#[derive(Default)]
pub(super) struct List {
    histogram: [[u64; SIZE_LIMITS.len() + 1]; COPY_CLASSES],
    heap: Vec<HeapCopy>,
    run_ends: Vec<usize>,
    repacked_saved_calls: usize,
    repacked_gap_bytes: u64,
}

impl List {
    pub(super) fn record(&mut self, copy: &CopyRef<'_>, len: u64, saved: usize, gap_bytes: u64) {
        let bucket = SIZE_LIMITS.partition_point(|&limit| limit < len);
        self.histogram[copy.class as usize][bucket] += 1;
        self.repacked_saved_calls += saved;
        self.repacked_gap_bytes += gap_bytes;
        if matches!(copy.class, CopyClass::Heap) {
            self.heap.push(HeapCopy {
                position: self.heap.len(),
                dst: copy.to.as_raw() as usize,
                src: copy.from.as_raw() as usize,
                at: copy.at,
                offset: copy.offset,
                len,
            });
        }
    }

    pub(super) fn end_run(&mut self) {
        let end = self.heap.len();
        if end > self.run_ends.last().copied().unwrap_or(0) {
            self.run_ends.push(end);
        }
    }

    pub(super) fn report(
        mut self,
        submission: u64,
        stamp: Stamp,
        counts: &[u64; 2 * COPY_CLASSES],
    ) {
        static FREQUENCY: OnceLock<i64> = OnceLock::new();
        let qpc_hz = *FREQUENCY.get_or_init(|| {
            let mut frequency = 0;
            // SAFETY: valid output pointer on Windows.
            unsafe { QueryPerformanceFrequency(&mut frequency) };
            frequency
        });
        let calls: [u64; COPY_CLASSES] = std::array::from_fn(|i| counts[2 * i]);
        let bytes: [u64; COPY_CLASSES] = std::array::from_fn(|i| counts[2 * i + 1]);
        let mib = bytes.map(|value| value as f64 / 1048576.0);
        let ownership = (!self.heap.is_empty())
            .then(crate::heapfeed::copy_probe_ownership)
            .flatten();
        let mut fragmentation = Fragmentation::default();
        let mut start = 0;
        for end in self.run_ends {
            fragmentation.add_run(&mut self.heap[start..end], ownership.as_ref());
            start = end;
        }
        tracing::info!(
            target: "larp_gpu::host",
            seq = stamp.seq,
            qpc = stamp.qpc,
            qpc_hz,
            tid = stamp.tid,
            present = stamp.frame,
            submission,
            total_calls = calls.iter().sum::<u64>(),
            calls = ?calls,
            bytes = ?bytes,
            mib = %format_args!("{mib:.3?}"),
            size_hist = ?self.histogram,
            repacked_saved_calls = self.repacked_saved_calls,
            repacked_gap_bytes = self.repacked_gap_bytes,
            heap_reorder_only = fragmentation.reorder_only,
            heap_dst_touch_src_break = fragmentation.src_break,
            heap_gap_clear = ?fragmentation.clear_gaps,
            heap_gap_clear_bytes = ?fragmentation.clear_gap_bytes,
            heap_gap_owned = fragmentation.owned_gaps,
            heap_gap_unknown = fragmentation.unknown_gaps,
            heap_dst_gap_over_4k = fragmentation.large_gaps,
            "copy_probe_list"
        );
    }
}

#[derive(Default)]
struct Fragmentation {
    reorder_only: u64,
    src_break: u64,
    clear_gaps: [u64; GAP_LIMITS.len()],
    clear_gap_bytes: [u64; GAP_LIMITS.len()],
    owned_gaps: u64,
    unknown_gaps: u64,
    large_gaps: u64,
}

impl Fragmentation {
    fn add_run(&mut self, copies: &mut [HeapCopy], ownership: Option<&(u64, Vec<(u64, u64)>)>) {
        // Compare destination neighbors inside the same barrier interval only.
        copies.sort_unstable_by_key(|copy| (copy.dst, copy.at));
        for pair in copies.windows(2) {
            let [left, right] = [pair[0], pair[1]];
            if left.dst != right.dst {
                continue;
            }
            let end = left.at.saturating_add(left.len);
            match right.at.checked_sub(end) {
                Some(0) => {
                    if left.src != right.src
                        || left.offset.checked_add(left.len) != Some(right.offset)
                    {
                        self.src_break += 1;
                    } else if left.position + 1 != right.position {
                        self.reorder_only += 1;
                    }
                }
                Some(gap) if gap <= GAP_LIMITS[2] => {
                    if let Some((base, protected)) = ownership {
                        let (start, end) =
                            (base.saturating_add(end), base.saturating_add(right.at));
                        if protected.iter().any(|&(a, b)| a < end && start < b) {
                            self.owned_gaps += 1;
                        } else {
                            let bucket = GAP_LIMITS.partition_point(|&limit| limit < gap);
                            self.clear_gaps[bucket] += 1;
                            self.clear_gap_bytes[bucket] += gap;
                        }
                    } else {
                        self.unknown_gaps += 1;
                    }
                }
                Some(_) => self.large_gaps += 1,
                None => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragmentation_counts_only_neighbors_in_one_run() {
        let copy = |position, src, at, offset| HeapCopy {
            position,
            dst: 1,
            src,
            at,
            offset,
            len: 256,
        };
        let mut copies = [
            copy(0, 1, 256, 256),
            copy(1, 1, 0, 0),
            copy(2, 2, 512, 0),
            copy(3, 2, 832, 256),
            copy(4, 2, 1344, 512),
            copy(5, 2, 5696, 768),
        ];
        let base = 100_000;
        let ownership = (base, vec![(base + 1600, base + 1601)]);
        let mut stats = Fragmentation::default();
        stats.add_run(&mut copies, Some(&ownership));
        assert_eq!(
            (stats.reorder_only, stats.src_break, stats.owned_gaps),
            (1, 1, 1)
        );
        assert_eq!(stats.clear_gaps, [1, 1, 0]);
        assert_eq!(stats.clear_gap_bytes, [64, 256, 0]);

        let mut stats = Fragmentation::default();
        let (first, second) = copies.split_at_mut(3);
        stats.add_run(first, None);
        stats.add_run(second, None);
        assert_eq!(stats.unknown_gaps, 2);
        assert_eq!(stats.clear_gaps, [0; 3]);
    }
}
