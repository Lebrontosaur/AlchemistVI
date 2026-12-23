//! Small exact clean-ups of a finished module, run on Arc hosts behind
//! `LARP_WAVEC_OPT` (default on):
//!
//! - `fold_exec_masks`: a wave vote (`waveAnyTrue`) inside a block only one branch edge reaches
//!   has the answer that edge fixes; repeated votes on one predicate in a block are one.
//! - `simplify_nextgen_idioms`: `sat(sat(x))`, `abs(abs(x))`, `max(x, x)`, `min(x, x)`, a
//!   `select` compared back to its own condition, and chained constant `UMin`/`UMax`.
//! - `coalesce_raw_reads`: neighbouring `rawBufferLoad` reads of 1 to 3 dwords of one place
//!   become one read where the handle proves the wide read cannot straddle the buffer's end.
//! - `reuse_material_reads`: an explicit-LOD or texel read of a read-only view is made once
//!   when the block that follows a branch repeats it within a few instructions.
//! - `dedup_discards`: a pixel `discard` of a condition the block already discarded on, or of
//!   `false`, is left out.

use super::*;

/// How far (in instructions) a read is carried into the block that follows its own.
const MATERIAL_WINDOW: usize = 32;
/// The largest byte offset that stays in range once a read is made wider.
const MAX_WIDE_OFFSET: u32 = 0x7fff_ffc0;

/// Whether `LARP_WAVEC_OPT` allows the passes of this file ([`larp_core::switch::asked`]): on
/// unless set off. Part of the translation: the shader cache keys on it.
pub(crate) fn wavec_opt_enabled() -> bool {
    static ASKED: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    ASKED
        .get_or_init(|| larp_core::switch::asked("LARP_WAVEC_OPT"))
        .unwrap_or(true)
}

/// One `rawBufferLoad` of 1 to 3 dwords whose place is `terms + offset` bytes.
struct RawRead {
    inst: u32,
    func: u32,
    handle: V,
    align: V,
    terms: Vec<V>,
    offset: u32,
    width: u32,
    kind: CoalesceHandle,
}

impl Module {
    /// `dx.op.discard` calls of a pixel shader that repeat one of the block's earlier conditions
    /// (the pixel is out already) or discard on `false`. Every other discard keeps its place.
    pub(super) fn dedup_discards(&mut self) -> bool {
        if !self.pixel {
            return false;
        }
        let Some(discard) = self.funcs.iter().position(|f| f.name == "dx.op.discard") else {
            return false;
        };
        let mut seen = Vec::new();
        let mut changed = false;
        for b in 0..self.blocks.len() {
            seen.clear();
            let mut body = std::mem::take(&mut self.blocks[b].body);
            let before = body.len();
            body.retain(|&id| {
                let Op::Call(f, args) = &self.insts[id as usize].op else {
                    return true;
                };
                if *f as usize != discard || args.len() != 2 {
                    return true;
                }
                let cond = args[1];
                if self.int_k(cond) == Some((1, 0)) || seen.contains(&cond) {
                    return false;
                }
                if matches!(cond, V::Inst(_)) {
                    seen.push(cond);
                }
                true
            });
            changed |= body.len() != before;
            self.blocks[b].body = body;
        }
        changed
    }

    /// The operand of `v` when it is `dx.op.<name>` with `opcode` and one operand.
    fn wc_unary_arg(&self, v: V, name: &str, opcode: i64) -> Option<V> {
        let &[code, x] = self.wc_call_args(v, name)? else {
            return None;
        };
        (self.int_value(code) == Some(opcode)).then_some(x)
    }

    fn wc_call_args(&self, v: V, name: &str) -> Option<&[V]> {
        let Op::Call(f, args) = self.op_of(v)? else {
            return None;
        };
        (self.func_name(*f) == name).then_some(args.as_slice())
    }

    /// The operands of `v` when it is `dx.op.binary.i32` with `opcode`.
    fn wc_binary_i32(&self, v: V, opcode: u64) -> Option<(V, V)> {
        self.binary_i32_args(self.op_of(v)?, opcode)
    }

    /// The `x` of `x ^ true`.
    fn wc_bool_not(&self, v: V) -> Option<V> {
        let &Op::Bin(Bin::Xor, x, y) = self.op_of(v)? else {
            return None;
        };
        if self.int_k(y) == Some((1, 1)) {
            Some(x)
        } else if self.int_k(x) == Some((1, 1)) {
            Some(y)
        } else {
            None
        }
    }

    /// What `guard == holds` says about `target`, looking through `and`, `or`, `not` and
    /// selects between constants down to `depth` operations.
    fn wc_guard_implies(&self, guard: V, holds: bool, target: V, depth: u32) -> Option<bool> {
        if guard == target {
            return Some(holds);
        }
        if depth == 0 {
            return None;
        }
        if let Some(op) = self.op_of(guard) {
            match *op {
                Op::Bin(Bin::And, a, b) if holds => {
                    for side in [a, b] {
                        if let Some(r) = self.wc_guard_implies(side, true, target, depth - 1) {
                            return Some(r);
                        }
                    }
                }
                Op::Bin(Bin::Or, a, b) if !holds => {
                    for side in [a, b] {
                        if let Some(r) = self.wc_guard_implies(side, false, target, depth - 1) {
                            return Some(r);
                        }
                    }
                }
                Op::Bin(Bin::Xor, a, b) => {
                    let inner = match (self.int_k(a), self.int_k(b)) {
                        (None, Some((1, 1))) => Some(a),
                        (Some((1, 1)), None) => Some(b),
                        _ => None,
                    };
                    if let Some(x) = inner
                        && let Some(r) = self.wc_guard_implies(x, !holds, target, depth - 1)
                    {
                        return Some(r);
                    }
                }
                Op::Select(c, t, f) if self.int_bits(self.type_of(guard)) == Some(1) => {
                    let kt = self.int_k(t).map(|k| k.1);
                    let kf = self.int_k(f).map(|k| k.1);
                    // `select(c, 0, f)` holds where `c` fails and `f` holds, and so on.
                    let (first, second, second_holds) = match (holds, kt, kf) {
                        (true, Some(0), _) => (Some((c, false)), Some(f), true),
                        (true, _, Some(0)) => (Some((c, true)), Some(t), true),
                        (false, Some(1), _) => (Some((c, false)), Some(f), false),
                        (false, _, Some(1)) => (Some((c, true)), Some(t), false),
                        _ => (None, None, false),
                    };
                    if let Some((cond, cond_holds)) = first
                        && let Some(r) = self.wc_guard_implies(cond, cond_holds, target, depth - 1)
                    {
                        return Some(r);
                    }
                    if let Some(arm) = second
                        && let Some(r) = self.wc_guard_implies(arm, second_holds, target, depth - 1)
                    {
                        return Some(r);
                    }
                }
                _ => {}
            }
        }
        if let Some(nt) = self.wc_bool_not(target) {
            return self.wc_guard_implies(guard, holds, nt, depth - 1).map(|v| !v);
        }
        None
    }

    /// A vote on a predicate in the block a branch edge alone reaches has the value that edge
    /// fixes for the predicate: every lane that runs the block took the edge. A second vote on
    /// one predicate in a block repeats the first. Pixel shaders are left alone (helper lanes
    /// are not voters).
    pub(super) fn fold_exec_masks(&mut self) -> bool {
        if self.pixel || self.blocks.is_empty() {
            return false;
        }
        let tree = self.dominator_tree();
        let mut repl: Vec<Option<V>> = vec![None; self.insts.len()];
        let mut changed = false;
        let yes_value = self.bool(true);
        let no_value = self.bool(false);
        let mut uses = vec![0u32; self.insts.len()];
        for blk in &self.blocks {
            for &id in blk.phis.iter().chain(&blk.body) {
                for_each_operand(&self.insts[id as usize].op, |v| {
                    if let V::Inst(u) = v {
                        uses[u as usize] += 1;
                    }
                });
            }
            if let Some(Term::CondBr(V::Inst(c), _, _)) = blk.term {
                uses[c as usize] += 1;
            }
        }
        for &b in &tree.order {
            let mut votes = FxHashMap::<V, V>::default();
            let mut edge = None;
            let mut vote_edge = None;
            if let &[parent] = tree.preds[b].as_slice()
                && parent != b
                && let Some(Term::CondBr(cond, yes, no)) = self.blocks[parent].term
                && yes != no
            {
                let taken = b == yes;
                let value = if taken { yes_value } else { no_value };
                votes.insert(cond, value);
                edge = Some((cond, taken));
                // A vote made in the branching block itself was cast by the lanes that run `b`.
                if let V::Inst(c) = cond
                    && self.blocks[parent].body.contains(&c)
                    && let Some(&[_, predicate]) = self.wc_call_args(cond, "dx.op.waveAnyTrue")
                {
                    vote_edge = Some((predicate, taken));
                    votes.insert(predicate, value);
                }
            }
            let mut previous = None;
            for &id in &self.blocks[b].body {
                let v = V::Inst(id);
                if let Some(&[_, predicate]) = self.wc_call_args(v, "dx.op.waveAnyTrue") {
                    let mut implied = None;
                    if !votes.contains_key(&predicate) {
                        if let Some((test, holds)) = edge {
                            implied = self.wc_guard_implies(test, holds, predicate, 4);
                        }
                        if implied.is_none()
                            && let Some((mask, any)) = vote_edge
                        {
                            implied = if any {
                                self.wc_guard_implies(mask, true, predicate, 4).filter(|&v| v)
                            } else {
                                self.wc_guard_implies(mask, false, predicate, 4)
                            };
                        }
                    }
                    let first = *votes.entry(predicate).or_insert(match implied {
                        Some(true) => yes_value,
                        Some(false) => no_value,
                        None => v,
                    });
                    if first != v {
                        repl[id as usize] = Some(first);
                        changed = true;
                    }
                }
                if let Op::Select(c, t, f) = self.insts[id as usize].op {
                    let mut arms = [t, f];
                    for (side, arm) in arms.iter_mut().enumerate() {
                        if Some(*arm) == previous
                            && matches!(*arm, V::Inst(i) if uses[i as usize] == 1)
                            && let Some(&Op::Select(inner, a, b)) = self.op_of(*arm)
                            && inner == c
                        {
                            *arm = [a, b][side];
                            changed = true;
                        }
                    }
                    self.insts[id as usize].op = Op::Select(c, arms[0], arms[1]);
                }
                previous = Some(v);
            }
        }
        if changed {
            for blk in &mut self.blocks {
                blk.body.retain(|&i| repl[i as usize].is_none());
            }
            self.rewrite_inst_values(&repl);
        }
        changed
    }

    /// Idioms the lowering leaves that the generic folds do not see: `sat(sat(x))`,
    /// `abs(abs(x))`, `fmax(x, x)`, `fmin(x, x)`, a select of a constant pair compared with
    /// zero, and `UMin`/`UMax` of a constant over the same op of a constant.
    pub(super) fn simplify_nextgen_idioms(&mut self) -> bool {
        let reached = self.reached();
        let mut repl: Vec<Option<V>> = vec![None; self.insts.len()];
        let mut any = false;
        let mut mutated = false;
        for b in 0..self.blocks.len() {
            if !reached[b] {
                continue;
            }
            for pos in 0..self.blocks[b].body.len() {
                let id = self.blocks[b].body[pos];
                let op = self.insts[id as usize].op.clone();
                match op {
                    Op::Select(_, a, b_v) if a == b_v => {
                        repl[id as usize] = Some(a);
                        any = true;
                    }
                    Op::Cmp(cmp @ (pred::NE | pred::EQ), x, y) => {
                        let sel = if self.int_k(y).is_some_and(|(_, k)| k == 0) {
                            Some(x)
                        } else if self.int_k(x).is_some_and(|(_, k)| k == 0) {
                            Some(y)
                        } else {
                            None
                        };
                        // `select(c, nonzero, 0) != 0` and `select(c, 0, nonzero) == 0` are `c`.
                        let (want_t_zero, want_f_zero) = if cmp == pred::NE { (false, true) } else { (true, false) };
                        if let Some(s) = sel
                            && let Some(&Op::Select(c, t, f)) = self.op_of(s)
                            && self.int_k(t).is_some_and(|(_, k)| (k == 0) == want_t_zero)
                            && self.int_k(f).is_some_and(|(_, k)| (k == 0) == want_f_zero)
                        {
                            repl[id as usize] = Some(c);
                            any = true;
                        }
                    }
                    Op::Call(f, args) => {
                        let name = self.func_name(f);
                        let code = args.first().and_then(|&v| self.int_k(v)).map(|(_, k)| k);
                        match (name, code, args.as_slice()) {
                            // A value `sat` made is in range already.
                            ("dx.op.unary.f32", Some(7), [_, inner]) => {
                                if self.wc_unary_arg(*inner, "dx.op.unary.f32", 7).is_some() {
                                    repl[id as usize] = Some(*inner);
                                    any = true;
                                }
                            }
                            ("dx.op.unary.f32", Some(6), [_, inner]) => {
                                if self.wc_unary_arg(*inner, "dx.op.unary.f32", 6).is_some() {
                                    repl[id as usize] = Some(*inner);
                                    any = true;
                                }
                            }
                            ("dx.op.binary.f32", Some(35 | 36), [_, a, b_v]) if a == b_v => {
                                repl[id as usize] = Some(*a);
                                any = true;
                            }
                            ("dx.op.binary.i32", Some(op_k @ (39 | 40)), [_, a, b_v]) => {
                                let pair = if let Some((32, c2)) = self.int_k(*b_v) {
                                    Some((*a, c2 as u32))
                                } else if let Some((32, c2)) = self.int_k(*a) {
                                    Some((*b_v, c2 as u32))
                                } else {
                                    None
                                };
                                if let Some((inner, c2)) = pair
                                    && let Some((ia, ib)) = self.wc_binary_i32(inner, op_k)
                                {
                                    let inner_pair = if let Some((32, c1)) = self.int_k(ib) {
                                        Some((ia, c1 as u32))
                                    } else if let Some((32, c1)) = self.int_k(ia) {
                                        Some((ib, c1 as u32))
                                    } else {
                                        None
                                    };
                                    if let Some((x, c1)) = inner_pair {
                                        let combined = if op_k == 40 { c1.min(c2) } else { c1.max(c2) };
                                        if combined == c1 {
                                            repl[id as usize] = Some(inner);
                                            any = true;
                                        } else {
                                            let c_val = self.i32(combined);
                                            if let Op::Call(_, cargs) = &mut self.insts[id as usize].op {
                                                cargs[1] = x;
                                                cargs[2] = c_val;
                                                mutated = true;
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
        if any {
            for blk in &mut self.blocks {
                blk.body.retain(|&i| repl[i as usize].is_none());
            }
            self.rewrite_inst_values(&repl);
        }
        any || mutated
    }

    /// Splits a byte address into the values it adds up (`terms`) and a constant (`offset`),
    /// looking through clamps, sums and `or`s that are proven to change nothing.
    fn wc_split_byte_address(&self, at: V, depth: u32, terms: &mut Vec<V>, offset: &mut u32) {
        if let Some((32, k)) = self.int_k(at) {
            *offset = offset.wrapping_add(k as u32);
            return;
        }
        if depth != 0
            && let Some(op) = self.op_of(at)
        {
            let next = depth - 1;
            if let Some((x, limit)) = self.umin_limit_of(op)
                && self.unsigned_max(x, 32, 8) <= limit
            {
                return self.wc_split_byte_address(x, next, terms, offset);
            }
            if let Some(sum) = self.nonwrapping_max_sum(op) {
                return self.wc_split_byte_address(sum, next, terms, offset);
            }
            if let Op::Select(c, _, sum) = *op
                && let Some(&Op::Cmp(pred::IULT, checked_sum, base)) = self.op_of(c)
                && sum == checked_sum
                && let Some(&Op::Bin(Bin::Add, a, b)) = self.op_of(sum)
                && (base == a || base == b)
                && self.add_cannot_wrap(a, b, 32, 8)
            {
                return self.wc_split_byte_address(sum, next, terms, offset);
            }
            if let Op::Bin(Bin::Add, a, b) = *op
                && self.add_cannot_wrap(a, b, 32, 8)
            {
                self.wc_split_byte_address(a, next, terms, offset);
                return self.wc_split_byte_address(b, next, terms, offset);
            }
            if let Op::Bin(Bin::Or, a, b) = *op {
                for (base, literal) in [(a, b), (b, a)] {
                    if let Some((32, k)) = self.int_k(literal)
                        && k != 0
                        && self.low_bits_zero(base, u64::BITS - k.leading_zeros(), 6)
                    {
                        *offset = offset.wrapping_add(k as u32);
                        return self.wc_split_byte_address(base, next, terms, offset);
                    }
                }
            }
        }
        terms.push(at);
    }

    /// `v` as a `rawBufferLoad.i32/f32` of 1 to 4 dwords with a defined address and an
    /// alignment of at least a dword: the call and its mask's width.
    fn wc_raw_read_args(&self, v: V) -> Option<(u32, &[V], u32)> {
        let Op::Call(f, args) = self.op_of(v)? else {
            return None;
        };
        if !matches!(self.func_name(*f), "dx.op.rawBufferLoad.i32" | "dx.op.rawBufferLoad.f32") {
            return None;
        }
        let [_, _, at, element, mask, align] = args[..] else {
            return None;
        };
        if !self.is_undef(element)
            || self.is_undef(at)
            || !self.int_k(align).is_some_and(|(bits, k)| bits == 32 && k >= 4)
        {
            return None;
        }
        let width = match self.int_k(mask) {
            Some((8, 1)) => 1,
            Some((8, 3)) => 2,
            Some((8, 7)) => 3,
            Some((8, 15)) => 4,
            _ => return None,
        };
        Some((*f, args, width))
    }

    /// The read of instruction `i` when it may be merged with its neighbours: a view the
    /// existing scalar coalescing already trusts not to straddle (`coalesce_handle_kind`), an
    /// address in range once made wider, and for a heap view an address on a 16-byte granule.
    fn wc_raw_read(&self, i: u32, ff: &FixedFuncs, heap_fn: Option<u32>) -> Option<RawRead> {
        let (func, args, width) = self.wc_raw_read_args(V::Inst(i))?;
        if width == 4 {
            return None;
        }
        let [_, handle, at, _, _, align] = args[..] else {
            unreachable!()
        };
        let kind = self.coalesce_handle_kind(handle, ff, heap_fn)?;
        if self.known_u32_max(at, 12) > MAX_WIDE_OFFSET {
            return None;
        }
        let mut terms = Vec::new();
        let mut offset = 0;
        self.wc_split_byte_address(at, 6, &mut terms, &mut offset);
        terms.sort_unstable();
        if terms.is_empty() && offset % 4 != 0 {
            return None;
        }
        if kind == CoalesceHandle::AlignedGranule16 && !terms.iter().all(|&t| self.low_bits_zero(t, 4, 6)) {
            return None;
        }
        Some(RawRead { inst: i, func, handle, align, terms, offset, width, kind })
    }

    /// Neighbouring `rawBufferLoad` reads (no store, barrier or other read between) of
    /// consecutive dwords of one place become the first read with a wider mask; the others'
    /// lanes are read from it. Only reads whose users are lane extracts are merged.
    pub(super) fn coalesce_raw_reads(&mut self) -> bool {
        if !self
            .funcs
            .iter()
            .any(|f| matches!(f.name.as_str(), "dx.op.rawBufferLoad.i32" | "dx.op.rawBufferLoad.f32"))
        {
            return false;
        }
        let effects = self.effects();
        let ff = self.fixed_funcs();
        let heap_fn = self
            .funcs
            .iter()
            .position(|f| f.name == "dx.op.createHandleFromHeap")
            .map(|i| i as u32);
        let mut unmergeable = vec![false; self.insts.len()];
        for blk in &self.blocks {
            for &i in blk.phis.iter().chain(&blk.body) {
                let op = &self.insts[i as usize].op;
                if let Op::Extract(v, lane @ 0..=3) = *op
                    && self.wc_raw_read_args(v).is_some_and(|(_, _, width)| lane < width)
                {
                    continue;
                }
                for_each_operand(op, |v| {
                    if let V::Inst(i) = v {
                        unmergeable[i as usize] = true;
                    }
                });
            }
            if let Some(Term::CondBr(V::Inst(c), _, _)) = blk.term {
                unmergeable[c as usize] = true;
            }
        }
        let reached = self.reached();
        let mut lanes: Vec<Option<(u32, u32)>> = vec![None; self.insts.len()];
        let mut pending = Vec::<RawRead>::with_capacity(4);
        let mut width = 0;
        for b in 0..self.blocks.len() {
            if !reached[b] {
                continue;
            }
            for n in 0..self.blocks[b].body.len() {
                let i = self.blocks[b].body[n];
                if let Some(read) = self.wc_raw_read(i, &ff, heap_fn) {
                    let granule = read.kind == CoalesceHandle::AlignedGranule16;
                    if pending.first().is_some_and(|first| {
                        first.func != read.func
                            || first.handle != read.handle
                            || first.align != read.align
                            || first.terms != read.terms
                            || first.offset.checked_add(4 * width) != Some(read.offset)
                            || read.width + width > 4
                            || (granule && first.offset % 16 + 4 * (width + read.width) > 16)
                    }) || unmergeable[i as usize]
                    {
                        self.wc_widen_raw_reads(&mut pending, &mut lanes);
                        width = 0;
                    }
                    if !unmergeable[i as usize] {
                        width += read.width;
                        pending.push(read);
                        if width == 4 {
                            self.wc_widen_raw_reads(&mut pending, &mut lanes);
                            width = 0;
                        }
                    }
                } else if self.class(&effects, i) == Effect::Writes {
                    self.wc_widen_raw_reads(&mut pending, &mut lanes);
                    width = 0;
                }
            }
            self.wc_widen_raw_reads(&mut pending, &mut lanes);
            width = 0;
        }
        if lanes.iter().all(Option::is_none) {
            return false;
        }
        for blk in &mut self.blocks {
            blk.body.retain(|&i| lanes[i as usize].is_none());
            for &i in &blk.body {
                if let Op::Extract(V::Inst(r), lane) = &mut self.insts[i as usize].op
                    && let Some((first, component)) = lanes[*r as usize]
                {
                    *r = first;
                    *lane += component;
                }
            }
        }
        true
    }

    fn wc_widen_raw_reads(&mut self, pending: &mut Vec<RawRead>, lanes: &mut [Option<(u32, u32)>]) {
        if let [first, later @ ..] = pending.as_slice()
            && !later.is_empty()
        {
            let mut width = first.width;
            for read in later {
                lanes[read.inst as usize] = Some((first.inst, width));
                width += read.width;
            }
            let mask = self.i8(((1u32 << width) - 1) as u8);
            let Op::Call(_, args) = &mut self.insts[first.inst as usize].op else {
                unreachable!()
            };
            args[4] = mask;
        }
        pending.clear();
    }

    /// An explicit-LOD or texel read of a read-only view in the block after a branch that the
    /// block before it made with the same operands (within [`MATERIAL_WINDOW`] instructions of
    /// the join and with no store between) gives that read's result.
    pub(super) fn reuse_material_reads(&mut self) -> bool {
        if self.blocks.is_empty()
            || !self.funcs.iter().any(|f| {
                matches!(
                    f.name.split('.').nth(2),
                    Some("textureLoad" | "sampleLevel" | "sampleCmpLevelZero" | "bufferLoad")
                )
            })
        {
            return false;
        }
        let tree = self.dominator_tree();
        let effects = self.effects();
        let mut repl: Vec<Option<V>> = vec![None; self.insts.len()];
        let mut seen = FxHashMap::<(u32, Vec<V>), (u32, usize)>::default();
        let mut changed = false;
        let read_of = |m: &Self, id: u32| -> Option<(u32, Vec<V>)> {
            let f = m.material_read(id)?;
            let Op::Call(_, args) = &m.insts[id as usize].op else {
                return None;
            };
            Some((f, args.clone()))
        };
        for &b in &tree.order {
            let &[parent] = tree.preds[b].as_slice() else {
                continue;
            };
            if parent == b || tree.idom[b] != parent {
                continue;
            }
            seen.clear();
            for (dist, &id) in self.blocks[parent].body.iter().rev().take(MATERIAL_WINDOW).enumerate() {
                if self.class(&effects, id) == Effect::Writes {
                    break;
                }
                if let Some(key) = read_of(self, id) {
                    seen.entry(key).or_insert((id, dist));
                }
            }
            if seen.is_empty() {
                continue;
            }
            for (pos, &id) in self.blocks[b].body.iter().take(MATERIAL_WINDOW).enumerate() {
                if self.class(&effects, id) == Effect::Writes {
                    break;
                }
                if let Some(key) = read_of(self, id)
                    && let Some(&(first, dist)) = seen.get(&key)
                    && dist + pos < MATERIAL_WINDOW
                {
                    repl[id as usize] = Some(V::Inst(first));
                    changed = true;
                }
            }
        }
        if changed {
            for blk in &mut self.blocks {
                blk.body.retain(|&i| repl[i as usize].is_none());
            }
            self.rewrite_inst_values(&repl);
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::shader::{SLOT_TABLES, Shader};

    fn count_calls(m: &Module, name: &str) -> usize {
        m.blocks
            .iter()
            .flat_map(|b| &b.body)
            .filter(|&&id| m.wc_call_args(V::Inst(id), name).is_some())
            .count()
    }

    #[test]
    fn dedup_discards_collapses_duplicate_and_false_discards_in_pixel_shader() {
        let mut s = Shader::new(true);
        s.m.pixel = true;
        let b = s.entry;
        let ptr_x = s.m.global("dx", s.t.i32, 3);
        let x = s.m.load(b, ptr_x);
        let zero = s.m.i32(0);
        let cond = s.m.cmp(b, pred::EQ, x, zero);
        let f_false = s.m.bool(false);
        s.op(b, "discard", Attr::NoUnwind, s.t.void, 82, &[cond]);
        s.op(b, "discard", Attr::NoUnwind, s.t.void, 82, &[f_false]);
        s.op(b, "discard", Attr::NoUnwind, s.t.void, 82, &[cond]);
        s.op(b, "discard", Attr::NoUnwind, s.t.void, 82, &[cond]);
        s.m.terminate(b, Term::Ret);

        assert!(s.m.dedup_discards());
        assert_eq!(count_calls(&s.m, "dx.op.discard"), 1);
    }

    #[test]
    fn dedup_discards_keeps_a_discard_of_another_condition_and_leaves_vertex_shaders_alone() {
        let mut s = Shader::new(true);
        let b = s.entry;
        let ptr_x = s.m.global("dx", s.t.i32, 3);
        let x = s.m.load(b, ptr_x);
        let zero = s.m.i32(0);
        let one = s.m.i32(1);
        let c0 = s.m.cmp(b, pred::EQ, x, zero);
        let c1 = s.m.cmp(b, pred::EQ, x, one);
        s.op(b, "discard", Attr::NoUnwind, s.t.void, 82, &[c0]);
        s.op(b, "discard", Attr::NoUnwind, s.t.void, 82, &[c1]);
        s.op(b, "discard", Attr::NoUnwind, s.t.void, 82, &[c0]);
        s.m.terminate(b, Term::Ret);
        assert!(!s.m.dedup_discards(), "not a pixel shader");
        s.m.pixel = true;
        assert!(s.m.dedup_discards());
        assert_eq!(count_calls(&s.m, "dx.op.discard"), 2);
    }

    #[test]
    fn simplify_nextgen_idioms_folds_redundant_sat_and_select_cmp() {
        let mut s = Shader::new(false);
        let b = s.entry;
        let ptr_x = s.m.global("nx", s.t.f32, 3);
        let ptr_i = s.m.global("ni", s.t.i32, 3);
        let ptr_o = s.m.global("no", s.t.f32, 3);
        let x = s.m.load(b, ptr_x);
        let iv = s.m.load(b, ptr_i);
        let s1 = s.op(b, "unary.f32", Attr::ReadNone, s.t.f32, 7, &[x]);
        let s2 = s.op(b, "unary.f32", Attr::ReadNone, s.t.f32, 7, &[s1]);
        let zero = s.m.i32(0);
        let one = s.m.i32(1);
        let c = s.m.cmp(b, pred::NE, iv, zero);
        let sel = s.m.select(b, c, one, zero);
        let cmp2 = s.m.cmp(b, pred::NE, sel, zero);
        let out = s.m.select(b, cmp2, s2, x);
        s.m.store(b, ptr_o, out);
        s.m.terminate(b, Term::Ret);

        assert!(s.m.simplify_nextgen_idioms());
        let V::Inst(oid) = out else { unreachable!() };
        assert!(
            matches!(s.m.insts[oid as usize].op, Op::Select(cc, t, _) if cc == c && t == s1),
            "expected sat(sat(x)) -> sat(x) and ne(select(c,1,0),0) -> c"
        );
    }

    #[test]
    fn simplify_nextgen_idioms_keeps_abs_of_sat_and_merges_chained_umin() {
        let mut s = Shader::new(false);
        let b = s.entry;
        let ptr_x = s.m.global("nx", s.t.f32, 3);
        let ptr_i = s.m.global("ni", s.t.i32, 3);
        let ptr_o = s.m.global("no", s.t.f32, 3);
        let ptr_u = s.m.global("nu", s.t.i32, 3);
        let x = s.m.load(b, ptr_x);
        let i = s.m.load(b, ptr_i);
        let sat = s.op(b, "unary.f32", Attr::ReadNone, s.t.f32, 7, &[x]);
        let abs = s.op(b, "unary.f32", Attr::ReadNone, s.t.f32, 6, &[sat]);
        s.m.store(b, ptr_o, abs);
        let k8 = s.m.i32(8);
        let k4 = s.m.i32(4);
        let inner = s.op(b, "binary.i32", Attr::ReadNone, s.t.i32, 40, &[i, k8]);
        let outer = s.op(b, "binary.i32", Attr::ReadNone, s.t.i32, 40, &[inner, k4]);
        s.m.store(b, ptr_u, outer);
        s.m.terminate(b, Term::Ret);
        assert!(s.m.simplify_nextgen_idioms());
        let V::Inst(o) = outer else { unreachable!() };
        let Op::Call(_, args) = &s.m.insts[o as usize].op else { unreachable!() };
        assert_eq!(args[1..], [i, k4], "umin(umin(x, 8), 4) is umin(x, 4)");
        let V::Inst(a) = abs else { unreachable!() };
        assert!(matches!(s.m.insts[a as usize].op, Op::Call(..)), "abs(sat(x)) is not folded");
    }

    #[test]
    fn fold_exec_masks_answers_a_vote_on_the_branch_condition() {
        let mut s = Shader::new(false);
        let entry = s.entry;
        let then = s.m.new_block();
        let other = s.m.new_block();
        let ptr_x = s.m.global("fx", s.t.i32, 3);
        let ptr_o = s.m.global("fo", s.t.i32, 3);
        let x = s.m.load(entry, ptr_x);
        let zero = s.m.i32(0);
        let cond = s.m.cmp(entry, pred::NE, x, zero);
        s.m.terminate(entry, Term::CondBr(cond, then, other));
        let vote = s.op(then, "waveAnyTrue", Attr::ReadOnly, s.t.i1, 113, &[cond]);
        let wide = s.m.cast(then, Cast::ZExt, vote, s.t.i32);
        s.m.store(then, ptr_o, wide);
        s.m.terminate(then, Term::Ret);
        let vote2 = s.op(other, "waveAnyTrue", Attr::ReadOnly, s.t.i1, 113, &[cond]);
        let vote3 = s.op(other, "waveAnyTrue", Attr::ReadOnly, s.t.i1, 113, &[cond]);
        let both = s.m.bin(other, Bin::Or, vote2, vote3);
        let wide = s.m.cast(other, Cast::ZExt, both, s.t.i32);
        s.m.store(other, ptr_o, wide);
        s.m.terminate(other, Term::Ret);

        assert!(s.m.fold_exec_masks());
        let t = s.m.bool(true);
        let f = s.m.bool(false);
        let V::Inst(w) = wide else { unreachable!() };
        let _ = w;
        assert_eq!(count_calls(&s.m, "dx.op.waveAnyTrue"), 0);
        let Some(Op::Cast(_, v)) = s.m.blocks[then].body.iter().find_map(|&i| match s.m.insts[i as usize].op {
            Op::Cast(c, v) => Some(Op::Cast(c, v)),
            _ => None,
        }) else {
            panic!("cast kept")
        };
        assert_eq!(v, t, "the true edge votes true");
        let Some(&Op::Bin(Bin::Or, a, b)) = s.m.blocks[other].body.iter().find_map(|&i| match &s.m.insts[i as usize].op {
            op @ Op::Bin(Bin::Or, ..) => Some(op),
            _ => None,
        }) else {
            panic!("or kept")
        };
        assert_eq!((a, b), (f, f), "the false edge votes false, twice");
    }

    #[test]
    fn fold_exec_masks_merges_repeated_votes_and_skips_pixel_shaders() {
        let build = |pixel: bool| {
            let mut s = Shader::new(false);
            let b = s.entry;
            s.m.pixel = pixel;
            let ptr_x = s.m.global("fx", s.t.i32, 3);
            let ptr_o = s.m.global("fo", s.t.i32, 3);
            let x = s.m.load(b, ptr_x);
            let zero = s.m.i32(0);
            let p = s.m.cmp(b, pred::NE, x, zero);
            let v1 = s.op(b, "waveAnyTrue", Attr::ReadOnly, s.t.i1, 113, &[p]);
            let v2 = s.op(b, "waveAnyTrue", Attr::ReadOnly, s.t.i1, 113, &[p]);
            let o = s.m.bin(b, Bin::And, v1, v2);
            let w = s.m.cast(b, Cast::ZExt, o, s.t.i32);
            s.m.store(b, ptr_o, w);
            s.m.terminate(b, Term::Ret);
            s
        };
        let mut s = build(false);
        assert!(s.m.fold_exec_masks());
        assert_eq!(count_calls(&s.m, "dx.op.waveAnyTrue"), 1);
        let mut s = build(true);
        assert!(!s.m.fold_exec_masks());
        assert_eq!(count_calls(&s.m, "dx.op.waveAnyTrue"), 2);
    }

    #[test]
    fn coalesce_raw_reads_widens_neighbouring_host_table_reads() {
        let mut s = Shader::new(false);
        let b = s.entry;
        let ptr_o = s.m.global("ro", s.t.i32, 3);
        let h = s.root_srv_handle(SLOT_TABLES);
        let k0 = s.m.i32(0);
        let k4 = s.m.i32(4);
        let l0 = s.raw_buffer_load_i32(b, h, k0, 1, 4, true);
        let l1 = s.raw_buffer_load_i32(b, h, k4, 1, 4, true);
        let e0 = s.m.extract(b, l0, 0);
        let e1 = s.m.extract(b, l1, 0);
        let sum = s.m.bin(b, Bin::Add, e0, e1);
        s.m.store(b, ptr_o, sum);
        s.m.terminate(b, Term::Ret);

        assert!(s.m.coalesce_raw_reads());
        assert_eq!(count_calls(&s.m, "dx.op.rawBufferLoad.i32"), 1);
        let V::Inst(e1) = e1 else { unreachable!() };
        assert!(matches!(s.m.insts[e1 as usize].op, Op::Extract(r, 1) if r == l0));
        let V::Inst(first) = l0 else { unreachable!() };
        let Op::Call(_, args) = &s.m.insts[first as usize].op else { unreachable!() };
        assert_eq!(s.m.int_k(args[4]), Some((8, 3)));
    }

    #[test]
    fn coalesce_raw_reads_keeps_reads_apart_across_a_store_and_on_unproven_handles() {
        let mut s = Shader::new(false);
        let b = s.entry;
        let ptr_o = s.m.global("ro", s.t.i32, 3);
        let h = s.root_srv_handle(SLOT_TABLES);
        let other = s.root_srv_handle(7);
        let k0 = s.m.i32(0);
        let k4 = s.m.i32(4);
        let l0 = s.raw_buffer_load_i32(b, h, k0, 1, 4, true);
        let e0 = s.m.extract(b, l0, 0);
        s.m.store(b, ptr_o, e0);
        let l1 = s.raw_buffer_load_i32(b, h, k4, 1, 4, true);
        let e1 = s.m.extract(b, l1, 0);
        let m0 = s.raw_buffer_load_i32(b, other, k0, 1, 4, true);
        let m1 = s.raw_buffer_load_i32(b, other, k4, 1, 4, true);
        let f0 = s.m.extract(b, m0, 0);
        let f1 = s.m.extract(b, m1, 0);
        let sum = s.m.bin(b, Bin::Add, e1, f0);
        let sum = s.m.bin(b, Bin::Add, sum, f1);
        s.m.store(b, ptr_o, sum);
        s.m.terminate(b, Term::Ret);
        assert!(!s.m.coalesce_raw_reads());
        assert_eq!(count_calls(&s.m, "dx.op.rawBufferLoad.i32"), 4);
    }
}
