//! Recover structured fast-skip branches around expensive private lighting,
//! shadow, and material dependency cones feeding one or more `Select` ops.
//!
//! Not the guarded-demand pass of `guarded_facts.rs` (`GUARDED`): that one
//! simplifies values; this one adds branches.
//!
//! Supports:
//! - Statically wave-uniform predicates (`CondBr(cond, ...)`), merging via
//!   direct `Phi([(taken, arm), (bypass, pre)])`.
//! - Spatially coherent per-lane predicates (`LARP_WAVE_FAST_SKIP`, default on
//!   for compute on every host but AMD; `LARP_PIXEL_WAVE_SKIP=1` opt-in for
//!   uniform-only pixel regions): emits `dx.op.waveAnyTrue(113, pred)` so an
//!   entire Wave32 skips heavy texture/buffer/ALU evaluation when no active
//!   lane needs it, while preserving exact per-lane `Select(cond, t, f)`
//!   inside `arm` when mixed lanes are active.
//! - Natural-loop interior blocks (`LARP_LOOP_LIGHTING_GATES`, default on on
//!   every host but AMD), preserving loop headers, backedges, and self-loop PHIs.
//!
//! Safety invariants:
//! - Only pure ALU/math intrinsics and explicit-LOD read-only resource loads
//!   move into the gated arm.
//! - Implicit-LOD `Sample`/`SampleBias`/`SampleCmp`/`SampleGrad`/`CalculateLOD`,
//!   derivatives (`DerivCoarseX/Y`, `DerivFineX/Y`), quad ops, wave ops,
//!   UAV/memory stores, atomics, barriers, and `discard` are never moved and
//!   act as hard collection fences.
//! - Pixel stages NEVER emit dynamic `waveAnyTrue` fast-skip branches because
//!   `waveAnyTrue` excludes helper lanes that downstream derivatives may read.

use std::collections::HashMap;

use super::super::{Attr, Bin, Const, Inst, Module, Op, Term, TypeDef, V, for_each_operand, successors};
use super::{Effect, dominates};

/// Wave-uniformity per instruction, from [`Module::wave_uniform_values`].
struct Uniform {
    value: Vec<bool>,
}

/// Weighted cost thresholds for hoisting a private dependency cone into a branch.
const UNIFORM_MIN_COST: u32 = 16;
const UNIFORM_MIN_PURE_INSTS: usize = 10;
const WAVE_SKIP_MIN_COST: u32 = 24;
const WAVE_SKIP_MIN_PURE_INSTS: usize = 18;
const MAX_GROUP_SELECTS: usize = 16;
const MAX_SCAN_BACK: usize = 192;
const MAX_GATES_PER_SHADER: usize = 16;
const MAX_BLOCKS_FOR_GATING: usize = 2048;

struct Gate {
    condition: V,
    take_true: bool,
    /// True when `condition` is per-lane and requires `dx.op.waveAnyTrue` + in-arm `Select`.
    dynamic_uniform: bool,
    start: usize,
    end: usize,
    moved: Vec<u32>,
}

#[derive(Clone, Copy)]
struct ConeStats {
    cost: u32,
    tex_ops: u32,
    mem_ops: u32,
    insts: usize,
}

impl Module {
    /// Adds the fast-skip gates the switches allow to a `pixel` or compute stage; how many.
    pub(crate) fn guard_material_work(&mut self, pixel: bool) -> usize {
        if !crate::emit::lighting_gates_enabled()
            || self.blocks.is_empty()
            || self.blocks.len() > MAX_BLOCKS_FOR_GATING
        {
            return 0;
        }
        if pixel && !crate::emit::pixel_wave_skip_enabled() {
            return 0;
        }
        // `dx.op.waveAnyTrue` excludes pixel helper lanes, which can corrupt
        // downstream screen-space derivatives or quad ops; disallow dynamic
        // wave skipping in pixel stages unconditionally.
        let allow_wave_skip = crate::emit::wave_fast_skip_enabled() && !pixel;
        let allow_loops = crate::emit::loop_lighting_gates_enabled();
        // A branch on a value the whole wave agrees on needs no vote. Taken on NVIDIA and
        // Intel hosts only.
        let allow_uniform = crate::emit::host_nvidia() || crate::emit::host_is_intel();
        if !allow_uniform && !allow_wave_skip {
            return 0;
        }
        self.guard_material_work_with(allow_uniform, allow_wave_skip, allow_loops, pixel)
    }

    pub(crate) fn guard_material_work_with(
        &mut self,
        allow_uniform: bool,
        allow_wave_skip: bool,
        allow_loops: bool,
        pixel: bool,
    ) -> usize {
        // Hard quad-lane safety invariant: pixel stages never use dynamic `waveAnyTrue`.
        let allow_wave_skip = allow_wave_skip && !pixel;
        if (!allow_uniform && !allow_wave_skip)
            || self.blocks.is_empty()
            || self.blocks.len() > MAX_BLOCKS_FOR_GATING
        {
            return 0;
        }
        let ua = if allow_uniform {
            self.wave_uniform_values()
        } else {
            None
        };
        let allow_uniform = allow_uniform && ua.is_some();
        if !allow_uniform && !allow_wave_skip {
            return 0;
        }
        let in_loop = if allow_loops {
            Vec::new()
        } else {
            self.natural_loop_blocks()
        };
        let effects = self.effects();
        let mut uses = vec![0usize; self.insts.len()];
        for block in &self.blocks {
            for &id in block.phis.iter().chain(&block.body) {
                for_each_operand(&self.insts[id as usize].op, |v| {
                    if let V::Inst(i) = v {
                        uses[i as usize] += 1;
                    }
                });
            }
            if let Some(Term::CondBr(V::Inst(i), ..)) = block.term {
                uses[i as usize] += 1;
            }
        }

        let mut inserted = 0usize;
        let mut remaining = MAX_GATES_PER_SHADER;
        let orig_blocks = self.blocks.len();
        for b in 0..orig_blocks {
            if remaining == 0 {
                break;
            }
            if (!allow_loops && in_loop[b]) || self.blocks[b].term.is_none() {
                continue;
            }
            let body = &self.blocks[b].body;
            let mut best: Option<(u32, Gate)> = None;
            let mut start = 0;
            while start < body.len() {
                let Op::Select(cond @ V::Inst(cond_id), _, _) = self.insts[body[start] as usize].op else {
                    start += 1;
                    continue;
                };
                let mut end = start + 1;
                while end < body.len()
                    && end - start < MAX_GROUP_SELECTS
                    && matches!(self.insts[body[end] as usize].op, Op::Select(c, ..) if c == cond)
                {
                    end += 1;
                }
                let types_ok = body[start..end].iter().all(|&id| {
                    matches!(
                        self.types[self.insts[id as usize].ty.0 as usize],
                        TypeDef::Int(32) | TypeDef::Int(1) | TypeDef::Float
                    )
                });
                if types_ok {
                    let is_uniform = allow_uniform
                        && ua.as_ref().is_some_and(|ua| ua.value[cond_id as usize]);
                    if is_uniform || allow_wave_skip {
                        let dynamic_uniform = !is_uniform;
                        for take_true in [true, false] {
                            if let Some((moved, stats)) = self.private_material_arm(
                                body,
                                start,
                                end,
                                cond,
                                take_true,
                                dynamic_uniform,
                                &uses,
                                &effects,
                            ) {
                                if best.as_ref().is_none_or(|(c, _)| stats.cost > *c) {
                                    best = Some((
                                        stats.cost,
                                        Gate {
                                            condition: cond,
                                            take_true,
                                            dynamic_uniform,
                                            start,
                                            end,
                                            moved,
                                        },
                                    ));
                                }
                            }
                        }
                    }
                }
                start = end;
            }
            if let Some((_, gate)) = best {
                self.split_material_arm(b, gate, &mut uses);
                remaining -= 1;
                inserted += 1;
            }
        }
        inserted
    }

    /// Which values every lane of a wave holds the same, or `None` when the CFG is not
    /// reducible. Deliberately smaller than a path-sensitive analysis: constants, pure
    /// arithmetic and handles of uniform operands, constant-buffer reads, group ids and wave
    /// reductions are uniform; a phi is when all its incoming values are and every branch
    /// on the way to it from its immediate dominator is on a uniform condition. Memory
    /// reads, lane and thread ids, and everything unknown are not. A value is taken uniform
    /// only from a proof (the sets only grow from "none"; a phi's own cycle counts as itself).
    fn wave_uniform_values(&self) -> Option<Uniform> {
        let tree = self.dominator_tree();
        let mut number = vec![usize::MAX; self.blocks.len()];
        for (k, &b) in tree.order.iter().enumerate() {
            number[b] = k;
        }
        for &b in &tree.order {
            for &s in successors(self.blocks[b].term).iter() {
                if number[s] <= number[b] && !dominates(&tree.idom, s, b) {
                    return None;
                }
            }
        }
        let mut uniform = vec![false; self.insts.len()];
        let is_u = |uniform: &[bool], v: V| match v {
            V::Const(_) | V::Global(_) | V::Func(_) => true,
            V::Inst(x) => uniform[x as usize],
        };
        for _ in 0..8 {
            let mut changed = false;
            for &b in &tree.order {
                let dom_b = tree.idom[b];
                if !self.blocks[b].phis.is_empty() && b != 0 && dom_b != usize::MAX {
                    let ctrl_uniform = tree.preds[b].iter().all(|&pred| {
                        let mut cur = pred;
                        loop {
                            if let Some(Term::CondBr(cond, ..)) = self.blocks[cur].term
                                && !is_u(&uniform, cond)
                            {
                                return false;
                            }
                            if cur == dom_b {
                                return true;
                            }
                            let next = tree.idom[cur];
                            if next == usize::MAX || next == cur {
                                return false;
                            }
                            cur = next;
                        }
                    });
                    if ctrl_uniform {
                        for &pid in &self.blocks[b].phis {
                            if uniform[pid as usize] {
                                continue;
                            }
                            if let Op::Phi(inc) = &self.insts[pid as usize].op
                                && !inc.is_empty()
                                && inc.iter().all(|&(v, _)| match v {
                                    V::Inst(x) if x == pid => true,
                                    v => is_u(&uniform, v),
                                })
                            {
                                uniform[pid as usize] = true;
                                changed = true;
                            }
                        }
                    }
                }
                for &id in &self.blocks[b].body {
                    if uniform[id as usize] {
                        continue;
                    }
                    let u = match &self.insts[id as usize].op {
                        Op::Bin(_, a, b) | Op::Cmp(_, a, b) => {
                            is_u(&uniform, *a) && is_u(&uniform, *b)
                        }
                        Op::Cast(_, a) | Op::Extract(a, _) => is_u(&uniform, *a),
                        Op::Select(c, a, b) => {
                            is_u(&uniform, *c) && is_u(&uniform, *a) && is_u(&uniform, *b)
                        }
                        Op::Call(f, args) => {
                            let name = self.func_name(*f);
                            let name = name.strip_prefix("dx.op.").unwrap_or(name);
                            let rest_u =
                                || args.len() > 1 && args[1..].iter().all(|&a| is_u(&uniform, a));
                            if name == "groupId.i32"
                                || name.starts_with("waveReadLaneFirst")
                                || name.starts_with("waveActive")
                                || name.starts_with("waveAll")
                                || name.starts_with("waveAny")
                            {
                                true
                            } else if name == "annotateHandle" || name == "getDimensions" {
                                args.get(1).is_some_and(|&h| is_u(&uniform, h))
                            } else if name.starts_with("cbufferLoadLegacy")
                                || name == "createHandleFromBinding"
                                || name.starts_with("binary.")
                                || name.starts_with("unary.")
                                || name.starts_with("tertiary.")
                                || name.starts_with("unaryBits.")
                                || name.starts_with("dot")
                                || matches!(
                                    name,
                                    "legacyF16ToF32" | "legacyF32ToF16" | "makeDouble" | "splitDouble"
                                )
                            {
                                // Not the screen-space derivatives: they read the quad.
                                !(name.starts_with("unary.f32")
                                    && args
                                        .first()
                                        .and_then(|&v| self.int_k(v))
                                        .is_some_and(|(_, k)| matches!(k, 83..=86)))
                                    && rest_u()
                            } else if name == "createHandleFromHeap" {
                                args.get(1).is_some_and(|&i| is_u(&uniform, i))
                                    && args
                                        .get(3)
                                        .and_then(|&nu| self.int_k(nu))
                                        .is_some_and(|(_, v)| v == 0)
                            } else {
                                false
                            }
                        }
                        _ => false,
                    };
                    if u {
                        uniform[id as usize] = true;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        Some(Uniform { value: uniform })
    }

    /// An exact SRV read: explicit-LOD or texel addressing, which depends on neither
    /// derivatives nor which lanes run it. UAV, ROV, coherent, raw and structured
    /// views are excluded.
    pub(super) fn material_read(&self, id: u32) -> Option<u32> {
        let Op::Call(f, args) = &self.insts[id as usize].op else {
            return None;
        };
        let op = self.func_name(*f).strip_prefix("dx.op.")?.split('.').next()?;
        if !matches!(op, "textureLoad" | "sampleLevel" | "sampleCmpLevelZero" | "bufferLoad") {
            return None;
        }
        let V::Inst(h) = *args.get(1)? else { return None };
        let Op::Call(a, annotate) = &self.insts[h as usize].op else {
            return None;
        };
        if self.func_name(*a) != "dx.op.annotateHandle" {
            return None;
        }
        let [_, _, V::Const(props)] = annotate[..] else {
            return None;
        };
        let Const::Aggregate(words) = &self.consts[props as usize].1 else {
            return None;
        };
        matches!(self.int_k(V::Const(*words.first()?)), Some((32, 1..=7 | 9 | 10))).then_some(*f)
    }

    fn natural_loop_blocks(&self) -> Vec<bool> {
        let nb = self.blocks.len();
        let mut inside = vec![false; nb];
        let tree = self.dominator_tree();
        let mut work = Vec::new();
        for &h in &tree.order {
            let tails: Vec<usize> = tree.preds[h]
                .iter()
                .copied()
                .filter(|&p| p < nb && dominates(&tree.idom, h, p))
                .collect();
            if tails.is_empty() {
                continue;
            }
            let mut seen = vec![false; nb];
            seen[h] = true;
            inside[h] = true;
            work.clear();
            for t in tails {
                if !seen[t] {
                    seen[t] = true;
                    inside[t] = true;
                    work.push(t);
                }
            }
            while let Some(b) = work.pop() {
                for &q in &tree.preds[b] {
                    if q < nb && !seen[q] {
                        seen[q] = true;
                        inside[q] = true;
                        work.push(q);
                    }
                }
            }
        }
        inside
    }

    /// Explicitly identifies any implicit-derivative, quad-neighbour, or
    /// wave-lane operation that must NEVER be hoisted across control flow.
    fn is_implicit_derivative_or_neighbour_op(&self, id: u32, effects: &[Effect]) -> bool {
        if matches!(self.class(effects, id), Effect::Writes | Effect::Lanes) {
            return true;
        }
        let Op::Call(f, args) = &self.insts[id as usize].op else {
            return false;
        };
        let name = self.func_name(*f);
        if name.starts_with("dx.op.sample.")
            || name.starts_with("dx.op.sampleBias.")
            || name.starts_with("dx.op.sampleCmp.")
            || name.starts_with("dx.op.sampleGrad.")
            || name.starts_with("dx.op.calculateLOD.")
            || name.starts_with("dx.op.deriv")
            || name.starts_with("dx.op.quad")
            || name.starts_with("dx.op.wave")
        {
            return true;
        }
        if name == "dx.op.unary.f32" {
            let code = args.first().and_then(|&v| self.int_k(v)).map(|(_, k)| k);
            // DXIL unary.f32 opcodes 83..=86 are screen-space derivatives
            // (DerivCoarseX/Y, DerivFineX/Y); never hoist across control flow.
            if matches!(code, Some(83..=86)) {
                return true;
            }
        }
        false
    }

    /// Returns `(cost, is_tex, is_mem)` if `id` is a side-effect-free,
    /// derivative-free, wave-independent operation safe to move into a
    /// guarded branch arm. Returns `None` for any disallowed operation.
    fn safe_speculative_op(&self, id: u32, effects: &[Effect]) -> Option<(u32, bool, bool)> {
        if self.is_implicit_derivative_or_neighbour_op(id, effects) {
            return None;
        }
        match &self.insts[id as usize].op {
            Op::Bin(Bin::SDiv | Bin::UDiv | Bin::URem, ..) => Some((2, false, false)),
            Op::Bin(..) | Op::Cast(..) | Op::Cmp(..) | Op::Extract(..) | Op::Select(..) => {
                Some((1, false, false))
            }
            Op::Call(f, args) => {
                let name = self.func_name(*f);
                if self.material_read(id).is_some()
                    || name.starts_with("dx.op.textureLoad.")
                    || name.starts_with("dx.op.sampleLevel.")
                    || name.starts_with("dx.op.sampleCmpLevelZero.")
                    || name.starts_with("dx.op.textureGather.")
                    || name.starts_with("dx.op.textureGatherCmp.")
                {
                    return Some((10, true, true));
                }
                if name.starts_with("dx.op.rawBufferLoad.") || name.starts_with("dx.op.bufferLoad.")
                {
                    return Some((4, false, true));
                }
                if name.starts_with("dx.op.cbufferLoadLegacy.")
                    || name.starts_with("dx.op.cbufferLoad.")
                {
                    return Some((2, false, true));
                }
                if matches!(
                    name,
                    "dx.op.createHandleFromBinding"
                        | "dx.op.createHandleFromHeap"
                        | "dx.op.annotateHandle"
                        | "dx.op.getDimensions"
                ) {
                    return Some((1, false, false));
                }
                if matches!(
                    name,
                    "dx.op.dot2.f32"
                        | "dx.op.dot3.f32"
                        | "dx.op.dot4.f32"
                        | "dx.op.tertiary.f32"
                ) {
                    return Some((2, false, false));
                }
                if name == "dx.op.unary.f32" {
                    let code = args.first().and_then(|&v| self.int_k(v)).map(|(_, k)| k);
                    if matches!(code, Some(83..=86)) {
                        return None;
                    }
                    let cost = if matches!(code, Some(12..=25)) { 2 } else { 1 };
                    return Some((cost, false, false));
                }
                if matches!(
                    name,
                    "dx.op.binary.f32"
                        | "dx.op.unary.i32"
                        | "dx.op.binary.i32"
                        | "dx.op.tertiary.i32"
                        | "dx.op.unaryBits.i32"
                        | "dx.op.isSpecialFloat.f32"
                        | "dx.op.legacyF16ToF32"
                        | "dx.op.legacyF32ToF16"
                        | "dx.op.makeDouble"
                        | "dx.op.splitDouble"
                ) {
                    return Some((1, false, false));
                }
                None
            }
            _ => None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn private_material_arm(
        &self,
        body: &[u32],
        start: usize,
        end: usize,
        cond: V,
        take_true: bool,
        dynamic_uniform: bool,
        uses: &[usize],
        effects: &[Effect],
    ) -> Option<(Vec<u32>, ConeStats)> {
        let mut needed: HashMap<u32, usize> = HashMap::default();
        for &id in &body[start..end] {
            let Op::Select(_, t, f) = self.insts[id as usize].op else {
                return None;
            };
            // All results become parallel PHIs at the join. A later select in this
            // group cannot consume an earlier result in the same group.
            if [t, f]
                .iter()
                .any(|v| matches!(v, V::Inst(i) if body[start..end].contains(i)))
            {
                return None;
            }
            let chosen = if take_true { t } else { f };
            if let V::Inst(src) = chosen {
                *needed.entry(src).or_default() += 1;
            }
        }
        if needed.is_empty() {
            return None;
        }
        let mut moved = Vec::new();
        let mut cost = 0u32;
        let mut tex_ops = 0u32;
        let mut mem_ops = 0u32;
        for &id in body[..start].iter().rev().take(MAX_SCAN_BACK) {
            let Some((op_cost, is_tex, is_mem)) = self.safe_speculative_op(id, effects) else {
                // Hard fence: never move loads or expressions across stores,
                // barriers, wave ops, derivatives, or unknown calls.
                break;
            };
            // Condition stays in the pre-block `b` for CondBr / waveAnyTrue.
            if V::Inst(id) == cond {
                continue;
            }
            // Only move instructions whose EVERY user in the entire function is
            // already inside this private arm (external uses pin the def in `b`).
            if needed.get(&id) != Some(&uses[id as usize]) {
                continue;
            }
            moved.push(id);
            cost = cost.saturating_add(op_cost);
            tex_ops += u32::from(is_tex);
            mem_ops += u32::from(is_mem);
            for_each_operand(&self.insts[id as usize].op, |v| {
                if let V::Inst(src) = v {
                    *needed.entry(src).or_default() += 1;
                }
            });
        }
        let stats = ConeStats {
            cost,
            tex_ops,
            mem_ops,
            insts: moved.len(),
        };
        let worthwhile = if dynamic_uniform {
            stats.cost >= WAVE_SKIP_MIN_COST
                && (stats.tex_ops >= 1
                    || stats.mem_ops >= 3
                    || stats.insts >= WAVE_SKIP_MIN_PURE_INSTS)
        } else {
            stats.cost >= UNIFORM_MIN_COST
                && (stats.mem_ops >= 1 || stats.insts >= UNIFORM_MIN_PURE_INSTS)
        };
        if !worthwhile {
            return None;
        }
        moved.reverse();
        Some((moved, stats))
    }

    fn split_material_arm(&mut self, b: usize, gate: Gate, uses: &mut [usize]) {
        let arm = self.new_block();
        let join = self.new_block();
        let mut body = std::mem::take(&mut self.blocks[b].body);
        self.blocks[join].body = body.split_off(gate.end);
        let selects = body.split_off(gate.start);
        let mut moving = gate.moved.iter().copied().peekable();
        body.retain(|id| moving.next_if_eq(id).is_none());
        self.blocks[b].body = body;
        self.blocks[arm].body = gate.moved;

        // Retarget outgoing edges of `b` (including self-loops `b -> b`) so PHIs
        // in successors receive incoming edges from `join`.
        let term = self.blocks[b].term.take();
        for &succ in successors(term).iter() {
            for &phi in &self.blocks[succ].phis {
                if let Op::Phi(ref mut incoming) = self.insts[phi as usize].op {
                    for (_, pred) in incoming {
                        if *pred == b {
                            *pred = join;
                        }
                    }
                }
            }
        }
        self.blocks[join].term = term;
        self.blocks[arm].term = Some(Term::Br(join));

        if gate.dynamic_uniform {
            // Emit `pred = take_true ? cond : !cond`, `any = waveAnyTrue(pred)`,
            // `CondBr(any, arm, join)`. Inside `arm`, keep exact per-lane
            // `Select(cond, t, f)` so inactive lanes in a mixed wave still
            // produce `bypass` identically.
            let i1_ty = self.int(1);
            let i32_ty = self.int(32);
            let vote_pred = if gate.take_true {
                gate.condition
            } else {
                let true_v = self.bool(true);
                let not_id = self.insts.len() as u32;
                self.insts.push(Inst {
                    ty: i1_ty,
                    op: Op::Bin(Bin::Xor, gate.condition, true_v),
                });
                self.blocks[b].body.push(not_id);
                V::Inst(not_id)
            };
            if let V::Inst(ci) = gate.condition
                && let Some(u) = uses.get_mut(ci as usize)
            {
                *u += 1;
            }
            let sig = self.func_ty(i1_ty, vec![i32_ty, i1_ty]);
            self.ptr(sig);
            let V::Func(f_any) =
                self.function("dx.op.waveAnyTrue", sig, Some(Attr::NoUnwind), false)
            else {
                unreachable!()
            };
            let op_any = self.i32(113);
            let any_id = self.insts.len() as u32;
            self.insts.push(Inst {
                ty: i1_ty,
                op: Op::Call(f_any, vec![op_any, vote_pred]),
            });
            self.blocks[b].body.push(any_id);
            self.blocks[b].term = Some(Term::CondBr(V::Inst(any_id), arm, join));

            for &id in &selects {
                let ty = self.insts[id as usize].ty;
                let Op::Select(cond, t, f) = self.insts[id as usize].op else {
                    unreachable!()
                };
                let bypass = if gate.take_true { f } else { t };
                if let V::Inst(bi) = bypass
                    && let Some(u) = uses.get_mut(bi as usize)
                {
                    *u += 1;
                }
                let arm_sel_id = self.insts.len() as u32;
                self.insts.push(Inst {
                    ty,
                    op: Op::Select(cond, t, f),
                });
                self.blocks[arm].body.push(arm_sel_id);
                self.insts[id as usize].op = Op::Phi(vec![(V::Inst(arm_sel_id), arm), (bypass, b)]);
            }
        } else {
            let (yes, no) = if gate.take_true { (arm, join) } else { (join, arm) };
            self.blocks[b].term = Some(Term::CondBr(gate.condition, yes, no));
            for &id in &selects {
                let Op::Select(_, t, f) = self.insts[id as usize].op else {
                    unreachable!()
                };
                let (taken, bypass) = if gate.take_true { (t, f) } else { (f, t) };
                self.insts[id as usize].op = Op::Phi(vec![(taken, arm), (bypass, b)]);
            }
        }
        self.blocks[join].phis = selects;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::bitcode::pred;

    #[test]
    fn wave_fast_skip_emits_wave_any_true_and_preserves_mixed_lane_select() {
        let mut s = crate::emit::shader::Shader::new(false);
        let b = s.entry;
        let ptr_c = s.m.global("gc", s.t.i32, 3);
        let ptr_x = s.m.global("gx", s.t.f32, 3);
        let ptr_o0 = s.m.global("go0", s.t.f32, 3);
        let ptr_o1 = s.m.global("go1", s.t.f32, 3);
        let lane = s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
        let c_val = s.m.load(b, ptr_c);
        let x = s.m.load(b, ptr_x);
        let sum_lane = s.m.bin(b, Bin::Add, c_val, lane);
        let zero_i = s.m.i32(0);
        let cond = s.m.cmp(b, pred::NE, sum_lane, zero_i);
        // Build an expensive private RGB cone (18 pure ALU + FMad ops) feeding two selects.
        let one = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..16 {
            acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
        }
        let r0 = s.op(b, "unary.f32", Attr::ReadNone, s.t.f32, 24, &[acc]);
        let r1 = s.m.bin(b, Bin::Mul, acc, one);
        let zero_f = s.m.f32(0.0f32.to_bits());
        let sel0 = s.m.select(b, cond, r0, zero_f);
        let sel1 = s.m.select(b, cond, r1, zero_f);
        s.m.store(b, ptr_o0, sel0);
        s.m.store(b, ptr_o1, sel1);
        s.m.terminate(b, Term::Ret);

        let before_blocks = s.m.blocks.len();
        let gates = s.m.guard_material_work_with(false, true, true, false);
        assert_eq!(gates, 1);
        assert_eq!(s.m.blocks.len(), before_blocks + 2, "expected arm + join blocks");
        let any_calls: usize = s.m.blocks[b]
            .body
            .iter()
            .filter(|&&id| matches!(s.m.insts[id as usize].op, Op::Call(f, _) if s.m.funcs[f as usize].name == "dx.op.waveAnyTrue"))
            .count();
        assert_eq!(any_calls, 1, "per-lane gate must emit dx.op.waveAnyTrue");
        // Verify arm still executes per-lane Select(cond, t, f) for both results.
        let arm = before_blocks;
        let arm_selects = s.m.blocks[arm]
            .body
            .iter()
            .filter(|&&id| matches!(s.m.insts[id as usize].op, Op::Select(c, _, _) if c == cond))
            .count();
        assert_eq!(arm_selects, 2, "arm must preserve per-lane selects for mixed waves");
        // Join block has both PHIs merging arm select and bypass zero.
        let join = before_blocks + 1;
        assert_eq!(s.m.blocks[join].phis.len(), 2);
    }

    #[test]
    fn inverted_polarity_wave_fast_skip_emits_xor_and_wave_any_true() {
        let mut s = crate::emit::shader::Shader::new(false);
        let b = s.entry;
        let ptr_x = s.m.global("ix", s.t.f32, 3);
        let ptr_o = s.m.global("io", s.t.f32, 3);
        let lane = s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
        let zero_i = s.m.i32(0);
        let cond = s.m.cmp(b, pred::EQ, lane, zero_i);
        let x = s.m.load(b, ptr_x);
        let one = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..18 {
            acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
        }
        let zero_f = s.m.f32(0.0f32.to_bits());
        // Heavy cone is on the FALSE arm (`take_true == false`).
        let sel = s.m.select(b, cond, zero_f, acc);
        s.m.store(b, ptr_o, sel);
        s.m.terminate(b, Term::Ret);

        let before = s.m.blocks.len();
        s.m.guard_material_work_with(false, true, true, false);
        assert_eq!(s.m.blocks.len(), before + 2);
        let has_not = s.m.blocks[b]
            .body
            .iter()
            .any(|&id| matches!(s.m.insts[id as usize].op, Op::Bin(Bin::Xor, c, _) if c == cond));
        assert!(has_not, "false-arm wave skip must negate cond before waveAnyTrue");
    }

    #[test]
    fn loop_lighting_gate_retargets_self_loop_phis_cleanly() {
        let mut s = crate::emit::shader::Shader::new(false);
        let entry = s.entry;
        let loop_b = s.m.new_block();
        let exit_b = s.m.new_block();
        let ptr_x = s.m.global("lx", s.t.f32, 3);
        let ptr_o = s.m.global("lo", s.t.f32, 3);
        let x = s.m.load(entry, ptr_x);
        let zero_i = s.m.i32(0);
        let one_i = s.m.i32(1);
        let four_i = s.m.i32(4);
        s.m.terminate(entry, Term::Br(loop_b));

        let iv_id = s.m.insts.len() as u32;
        s.m.insts.push(Inst { ty: s.t.i32, op: Op::Phi(vec![(zero_i, entry)]) });
        s.m.blocks[loop_b].phis.push(iv_id);
        let iv = V::Inst(iv_id);
        let lane = s.op(loop_b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
        let cond = s.m.cmp(loop_b, pred::NE, lane, iv);
        let one_f = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..18 {
            acc = s.op(loop_b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one_f]);
        }
        let zero_f = s.m.f32(0.0f32.to_bits());
        let sel = s.m.select(loop_b, cond, acc, zero_f);
        s.m.store(loop_b, ptr_o, sel);
        let next_iv = s.m.bin(loop_b, Bin::Add, iv, one_i);
        let keep = s.m.cmp(loop_b, pred::IULT, next_iv, four_i);
        if let Op::Phi(ref mut inc) = s.m.insts[iv_id as usize].op {
            inc.push((next_iv, loop_b));
        }
        s.m.terminate(loop_b, Term::CondBr(keep, loop_b, exit_b));
        s.m.terminate(exit_b, Term::Ret);

        // With allow_loops=false, loop block must NOT be split.
        let before = s.m.blocks.len();
        assert_eq!(s.m.guard_material_work_with(false, true, false, false), 0);
        assert_eq!(s.m.blocks.len(), before);

        // With allow_loops=true, loop block splits and retargets backedge PHI cleanly.
        assert_eq!(s.m.guard_material_work_with(false, true, true, false), 1);
        assert_eq!(s.m.blocks.len(), before + 2, "loop block must split when allow_loops=true");
        let join = before + 1;
        let Op::Phi(ref inc) = s.m.insts[iv_id as usize].op else { unreachable!() };
        assert!(inc.contains(&(zero_i, entry)));
        assert!(inc.contains(&(next_iv, join)));
        assert!(!inc.iter().any(|&(_, p)| p == loop_b));
    }

    #[test]
    fn side_effect_fence_blocks_moving_across_store() {
        let mut s = crate::emit::shader::Shader::new(false);
        let b = s.entry;
        let ptr_x = s.m.global("fx", s.t.f32, 3);
        let ptr_side = s.m.global("fside", s.t.f32, 3);
        let ptr_o = s.m.global("fo", s.t.f32, 3);
        let lane = s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
        let zero_i = s.m.i32(0);
        let cond = s.m.cmp(b, pred::NE, lane, zero_i);
        let x = s.m.load(b, ptr_x);
        let one = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..18 {
            acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
        }
        // Intervening store acts as a hard fence between `acc` and `sel`.
        s.m.store(b, ptr_side, one);
        let zero_f = s.m.f32(0.0f32.to_bits());
        let sel = s.m.select(b, cond, acc, zero_f);
        s.m.store(b, ptr_o, sel);
        s.m.terminate(b, Term::Ret);

        let before = s.m.blocks.len();
        s.m.guard_material_work_with(false, true, true, false);
        assert_eq!(s.m.blocks.len(), before, "store fence must block speculative motion");
    }

    #[test]
    fn wave_fast_skip_compute_shader_passes_dxil_validation() {
        let mut s = crate::emit::shader::Shader::new(false);
        s.threads = Some([64, 1, 1]);
        s.lds_dwords = 4;
        let b = s.entry;
        let lds = s.lds();
        let tid = s.op(b, "flattenedThreadIdInGroup.i32", Attr::ReadNone, s.t.i32, 96, &[]);
        let zero_i = s.m.i32(0);
        let one_i = s.m.i32(1);
        let p0 = s.m.element(b, lds, zero_i);
        let p1 = s.m.element(b, lds, one_i);
        let raw_x = s.m.load(b, p0);
        let x = s.m.cast(b, crate::emit::bitcode::Cast::Bitcast, raw_x, s.t.f32);
        let cond = s.m.cmp(b, pred::NE, tid, zero_i);
        let one_f = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..18 {
            acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one_f]);
        }
        let zero_f = s.m.f32(0.0f32.to_bits());
        let sel = s.m.select(b, cond, acc, zero_f);
        let out_bits = s.m.cast(b, crate::emit::bitcode::Cast::Bitcast, sel, s.t.i32);
        s.m.store(b, p1, out_bits);
        s.m.terminate(b, Term::Ret);

        // `finish()` runs `optimise`, then `guard_material_work()`, then sets `WAVE_OPS`.
        let mut blob = crate::emit::with_wave_fast_skip(true, || s.finish());
        if let Some(path) = crate::emit::validator::Validator::default_path() {
            let mut v = crate::emit::validator::Validator::load(Some(&path))
                .expect("load dxil.dll");
            v.validate(&mut blob)
                .expect("DXIL validation of wave-fast-skip guarded compute shader");
        }
    }

    #[test]
    fn pixel_stage_disallows_dynamic_wave_any_true_skip() {
        let mut s = crate::emit::shader::Shader::new(false);
        let b = s.entry;
        let ptr_x = s.m.global("px", s.t.f32, 3);
        let ptr_o = s.m.global("po", s.t.f32, 3);
        let lane = s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
        let zero_i = s.m.i32(0);
        let cond = s.m.cmp(b, pred::NE, lane, zero_i);
        let x = s.m.load(b, ptr_x);
        let one = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..18 {
            acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
        }
        let zero_f = s.m.f32(0.0f32.to_bits());
        let sel = s.m.select(b, cond, acc, zero_f);
        s.m.store(b, ptr_o, sel);
        s.m.terminate(b, Term::Ret);

        let before = s.m.blocks.len();
        s.m.guard_material_work_with(false, true, true, true);
        assert_eq!(s.m.blocks.len(), before, "pixel stage must never emit dynamic waveAnyTrue skip");
    }

    #[test]
    fn derivative_opcode_blocks_hoisting_into_gate() {
        let mut s = crate::emit::shader::Shader::new(false);
        let b = s.entry;
        let ptr_x = s.m.global("dx", s.t.f32, 3);
        let ptr_o = s.m.global("do", s.t.f32, 3);
        let lane = s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
        let zero_i = s.m.i32(0);
        let cond = s.m.cmp(b, pred::NE, lane, zero_i);
        let x = s.m.load(b, ptr_x);
        let one = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..18 {
            acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
        }
        // DXIL opcode 83 = DerivCoarseX; must act as a hard non-movable op.
        let ddx = s.op(b, "unary.f32", Attr::ReadNone, s.t.f32, 83, &[acc]);
        let zero_f = s.m.f32(0.0f32.to_bits());
        let sel = s.m.select(b, cond, ddx, zero_f);
        s.m.store(b, ptr_o, sel);
        s.m.terminate(b, Term::Ret);

        let before = s.m.blocks.len();
        s.m.guard_material_work_with(false, true, true, false);
        assert_eq!(s.m.blocks.len(), before, "derivative opcodes 83..=86 must never move into a gate");
    }

    #[test]
    fn implicit_sample_and_quad_ops_block_hoisting_into_gate() {
        // 1. Implicit-LOD dx.op.sample.f32 must act as a hard non-movable fence.
        {
            let mut s = crate::emit::shader::Shader::new(false);
            let b = s.entry;
            let ptr_x = s.m.global("sx", s.t.f32, 3);
            let ptr_o = s.m.global("so", s.t.f32, 3);
            let lane = s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
            let zero_i = s.m.i32(0);
            let cond = s.m.cmp(b, pred::NE, lane, zero_i);
            let x = s.m.load(b, ptr_x);
            let one = s.m.f32(1.0f32.to_bits());
            let mut acc = x;
            for _ in 0..18 {
                acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
            }
            let samp = s.op(b, "sample.f32", Attr::ReadOnly, s.t.f32, 60, &[acc]);
            let zero_f = s.m.f32(0.0f32.to_bits());
            let sel = s.m.select(b, cond, samp, zero_f);
            s.m.store(b, ptr_o, sel);
            s.m.terminate(b, Term::Ret);

            let before = s.m.blocks.len();
            assert_eq!(s.m.guard_material_work_with(false, true, true, false), 0);
            assert_eq!(s.m.blocks.len(), before, "implicit dx.op.sample.* must never move into a gate");
        }
        // 2. Quad op dx.op.quadReadLaneAt.i32 must act as a hard non-movable fence.
        {
            let mut s = crate::emit::shader::Shader::new(false);
            let b = s.entry;
            let ptr_x = s.m.global("qx", s.t.f32, 3);
            let ptr_o = s.m.global("qo", s.t.f32, 3);
            let lane = s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[]);
            let zero_i = s.m.i32(0);
            let cond = s.m.cmp(b, pred::NE, lane, zero_i);
            let x = s.m.load(b, ptr_x);
            let one = s.m.f32(1.0f32.to_bits());
            let mut acc = x;
            for _ in 0..18 {
                acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
            }
            let bits = s.m.cast(b, crate::emit::bitcode::Cast::Bitcast, acc, s.t.i32);
            let ql = s.op(b, "quadReadLaneAt.i32", Attr::ReadOnly, s.t.i32, 122, &[bits, zero_i]);
            let qf = s.m.cast(b, crate::emit::bitcode::Cast::Bitcast, ql, s.t.f32);
            let zero_f = s.m.f32(0.0f32.to_bits());
            let sel = s.m.select(b, cond, qf, zero_f);
            s.m.store(b, ptr_o, sel);
            s.m.terminate(b, Term::Ret);

            let before = s.m.blocks.len();
            assert_eq!(s.m.guard_material_work_with(false, true, true, false), 0);
            assert_eq!(s.m.blocks.len(), before, "quadReadLaneAt must never move into a gate");
        }
    }

    /// A cone of 18 FMads feeding `select(cond, cone, 0)` where `cond` compares `id` with 0.
    fn cone_on(s: &mut crate::emit::shader::Shader, group_id: bool) {
        let b = s.entry;
        let ptr_x = s.m.global("ux", s.t.f32, 3);
        let ptr_o = s.m.global("uo", s.t.f32, 3);
        let zero_i = s.m.i32(0);
        let id = if group_id {
            s.op(b, "groupId.i32", Attr::ReadNone, s.t.i32, 94, &[zero_i])
        } else {
            s.op(b, "waveGetLaneIndex", Attr::ReadNone, s.t.i32, 111, &[])
        };
        let cond = s.m.cmp(b, pred::NE, id, zero_i);
        let x = s.m.load(b, ptr_x);
        let one = s.m.f32(1.0f32.to_bits());
        let mut acc = x;
        for _ in 0..18 {
            acc = s.op(b, "tertiary.f32", Attr::ReadNone, s.t.f32, 46, &[acc, x, one]);
        }
        let zero_f = s.m.f32(0.0f32.to_bits());
        let sel = s.m.select(b, cond, acc, zero_f);
        s.m.store(b, ptr_o, sel);
        s.m.terminate(b, Term::Ret);
    }

    #[test]
    fn wave_uniform_condition_gets_a_plain_branch_without_a_vote() {
        let mut s = crate::emit::shader::Shader::new(false);
        cone_on(&mut s, true);
        let before = s.m.blocks.len();
        assert_eq!(s.m.guard_material_work_with(true, false, true, false), 1);
        assert_eq!(s.m.blocks.len(), before + 2);
        let entry = s.entry;
        assert!(matches!(s.m.blocks[entry].term, Some(Term::CondBr(..))));
        let votes = s.m.insts.iter().filter(|i| {
            matches!(i.op, Op::Call(f, _) if s.m.funcs[f as usize].name == "dx.op.waveAnyTrue")
        });
        assert_eq!(votes.count(), 0);
    }

    #[test]
    fn lane_dependent_condition_is_not_taken_as_wave_uniform() {
        let mut s = crate::emit::shader::Shader::new(false);
        cone_on(&mut s, false);
        let before = s.m.blocks.len();
        assert_eq!(s.m.guard_material_work_with(true, false, true, false), 0);
        assert_eq!(s.m.blocks.len(), before);
    }
}
