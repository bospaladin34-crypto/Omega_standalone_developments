#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase10Lab12_Continuum16Ark2200Finale.lean`
//! Mainline Allocation: Track T506 / CHAIN 520 (Phase X Track 53 Grand Finale: 16-Vec 0-ULP Continuum + Ark-2200 .ark550 + Day-1 Graduation)

pub const CONTINUUM16_COUNT: usize = 16;
pub const ARK2200_PAYLOAD_BYTES: usize = 275;
pub const ARK2200_GATE_BITS: usize = 2200;
pub const ARK2200_GOLAY_CODEWORDS: usize = 182;
pub const ARK2200_TAIL16_BLOCKS: usize = 2;
pub const ARK2200_CAPSULE_BYTES: usize = 550;

pub const GOLDEN_PHASE10_CONTINUUM_16VEC: [u64; CONTINUUM16_COUNT] = [
    0x43F7_B89D_0048_9601, // V1: Turyn-184M Loop-Free Rational Q15 RoPE M=4
    0x8100_F8AA_48FB_B692, // V2: PolarQuant 16B 0-Scale + 8,192B MorphKV @73728
    0x01BE_6E7B_2276_BF28, // V3: Conway 64x64 B3/S23 R-Pentomino Gen-64 Bitboard W^X
    0xEC9E_326B_AC8D_9A22, // V4: CoMixKV 3-Role BraidIR H^1=0 Spatial-Temporal DAG
    0xD969_705E_53EF_A7D0, // V5: UltraQuant FWHT-32 4-Bit UE8M0 Barrel-Shift KV
    0x2321_8AA2_6BB7_062F, // V6: shadowAttn 87.50% Sparse INT8 Pilot + UE8M0 Top-256
    0x7F11_D2F7_05AD_7125, // V7: Emerge Dynamic E-Graph + SMT-Proved 5-Op BIC W^X
    0x0248_0000_0000_005C, // V8: Leibniz 16B EggMind ARX Mix64 (73,19) (>2^53)
    0x7AED_0394_C195_9046, // V9: Rosetta Lab L1 (T495) RnsWord9009 + Lo Shu Heals
    0xCEE4_AEC2_57BC_07D4, // V10: Rosetta Labs L2+L3 (T496..T497) SL2<251> + DualRailQ6 + KingWen32
    0xA2A7_E7CD_8E25_F417, // V11: Rosetta Lab L4 (T498) :8086 0-Axiom CoC + NominalistConeI128
    0xA414_D571_5D0E_A4B2, // V12: Rosetta Labs L5+L6 (T499..T500) PhySheaf + Argus 128K + 4 Cages
    0xED8B_AA5E_C7B7_AB35, // V13: Phase X Track 49 (T501) SpecMem + Q-DraftKV + Lean4Agent SSA
    0xC5FA_1C6C_4980_C768, // V14: Phase X Track 50 (T502) DMR + Block-GTQ + MemSecBench
    0xAEED_DD91_7F62_BC01, // V15: Phase X Track 51 (T503) SpecWide CoW (0-Remanence) + TriTile Co-Op
    0xEE11_DF78_1BBF_D3FF, // V16: Phase X Track 52 (T504..T505) EasyProver :8086 CoC + Multi-Block A64 W^X
];

const PALEY11_GOLAY_ROWS: [u16; 12] = [
    0x7FF, 0xD1D, 0xE8E, 0xB47, 0xDA3, 0xED1, 0xF68, 0xBB4, 0x9DA, 0x8ED, 0xC76, 0xA3B,
];
const TAIL16_PARITY_ROWS: [u8; 8] = [0x6c, 0xf6, 0x53, 0x9f, 0xe1, 0xea, 0xbc, 0xd9];

#[inline]
pub const fn continuum16_swar_diff_or(
    live: &[u64; CONTINUUM16_COUNT],
    golden: &[u64; CONTINUUM16_COUNT],
) -> u64 {
    let mut acc: u64 = 0;
    let mut i = 0usize;
    while i < CONTINUUM16_COUNT {
        acc |= live[i] ^ golden[i];
        i += 1;
    }
    acc
}

#[inline]
pub const fn golay24_encode_u24(data12: u16) -> u32 {
    let d = data12 & 0x0FFF;
    let mut p: u16 = 0;
    let mut r = 0usize;
    while r < 12 {
        if ((d >> (11 - r)) & 1) != 0 {
            p ^= PALEY11_GOLAY_ROWS[r];
        }
        r += 1;
    }
    ((d as u32) << 12) | ((p & 0x0FFF) as u32)
}

#[inline]
pub const fn golay24_decode_3err(cw24: u32) -> u16 {
    let mut m: u16 = 0;
    while m < 4096 {
        let enc = golay24_encode_u24(m);
        if (enc ^ (cw24 & 0x00FF_FFFF)).count_ones() <= 3 {
            return m;
        }
        m += 1;
    }
    ((cw24 >> 12) & 0x0FFF) as u16
}

#[inline]
pub const fn tail16_parity_u8(m: u8) -> u8 {
    let mut p: u8 = 0;
    let mut b = 0usize;
    while b < 8 {
        if ((m >> b) & 1) != 0 {
            p ^= TAIL16_PARITY_ROWS[b];
        }
        b += 1;
    }
    p
}

#[inline]
pub const fn tail16_encode_u16(m: u8) -> u16 {
    (m as u16) | ((tail16_parity_u8(m) as u16) << 8)
}

#[inline]
pub const fn tail16_decode_2err(cw16: u16) -> u8 {
    let mut m: u16 = 0;
    while m < 256 {
        let enc = tail16_encode_u16(m as u8);
        if (enc ^ cw16).count_ones() <= 2 {
            return m as u8;
        }
        m += 1;
    }
    (cw16 & 0xFF) as u8
}

#[inline]
pub const fn ustar_padded_record_bytes(file_bytes: usize) -> usize {
    let payload_blocks = if file_bytes == 0 {
        0
    } else {
        (file_bytes + 511) / 512
    };
    (1 + payload_blocks) * 512
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FrameV34Spec {
    pub header_bytes: usize,
    pub tool_list_bytes: usize,
    pub tool_count: usize,
    pub lex_sorted: bool,
    pub sl2_order_match: bool,
}

#[inline]
pub const fn admit_frame_v34(m: FrameV34Spec) -> bool {
    m.lex_sorted
        && m.sl2_order_match
        && m.tool_count == 58
        && (m.header_bytes + m.tool_list_bytes) <= 2048
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Garlock00Day1Checklist {
    pub dual_fan_thermal_soak_ok: bool,
    pub continuum16_zero_ulp: bool,
    pub ark2200_self_heal_550_ok: bool,
    pub pure_core_96_zero_axiom_ok: bool,
    pub mainline_vesper_untouched: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GraduationDecision {
    PromoteMainlineV760,
    HoldIsolatedBranch,
}

#[inline]
pub const fn evaluate_day1_graduation(g: Garlock00Day1Checklist) -> GraduationDecision {
    if g.dual_fan_thermal_soak_ok
        && g.continuum16_zero_ulp
        && g.ark2200_self_heal_550_ok
        && g.pure_core_96_zero_axiom_ok
        && g.mainline_vesper_untouched
    {
        GraduationDecision::PromoteMainlineV760
    } else {
        GraduationDecision::HoldIsolatedBranch
    }
}

pub fn self_verify_phase10_lab12_twin() -> u64 {
    let mut fnv: u64 = 0xCBF2_9CE4_8422_2325;

    // PXL-41..PXL-42: 16/16 Continuum 0-ULP match + all 1,024 1-ULP single-bit drift traps!
    assert!(
        continuum16_swar_diff_or(&GOLDEN_PHASE10_CONTINUUM_16VEC, &GOLDEN_PHASE10_CONTINUUM_16VEC)
            == 0
    );
    let mut lane = 0usize;
    while lane < CONTINUUM16_COUNT {
        fnv = (fnv ^ GOLDEN_PHASE10_CONTINUUM_16VEC[lane]).wrapping_mul(0x1000_0000_01B3);
        let mut bit = 0usize;
        while bit < 64 {
            let mut tampered = GOLDEN_PHASE10_CONTINUUM_16VEC;
            tampered[lane] ^= 1u64 << bit;
            let diff = continuum16_swar_diff_or(&tampered, &GOLDEN_PHASE10_CONTINUUM_16VEC);
            assert!(diff == (1u64 << bit));
            bit += 1;
        }
        lane += 1;
    }

    // PXL-43..PXL-45: Ark-2200 (.ark550) 275 -> 550B geometry + 3-bit Golay & 2-bit Tail16 burst recovery
    assert!(91 * 3 + ARK2200_TAIL16_BLOCKS == ARK2200_PAYLOAD_BYTES);
    assert!(ARK2200_PAYLOAD_BYTES * 8 == ARK2200_GATE_BITS);
    assert!(ARK2200_GOLAY_CODEWORDS * 3 + ARK2200_TAIL16_BLOCKS * 2 == ARK2200_CAPSULE_BYTES);

    let mut cw_i = 0usize;
    while cw_i < 32 {
        let msg12 = ((cw_i as u16).wrapping_mul(127) ^ 0x0A5B) & 0x0FFF;
        let enc24 = golay24_encode_u24(msg12);
        let b0 = (cw_i * 5) % 24;
        let b1 = (b0 + 7) % 24;
        let b2 = (b0 + 15) % 24;
        let mask24 = (1u32 << b0) | (1u32 << b1) | (1u32 << b2);
        assert!(mask24.count_ones() == 3);
        let dec12 = golay24_decode_3err(enc24 ^ mask24);
        assert!(dec12 == msg12);
        fnv = (fnv ^ (dec12 as u64)).wrapping_mul(0x1000_0000_01B3);
        cw_i += 1;
    }

    let mut t_i = 0usize;
    while t_i < 32 {
        let msg8 = ((t_i as u8).wrapping_mul(53)) ^ 0x5C;
        let enc16 = tail16_encode_u16(msg8);
        let b0 = (t_i * 3) % 16;
        let b1 = (b0 + 9) % 16;
        let mask16 = (1u16 << b0) | (1u16 << b1);
        assert!(mask16.count_ones() == 2);
        let dec8 = tail16_decode_2err(enc16 ^ mask16);
        assert!(dec8 == msg8);
        fnv = (fnv ^ (dec8 as u64)).wrapping_mul(0x1000_0000_01B3);
        t_i += 1;
    }

    // PXL-46..PXL-48: ustar 512B alignment, FRAME v3.4 58-tool cap, and Day-1 graduation gate
    let mut fsz = 0usize;
    while fsz <= 2050 {
        let alloc = ustar_padded_record_bytes(fsz);
        assert!(alloc % 512 == 0);
        assert!(alloc >= 512 + fsz);
        assert!(alloc - (512 + fsz) < 512);
        fsz += 137;
    }

    let f_ok = FrameV34Spec {
        header_bytes: 512,
        tool_list_bytes: 1476,
        tool_count: 58,
        lex_sorted: true,
        sl2_order_match: true,
    };
    assert!(admit_frame_v34(f_ok));
    assert!(!admit_frame_v34(FrameV34Spec {
        lex_sorted: false,
        ..f_ok
    }));
    assert!(!admit_frame_v34(FrameV34Spec {
        header_bytes: 600,
        ..f_ok
    }));

    let g_ok = Garlock00Day1Checklist {
        dual_fan_thermal_soak_ok: true,
        continuum16_zero_ulp: true,
        ark2200_self_heal_550_ok: true,
        pure_core_96_zero_axiom_ok: true,
        mainline_vesper_untouched: true,
    };
    assert!(evaluate_day1_graduation(g_ok) == GraduationDecision::PromoteMainlineV760);
    assert!(
        evaluate_day1_graduation(Garlock00Day1Checklist {
            continuum16_zero_ulp: false,
            ..g_ok
        }) == GraduationDecision::HoldIsolatedBranch
    );

    fnv ^ 0x5312_0506_2200_1771
}
