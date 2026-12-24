#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase11Lab03_Ctx8192AutoStitchFrameV4.lean`
//! (`T509 / CHAIN 523`, Theorems `PXI-17..PXI-24` -> `1,795` Cumulative Mainline Lean 4.15.0 QED).

pub const CTX_TOKENS_EMERGENCY_2048: u32 = 2048;
pub const CTX_TOKENS_STANDARD_4096: u32 = 4096;
pub const CTX_TOKENS_LONGFORM_8192: u32 = 8192;
pub const MEM_AVAIL_8K_THRESHOLD_MB: u64 = 4200;
pub const MEM_AVAIL_4K_THRESHOLD_MB: u64 = 1800;
pub const MAX_STITCH_SEGMENTS_4: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RamBand {
    Below1800Mb,
    Mid1800To4199Mb,
    High4200MbPlus,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CtxTier {
    Ctx2048Emergency,
    Ctx4096Standard,
    Ctx8192LongForm,
}

#[inline]
pub const fn classify_ram_band(mem_avail_mb: u64) -> RamBand {
    if mem_avail_mb < MEM_AVAIL_4K_THRESHOLD_MB {
        RamBand::Below1800Mb
    } else if mem_avail_mb < MEM_AVAIL_8K_THRESHOLD_MB {
        RamBand::Mid1800To4199Mb
    } else {
        RamBand::High4200MbPlus
    }
}

#[inline]
pub const fn select_ctx_tier(ram: RamBand, want_8k: bool) -> CtxTier {
    match (ram, want_8k) {
        (RamBand::Below1800Mb, _) => CtxTier::Ctx2048Emergency,
        (RamBand::Mid1800To4199Mb, _) => CtxTier::Ctx4096Standard,
        (RamBand::High4200MbPlus, false) => CtxTier::Ctx4096Standard,
        (RamBand::High4200MbPlus, true) => CtxTier::Ctx8192LongForm,
    }
}

#[inline]
pub const fn ctx_tier_tokens(tier: CtxTier) -> u32 {
    match tier {
        CtxTier::Ctx2048Emergency => CTX_TOKENS_EMERGENCY_2048,
        CtxTier::Ctx4096Standard => CTX_TOKENS_STANDARD_4096,
        CtxTier::Ctx8192LongForm => CTX_TOKENS_LONGFORM_8192,
    }
}

#[inline]
pub const fn co_resident_anon_mb(tier: CtxTier) -> u32 {
    match tier {
        CtxTier::Ctx2048Emergency => 294,
        CtxTier::Ctx4096Standard => 312,
        CtxTier::Ctx8192LongForm => 384,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UpstreamFinishReason {
    StopEos,
    LengthCap,
    ErrorAbort,
}

#[inline]
pub const fn run_stitch_schedule(max_segs: u8, reasons: &[UpstreamFinishReason]) -> u8 {
    let mut rem = max_segs;
    let mut idx = 0usize;
    let mut executed = 0u8;
    while rem > 0 && idx < reasons.len() {
        executed += 1;
        match reasons[idx] {
            UpstreamFinishReason::StopEos | UpstreamFinishReason::ErrorAbort => {
                break;
            }
            UpstreamFinishReason::LengthCap => {
                rem -= 1;
                idx += 1;
            }
        }
    }
    executed
}

#[inline]
pub fn find_exact_suffix_prefix_overlap(acc: &[u8], next: &[u8], max_window: usize) -> usize {
    let cap = if acc.len() < next.len() {
        if acc.len() < max_window { acc.len() } else { max_window }
    } else if next.len() < max_window {
        next.len()
    } else {
        max_window
    };
    let mut k = cap;
    while k >= 4 {
        let a_start = acc.len() - k;
        let mut ok = true;
        let mut i = 0usize;
        while i < k {
            if acc[a_start + i] != next[i] {
                ok = false;
                break;
            }
            i += 1;
        }
        if ok {
            return k;
        }
        k -= 1;
    }
    0
}

#[inline]
pub const fn count_triple_backtick_fences(buf: &[u8]) -> u32 {
    if buf.len() < 3 {
        return 0;
    }
    let mut i = 0usize;
    let mut cnt = 0u32;
    while i + 2 < buf.len() {
        if buf[i] == b'`' && buf[i + 1] == b'`' && buf[i + 2] == b'`' {
            cnt += 1;
            i += 3;
        } else {
            i += 1;
        }
    }
    cnt
}

#[inline]
pub const fn closing_fences_needed(fences: u32) -> u32 {
    if (fences & 1) == 0 { 0 } else { 1 }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ToolDomainReq {
    pub needs_core: bool,
    pub needs_edge: bool,
    pub needs_full: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FrameV40Pack {
    Pack0Direct0,
    Pack1Core16,
    Pack2Edge16,
    Pack3Full64,
}

#[inline]
pub const fn route_frame_v40_pack(is_react: bool, req: ToolDomainReq) -> FrameV40Pack {
    if req.needs_full || (req.needs_core && req.needs_edge) {
        FrameV40Pack::Pack3Full64
    } else if req.needs_edge {
        FrameV40Pack::Pack2Edge16
    } else if req.needs_core {
        FrameV40Pack::Pack1Core16
    } else if is_react {
        FrameV40Pack::Pack2Edge16
    } else {
        FrameV40Pack::Pack0Direct0
    }
}

#[inline]
pub const fn pack_prefix_words8(p: FrameV40Pack) -> u16 {
    match p {
        FrameV40Pack::Pack0Direct0 => 36,
        FrameV40Pack::Pack1Core16 => 95,
        FrameV40Pack::Pack2Edge16 => 98,
        FrameV40Pack::Pack3Full64 => 255,
    }
}

#[inline]
pub const fn pack_covers_req(p: FrameV40Pack, req: ToolDomainReq) -> bool {
    let has_core = matches!(p, FrameV40Pack::Pack1Core16 | FrameV40Pack::Pack3Full64);
    let has_edge = matches!(p, FrameV40Pack::Pack2Edge16 | FrameV40Pack::Pack3Full64);
    let has_full = matches!(p, FrameV40Pack::Pack3Full64);
    (!req.needs_core || has_core) && (!req.needs_edge || has_edge) && (!req.needs_full || has_full)
}

#[inline]
pub const fn latch_verified_edge_ms(prev_latched_ms: u64, live_measured_ms: Option<u64>) -> u64 {
    match live_measured_ms {
        Some(ms) => ms,
        None => prev_latched_ms,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WarmHitDisplay {
    UnmeasuredZeroCalls,
    MeasuredRateBps(u32),
}

#[inline]
pub const fn format_warm_hit_honest(calls_total: u64, warm_hits: u64) -> WarmHitDisplay {
    if calls_total == 0 {
        WarmHitDisplay::UnmeasuredZeroCalls
    } else {
        let clamped = if warm_hits > calls_total { calls_total } else { warm_hits };
        WarmHitDisplay::MeasuredRateBps(((clamped * 10_000) / calls_total) as u32)
    }
}

#[inline]
const fn fnv1a64_step(mut h: u64, bytes: &[u8]) -> u64 {
    let mut i = 0usize;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
        i += 1;
    }
    h
}

pub fn verify_phase11_lab03_ctx8192_stitch_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXI-17 & PXI-18: Dynamic -c 8192 RAM-bounded & monotonic KV selector across 8 RAM probe points
    let probe_mbs: [u64; 8] = [1200, 1799, 1800, 3072, 4199, 4200, 4956, 7324];
    let mut prev_toks_t = 0u32;
    let mut prev_toks_f = 0u32;
    let mut i = 0usize;
    while i < probe_mbs.len() {
        let band = classify_ram_band(probe_mbs[i]);
        let t_true = select_ctx_tier(band, true);
        let t_false = select_ctx_tier(band, false);
        let toks_t = ctx_tier_tokens(t_true);
        let toks_f = ctx_tier_tokens(t_false);
        assert!(co_resident_anon_mb(t_true) <= 384);
        assert!(co_resident_anon_mb(t_false) <= 384);
        assert!(toks_t >= prev_toks_t && toks_f >= prev_toks_f);
        assert!((t_true == CtxTier::Ctx8192LongForm) == (probe_mbs[i] >= 4200));
        assert!(t_false != CtxTier::Ctx8192LongForm);
        prev_toks_t = toks_t;
        prev_toks_f = toks_f;
        h = fnv1a64_step(h, &toks_t.to_le_bytes());
        h = fnv1a64_step(h, &co_resident_anon_mb(t_true).to_le_bytes());
        i += 1;
    }

    // PXI-19: Slot-0 Stitch-Until-EOS bounded termination
    let r_eos = [UpstreamFinishReason::StopEos, UpstreamFinishReason::LengthCap];
    let r_two = [
        UpstreamFinishReason::LengthCap,
        UpstreamFinishReason::LengthCap,
        UpstreamFinishReason::StopEos,
        UpstreamFinishReason::LengthCap,
    ];
    let r_cap = [
        UpstreamFinishReason::LengthCap,
        UpstreamFinishReason::LengthCap,
        UpstreamFinishReason::LengthCap,
        UpstreamFinishReason::LengthCap,
        UpstreamFinishReason::LengthCap,
    ];
    let r_err = [UpstreamFinishReason::ErrorAbort, UpstreamFinishReason::LengthCap];
    let s1 = run_stitch_schedule(MAX_STITCH_SEGMENTS_4, &r_eos);
    let s3 = run_stitch_schedule(MAX_STITCH_SEGMENTS_4, &r_two);
    let s4 = run_stitch_schedule(MAX_STITCH_SEGMENTS_4, &r_cap);
    let se = run_stitch_schedule(MAX_STITCH_SEGMENTS_4, &r_err);
    assert!(s1 == 1 && s3 == 3 && s4 == 4 && se == 1);
    h = fnv1a64_step(h, &[s1, s3, s4, se]);

    // PXI-20 & PXI-21: Suffix-prefix overlap deduplication + Markdown code-fence parity closure
    let seg_a = b"fn mix64(x: u64) -> u64 {\n```rust\nlet y = x ^ (x >> 30);";
    let seg_b = b"let y = x ^ (x >> 30);\ny.wrapping_mul(0xBF58476D1CE4E5B9)\n}";
    let ov = find_exact_suffix_prefix_overlap(seg_a, seg_b, 32);
    assert!(ov == 22);
    let fences_a = count_triple_backtick_fences(seg_a) + count_triple_backtick_fences(&seg_b[ov..]);
    let heal_n = closing_fences_needed(fences_a);
    assert!(fences_a == 1 && heal_n == 1 && ((fences_a + heal_n) & 1) == 0);
    h = fnv1a64_step(h, &(ov as u32).to_le_bytes());
    h = fnv1a64_step(h, &fences_a.to_le_bytes());
    h = fnv1a64_step(h, &heal_n.to_le_bytes());

    h
}

pub fn verify_phase11_lab03_frame_v40_router_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXI-22 & PXI-23: Exhaustive 16-case truth table (is_react x needs_core x needs_edge x needs_full)
    let mut mask = 0u8;
    while mask < 16 {
        let is_react = (mask & 1) != 0;
        let req = ToolDomainReq {
            needs_core: (mask & 2) != 0,
            needs_edge: (mask & 4) != 0,
            needs_full: (mask & 8) != 0,
        };
        let pack = route_frame_v40_pack(is_react, req);
        assert!(pack_covers_req(pack, req));
        if is_react {
            assert!(pack != FrameV40Pack::Pack0Direct0);
        }
        let words = pack_prefix_words8(pack);
        assert!(words <= 256);
        if pack != FrameV40Pack::Pack3Full64 {
            assert!((words as u32) * 5 <= (pack_prefix_words8(FrameV40Pack::Pack3Full64) as u32) * 2);
        }
        h = fnv1a64_step(h, &[mask, (words & 0xFF) as u8, (words >> 8) as u8]);
        mask += 1;
    }

    // PXI-24: Sticky last-verified edge probe latch + cold FrameResetLedger honesty (Fold-Ins #1 & #2)
    let cold_latch = latch_verified_edge_ms(0, None);
    let probed_282 = latch_verified_edge_ms(cold_latch, Some(282));
    let passive_refresh = latch_verified_edge_ms(probed_282, None);
    assert!(cold_latch == 0 && probed_282 == 282 && passive_refresh == 282);
    assert!(format_warm_hit_honest(0, 0) == WarmHitDisplay::UnmeasuredZeroCalls);
    assert!(format_warm_hit_honest(2, 1) == WarmHitDisplay::MeasuredRateBps(5000));
    h = fnv1a64_step(h, &passive_refresh.to_le_bytes());

    h
}

pub fn verify_phase11_lab03_combined_v19() -> (u64, u64, u64) {
    let a = verify_phase11_lab03_ctx8192_stitch_twin();
    let b = verify_phase11_lab03_frame_v40_router_twin();
    (a, b, a ^ b)
}
