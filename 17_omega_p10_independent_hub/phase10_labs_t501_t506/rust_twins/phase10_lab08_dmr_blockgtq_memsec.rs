#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase10Lab08_DmrBlockGtqMemSec.lean`
//! Mainline Allocation: Track T502 / CHAIN 516 (Phase X Track 50: DMR + Block-GTQ + MemSecBench)

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DmrTier {
    Tier8Prefill,
    Tier4Mid,
    Tier2Compact,
}

#[inline]
pub const fn pack_nested_8(hi_nib: u8, lo_nib: u8) -> u8 {
    ((hi_nib & 0x0F) << 4) | (lo_nib & 0x0F)
}

#[inline]
pub const fn tier8_to_tier4(code8: u8) -> u8 {
    (code8 >> 4) & 0x0F
}

#[inline]
pub const fn tier4_to_tier2(code4: u8) -> u8 {
    (code4 >> 2) & 0x03
}

#[inline]
pub const fn tier8_to_tier2(code8: u8) -> u8 {
    (code8 >> 6) & 0x03
}

#[inline]
pub const fn reprefill_tokens_needed(has_nested_8bit_span: bool, _target: DmrTier, span_len: usize) -> usize {
    if has_nested_8bit_span {
        0
    } else {
        span_len
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RopeBand {
    LowFreqAnchor,
    MidFreqContext,
    HighFreqLocal,
}

#[inline]
pub const fn rope_band_bits(b: RopeBand) -> u8 {
    match b {
        RopeBand::LowFreqAnchor => 8,
        RopeBand::MidFreqContext => 4,
        RopeBand::HighFreqLocal => 2,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Sl2Mat251(pub [[u16; 2]; 2]);

impl Sl2Mat251 {
    #[inline]
    pub const fn from_symbol(sym: u16) -> Self {
        let r = sym % 251;
        Self([[1, r], [1, (r + 1) % 251]])
    }

    #[inline]
    pub const fn mul_mod251(self, rhs: Self) -> Self {
        let (a, b) = (self.0, rhs.0);
        Self([
            [
                ((a[0][0] as u32 * b[0][0] as u32 + a[0][1] as u32 * b[1][0] as u32) % 251) as u16,
                ((a[0][0] as u32 * b[0][1] as u32 + a[0][1] as u32 * b[1][1] as u32) % 251) as u16,
            ],
            [
                ((a[1][0] as u32 * b[0][0] as u32 + a[1][1] as u32 * b[1][0] as u32) % 251) as u16,
                ((a[1][0] as u32 * b[0][1] as u32 + a[1][1] as u32 * b[1][1] as u32) % 251) as u16,
            ],
        ])
    }

    #[inline]
    pub const fn pack32(self) -> u32 {
        (self.0[0][0] as u32)
            | ((self.0[0][1] as u32) << 8)
            | ((self.0[1][0] as u32) << 16)
            | ((self.0[1][1] as u32) << 24)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GolayStatus {
    Clean,
    HealedUpTo3Bits,
    Uncorrectable,
}

#[inline]
pub const fn memsec_admit_entry(stored_tag: u64, actual_tag: u64, g: GolayStatus) -> bool {
    match g {
        GolayStatus::Uncorrectable => false,
        GolayStatus::Clean | GolayStatus::HealedUpTo3Bits => stored_tag == actual_tag,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReactNextMode {
    AllowToolEmission,
    ForceToolFreeSynthesis,
}

#[inline]
pub const fn select_next_react_mode(step_at_least_2: bool, all_calls_were_specmem_dup: bool) -> ReactNextMode {
    if step_at_least_2 && all_calls_were_specmem_dup {
        ReactNextMode::ForceToolFreeSynthesis
    } else {
        ReactNextMode::AllowToolEmission
    }
}

pub fn self_verify_phase10_lab08_twin() -> u64 {
    let mut fnv: u64 = 0xCBF2_9CE4_8422_2325;
    // Exhaustively verify all 256 Byte8 DMR bitplane nestings (PXL-09 & PXL-10)
    let mut b: usize = 0;
    while b < 256 {
        let hi = ((b >> 4) & 0x0F) as u8;
        let lo = (b & 0x0F) as u8;
        let packed = pack_nested_8(hi, lo);
        assert!(packed == (b as u8));
        assert!(tier8_to_tier4(packed) == hi);
        assert!(tier4_to_tier2(tier8_to_tier4(packed)) == tier8_to_tier2(packed));
        fnv = (fnv ^ (packed as u64)).wrapping_mul(0x1000_0000_01B3);
        b += 1;
    }
    assert!(reprefill_tokens_needed(true, DmrTier::Tier4Mid, 4096) == 0);
    assert!(reprefill_tokens_needed(true, DmrTier::Tier2Compact, 4096) == 0);
    assert!(rope_band_bits(RopeBand::LowFreqAnchor) > rope_band_bits(RopeBand::MidFreqContext));
    assert!(rope_band_bits(RopeBand::MidFreqContext) > rope_band_bits(RopeBand::HighFreqLocal));

    let m12 = Sl2Mat251::from_symbol(1).mul_mod251(Sl2Mat251::from_symbol(2));
    let m21 = Sl2Mat251::from_symbol(2).mul_mod251(Sl2Mat251::from_symbol(1));
    assert!(m12 != m21);
    assert!(!memsec_admit_entry(m12.pack32() as u64, m21.pack32() as u64, GolayStatus::Clean));
    assert!(!memsec_admit_entry(777, 777, GolayStatus::Uncorrectable));
    assert!(memsec_admit_entry(777, 777, GolayStatus::HealedUpTo3Bits));
    assert!(select_next_react_mode(true, true) == ReactNextMode::ForceToolFreeSynthesis);
    fnv ^ (m12.pack32() as u64)
}
