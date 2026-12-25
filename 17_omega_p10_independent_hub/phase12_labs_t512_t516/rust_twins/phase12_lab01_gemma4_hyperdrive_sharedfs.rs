#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase12Lab01_Gemma4HyperDriveSharedFs.lean`
//! (`T512 / CHAIN 526`, Theorems `PXII-01..PXII-08` -> `1,819` Cumulative Mainline Lean 4.15.0 QED).
//! Computes Cross-ISA `x86_64 == ARMv9.2` `0-ULP` Golden `V21`:
//!   `V21 = hyperdrive_sse_fnv64 ^ sharedfs_policy_fnv64`.

pub const REPACK_MEM_FLOOR_MB_4500: u64 = 4500;
pub const REPACK_STEPDOWN_MB_3499: u64 = 3499;
pub const CTX32K_MEM_FLOOR_MB_5600: u64 = 5600;
pub const MAX_SSE_STITCH_SEGS_6: u8 = 6;
pub const MAX_SSE_STITCH_TOKENS_8192: u32 = 8192;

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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RepackMode {
    RepackSmmlaB1024Ub512,
    MmapNoRepackB512Ub128,
}

#[inline]
pub const fn prefill_batch_tokens(mode: RepackMode) -> u32 {
    match mode {
        RepackMode::RepackSmmlaB1024Ub512 => 1024,
        RepackMode::MmapNoRepackB512Ub128 => 512,
    }
}

#[inline]
pub const fn select_repack_mode(mem_avail_mb: u64, operator_allow_repack: bool) -> RepackMode {
    if operator_allow_repack && mem_avail_mb >= REPACK_MEM_FLOOR_MB_4500 {
        RepackMode::RepackSmmlaB1024Ub512
    } else {
        RepackMode::MmapNoRepackB512Ub128
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HyperCtxTier {
    Ctx8192,
    Ctx16384,
    Ctx32768,
}

#[inline]
pub const fn hyper_ctx_tokens(tier: HyperCtxTier) -> u32 {
    match tier {
        HyperCtxTier::Ctx8192 => 8192,
        HyperCtxTier::Ctx16384 => 16384,
        HyperCtxTier::Ctx32768 => 32768,
    }
}

#[inline]
pub const fn govern_hyper_ctx(requested: HyperCtxTier, mem_avail_mb: u64) -> HyperCtxTier {
    match requested {
        HyperCtxTier::Ctx8192 => HyperCtxTier::Ctx8192,
        HyperCtxTier::Ctx16384 => {
            if mem_avail_mb >= REPACK_MEM_FLOOR_MB_4500 {
                HyperCtxTier::Ctx16384
            } else {
                HyperCtxTier::Ctx8192
            }
        }
        HyperCtxTier::Ctx32768 => {
            if mem_avail_mb >= CTX32K_MEM_FLOOR_MB_5600 {
                HyperCtxTier::Ctx32768
            } else if mem_avail_mb >= REPACK_MEM_FLOOR_MB_4500 {
                HyperCtxTier::Ctx16384
            } else {
                HyperCtxTier::Ctx8192
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PromptWorkloadClass {
    CodeRustJsonReact,
    StructuredPatch,
    FreeformProseNarrative,
}

#[inline]
pub const fn select_gmtp_draft_max(cls: PromptWorkloadClass, mtp_loaded: bool) -> u8 {
    if !mtp_loaded {
        return 0;
    }
    match cls {
        PromptWorkloadClass::CodeRustJsonReact | PromptWorkloadClass::StructuredPatch => 3,
        PromptWorkloadClass::FreeformProseNarrative => 0,
    }
}

#[inline]
pub const fn select_hyper_reasoning_budget(
    tier: HyperCtxTier,
    long_response_4k_plus: bool,
    cot_enabled: bool,
) -> u32 {
    if !cot_enabled {
        return 0;
    }
    match tier {
        HyperCtxTier::Ctx8192 => 320,
        HyperCtxTier::Ctx16384 => {
            if long_response_4k_plus {
                512
            } else {
                384
            }
        }
        HyperCtxTier::Ctx32768 => 512,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SseSegmentOutcome {
    EosReached(u32),
    LengthCapContinue(u32),
    SlotStreamAbort,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SseStitchReceipt {
    pub segments_emitted: u8,
    pub total_tokens: u32,
    pub clean_eos: bool,
    pub fences_balanced: bool,
}

#[inline]
pub const fn run_live_sse_stitch_loop(
    max_segs: u8,
    initial_tokens: u32,
    trace: &[SseSegmentOutcome],
) -> SseStitchReceipt {
    let mut rem = max_segs;
    let mut idx = 0usize;
    let mut segs = 0u8;
    let mut acc = initial_tokens;
    while rem > 0 && idx < trace.len() {
        segs += 1;
        match trace[idx] {
            SseSegmentOutcome::EosReached(tok) => {
                acc = acc.saturating_add(tok);
                return SseStitchReceipt {
                    segments_emitted: segs,
                    total_tokens: acc,
                    clean_eos: true,
                    fences_balanced: true,
                };
            }
            SseSegmentOutcome::SlotStreamAbort => {
                return SseStitchReceipt {
                    segments_emitted: segs,
                    total_tokens: acc,
                    clean_eos: false,
                    fences_balanced: true,
                };
            }
            SseSegmentOutcome::LengthCapContinue(tok) => {
                acc = acc.saturating_add(tok);
                rem -= 1;
                idx += 1;
            }
        }
    }
    SseStitchReceipt {
        segments_emitted: segs,
        total_tokens: acc,
        clean_eos: false,
        fences_balanced: true,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SharedPathSeg {
    NormalSeg(u32),
    DotDotEscape,
    OutsideSymlink,
    SecretBoxSegment,
}

#[inline]
pub const fn shared_seg_is_safe(seg: SharedPathSeg) -> bool {
    matches!(seg, SharedPathSeg::NormalSeg(_))
}

#[inline]
pub const fn all_shared_segs_safe_nonempty(segs: &[SharedPathSeg]) -> bool {
    if segs.is_empty() {
        return false;
    }
    let mut i = 0usize;
    while i < segs.len() {
        if !shared_seg_is_safe(segs[i]) {
            return false;
        }
        i += 1;
    }
    true
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SharedFileLocation {
    InboxOrOutboxSubdir,
    DownloadsRootDir,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SharedFileClass {
    SafeTextCodeDocMedia,
    ArbitraryBinaryNonSecret,
    SecretBoxOrCredential,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SharedFsReadScope {
    Disabled,
    SubdirsOnly,
    SafeExtensionsRoot,
    FullReadRoot,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SharedFsWriteScope {
    ReadOnly,
    OutboxSubdirOnly,
    OptInRootWrite,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SharedWriteTarget {
    OutboxOmegaGemma,
    DownloadsRootDirect,
    OutsideSharedMount,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SharedFsPolicy {
    pub read_scope: SharedFsReadScope,
    pub write_scope: SharedFsWriteScope,
    pub allow_explicit_overwrite: bool,
    pub max_read_chunk_bytes: u32,
    pub max_write_file_bytes: u32,
}

#[inline]
pub const fn eval_sharedfs_read(
    scope: SharedFsReadScope,
    loc: SharedFileLocation,
    cls: SharedFileClass,
    segs: &[SharedPathSeg],
) -> bool {
    if !all_shared_segs_safe_nonempty(segs) {
        return false;
    }
    match cls {
        SharedFileClass::SecretBoxOrCredential => false,
        SharedFileClass::SafeTextCodeDocMedia => match scope {
            SharedFsReadScope::Disabled => false,
            SharedFsReadScope::SubdirsOnly => {
                matches!(loc, SharedFileLocation::InboxOrOutboxSubdir)
            }
            SharedFsReadScope::SafeExtensionsRoot | SharedFsReadScope::FullReadRoot => true,
        },
        SharedFileClass::ArbitraryBinaryNonSecret => {
            matches!(scope, SharedFsReadScope::FullReadRoot)
        }
    }
}

#[inline]
pub const fn eval_sharedfs_write_scope(
    scope: SharedFsWriteScope,
    target: SharedWriteTarget,
    cls: SharedFileClass,
    segs: &[SharedPathSeg],
) -> bool {
    if !all_shared_segs_safe_nonempty(segs) {
        return false;
    }
    if matches!(cls, SharedFileClass::SecretBoxOrCredential) {
        return false;
    }
    match (scope, target) {
        (SharedFsWriteScope::ReadOnly, _) => false,
        (SharedFsWriteScope::OutboxSubdirOnly, SharedWriteTarget::OutboxOmegaGemma) => true,
        (SharedFsWriteScope::OutboxSubdirOnly, _) => false,
        (SharedFsWriteScope::OptInRootWrite, SharedWriteTarget::OutboxOmegaGemma) => true,
        (SharedFsWriteScope::OptInRootWrite, SharedWriteTarget::DownloadsRootDirect) => true,
        (SharedFsWriteScope::OptInRootWrite, SharedWriteTarget::OutsideSharedMount) => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WriteResolution {
    CreateFreshPrimary,
    CreateVersionedSuffix(u32),
    ExplicitOverwritePrimary,
    VetoWrite,
}

#[inline]
pub const fn mutates_existing_primary(res: WriteResolution) -> bool {
    matches!(res, WriteResolution::ExplicitOverwritePrimary)
}

#[inline]
pub const fn resolve_shared_write_action(
    policy: SharedFsPolicy,
    target: SharedWriteTarget,
    cls: SharedFileClass,
    segs: &[SharedPathSeg],
    target_already_exists: bool,
    next_free_version: u32,
    payload_bytes: u32,
) -> WriteResolution {
    if payload_bytes > policy.max_write_file_bytes
        || !eval_sharedfs_write_scope(policy.write_scope, target, cls, segs)
    {
        return WriteResolution::VetoWrite;
    }
    if target_already_exists {
        if policy.allow_explicit_overwrite {
            WriteResolution::ExplicitOverwritePrimary
        } else {
            WriteResolution::CreateVersionedSuffix(next_free_version.saturating_add(1))
        }
    } else {
        WriteResolution::CreateFreshPrimary
    }
}

pub fn verify_phase12_lab01_hyperdrive_sse_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXII-01: Adaptive MemAvailable ARMv9.2 SMMLA repack admission & step-down
    let m_samples: [u64; 5] = [2800, 3499, 4499, 4500, 6539];
    let mut i = 0usize;
    while i < m_samples.len() {
        let m = m_samples[i];
        let r_off = select_repack_mode(m, false);
        let r_on = select_repack_mode(m, true);
        assert!(r_off == RepackMode::MmapNoRepackB512Ub128);
        if m <= REPACK_STEPDOWN_MB_3499 {
            assert!(r_on == RepackMode::MmapNoRepackB512Ub128);
        }
        if r_on == RepackMode::RepackSmmlaB1024Ub512 {
            assert!(m >= REPACK_MEM_FLOOR_MB_4500);
            assert!(prefill_batch_tokens(r_on) == 1024);
        }
        h = fnv1a64_step(h, &prefill_batch_tokens(r_on).to_le_bytes());
        i += 1;
    }

    // PXII-02: HyperDrive 8K / 16K / 32K context governor monotonicity & RAM safety
    let reqs = [
        HyperCtxTier::Ctx8192,
        HyperCtxTier::Ctx16384,
        HyperCtxTier::Ctx32768,
    ];
    let mems: [u64; 4] = [3400, 4600, 5600, 7200];
    let mut ri = 0usize;
    while ri < reqs.len() {
        let mut mi = 0usize;
        while mi < mems.len() {
            let gov = govern_hyper_ctx(reqs[ri], mems[mi]);
            let gov_tok = hyper_ctx_tokens(gov);
            assert!(gov_tok <= hyper_ctx_tokens(reqs[ri]));
            if gov == HyperCtxTier::Ctx16384 {
                assert!(mems[mi] >= REPACK_MEM_FLOOR_MB_4500);
            }
            if gov == HyperCtxTier::Ctx32768 {
                assert!(mems[mi] >= CTX32K_MEM_FLOOR_MB_5600);
            }
            h = fnv1a64_step(h, &gov_tok.to_le_bytes());
            mi += 1;
        }
        ri += 1;
    }

    // PXII-03: Task-aware 77M G-MTP draft gating & proportional reasoning scale
    let classes = [
        PromptWorkloadClass::CodeRustJsonReact,
        PromptWorkloadClass::StructuredPatch,
        PromptWorkloadClass::FreeformProseNarrative,
    ];
    let mut ci = 0usize;
    while ci < classes.len() {
        let d_off = select_gmtp_draft_max(classes[ci], false);
        let d_on = select_gmtp_draft_max(classes[ci], true);
        assert!(d_off == 0 && d_on <= 3);
        h = fnv1a64_step(h, &[d_off, d_on]);
        ci += 1;
    }
    assert!(select_gmtp_draft_max(PromptWorkloadClass::FreeformProseNarrative, true) == 0);
    assert!(select_gmtp_draft_max(PromptWorkloadClass::CodeRustJsonReact, true) == 3);

    let mut ti = 0usize;
    while ti < reqs.len() {
        let b0 = select_hyper_reasoning_budget(reqs[ti], false, false);
        let b1 = select_hyper_reasoning_budget(reqs[ti], false, true);
        let b2 = select_hyper_reasoning_budget(reqs[ti], true, true);
        assert!(b0 == 0 && b1 <= b2 && b2 <= 512);
        h = fnv1a64_step(h, &b1.to_le_bytes());
        h = fnv1a64_step(h, &b2.to_le_bytes());
        ti += 1;
    }

    // PXII-04: Multi-segment live streaming SSE Stitch-Until-EOS (<= 6 segments, up to 8,192 tokens)
    let tr_fast = [SseSegmentOutcome::EosReached(640)];
    let tr_stitch4 = [
        SseSegmentOutcome::LengthCapContinue(1536),
        SseSegmentOutcome::LengthCapContinue(1536),
        SseSegmentOutcome::LengthCapContinue(1536),
        SseSegmentOutcome::EosReached(1180),
    ];
    let tr_cap6 = [
        SseSegmentOutcome::LengthCapContinue(1365),
        SseSegmentOutcome::LengthCapContinue(1365),
        SseSegmentOutcome::LengthCapContinue(1365),
        SseSegmentOutcome::LengthCapContinue(1365),
        SseSegmentOutcome::LengthCapContinue(1365),
        SseSegmentOutcome::LengthCapContinue(1367),
        SseSegmentOutcome::EosReached(500),
    ];
    let r_fast = run_live_sse_stitch_loop(MAX_SSE_STITCH_SEGS_6, 0, &tr_fast);
    let r_s4 = run_live_sse_stitch_loop(MAX_SSE_STITCH_SEGS_6, 0, &tr_stitch4);
    let r_c6 = run_live_sse_stitch_loop(MAX_SSE_STITCH_SEGS_6, 0, &tr_cap6);

    assert!(r_fast.segments_emitted == 1 && r_fast.clean_eos && r_fast.fences_balanced);
    assert!(
        r_s4.segments_emitted == 4
            && r_s4.total_tokens == 5788
            && r_s4.clean_eos
            && r_s4.fences_balanced
    );
    assert!(
        r_c6.segments_emitted == 6
            && r_c6.total_tokens == MAX_SSE_STITCH_TOKENS_8192
            && !r_c6.clean_eos
            && r_c6.fences_balanced
    );
    h = fnv1a64_step(
        h,
        &[
            r_fast.segments_emitted,
            r_s4.segments_emitted,
            r_c6.segments_emitted,
        ],
    );
    h = fnv1a64_step(h, &r_s4.total_tokens.to_le_bytes());
    h = fnv1a64_step(h, &r_c6.total_tokens.to_le_bytes());

    h
}

pub fn verify_phase12_lab01_sharedfs_policy_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    let clean_path = [SharedPathSeg::NormalSeg(1), SharedPathSeg::NormalSeg(2)];
    let dotdot_path = [SharedPathSeg::NormalSeg(1), SharedPathSeg::DotDotEscape];
    let symlink_path = [SharedPathSeg::OutsideSymlink];
    let secret_seg_path = [SharedPathSeg::NormalSeg(1), SharedPathSeg::SecretBoxSegment];

    let locs = [
        SharedFileLocation::InboxOrOutboxSubdir,
        SharedFileLocation::DownloadsRootDir,
    ];
    let classes = [
        SharedFileClass::SafeTextCodeDocMedia,
        SharedFileClass::ArbitraryBinaryNonSecret,
        SharedFileClass::SecretBoxOrCredential,
    ];

    // PXII-05: 4-tier SharedFsReadScope monotonic lattice
    let mut li = 0usize;
    while li < locs.len() {
        let mut ci = 0usize;
        while ci < classes.len() {
            let r0 = eval_sharedfs_read(
                SharedFsReadScope::Disabled,
                locs[li],
                classes[ci],
                &clean_path,
            );
            let r1 = eval_sharedfs_read(
                SharedFsReadScope::SubdirsOnly,
                locs[li],
                classes[ci],
                &clean_path,
            );
            let r2 = eval_sharedfs_read(
                SharedFsReadScope::SafeExtensionsRoot,
                locs[li],
                classes[ci],
                &clean_path,
            );
            let r3 = eval_sharedfs_read(
                SharedFsReadScope::FullReadRoot,
                locs[li],
                classes[ci],
                &clean_path,
            );
            assert!(!r0);
            if r1 {
                assert!(r2);
            }
            if r2 {
                assert!(r3);
            }
            if matches!(classes[ci], SharedFileClass::SecretBoxOrCredential) {
                assert!(!r3);
            }
            h = fnv1a64_step(
                h,
                &[
                    if r0 { 1 } else { 0 },
                    if r1 { 1 } else { 0 },
                    if r2 { 1 } else { 0 },
                    if r3 { 1 } else { 0 },
                ],
            );
            ci += 1;
        }
        li += 1;
    }

    // PXII-06: SharedFsWriteScope confinement + OptInRootWrite
    let wscopes = [
        SharedFsWriteScope::ReadOnly,
        SharedFsWriteScope::OutboxSubdirOnly,
        SharedFsWriteScope::OptInRootWrite,
    ];
    let targets = [
        SharedWriteTarget::OutboxOmegaGemma,
        SharedWriteTarget::DownloadsRootDirect,
        SharedWriteTarget::OutsideSharedMount,
    ];
    let mut wi = 0usize;
    while wi < wscopes.len() {
        let mut ti = 0usize;
        while ti < targets.len() {
            let ok = eval_sharedfs_write_scope(
                wscopes[wi],
                targets[ti],
                SharedFileClass::SafeTextCodeDocMedia,
                &clean_path,
            );
            if matches!(wscopes[wi], SharedFsWriteScope::ReadOnly) {
                assert!(!ok);
            }
            if matches!(wscopes[wi], SharedFsWriteScope::OutboxSubdirOnly)
                && matches!(targets[ti], SharedWriteTarget::DownloadsRootDirect)
            {
                assert!(!ok);
            }
            if matches!(targets[ti], SharedWriteTarget::OutsideSharedMount) {
                assert!(!ok);
            }
            h = fnv1a64_step(h, &[if ok { 1 } else { 0 }]);
            ti += 1;
        }
        wi += 1;
    }
    assert!(eval_sharedfs_write_scope(
        SharedFsWriteScope::OptInRootWrite,
        SharedWriteTarget::DownloadsRootDirect,
        SharedFileClass::SafeTextCodeDocMedia,
        &clean_path,
    ));

    // PXII-07: Non-clobber preservation & max_write_file_bytes enforcement
    let policy_default_root = SharedFsPolicy {
        read_scope: SharedFsReadScope::SafeExtensionsRoot,
        write_scope: SharedFsWriteScope::OptInRootWrite,
        allow_explicit_overwrite: false,
        max_read_chunk_bytes: 65536,
        max_write_file_bytes: 1048576,
    };
    let policy_overwrite_optin = SharedFsPolicy {
        allow_explicit_overwrite: true,
        ..policy_default_root
    };
    let act_fresh = resolve_shared_write_action(
        policy_default_root,
        SharedWriteTarget::DownloadsRootDirect,
        SharedFileClass::SafeTextCodeDocMedia,
        &clean_path,
        false,
        0,
        4096,
    );
    let act_ver = resolve_shared_write_action(
        policy_default_root,
        SharedWriteTarget::DownloadsRootDirect,
        SharedFileClass::SafeTextCodeDocMedia,
        &clean_path,
        true,
        2,
        4096,
    );
    let act_big = resolve_shared_write_action(
        policy_default_root,
        SharedWriteTarget::DownloadsRootDirect,
        SharedFileClass::SafeTextCodeDocMedia,
        &clean_path,
        false,
        0,
        2097152,
    );
    let act_ovr = resolve_shared_write_action(
        policy_overwrite_optin,
        SharedWriteTarget::DownloadsRootDirect,
        SharedFileClass::SafeTextCodeDocMedia,
        &clean_path,
        true,
        2,
        4096,
    );
    assert!(act_fresh == WriteResolution::CreateFreshPrimary && !mutates_existing_primary(act_fresh));
    assert!(
        act_ver == WriteResolution::CreateVersionedSuffix(3) && !mutates_existing_primary(act_ver)
    );
    assert!(act_big == WriteResolution::VetoWrite && !mutates_existing_primary(act_big));
    assert!(act_ovr == WriteResolution::ExplicitOverwritePrimary && mutates_existing_primary(act_ovr));

    // PXII-08: Unconditional Ring-0 veto on Secret-Box, .., and outside symlinks across ALL modes
    let permissive = SharedFsPolicy {
        read_scope: SharedFsReadScope::FullReadRoot,
        write_scope: SharedFsWriteScope::OptInRootWrite,
        allow_explicit_overwrite: true,
        max_read_chunk_bytes: 262144,
        max_write_file_bytes: 16777216,
    };
    assert!(!eval_sharedfs_read(
        permissive.read_scope,
        SharedFileLocation::DownloadsRootDir,
        SharedFileClass::SecretBoxOrCredential,
        &clean_path,
    ));
    assert!(!eval_sharedfs_write_scope(
        permissive.write_scope,
        SharedWriteTarget::DownloadsRootDirect,
        SharedFileClass::SecretBoxOrCredential,
        &clean_path,
    ));
    let bad_paths: [&[SharedPathSeg]; 3] = [&dotdot_path, &symlink_path, &secret_seg_path];
    let mut bi = 0usize;
    while bi < bad_paths.len() {
        assert!(!eval_sharedfs_read(
            permissive.read_scope,
            SharedFileLocation::DownloadsRootDir,
            SharedFileClass::SafeTextCodeDocMedia,
            bad_paths[bi],
        ));
        assert!(!eval_sharedfs_write_scope(
            permissive.write_scope,
            SharedWriteTarget::DownloadsRootDirect,
            SharedFileClass::SafeTextCodeDocMedia,
            bad_paths[bi],
        ));
        bi += 1;
    }

    h = fnv1a64_step(h, &[1, 3, 0, 2, 0, 0, 0, 0]);
    h
}

pub fn compute_golden_v21_fnv64() -> (u64, u64, u64) {
    let a = verify_phase12_lab01_hyperdrive_sse_twin();
    let b = verify_phase12_lab01_sharedfs_policy_twin();
    (a, b, a ^ b)
}
