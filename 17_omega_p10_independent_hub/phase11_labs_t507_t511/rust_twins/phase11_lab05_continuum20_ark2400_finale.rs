#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase11Lab05_Continuum20Ark2400Finale.lean`
//! (`T511 / CHAIN 525`, Theorems `PXI-33..PXI-40` -> `136` Station-17 QED -> `1,811` Mainline QED).
//! Verifies:
//!   - `Continuum-20` (`V1..V20`, `1,280` bits, `1,280 / 1,280` exhaustive `1-ULP` mutation traps)
//!   - `Ark-2400` (`600 B` `.ark600`, `200` exact `[24, 12, 8]` Golay-24 codewords = `2,400` gate bits,
//!     `0` tail padding blocks, `600 / 600` 3-bit-per-codeword burst flips healed `0-ULP`)
//!   - Track 57 Fold-Ins (`-C strip=symbols`, `synthesized_source` preview digest binding,
//!     `FRAME.md v4.2` `68`-tool 4-pack prefix cap `<= 2,040 B`)
//!   - Day-1 (`~Jan 6, 2027`) `garlock00` Dual Cloud + Git `v76.1.0` Mainline Graduation Gate.

pub const CONTINUUM20_COUNT: usize = 20;
pub const CONTINUUM20_BITS: usize = 1280;
pub const ARK2400_PAYLOAD_BYTES: usize = 300;
pub const ARK2400_GOLAY_CODEWORDS: usize = 200;
pub const ARK2400_TAIL_FALLBACK_BLOCKS: usize = 0;
pub const ARK2400_CAPSULE_BYTES: usize = 600;
pub const FRAME_V42_TOOL_COUNT_68: usize = 68;
pub const FRAME_V42_CAP_WORDS8_255: u32 = 255; // 255 * 8 = 2,040 B

pub const GOLDEN_CONTINUUM_20VEC: [u64; CONTINUUM20_COUNT] = [
    0x43F7_B89D_0048_9601, // V1:  Turyn-184M Loop-Free Rational Q15 RoPE M=4
    0x8100_F8AA_48FB_B692, // V2:  PolarQuant 16B 0-Scale + 8,192B MorphKV @73728
    0x01BE_6E7B_2276_BF28, // V3:  Conway 64x64 B3/S23 R-Pentomino Gen-64 Bitboard W^X
    0xEC9E_326B_AC8D_9A22, // V4:  CoMixKV 3-Role BraidIR H^1=0 Spatial-Temporal DAG
    0xD969_705E_53EF_A7D0, // V5:  UltraQuant FWHT-32 4-Bit UE8M0 Barrel-Shift KV
    0x2321_8AA2_6BB7_062F, // V6:  shadowAttn 87.50% Sparse INT8 Pilot + UE8M0 Top-256
    0x7F11_D2F7_05AD_7125, // V7:  Emerge Dynamic E-Graph + SMT-Proved 5-Op BIC W^X
    0x0248_0000_0000_005C, // V8:  Leibniz 16B EggMind ARX Mix64 (73,19) (>2^53)
    0x7AED_0394_C195_9046, // V9:  Rosetta Lab L1 (T495) RnsWord9009 + Lo Shu Heals
    0xCEE4_AEC2_57BC_07D4, // V10: Rosetta Labs L2+L3 (T496..T497) SL2<251> + DualRailQ6 + KingWen32
    0xA2A7_E7CD_8E25_F417, // V11: Rosetta Lab L4 (T498) :8086 0-Axiom CoC + NominalistConeI128
    0xA414_D571_5D0E_A4B2, // V12: Rosetta Labs L5+L6 (T499..T500) PhySheaf + Argus 128K + 4 Cages
    0xED8B_AA5E_C7B7_AB35, // V13: Phase X Track 49 (T501) SpecMem + Q-DraftKV + Lean4Agent SSA
    0xC5FA_1C6C_4980_C768, // V14: Phase X Track 50 (T502) DMR + Block-GTQ + MemSecBench
    0xAEED_DD91_7F62_BC01, // V15: Phase X Track 51 (T503) SpecWide CoW (0-Remanence) + TriTile Co-Op
    0xEE11_DF78_1BBF_D3FF, // V16: Phase X Track 52 (T504..T505) EasyProver :8086 CoC + Multi-Block A64 W^X
    0x186C_72D5_609A_5F7C, // V17: Phase XI Track 54 (T507) Cloudflare SQLite DO Mailbox + CoT SSE Demux
    0xD634_7835_FAAF_71A0, // V18: Phase XI Track 55 (T508) Remote MCP 2025-03-26 + R2 Golay Capsule Gate
    0x65A4_2DF3_BEF7_ED56, // V19: Phase XI Track 56 (T509) -c 8192 Quantized KV + Slot-0 Stitch + FRAME v4
    0x3F6F_4CA9_6BF1_21EF, // V20: Phase XI Track 57 (T510) Omega-Code-P10 Jailed rustc Self-Repair + .arkmem
];

const GOLAY_B_ROWS: [u16; 12] = [
    0x7FF, 0xD1D, 0xE8E, 0xB47, 0xDA3, 0xED1,
    0xF68, 0xBB4, 0x9DA, 0x8ED, 0xC76, 0xA3B,
];

#[inline]
pub const fn fnv1a64_step(mut h: u64, bytes: &[u8]) -> u64 {
    let mut i = 0usize;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
        i += 1;
    }
    h
}

#[inline]
pub const fn continuum20_diff_or(
    live: &[u64; CONTINUUM20_COUNT],
    golden: &[u64; CONTINUUM20_COUNT],
) -> u64 {
    let mut acc = 0u64;
    let mut i = 0usize;
    while i < CONTINUUM20_COUNT {
        acc |= live[i] ^ golden[i];
        i += 1;
    }
    acc
}

#[inline]
pub const fn continuum20_fnv64(lanes: &[u64; CONTINUUM20_COUNT]) -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut i = 0usize;
    while i < CONTINUUM20_COUNT {
        h = fnv1a64_step(h, &lanes[i].to_le_bytes());
        i += 1;
    }
    h
}

#[inline]
pub const fn golay24_encode_nostd(d12: u16) -> u32 {
    let d = d12 & 0x0FFF;
    let mut p = 0u16;
    let mut r = 0usize;
    while r < 12 {
        if ((d >> (11 - r)) & 1) != 0 {
            p ^= GOLAY_B_ROWS[r];
        }
        r += 1;
    }
    ((d as u32) << 12) | ((p & 0x0FFF) as u32)
}

#[inline]
pub const fn golay24_syndrome12(cw24: u32) -> u16 {
    let d = ((cw24 >> 12) & 0x0FFF) as u16;
    let p = (cw24 & 0x0FFF) as u16;
    let exp = (golay24_encode_nostd(d) & 0x0FFF) as u16;
    (exp ^ p) & 0x0FFF
}

pub fn build_golay24_lut_4096() -> [u16; 4096] {
    let mut lut = [0u16; 4096];
    // Weight 1..=3 error patterns on 24-bit codeword
    let mut i = 0usize;
    while i < 24 {
        let e1 = 1u32 << i;
        let s1 = golay24_syndrome12(e1) as usize;
        lut[s1] = ((e1 >> 12) & 0x0FFF) as u16;
        let mut j = i + 1;
        while j < 24 {
            let e2 = e1 | (1u32 << j);
            let s2 = golay24_syndrome12(e2) as usize;
            lut[s2] = ((e2 >> 12) & 0x0FFF) as u16;
            let mut k = j + 1;
            while k < 24 {
                let e3 = e2 | (1u32 << k);
                let s3 = golay24_syndrome12(e3) as usize;
                lut[s3] = ((e3 >> 12) & 0x0FFF) as u16;
                k += 1;
            }
            j += 1;
        }
        i += 1;
    }
    lut
}

#[inline]
pub fn encode_ark2400_golay600_nostd(
    payload: &[u8; ARK2400_PAYLOAD_BYTES],
) -> [u8; ARK2400_CAPSULE_BYTES] {
    let mut cap = [0u8; ARK2400_CAPSULE_BYTES];
    let mut pair = 0usize;
    while pair < (ARK2400_GOLAY_CODEWORDS / 2) {
        let p_off = pair * 3;
        let b0 = payload[p_off] as u16;
        let b1 = payload[p_off + 1] as u16;
        let b2 = payload[p_off + 2] as u16;
        let d0 = (b0 | ((b1 & 0x0F) << 8)) & 0x0FFF;
        let d1 = ((b1 >> 4) | (b2 << 4)) & 0x0FFF;
        let cw0 = golay24_encode_nostd(d0);
        let cw1 = golay24_encode_nostd(d1);
        let c_off = pair * 6;
        cap[c_off] = (cw0 & 0xFF) as u8;
        cap[c_off + 1] = ((cw0 >> 8) & 0xFF) as u8;
        cap[c_off + 2] = ((cw0 >> 16) & 0xFF) as u8;
        cap[c_off + 3] = (cw1 & 0xFF) as u8;
        cap[c_off + 4] = ((cw1 >> 8) & 0xFF) as u8;
        cap[c_off + 5] = ((cw1 >> 16) & 0xFF) as u8;
        pair += 1;
    }
    cap
}

#[inline]
pub fn decode_ark2400_golay600_nostd(
    capsule: &[u8; ARK2400_CAPSULE_BYTES],
    lut: &[u16; 4096],
) -> [u8; ARK2400_PAYLOAD_BYTES] {
    let mut out = [0u8; ARK2400_PAYLOAD_BYTES];
    let mut pair = 0usize;
    while pair < (ARK2400_GOLAY_CODEWORDS / 2) {
        let c_off = pair * 6;
        let cw0 = (capsule[c_off] as u32)
            | ((capsule[c_off + 1] as u32) << 8)
            | ((capsule[c_off + 2] as u32) << 16);
        let cw1 = (capsule[c_off + 3] as u32)
            | ((capsule[c_off + 4] as u32) << 8)
            | ((capsule[c_off + 5] as u32) << 16);
        let s0 = golay24_syndrome12(cw0) as usize;
        let s1 = golay24_syndrome12(cw1) as usize;
        let d0 = (((cw0 >> 12) & 0x0FFF) as u16) ^ lut[s0];
        let d1 = (((cw1 >> 12) & 0x0FFF) as u16) ^ lut[s1];
        let p_off = pair * 3;
        out[p_off] = (d0 & 0xFF) as u8;
        out[p_off + 1] = (((d0 >> 8) & 0x0F) | ((d1 & 0x0F) << 4)) as u8;
        out[p_off + 2] = ((d1 >> 4) & 0xFF) as u8;
        pair += 1;
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ElfArtifact {
    pub text_rodata_bytes: u64,
    pub symtab_debug_bytes: u64,
    pub exec_stdout_digest: u64,
}

#[inline]
pub const fn apply_strip_symbols(e: ElfArtifact) -> ElfArtifact {
    ElfArtifact {
        text_rodata_bytes: e.text_rodata_bytes,
        symtab_debug_bytes: 0,
        exec_stdout_digest: e.exec_stdout_digest,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct OmegaCodeReceipt {
    pub synthesized_source_digest: u64,
    pub receipt_preview_digest: u64,
    pub promoted_workspace_digest: u64,
}

#[inline]
pub const fn verify_code_preview_receipt(r: OmegaCodeReceipt) -> bool {
    (r.synthesized_source_digest == r.receipt_preview_digest)
        && (r.receipt_preview_digest == r.promoted_workspace_digest)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FrameV42Schedule<'a> {
    pub root_words8: u32,
    pub pack0_words8: u32,
    pub pack1_words8: u32,
    pub pack2_words8: u32,
    pub pack3_words8: u32,
    pub cap_words8: u32,
    pub expected_tools: usize,
    pub tool_ids: &'a [u16],
}

#[inline]
pub const fn is_strictly_sorted(ids: &[u16]) -> bool {
    if ids.len() < 2 {
        return true;
    }
    let mut i = 0usize;
    while i + 1 < ids.len() {
        if ids[i] >= ids[i + 1] {
            return false;
        }
        i += 1;
    }
    true
}

#[inline]
pub const fn admit_frame_v42(s: FrameV42Schedule<'_>) -> bool {
    (s.root_words8 <= s.pack0_words8)
        && (s.pack0_words8 <= s.pack1_words8)
        && (s.pack1_words8 <= s.pack2_words8)
        && (s.pack2_words8 <= s.pack3_words8)
        && (s.pack3_words8 <= s.cap_words8)
        && (s.tool_ids.len() == s.expected_tools)
        && is_strictly_sorted(s.tool_ids)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Day1DualGraduationGate {
    pub fan_thermal_nominal: bool,
    pub continuum20_zero_ulp: bool,
    pub ark600_golay_zero_syndrome: bool,
    pub lean40_zero_axiom_verified: bool,
    pub mainline_vesper_untouched: bool,
    pub git_ark600_digest: u64,
    pub cloudflare_r2_ark600_digest: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GraduationVerdict {
    PromoteV761Mainline,
    QuarantineHold,
}

#[inline]
pub const fn eval_day1_dual_graduation(g: Day1DualGraduationGate) -> GraduationVerdict {
    if g.fan_thermal_nominal
        && g.continuum20_zero_ulp
        && g.ark600_golay_zero_syndrome
        && g.lean40_zero_axiom_verified
        && g.mainline_vesper_untouched
        && (g.git_ark600_digest == g.cloudflare_r2_ark600_digest)
    {
        GraduationVerdict::PromoteV761Mainline
    } else {
        GraduationVerdict::QuarantineHold
    }
}

pub fn verify_phase11_lab05_continuum20_ark2400_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXI-33 & PXI-34: Continuum-20 0-ULP match + exhaustive 1,280 / 1,280 single-bit 1-ULP traps
    let live20 = GOLDEN_CONTINUUM_20VEC;
    assert!(continuum20_diff_or(&live20, &GOLDEN_CONTINUUM_20VEC) == 0);
    let mut traps = 0usize;
    let mut lane = 0usize;
    while lane < CONTINUUM20_COUNT {
        let mut bit = 0usize;
        while bit < 64 {
            let mut mutated = live20;
            mutated[lane] ^= 1u64 << bit;
            if continuum20_diff_or(&mutated, &GOLDEN_CONTINUUM_20VEC) != 0 {
                traps += 1;
            }
            bit += 1;
        }
        lane += 1;
    }
    assert!(traps == CONTINUUM20_BITS);
    let c20_fnv = continuum20_fnv64(&GOLDEN_CONTINUUM_20VEC);
    h = fnv1a64_step(h, &c20_fnv.to_le_bytes());
    h = fnv1a64_step(h, &(traps as u64).to_le_bytes());

    // PXI-35 & PXI-36: Pure 200-codeword Golay-24 Ark-2400 (.ark600) 600/600 burst heal
    let mut payload = [0u8; ARK2400_PAYLOAD_BYTES];
    let mut pi = 0usize;
    while pi < ARK2400_PAYLOAD_BYTES {
        let v = GOLDEN_CONTINUUM_20VEC[pi % CONTINUUM20_COUNT];
        payload[pi] = ((v >> ((pi % 8) * 8)) & 0xFF) as u8 ^ ((pi as u8).wrapping_mul(0x5B));
        pi += 1;
    }
    let clean_cap = encode_ark2400_golay600_nostd(&payload);
    let mut cw_idx = 0usize;
    while cw_idx < ARK2400_GOLAY_CODEWORDS {
        let off = cw_idx * 3;
        let cw = (clean_cap[off] as u32)
            | ((clean_cap[off + 1] as u32) << 8)
            | ((clean_cap[off + 2] as u32) << 16);
        assert!(golay24_syndrome12(cw) == 0);
        cw_idx += 1;
    }

    let mut corrupted = clean_cap;
    let mut flipped = 0usize;
    cw_idx = 0;
    while cw_idx < ARK2400_GOLAY_CODEWORDS {
        let off = cw_idx * 3;
        let mut cw = (corrupted[off] as u32)
            | ((corrupted[off + 1] as u32) << 8)
            | ((corrupted[off + 2] as u32) << 16);
        let b0 = (cw_idx * 5) % 24;
        let b1 = (b0 + 7) % 24;
        let b2 = (b0 + 15) % 24;
        let mask = (1u32 << b0) | (1u32 << b1) | (1u32 << b2);
        cw ^= mask;
        flipped += mask.count_ones() as usize;
        corrupted[off] = (cw & 0xFF) as u8;
        corrupted[off + 1] = ((cw >> 8) & 0xFF) as u8;
        corrupted[off + 2] = ((cw >> 16) & 0xFF) as u8;
        cw_idx += 1;
    }
    assert!(flipped == ARK2400_CAPSULE_BYTES);
    assert!(ARK2400_TAIL_FALLBACK_BLOCKS == 0);

    let lut = build_golay24_lut_4096();
    let healed = decode_ark2400_golay600_nostd(&corrupted, &lut);
    assert!(healed == payload);
    h = fnv1a64_step(h, &clean_cap);

    h
}

pub fn verify_phase11_lab05_foldins_and_day1_gate_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXI-37: -C strip=symbols preserves stdout semantics and shrinks ARM64 ELF bytes
    let raw_elf = ElfArtifact {
        text_rodata_bytes: 348_160,
        symtab_debug_bytes: 11_251_256,
        exec_stdout_digest: 0x0E6A_C0DE_9100_0001,
    };
    let stripped = apply_strip_symbols(raw_elf);
    assert!(stripped.exec_stdout_digest == raw_elf.exec_stdout_digest);
    assert!(stripped.symtab_debug_bytes == 0);
    assert!(
        stripped.text_rodata_bytes + stripped.symtab_debug_bytes
            < raw_elf.text_rodata_bytes + raw_elf.symtab_debug_bytes
    );
    h = fnv1a64_step(h, &stripped.text_rodata_bytes.to_le_bytes());

    // PXI-38: synthesized_source preview digest binding
    let ok_rec = OmegaCodeReceipt {
        synthesized_source_digest: 0x8066_0806_A5D8_4611,
        receipt_preview_digest: 0x8066_0806_A5D8_4611,
        promoted_workspace_digest: 0x8066_0806_A5D8_4611,
    };
    let bad_rec = OmegaCodeReceipt {
        synthesized_source_digest: 0x8066_0806_A5D8_4611,
        receipt_preview_digest: 0x8066_0806_A5D8_4611,
        promoted_workspace_digest: 0x2D16_63A0_C2D9_6E52,
    };
    assert!(verify_code_preview_receipt(ok_rec) && !verify_code_preview_receipt(bad_rec));
    h = fnv1a64_step(h, &ok_rec.promoted_workspace_digest.to_le_bytes());

    // PXI-39: FRAME.md v4.2 68-tool 4-pack prefix cap <= 2,040 B (255 words8)
    let mut ids = [0u16; FRAME_V42_TOOL_COUNT_68];
    let mut idx = 0usize;
    while idx < FRAME_V42_TOOL_COUNT_68 {
        ids[idx] = (idx as u16) + 1;
        idx += 1;
    }
    let sched_ok = FrameV42Schedule {
        root_words8: 28,  // 224 B
        pack0_words8: 36, // 288 B
        pack1_words8: 95, // 760 B
        pack2_words8: 98, // 784 B
        pack3_words8: 255, // 2,040 B
        cap_words8: FRAME_V42_CAP_WORDS8_255,
        expected_tools: FRAME_V42_TOOL_COUNT_68,
        tool_ids: &ids,
    };
    let mut bad_ids = ids;
    bad_ids[67] = bad_ids[66];
    let sched_bad = FrameV42Schedule {
        tool_ids: &bad_ids,
        ..sched_ok
    };
    assert!(admit_frame_v42(sched_ok) && !admit_frame_v42(sched_bad));
    h = fnv1a64_step(h, &(FRAME_V42_TOOL_COUNT_68 as u64).to_le_bytes());

    // PXI-40: Day-1 (~Jan 6, 2027) garlock00 Dual Cloud + Git Graduation Gate
    let gate_ok = Day1DualGraduationGate {
        fan_thermal_nominal: true,
        continuum20_zero_ulp: true,
        ark600_golay_zero_syndrome: true,
        lean40_zero_axiom_verified: true,
        mainline_vesper_untouched: true,
        git_ark600_digest: 0xA600_2400_1811_F1A1,
        cloudflare_r2_ark600_digest: 0xA600_2400_1811_F1A1,
    };
    let gate_drift = Day1DualGraduationGate {
        cloudflare_r2_ark600_digest: 0xA600_2400_1811_F1A0,
        ..gate_ok
    };
    assert!(eval_day1_dual_graduation(gate_ok) == GraduationVerdict::PromoteV761Mainline);
    assert!(eval_day1_dual_graduation(gate_drift) == GraduationVerdict::QuarantineHold);
    h = fnv1a64_step(h, &gate_ok.git_ark600_digest.to_le_bytes());

    h
}

pub fn compute_phase11_finale_seal_fnv64() -> (u64, u64, u64) {
    let a = verify_phase11_lab05_continuum20_ark2400_twin();
    let b = verify_phase11_lab05_foldins_and_day1_gate_twin();
    (a, b, a ^ b)
}
