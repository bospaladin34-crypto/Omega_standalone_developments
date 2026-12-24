#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase10Lab07_Lean4AgentSsaDag.lean`
//! Mainline Allocation: Track T501 / CHAIN 515 (Phase X Kickoff Track 49)

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SideEffectClass {
    PureIdempotentRead,
    StatefulWriteDeferred,
}

#[inline]
pub const fn allows_speculative_memo(c: SideEffectClass) -> bool {
    matches!(c, SideEffectClass::PureIdempotentRead)
}

#[inline]
pub const fn session_match(slot_sess: u64, query_sess: u64) -> bool {
    slot_sess == query_sess
}

#[inline]
pub const fn dom_intersect(a: u64, b: u64) -> u64 {
    a & b
}

#[inline]
pub const fn hoare_write_admitted(is_stateful: bool, guard_present: bool) -> bool {
    (!is_stateful) || guard_present
}

#[inline]
pub const fn verifier_commit_token(draft_tok: u16, target_tok: u16) -> u16 {
    if draft_tok == target_tok {
        draft_tok
    } else {
        target_tok
    }
}

pub fn self_verify_phase10_lab07_twin() -> u64 {
    assert!(!allows_speculative_memo(SideEffectClass::StatefulWriteDeferred));
    assert!(allows_speculative_memo(SideEffectClass::PureIdempotentRead));
    assert!(!session_match(0x5E55_10AA_0000_0001, 0x5E55_10BB_0000_0002));
    assert!(!hoare_write_admitted(true, false));
    assert!(hoare_write_admitted(true, true));

    let mut fnv: u64 = 0xCBF2_9CE4_8422_2325;
    let mut i: u64 = 0;
    while i < 1024 {
        let a = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let b = (i ^ 0x55AA).wrapping_mul(0x517C_C1B7_2722_0A95);
        let c = (i + 17).wrapping_mul(0x94D0_49BB_1331_11EB);
        assert!(dom_intersect(a, b) == dom_intersect(b, a));
        assert!(dom_intersect(dom_intersect(a, b), c) == dom_intersect(a, dom_intersect(b, c)));
        assert!(dom_intersect(a, a) == a);
        let d_tok = (a & 0x3FFF) as u16;
        let t_tok = (b & 0x3FFF) as u16;
        assert!(verifier_commit_token(d_tok, t_tok) == t_tok);
        fnv = (fnv ^ dom_intersect(a, b)).wrapping_mul(0x1000_0000_01B3);
        i += 1;
    }
    fnv
}
