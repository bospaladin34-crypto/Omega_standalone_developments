#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase10Lab11_MultiBlockArmv92WxSuperopt.lean`
//! Mainline Allocation: Track T505 / CHAIN 519 (Phase X Track 52: Multi-Block ARMv9.2 A64 W^X Superoptimizer)

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WxPermState {
    Unmapped,
    RwStaging,
    RxSealed,
    Quarantined,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WxTransition {
    AllocRw,
    SealRx { proof_ok: bool, barrier_ok: bool },
    UnmapPage,
}

#[inline]
pub const fn is_writable(st: WxPermState) -> bool {
    matches!(st, WxPermState::RwStaging)
}

#[inline]
pub const fn is_executable(st: WxPermState) -> bool {
    matches!(st, WxPermState::RxSealed)
}

#[inline]
pub const fn step_wx_state(st: WxPermState, tr: WxTransition) -> WxPermState {
    match (st, tr) {
        (WxPermState::Unmapped, WxTransition::AllocRw) => WxPermState::RwStaging,
        (WxPermState::RwStaging, WxTransition::SealRx { proof_ok, barrier_ok }) => {
            if proof_ok && barrier_ok {
                WxPermState::RxSealed
            } else {
                WxPermState::Quarantined
            }
        }
        (_, WxTransition::UnmapPage) => WxPermState::Unmapped,
        _ => WxPermState::Quarantined,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Armv92CacheOp {
    DcCvau,
    DsbIsh,
    IcIvau,
    Isb,
}

#[inline]
pub const fn verify_armv92_5step_barrier(ops: &[Armv92CacheOp]) -> bool {
    if ops.len() != 5 {
        return false;
    }
    matches!(
        (ops[0], ops[1], ops[2], ops[3], ops[4]),
        (
            Armv92CacheOp::DcCvau,
            Armv92CacheOp::DsbIsh,
            Armv92CacheOp::IcIvau,
            Armv92CacheOp::DsbIsh,
            Armv92CacheOp::Isb
        )
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MultiBlockCandidate {
    pub orig_cost_cycles: u32,
    pub cand_cost_cycles: u32,
    pub proof_verified: bool,
    pub icache_barrier_ok: bool,
    pub a64_code_bytes: u32,
}

#[inline]
pub const fn emit_rx_code_bytes(c: MultiBlockCandidate) -> u32 {
    if c.proof_verified && c.icache_barrier_ok && c.cand_cost_cycles < c.orig_cost_cycles {
        c.a64_code_bytes
    } else {
        0
    }
}

#[inline]
pub const fn multiblock_unopt_kernel_u64(x: u64, y: u64, z: u64) -> u64 {
    // 4-block unoptimized sequence:
    //   1. MBA add: (x ^ y) + ((x & y) << 1)
    //   2. BIC+BIC+EOR sym-diff: ((x & !y) ^ (!x & y))
    //   3. MADD * 9: z * 9 + mba
    //   4. Diamond branch on bit 0
    let mba = (x ^ y).wrapping_add((x & y).wrapping_shl(1));
    let bic_sym = (x & !y) ^ (!x & y);
    let madd9 = z.wrapping_mul(9).wrapping_add(mba);
    if (bic_sym & 1) != 0 {
        (madd9.wrapping_add(0x9E37_79B9_7F4A_7C15)) ^ bic_sym
    } else {
        (madd9.wrapping_add(0x517C_C1B7_2722_0A95)) ^ bic_sym
    }
}

#[inline]
pub const fn multiblock_fused_a64_model_u64(x: u64, y: u64, z: u64) -> u64 {
    // Proved fused single-block straight-line A64 sequence:
    //   ADD s, x, y
    //   EOR d, x, y
    //   ADD t, z, z, LSL #3
    //   ADD m, t, s
    //   TST d, #1 ; CSEL k, c_odd, c_even, NE
    //   ADD r, m, k ; EOR r, r, d
    let s = x.wrapping_add(y);
    let d = x ^ y;
    let m = (z.wrapping_add(z.wrapping_shl(3))).wrapping_add(s);
    let k = if (d & 1) != 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        0x517C_C1B7_2722_0A95
    };
    m.wrapping_add(k) ^ d
}

pub fn self_verify_phase10_lab11_twin() -> u64 {
    let mut fnv: u64 = 0xCBF2_9CE4_8422_2325;

    // PXL-33..PXL-34 & PXL-39..PXL-40: W^X state exclusivity, 5-step barrier & 0-RX unproved gate
    let trace = [
        WxTransition::AllocRw,
        WxTransition::SealRx {
            proof_ok: true,
            barrier_ok: true,
        },
        WxTransition::UnmapPage,
    ];
    let mut st = WxPermState::Unmapped;
    let mut ti = 0usize;
    while ti < trace.len() {
        st = step_wx_state(st, trace[ti]);
        assert!(!(is_writable(st) && is_executable(st)));
        ti += 1;
    }
    let bad_st = step_wx_state(
        WxPermState::RwStaging,
        WxTransition::SealRx {
            proof_ok: false,
            barrier_ok: true,
        },
    );
    assert!(bad_st == WxPermState::Quarantined && !is_executable(bad_st));

    let good_ops = [
        Armv92CacheOp::DcCvau,
        Armv92CacheOp::DsbIsh,
        Armv92CacheOp::IcIvau,
        Armv92CacheOp::DsbIsh,
        Armv92CacheOp::Isb,
    ];
    assert!(verify_armv92_5step_barrier(&good_ops));
    assert!(!verify_armv92_5step_barrier(&good_ops[..4]));

    let cand_ok = MultiBlockCandidate {
        orig_cost_cycles: 19,
        cand_cost_cycles: 7,
        proof_verified: true,
        icache_barrier_ok: true,
        a64_code_bytes: 48,
    };
    assert!(emit_rx_code_bytes(cand_ok) == 48);
    assert!(
        emit_rx_code_bytes(MultiBlockCandidate {
            proof_verified: false,
            ..cand_ok
        }) == 0
    );
    assert!(
        emit_rx_code_bytes(MultiBlockCandidate {
            icache_barrier_ok: false,
            ..cand_ok
        }) == 0
    );
    assert!(
        emit_rx_code_bytes(MultiBlockCandidate {
            cand_cost_cycles: 19,
            ..cand_ok
        }) == 0
    );

    // PXL-35..PXL-38: 1,024-vector 0-ULP multi-block MBA + BIC + LSL3 + CSEL equivalence
    let mut s0: u64 = 0x243F_6A88_85A3_08D3;
    let mut i = 0usize;
    while i < 1024 {
        s0 = s0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let x = s0 ^ (s0 >> 17);
        let y = s0.rotate_left(23).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = s0.rotate_right(11) ^ 0x94D0_49BB_1331_11EB;
        let u_out = multiblock_unopt_kernel_u64(x, y, z);
        let f_out = multiblock_fused_a64_model_u64(x, y, z);
        assert!(u_out == f_out);
        fnv = (fnv ^ f_out).wrapping_mul(0x1000_0000_01B3);
        i += 1;
    }

    fnv ^ 0x5211_0505_2160_1763
}
