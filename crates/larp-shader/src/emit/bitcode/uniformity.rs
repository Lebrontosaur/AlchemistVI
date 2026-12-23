//! Conservative uniformity facts about handles (the rest of lmb's `uniformity.rs` is
//! not ported: nothing here reads it).

use super::{Const, Module, Op, V};

impl Module {
    pub(super) fn is_uniform_slot_table_handle(&self, h: V) -> bool {
        use crate::emit::shader::{ROOT_CBV_SPACE, SLOT_SHIFTS, SLOT_STRIDES, SLOT_TABLES};
        let V::Inst(a) = h else { return false };
        let Op::Call(fa, a_args) = &self.insts[a as usize].op else {
            return false;
        };
        if self.funcs[*fa as usize].name != "dx.op.annotateHandle" {
            return false;
        }
        let Some(&V::Inst(b)) = a_args.get(1) else {
            return false;
        };
        let Op::Call(fb, b_args) = &self.insts[b as usize].op else {
            return false;
        };
        if self.funcs[*fb as usize].name != "dx.op.createHandleFromBinding" {
            return false;
        }
        let Some(&V::Const(bind)) = b_args.get(1) else {
            return false;
        };
        let Const::Aggregate(fields) = &self.consts[bind as usize].1 else {
            return false;
        };
        let field = |n: usize| match self.consts[*fields.get(n)? as usize].1 {
            Const::Int(x) => Some(x as u64 & 0xffff_ffff),
            _ => None,
        };
        let tables = [SLOT_TABLES, SLOT_SHIFTS, SLOT_STRIDES].map(u64::from);
        field(0).is_some_and(|s| tables.contains(&s))
            && field(2) == Some(u64::from(ROOT_CBV_SPACE))
            && field(3) == Some(0)
    }
}
