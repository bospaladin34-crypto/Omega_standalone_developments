#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase11Lab04_OmegaCodeP10CompilerLoop.lean`
//! (`T510 / CHAIN 524`, Theorems `PXI-25..PXI-32` -> `1,803` Cumulative Mainline Lean 4.15.0 QED).
//! Computes Cross-ISA `x86_64 == ARMv9.2` `0-ULP` Golden `V20`:
//!   `V20 = omega_code_jail_fnv64 ^ rustc_repair_arkmem_fnv64`.

pub const MAX_REPAIR_ITERS_4: u8 = 4;
pub const COT_BUDGET_STANDARD_192: u32 = 192;
pub const COT_BUDGET_LONGFORM_320: u32 = 320;
pub const WILLNEED_GGUF_MB_1380: u64 = 1380;
pub const WILLNEED_SAFETY_FLOOR_MB_3620: u64 = 3620;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetTree {
    WorkspaceScratch,
    GitRepoReadonly,
    SystemRoot,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PathSeg {
    NormalSeg(u32),
    ParentDotDot,
    SymlinkHop,
    AbsRoot,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JailWriteDecision {
    AdmitWorkspace,
    VetoReadonlyOrEscape,
}

#[inline]
pub const fn seg_is_safe(seg: PathSeg) -> bool {
    matches!(seg, PathSeg::NormalSeg(_))
}

#[inline]
pub const fn eval_jailed_write(tree: TargetTree, segs: &[PathSeg]) -> JailWriteDecision {
    match tree {
        TargetTree::WorkspaceScratch => {
            if segs.is_empty() {
                return JailWriteDecision::VetoReadonlyOrEscape;
            }
            let mut i = 0usize;
            while i < segs.len() {
                if !seg_is_safe(segs[i]) {
                    return JailWriteDecision::VetoReadonlyOrEscape;
                }
                i += 1;
            }
            JailWriteDecision::AdmitWorkspace
        }
        TargetTree::GitRepoReadonly | TargetTree::SystemRoot => {
            JailWriteDecision::VetoReadonlyOrEscape
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SourceSafetyScan {
    pub has_unsafe: bool,
    pub has_float_type: bool,
    pub has_extern_crate: bool,
    pub has_proc_spawn: bool,
    pub is_7bit_ascii: bool,
}

#[inline]
pub const fn admit_rustc_source(scan: SourceSafetyScan) -> bool {
    (!scan.has_unsafe)
        && (!scan.has_float_type)
        && (!scan.has_extern_crate)
        && (!scan.has_proc_spawn)
        && scan.is_7bit_ascii
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CompileTestOutcome {
    PassClean0Warnings,
    RustcDiagnosticError(u16),
    TestAssertionFail,
    SafetyGateVeto,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RepairSummary {
    pub attempts: u8,
    pub promoted: bool,
}

#[inline]
pub const fn run_compiler_repair_loop(
    max_iters: u8,
    trace: &[CompileTestOutcome],
) -> RepairSummary {
    let mut rem = max_iters;
    let mut idx = 0usize;
    let mut attempts = 0u8;
    while rem > 0 && idx < trace.len() {
        attempts += 1;
        match trace[idx] {
            CompileTestOutcome::PassClean0Warnings => {
                return RepairSummary {
                    attempts,
                    promoted: true,
                };
            }
            CompileTestOutcome::SafetyGateVeto => {
                return RepairSummary {
                    attempts,
                    promoted: false,
                };
            }
            CompileTestOutcome::RustcDiagnosticError(_)
            | CompileTestOutcome::TestAssertionFail => {
                rem -= 1;
                idx += 1;
            }
        }
    }
    RepairSummary {
        attempts,
        promoted: false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceSnapshot {
    pub file_digest: u64,
    pub byte_len: u32,
    pub golay_codewords: u16,
}

#[inline]
pub const fn apply_coding_transaction(
    pre: WorkspaceSnapshot,
    candidate: WorkspaceSnapshot,
    outcome: CompileTestOutcome,
) -> WorkspaceSnapshot {
    match outcome {
        CompileTestOutcome::PassClean0Warnings => candidate,
        CompileTestOutcome::RustcDiagnosticError(_)
        | CompileTestOutcome::TestAssertionFail
        | CompileTestOutcome::SafetyGateVeto => pre,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DocChunk {
    ProseChatter(u32),
    RustFenceBlock(u32),
}

#[inline]
pub fn extract_rust_blocks(chunks: &[DocChunk], out: &mut [u32]) -> usize {
    let mut w = 0usize;
    let mut i = 0usize;
    while i < chunks.len() {
        if let DocChunk::RustFenceBlock(code_id) = chunks[i] {
            if w < out.len() {
                out[w] = code_id;
                w += 1;
            }
        }
        i += 1;
    }
    w
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CtxTier {
    Ctx2048,
    Ctx4096,
    Ctx8192,
}

#[inline]
pub const fn ctx_tier_tokens(tier: CtxTier) -> u32 {
    match tier {
        CtxTier::Ctx2048 => 2048,
        CtxTier::Ctx4096 => 4096,
        CtxTier::Ctx8192 => 8192,
    }
}

#[inline]
pub const fn cli_reasoning_budget(tier: CtxTier, cot_enabled: bool) -> u32 {
    if !cot_enabled {
        0
    } else {
        match tier {
            CtxTier::Ctx2048 | CtxTier::Ctx4096 => COT_BUDGET_STANDARD_192,
            CtxTier::Ctx8192 => COT_BUDGET_LONGFORM_320,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EdgeBootProvenance {
    ColdUnprobedZero,
    CachedDiskReceipt(u64),
    FreshLiveProbe(u64),
}

#[inline]
pub const fn resolve_edge_probe_provenance(
    disk_cached_ms: Option<u64>,
    live_probe_ms: Option<u64>,
) -> EdgeBootProvenance {
    match live_probe_ms {
        Some(ms) => EdgeBootProvenance::FreshLiveProbe(ms),
        None => match disk_cached_ms {
            Some(ms) => EdgeBootProvenance::CachedDiskReceipt(ms),
            None => EdgeBootProvenance::ColdUnprobedZero,
        },
    }
}

#[inline]
pub const fn should_trigger_willneed(
    mem_avail_mb: u64,
    gguf_size_mb: u64,
    safety_floor_mb: u64,
) -> bool {
    gguf_size_mb.saturating_add(safety_floor_mb) <= mem_avail_mb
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

pub fn verify_phase11_lab04_omega_code_jail_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXI-25: Jailed ~/omega_p10_workspace/ confinement + read-only ~/omega_p10_git/ isolation
    let safe_segs = [PathSeg::NormalSeg(17), PathSeg::NormalSeg(57)];
    let dotdot_segs = [PathSeg::NormalSeg(17), PathSeg::ParentDotDot, PathSeg::NormalSeg(99)];
    let symlink_segs = [PathSeg::SymlinkHop, PathSeg::NormalSeg(57)];
    let abs_segs = [PathSeg::AbsRoot, PathSeg::NormalSeg(1)];

    let d_ok = eval_jailed_write(TargetTree::WorkspaceScratch, &safe_segs);
    let d_empty = eval_jailed_write(TargetTree::WorkspaceScratch, &[]);
    let d_dot = eval_jailed_write(TargetTree::WorkspaceScratch, &dotdot_segs);
    let d_sym = eval_jailed_write(TargetTree::WorkspaceScratch, &symlink_segs);
    let d_abs = eval_jailed_write(TargetTree::WorkspaceScratch, &abs_segs);
    let d_git = eval_jailed_write(TargetTree::GitRepoReadonly, &safe_segs);
    let d_sys = eval_jailed_write(TargetTree::SystemRoot, &safe_segs);

    assert!(d_ok == JailWriteDecision::AdmitWorkspace);
    assert!(d_empty == JailWriteDecision::VetoReadonlyOrEscape);
    assert!(d_dot == JailWriteDecision::VetoReadonlyOrEscape);
    assert!(d_sym == JailWriteDecision::VetoReadonlyOrEscape);
    assert!(d_abs == JailWriteDecision::VetoReadonlyOrEscape);
    assert!(d_git == JailWriteDecision::VetoReadonlyOrEscape);
    assert!(d_sys == JailWriteDecision::VetoReadonlyOrEscape);
    h = fnv1a64_step(h, &[1, 0, 0, 0, 0, 0, 0]);

    // PXI-26: Exhaustive 32-state SourceSafetyScan truth table (exact 1/32 admit)
    let mut mask = 0u8;
    let mut admitted_cnt = 0u8;
    while mask < 32 {
        let scan = SourceSafetyScan {
            has_unsafe: (mask & 1) != 0,
            has_float_type: (mask & 2) != 0,
            has_extern_crate: (mask & 4) != 0,
            has_proc_spawn: (mask & 8) != 0,
            is_7bit_ascii: (mask & 16) != 0,
        };
        let ok = admit_rustc_source(scan);
        let expected = mask == 16;
        assert!(ok == expected);
        if ok {
            admitted_cnt += 1;
        }
        h = fnv1a64_step(h, &[mask, if ok { 1 } else { 0 }]);
        mask += 1;
    }
    assert!(admitted_cnt == 1);

    // PXI-29: Multi-block fenced Rust extractor homomorphism across stitched turns
    let seg1 = [
        DocChunk::ProseChatter(101),
        DocChunk::RustFenceBlock(0x5701),
        DocChunk::ProseChatter(102),
    ];
    let seg2 = [
        DocChunk::RustFenceBlock(0x5702),
        DocChunk::ProseChatter(103),
        DocChunk::RustFenceBlock(0x5703),
    ];
    let combined = [
        DocChunk::ProseChatter(101),
        DocChunk::RustFenceBlock(0x5701),
        DocChunk::ProseChatter(102),
        DocChunk::RustFenceBlock(0x5702),
        DocChunk::ProseChatter(103),
        DocChunk::RustFenceBlock(0x5703),
    ];
    let mut b1 = [0u32; 4];
    let mut b2 = [0u32; 4];
    let mut bc = [0u32; 8];
    let n1 = extract_rust_blocks(&seg1, &mut b1);
    let n2 = extract_rust_blocks(&seg2, &mut b2);
    let nc = extract_rust_blocks(&combined, &mut bc);
    assert!(n1 == 1 && n2 == 2 && nc == 3);
    assert!(bc[0] == b1[0] && bc[1] == b2[0] && bc[2] == b2[1]);
    h = fnv1a64_step(h, &bc[0].to_le_bytes());
    h = fnv1a64_step(h, &bc[1].to_le_bytes());
    h = fnv1a64_step(h, &bc[2].to_le_bytes());

    h
}

pub fn verify_phase11_lab04_rustc_repair_arkmem_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXI-27: Bounded autonomous rustc self-repair loop (<= 4 iterations)
    let tr_clean = [CompileTestOutcome::PassClean0Warnings];
    let tr_repair2 = [
        CompileTestOutcome::RustcDiagnosticError(2),
        CompileTestOutcome::TestAssertionFail,
        CompileTestOutcome::PassClean0Warnings,
        CompileTestOutcome::RustcDiagnosticError(1),
    ];
    let tr_veto = [
        CompileTestOutcome::SafetyGateVeto,
        CompileTestOutcome::PassClean0Warnings,
    ];
    let tr_exhaust = [
        CompileTestOutcome::RustcDiagnosticError(3),
        CompileTestOutcome::RustcDiagnosticError(2),
        CompileTestOutcome::RustcDiagnosticError(1),
        CompileTestOutcome::TestAssertionFail,
        CompileTestOutcome::PassClean0Warnings,
    ];

    let r_clean = run_compiler_repair_loop(MAX_REPAIR_ITERS_4, &tr_clean);
    let r_rep2 = run_compiler_repair_loop(MAX_REPAIR_ITERS_4, &tr_repair2);
    let r_veto = run_compiler_repair_loop(MAX_REPAIR_ITERS_4, &tr_veto);
    let r_exh = run_compiler_repair_loop(MAX_REPAIR_ITERS_4, &tr_exhaust);

    assert!(r_clean.attempts == 1 && r_clean.promoted);
    assert!(r_rep2.attempts == 3 && r_rep2.promoted);
    assert!(r_veto.attempts == 1 && !r_veto.promoted);
    assert!(r_exh.attempts == 4 && !r_exh.promoted);
    h = fnv1a64_step(
        h,
        &[
            r_clean.attempts,
            r_rep2.attempts,
            r_veto.attempts,
            r_exh.attempts,
            1,
            1,
            0,
            0,
        ],
    );

    // PXI-28: Atomic .arkmem pre-patch snapshot & rollback exact restoration
    let pre = WorkspaceSnapshot {
        file_digest: 0x65A4_2DF3_BEF7_ED56,
        byte_len: 4096,
        golay_codewords: 64,
    };
    let cand = WorkspaceSnapshot {
        file_digest: 0xA7C0_DE57_0057_2360,
        byte_len: 5120,
        golay_codewords: 80,
    };
    let s_pass = apply_coding_transaction(pre, cand, CompileTestOutcome::PassClean0Warnings);
    let s_err = apply_coding_transaction(pre, cand, CompileTestOutcome::RustcDiagnosticError(1));
    let s_fail = apply_coding_transaction(pre, cand, CompileTestOutcome::TestAssertionFail);
    let s_veto = apply_coding_transaction(pre, cand, CompileTestOutcome::SafetyGateVeto);
    assert!(s_pass == cand && s_err == pre && s_fail == pre && s_veto == pre);
    h = fnv1a64_step(h, &s_pass.file_digest.to_le_bytes());
    h = fnv1a64_step(h, &s_err.file_digest.to_le_bytes());

    // PXI-30: Dynamic CLI --reasoning-budget scaling (192 -> 320 on -c 8192)
    let tiers = [CtxTier::Ctx2048, CtxTier::Ctx4096, CtxTier::Ctx8192];
    let mut prev_b = 0u32;
    let mut ti = 0usize;
    while ti < tiers.len() {
        let b_off = cli_reasoning_budget(tiers[ti], false);
        let b_on = cli_reasoning_budget(tiers[ti], true);
        assert!(b_off == 0);
        assert!(b_on >= prev_b);
        assert!(b_on * 10 <= ctx_tier_tokens(tiers[ti]));
        prev_b = b_on;
        h = fnv1a64_step(h, &b_on.to_le_bytes());
        ti += 1;
    }
    assert!(prev_b == 320);

    // PXI-31 & PXI-32: Cross-track edge receipt provenance + MemAvailable WILLNEED guard
    let p_live = resolve_edge_probe_provenance(Some(282), Some(237));
    let p_disk = resolve_edge_probe_provenance(Some(282), None);
    let p_cold = resolve_edge_probe_provenance(None, None);
    assert!(p_live == EdgeBootProvenance::FreshLiveProbe(237));
    assert!(p_disk == EdgeBootProvenance::CachedDiskReceipt(282));
    assert!(p_cold == EdgeBootProvenance::ColdUnprobedZero);

    let wn_low = should_trigger_willneed(4956, WILLNEED_GGUF_MB_1380, WILLNEED_SAFETY_FLOOR_MB_3620);
    let wn_exact = should_trigger_willneed(5000, WILLNEED_GGUF_MB_1380, WILLNEED_SAFETY_FLOOR_MB_3620);
    let wn_high = should_trigger_willneed(6539, WILLNEED_GGUF_MB_1380, WILLNEED_SAFETY_FLOOR_MB_3620);
    assert!(!wn_low && wn_exact && wn_high);
    h = fnv1a64_step(
        h,
        &[
            237u8,
            26u8,
            0u8,
            if wn_low { 1 } else { 0 },
            if wn_exact { 1 } else { 0 },
            if wn_high { 1 } else { 0 },
        ],
    );

    h
}

pub fn compute_golden_v20_fnv64() -> (u64, u64, u64) {
    let a = verify_phase11_lab04_omega_code_jail_twin();
    let b = verify_phase11_lab04_rustc_repair_arkmem_twin();
    (a, b, a ^ b)
}
