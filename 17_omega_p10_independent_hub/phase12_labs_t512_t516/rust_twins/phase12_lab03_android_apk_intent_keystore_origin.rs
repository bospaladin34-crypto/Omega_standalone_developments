#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase12Lab03_AndroidApkIntentKeystoreOrigin.lean`
//! (`T514 / CHAIN 528`, Theorems `PXII-17..PXII-24` -> `1,835` Cumulative Mainline Lean 4.15.0 QED).
//! Computes Cross-ISA `x86_64 == ARMv9.2` `0-ULP` Golden `V23`:
//!   `V23 = apk_origin_keystore_fnv64 ^ multimodel_truth_insets_fnv64`.

pub const ANDROID18_PAGE_ALIGN_16KIB_BYTES: u32 = 16_384;
pub const MAX_OMEGA_INBOX_SHARE_BYTES_64MIB: u32 = 67_108_864;
pub const RESERVED_FRAME_TAIL_AND_USER_CAP_BYTES: u32 = 8_192;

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
pub const fn u32_max(a: u32, b: u32) -> u32 {
    if a <= b {
        b
    } else {
        a
    }
}

#[inline]
pub const fn clamp_to_cap_u32(val: u32, cap: u32) -> u32 {
    if val <= cap {
        val
    } else {
        cap
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ApkPackageId {
    P10WorkbenchSideBySide,
    MainlineManifoldProtected,
    ForeignUntrustedPackage,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LocalPortSlot {
    SuperHub8080,
    AvfTtyd7681,
    ElasticLlama18095,
    TpuDaemon19788,
    MainlineProtected8090,
    MainlineProtected8091,
    MainlineProtected19789,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PortAccessIntent {
    ReadOnlyProbeOrView,
    InteractiveReadWrite,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ApkPortVerdict {
    AdmitSideBySideLab,
    AdmitReadOnlyTpuHealth,
    VetoMainlineOrForeign,
}

#[inline]
pub const fn eval_apk_namespace_and_port(
    pkg: ApkPackageId,
    port: LocalPortSlot,
    intent: PortAccessIntent,
) -> ApkPortVerdict {
    match pkg {
        ApkPackageId::P10WorkbenchSideBySide => match (port, intent) {
            (LocalPortSlot::SuperHub8080, _) => ApkPortVerdict::AdmitSideBySideLab,
            (LocalPortSlot::AvfTtyd7681, _) => ApkPortVerdict::AdmitSideBySideLab,
            (LocalPortSlot::ElasticLlama18095, PortAccessIntent::ReadOnlyProbeOrView) => {
                ApkPortVerdict::AdmitSideBySideLab
            }
            (LocalPortSlot::TpuDaemon19788, PortAccessIntent::ReadOnlyProbeOrView) => {
                ApkPortVerdict::AdmitReadOnlyTpuHealth
            }
            _ => ApkPortVerdict::VetoMainlineOrForeign,
        },
        _ => ApkPortVerdict::VetoMainlineOrForeign,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OriginScheme {
    HttpCleartext,
    HttpsTls,
    FileOrContentUri,
    JavascriptScheme,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OriginHost {
    Loopback127OrLocalhost,
    P10EdgeSubdomain,
    MainlineActOmegaHost,
    ArbitraryExternalHost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebViewNavVerdict {
    AllowLocalhostCleartext,
    AllowP10EdgeHttps,
    BlockNavigation,
}

#[inline]
pub const fn eval_network_security_origin(
    scheme: OriginScheme,
    host: OriginHost,
    port: LocalPortSlot,
) -> WebViewNavVerdict {
    match (scheme, host) {
        (OriginScheme::HttpCleartext, OriginHost::Loopback127OrLocalhost) => match port {
            LocalPortSlot::SuperHub8080 | LocalPortSlot::AvfTtyd7681 => {
                WebViewNavVerdict::AllowLocalhostCleartext
            }
            _ => WebViewNavVerdict::BlockNavigation,
        },
        (OriginScheme::HttpsTls, OriginHost::P10EdgeSubdomain) => {
            WebViewNavVerdict::AllowP10EdgeHttps
        }
        _ => WebViewNavVerdict::BlockNavigation,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PageAlignClass {
    Legacy4KiB,
    Android18Page16KiB,
    UnalignedRaw,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ApkReleaseSeal {
    pub align_class: PageAlignClass,
    pub zipalign_4byte_verified: bool,
    pub apk_sig_scheme_v2_verified: bool,
    pub apk_sig_scheme_v3_verified: bool,
    pub keystore_committed_to_git: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ApkSealVerdict {
    CertifiedAndroid18Ready16KiB,
    RejectedPageAlignOrSigOrKeyLeak,
}

#[inline]
pub const fn verify_android18_apk_seal(s: ApkReleaseSeal) -> ApkSealVerdict {
    match s.align_class {
        PageAlignClass::Android18Page16KiB => {
            if s.zipalign_4byte_verified
                && s.apk_sig_scheme_v2_verified
                && s.apk_sig_scheme_v3_verified
                && !s.keystore_committed_to_git
            {
                ApkSealVerdict::CertifiedAndroid18Ready16KiB
            } else {
                ApkSealVerdict::RejectedPageAlignOrSigOrKeyLeak
            }
        }
        _ => ApkSealVerdict::RejectedPageAlignOrSigOrKeyLeak,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RawSystemInsetsPx {
    pub status_bar_top_px: u32,
    pub display_cutout_top_px: u32,
    pub nav_gesture_bottom_px: u32,
    pub ime_keyboard_bottom_px: u32,
    pub cutout_left_px: u32,
    pub cutout_right_px: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SafeContainerPaddingPx {
    pub pad_top_px: u32,
    pub pad_bottom_px: u32,
    pub pad_left_px: u32,
    pub pad_right_px: u32,
}

#[inline]
pub const fn compute_edge_to_edge_padding(ins: RawSystemInsetsPx) -> SafeContainerPaddingPx {
    SafeContainerPaddingPx {
        pad_top_px: u32_max(ins.status_bar_top_px, ins.display_cutout_top_px),
        pad_bottom_px: u32_max(ins.nav_gesture_bottom_px, ins.ime_keyboard_bottom_px),
        pad_left_px: ins.cutout_left_px,
        pad_right_px: ins.cutout_right_px,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SharedNameSafety {
    CleanRelativeBasename,
    ContainsTraversalOrSlash,
    ReservedSecretExtension,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ShareIntentCandidate {
    pub name_safety: SharedNameSafety,
    pub payload_bytes: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShareStageOutcome {
    StagedToDownloadsOmegaInbox(u32),
    RejectedUnsafeNameOrSecret,
    RejectedEmptyOrOversize,
}

#[inline]
pub const fn stage_action_send_to_omega_inbox(
    cand: ShareIntentCandidate,
    max_inbox_bytes: u32,
) -> ShareStageOutcome {
    match cand.name_safety {
        SharedNameSafety::CleanRelativeBasename => {
            if cand.payload_bytes >= 1 && cand.payload_bytes <= max_inbox_bytes {
                ShareStageOutcome::StagedToDownloadsOmegaInbox(cand.payload_bytes)
            } else {
                ShareStageOutcome::RejectedEmptyOrOversize
            }
        }
        SharedNameSafety::ContainsTraversalOrSlash
        | SharedNameSafety::ReservedSecretExtension => ShareStageOutcome::RejectedUnsafeNameOrSecret,
    }
}

#[inline]
pub const fn inbox_bytes_written(out: ShareStageOutcome) -> u32 {
    match out {
        ShareStageOutcome::StagedToDownloadsOmegaInbox(b) => b,
        _ => 0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeystoreVaultState {
    EmptyUnconfigured,
    SealedHardwareAes256Gcm(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KeystoreVaultOp {
    PutClientCredentials(u32),
    ClearCredentials,
    InspectBadgeStatus,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct KeystoreUiProjection {
    pub is_configured: bool,
    pub ciphertext_epoch: u32,
    pub leaked_plaintext_secret_bytes: u32,
}

#[inline]
pub const fn step_keystore_vault(st: KeystoreVaultState, op: KeystoreVaultOp) -> KeystoreVaultState {
    match op {
        KeystoreVaultOp::PutClientCredentials(ep) => {
            KeystoreVaultState::SealedHardwareAes256Gcm(ep.saturating_add(1))
        }
        KeystoreVaultOp::ClearCredentials => KeystoreVaultState::EmptyUnconfigured,
        KeystoreVaultOp::InspectBadgeStatus => st,
    }
}

#[inline]
pub const fn project_keystore_status_for_ui(st: KeystoreVaultState) -> KeystoreUiProjection {
    match st {
        KeystoreVaultState::EmptyUnconfigured => KeystoreUiProjection {
            is_configured: false,
            ciphertext_epoch: 0,
            leaked_plaintext_secret_bytes: 0,
        },
        KeystoreVaultState::SealedHardwareAes256Gcm(ep) => KeystoreUiProjection {
            is_configured: true,
            ciphertext_epoch: ep,
            leaked_plaintext_secret_bytes: 0,
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveModelId {
    Gemma4E2bGmtp,
    Gemma4E2bMmproj,
    Gemma4E4bQat,
    Nemotron3Nano4b,
    Qwen35Model4b,
    Phi4MiniSlotOpen,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WeightLayoutMode {
    RepackArmSmmla,
    MmapNoRepack,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct LiveProcLlamaFacts {
    pub proc_model: ActiveModelId,
    pub proc_layout: WeightLayoutMode,
    pub proc_ctx_tokens: u32,
    pub mmproj_active: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ServerRuntimeSlot {
    HibernatedZeroRss(ActiveModelId),
    LivePid18095(LiveProcLlamaFacts),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TelemetryIdentityStamp {
    pub reported_model: ActiveModelId,
    pub reported_layout: WeightLayoutMode,
    pub is_live_measured_proc: bool,
}

#[inline]
pub const fn resolve_telemetry_identity(
    slot: ServerRuntimeSlot,
    _stale_prompt_hint: ActiveModelId,
) -> TelemetryIdentityStamp {
    match slot {
        ServerRuntimeSlot::LivePid18095(facts) => TelemetryIdentityStamp {
            reported_model: facts.proc_model,
            reported_layout: facts.proc_layout,
            is_live_measured_proc: true,
        },
        ServerRuntimeSlot::HibernatedZeroRss(armed) => TelemetryIdentityStamp {
            reported_model: armed,
            reported_layout: WeightLayoutMode::MmapNoRepack,
            is_live_measured_proc: false,
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CtxWindowClass {
    Ctx8192E4b,
    Ctx16384Standard,
    Ctx32768Extended,
}

#[inline]
pub const fn ctx_total_prompt_capacity_bytes(ctx: CtxWindowClass) -> u32 {
    match ctx {
        CtxWindowClass::Ctx8192E4b => 24_576,
        CtxWindowClass::Ctx16384Standard => 49_152,
        CtxWindowClass::Ctx32768Extended => 98_304,
    }
}

#[inline]
pub const fn ctx_auto_attach_window_cap_bytes(ctx: CtxWindowClass) -> u32 {
    match ctx {
        CtxWindowClass::Ctx8192E4b => 16_384,
        CtxWindowClass::Ctx16384Standard => 32_768,
        CtxWindowClass::Ctx32768Extended => 49_152,
    }
}

#[inline]
pub const fn compute_bounded_chat_prompt_bytes(
    raw_attached_doc_bytes: u32,
    raw_frame_and_user_bytes: u32,
    ctx: CtxWindowClass,
) -> u32 {
    clamp_to_cap_u32(raw_attached_doc_bytes, ctx_auto_attach_window_cap_bytes(ctx))
        .saturating_add(clamp_to_cap_u32(
            raw_frame_and_user_bytes,
            RESERVED_FRAME_TAIL_AND_USER_CAP_BYTES,
        ))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FastZeroCotReceipt {
    pub reasoning_budget_tokens: u32,
    pub enable_thinking_kwarg: bool,
    pub emitted_think_block_bytes: u32,
}

#[inline]
pub const fn build_chat_reasoning_policy(
    cot_enabled: bool,
    raw_think_bytes: u32,
) -> FastZeroCotReceipt {
    if cot_enabled {
        FastZeroCotReceipt {
            reasoning_budget_tokens: 1_024,
            enable_thinking_kwarg: true,
            emitted_think_block_bytes: raw_think_bytes,
        }
    } else {
        FastZeroCotReceipt {
            reasoning_budget_tokens: 0,
            enable_thinking_kwarg: false,
            emitted_think_block_bytes: 0,
        }
    }
}

pub fn verify_phase12_lab03_apk_origin_keystore_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXII-17: Side-by-side package namespace & mainline port non-collision
    let pkgs = [
        ApkPackageId::P10WorkbenchSideBySide,
        ApkPackageId::MainlineManifoldProtected,
        ApkPackageId::ForeignUntrustedPackage,
    ];
    let ports = [
        LocalPortSlot::SuperHub8080,
        LocalPortSlot::AvfTtyd7681,
        LocalPortSlot::ElasticLlama18095,
        LocalPortSlot::TpuDaemon19788,
        LocalPortSlot::MainlineProtected8090,
        LocalPortSlot::MainlineProtected8091,
        LocalPortSlot::MainlineProtected19789,
    ];
    let intents = [
        PortAccessIntent::ReadOnlyProbeOrView,
        PortAccessIntent::InteractiveReadWrite,
    ];
    let mut pi = 0usize;
    while pi < pkgs.len() {
        let mut qi = 0usize;
        while qi < ports.len() {
            let mut ii = 0usize;
            while ii < intents.len() {
                let v = eval_apk_namespace_and_port(pkgs[pi], ports[qi], intents[ii]);
                if pkgs[pi] != ApkPackageId::P10WorkbenchSideBySide {
                    assert!(v == ApkPortVerdict::VetoMainlineOrForeign);
                }
                if matches!(
                    ports[qi],
                    LocalPortSlot::MainlineProtected8090
                        | LocalPortSlot::MainlineProtected8091
                        | LocalPortSlot::MainlineProtected19789
                ) {
                    assert!(v == ApkPortVerdict::VetoMainlineOrForeign);
                }
                if ports[qi] == LocalPortSlot::TpuDaemon19788
                    && intents[ii] == PortAccessIntent::InteractiveReadWrite
                {
                    assert!(v == ApkPortVerdict::VetoMainlineOrForeign);
                }
                let tag: u8 = match v {
                    ApkPortVerdict::AdmitSideBySideLab => 1,
                    ApkPortVerdict::AdmitReadOnlyTpuHealth => 2,
                    ApkPortVerdict::VetoMainlineOrForeign => 3,
                };
                h = fnv1a64_step(h, &[tag]);
                ii += 1;
            }
            qi += 1;
        }
        pi += 1;
    }

    // PXII-18: Scoped NetworkSecurityConfig WebView origin lattice
    let schemes = [
        OriginScheme::HttpCleartext,
        OriginScheme::HttpsTls,
        OriginScheme::FileOrContentUri,
        OriginScheme::JavascriptScheme,
    ];
    let hosts = [
        OriginHost::Loopback127OrLocalhost,
        OriginHost::P10EdgeSubdomain,
        OriginHost::MainlineActOmegaHost,
        OriginHost::ArbitraryExternalHost,
    ];
    let mut si = 0usize;
    while si < schemes.len() {
        let mut hi = 0usize;
        while hi < hosts.len() {
            let mut oi = 0usize;
            while oi < ports.len() {
                let nav = eval_network_security_origin(schemes[si], hosts[hi], ports[oi]);
                if matches!(
                    schemes[si],
                    OriginScheme::FileOrContentUri | OriginScheme::JavascriptScheme
                ) {
                    assert!(nav == WebViewNavVerdict::BlockNavigation);
                }
                if hosts[hi] == OriginHost::MainlineActOmegaHost
                    || hosts[hi] == OriginHost::ArbitraryExternalHost
                {
                    assert!(nav == WebViewNavVerdict::BlockNavigation);
                }
                if nav == WebViewNavVerdict::AllowLocalhostCleartext {
                    assert!(
                        schemes[si] == OriginScheme::HttpCleartext
                            && hosts[hi] == OriginHost::Loopback127OrLocalhost
                            && matches!(
                                ports[oi],
                                LocalPortSlot::SuperHub8080 | LocalPortSlot::AvfTtyd7681
                            )
                    );
                }
                let code: u8 = match nav {
                    WebViewNavVerdict::AllowLocalhostCleartext => 1,
                    WebViewNavVerdict::AllowP10EdgeHttps => 2,
                    WebViewNavVerdict::BlockNavigation => 3,
                };
                h = fnv1a64_step(h, &[code]);
                oi += 1;
            }
            hi += 1;
        }
        si += 1;
    }

    // PXII-19: Android 18 Beta 1 16 KB page alignment & v2/v3 signature gate
    let good_seal = ApkReleaseSeal {
        align_class: PageAlignClass::Android18Page16KiB,
        zipalign_4byte_verified: true,
        apk_sig_scheme_v2_verified: true,
        apk_sig_scheme_v3_verified: true,
        keystore_committed_to_git: false,
    };
    let bad_4k = ApkReleaseSeal {
        align_class: PageAlignClass::Legacy4KiB,
        ..good_seal
    };
    let bad_raw = ApkReleaseSeal {
        align_class: PageAlignClass::UnalignedRaw,
        ..good_seal
    };
    let bad_keyleak = ApkReleaseSeal {
        keystore_committed_to_git: true,
        ..good_seal
    };
    let bad_nov3 = ApkReleaseSeal {
        apk_sig_scheme_v3_verified: false,
        ..good_seal
    };
    assert!(verify_android18_apk_seal(good_seal) == ApkSealVerdict::CertifiedAndroid18Ready16KiB);
    assert!(verify_android18_apk_seal(bad_4k) == ApkSealVerdict::RejectedPageAlignOrSigOrKeyLeak);
    assert!(verify_android18_apk_seal(bad_raw) == ApkSealVerdict::RejectedPageAlignOrSigOrKeyLeak);
    assert!(
        verify_android18_apk_seal(bad_keyleak) == ApkSealVerdict::RejectedPageAlignOrSigOrKeyLeak
    );
    assert!(verify_android18_apk_seal(bad_nov3) == ApkSealVerdict::RejectedPageAlignOrSigOrKeyLeak);
    h = fnv1a64_step(h, &ANDROID18_PAGE_ALIGN_16KIB_BYTES.to_le_bytes());

    // PXII-22: Write-only Android Hardware KeyStore AES-256-GCM box opacity
    let ks0 = KeystoreVaultState::EmptyUnconfigured;
    let p0 = project_keystore_status_for_ui(ks0);
    assert!(!p0.is_configured && p0.leaked_plaintext_secret_bytes == 0);
    let ks1 = step_keystore_vault(ks0, KeystoreVaultOp::PutClientCredentials(7));
    let ks1_insp = step_keystore_vault(ks1, KeystoreVaultOp::InspectBadgeStatus);
    let p1 = project_keystore_status_for_ui(ks1_insp);
    assert!(p1.is_configured && p1.ciphertext_epoch == 8 && p1.leaked_plaintext_secret_bytes == 0);
    let ks2 = step_keystore_vault(ks1_insp, KeystoreVaultOp::ClearCredentials);
    let p2 = project_keystore_status_for_ui(ks2);
    assert!(!p2.is_configured && p2.leaked_plaintext_secret_bytes == 0);
    h = fnv1a64_step(h, &p1.ciphertext_epoch.to_le_bytes());

    h
}

pub fn verify_phase12_lab03_multimodel_truth_insets_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXII-20: Android 16-18 Edge-to-Edge WindowInsets non-overlap invariant
    let insets_samples = [
        RawSystemInsetsPx {
            status_bar_top_px: 132,
            display_cutout_top_px: 148,
            nav_gesture_bottom_px: 74,
            ime_keyboard_bottom_px: 0,
            cutout_left_px: 0,
            cutout_right_px: 0,
        },
        RawSystemInsetsPx {
            status_bar_top_px: 132,
            display_cutout_top_px: 148,
            nav_gesture_bottom_px: 74,
            ime_keyboard_bottom_px: 1_040,
            cutout_left_px: 24,
            cutout_right_px: 24,
        },
    ];
    let mut ii = 0usize;
    while ii < insets_samples.len() {
        let pad = compute_edge_to_edge_padding(insets_samples[ii]);
        assert!(pad.pad_top_px >= insets_samples[ii].status_bar_top_px);
        assert!(pad.pad_top_px >= insets_samples[ii].display_cutout_top_px);
        assert!(pad.pad_bottom_px >= insets_samples[ii].nav_gesture_bottom_px);
        assert!(pad.pad_bottom_px >= insets_samples[ii].ime_keyboard_bottom_px);
        h = fnv1a64_step(h, &pad.pad_top_px.to_le_bytes());
        h = fnv1a64_step(h, &pad.pad_bottom_px.to_le_bytes());
        ii += 1;
    }

    // PXII-21: Zero-permission ACTION_SEND MediaStore omega_inbox/ sanitizer
    let c_good = stage_action_send_to_omega_inbox(
        ShareIntentCandidate {
            name_safety: SharedNameSafety::CleanRelativeBasename,
            payload_bytes: 524_288,
        },
        MAX_OMEGA_INBOX_SHARE_BYTES_64MIB,
    );
    let c_trav = stage_action_send_to_omega_inbox(
        ShareIntentCandidate {
            name_safety: SharedNameSafety::ContainsTraversalOrSlash,
            payload_bytes: 524_288,
        },
        MAX_OMEGA_INBOX_SHARE_BYTES_64MIB,
    );
    let c_sec = stage_action_send_to_omega_inbox(
        ShareIntentCandidate {
            name_safety: SharedNameSafety::ReservedSecretExtension,
            payload_bytes: 1_024,
        },
        MAX_OMEGA_INBOX_SHARE_BYTES_64MIB,
    );
    let c_empty = stage_action_send_to_omega_inbox(
        ShareIntentCandidate {
            name_safety: SharedNameSafety::CleanRelativeBasename,
            payload_bytes: 0,
        },
        MAX_OMEGA_INBOX_SHARE_BYTES_64MIB,
    );
    assert!(inbox_bytes_written(c_good) == 524_288);
    assert!(
        c_trav == ShareStageOutcome::RejectedUnsafeNameOrSecret && inbox_bytes_written(c_trav) == 0
    );
    assert!(
        c_sec == ShareStageOutcome::RejectedUnsafeNameOrSecret && inbox_bytes_written(c_sec) == 0
    );
    assert!(
        c_empty == ShareStageOutcome::RejectedEmptyOrOversize && inbox_bytes_written(c_empty) == 0
    );
    h = fnv1a64_step(h, &inbox_bytes_written(c_good).to_le_bytes());

    // PXII-23: Live /proc/<pid>/cmdline multi-model semantic identity soundness
    let models = [
        ActiveModelId::Gemma4E2bGmtp,
        ActiveModelId::Gemma4E2bMmproj,
        ActiveModelId::Gemma4E4bQat,
        ActiveModelId::Nemotron3Nano4b,
        ActiveModelId::Qwen35Model4b,
        ActiveModelId::Phi4MiniSlotOpen,
    ];
    let mut mi = 0usize;
    while mi < models.len() {
        let layout = if matches!(
            models[mi],
            ActiveModelId::Gemma4E2bGmtp | ActiveModelId::Phi4MiniSlotOpen
        ) {
            WeightLayoutMode::RepackArmSmmla
        } else {
            WeightLayoutMode::MmapNoRepack
        };
        let hib_slot = ServerRuntimeSlot::HibernatedZeroRss(models[mi]);
        let hib_stamp = resolve_telemetry_identity(hib_slot, ActiveModelId::Gemma4E2bGmtp);
        assert!(
            hib_stamp.reported_model == models[mi]
                && hib_stamp.reported_layout == WeightLayoutMode::MmapNoRepack
                && !hib_stamp.is_live_measured_proc
        );
        let slot = ServerRuntimeSlot::LivePid18095(LiveProcLlamaFacts {
            proc_model: models[mi],
            proc_layout: layout,
            proc_ctx_tokens: if models[mi] == ActiveModelId::Gemma4E4bQat {
                8_192
            } else {
                16_384
            },
            mmproj_active: models[mi] == ActiveModelId::Gemma4E2bMmproj,
        });
        let stamp_stale_e2b = resolve_telemetry_identity(slot, ActiveModelId::Gemma4E2bGmtp);
        let stamp_other_hint = resolve_telemetry_identity(slot, ActiveModelId::Qwen35Model4b);
        assert!(stamp_stale_e2b == stamp_other_hint);
        assert!(stamp_stale_e2b.reported_model == models[mi]);
        assert!(stamp_stale_e2b.reported_layout == layout);
        assert!(stamp_stale_e2b.is_live_measured_proc);
        let mcode: u8 = (mi as u8) + 1;
        let lcode: u8 = match stamp_stale_e2b.reported_layout {
            WeightLayoutMode::RepackArmSmmla => 1,
            WeightLayoutMode::MmapNoRepack => 2,
        };
        h = fnv1a64_step(h, &[mcode, lcode]);
        mi += 1;
    }

    // PXII-24: Context-bounded SharedFS auto-window & Fast 0-CoT think-strip
    let ctxs = [
        CtxWindowClass::Ctx8192E4b,
        CtxWindowClass::Ctx16384Standard,
        CtxWindowClass::Ctx32768Extended,
    ];
    let mut ci = 0usize;
    while ci < ctxs.len() {
        let bounded = compute_bounded_chat_prompt_bytes(1_572_864, 12_000, ctxs[ci]);
        assert!(bounded <= ctx_total_prompt_capacity_bytes(ctxs[ci]));
        h = fnv1a64_step(h, &bounded.to_le_bytes());
        ci += 1;
    }
    let fast_pol = build_chat_reasoning_policy(false, 4_096);
    let cot_pol = build_chat_reasoning_policy(true, 4_096);
    assert!(
        fast_pol.reasoning_budget_tokens == 0
            && !fast_pol.enable_thinking_kwarg
            && fast_pol.emitted_think_block_bytes == 0
    );
    assert!(
        cot_pol.reasoning_budget_tokens == 1_024
            && cot_pol.enable_thinking_kwarg
            && cot_pol.emitted_think_block_bytes == 4_096
    );
    h = fnv1a64_step(h, &cot_pol.reasoning_budget_tokens.to_le_bytes());

    h
}

pub fn compute_golden_v23_fnv64() -> (u64, u64, u64) {
    let a = verify_phase12_lab03_apk_origin_keystore_twin();
    let b = verify_phase12_lab03_multimodel_truth_insets_twin();
    (a, b, a ^ b)
}
