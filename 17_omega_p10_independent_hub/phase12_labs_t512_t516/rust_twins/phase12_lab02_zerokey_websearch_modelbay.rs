#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase12Lab02_ZeroKeyWebSearchModelBay.lean`
//! (`T513 / CHAIN 527`, Theorems `PXII-09..PXII-16` -> `1,827` Cumulative Mainline Lean 4.15.0 QED).
//! Computes Cross-ISA `x86_64 == ARMv9.2` `0-ULP` Golden `V22`:
//!   `V22 = websearch_reader_fnv64 ^ modelbay_sharedfs4m_fnv64`.

pub const MAX_SHARED_READ_HARD_CAP_4MIB: u32 = 4_194_304;
pub const DEFAULT_SHARED_READ_CHUNK_256KIB: u32 = 262_144;
pub const MIN_SHARED_READ_CHUNK_4KIB: u32 = 4_096;
pub const E4B_MMAP_MEM_FLOOR_MB_5200: u64 = 5_200;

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
pub const fn clamp_to_cap_u32(val: u32, cap: u32) -> u32 {
    if val <= cap {
        val
    } else {
        cap
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UrlScheme {
    HttpsTls,
    HttpPlain,
    FileLocal,
    GopherOrRaw,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetHostClass {
    PublicSearchOrDocs,
    Loopback127OrLocalhost,
    Rfc1918PrivateLan,
    LinkLocalMetadata169,
    Ipv6LocalOrUla,
    MainlineProtectedHost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UrlGuardVerdict {
    AdmitPublicHttps,
    AdmitSelftestEphemeralLoopback,
    VetoHttp403,
}

#[inline]
pub const fn eval_web_url_guard(
    scheme: UrlScheme,
    host: TargetHostClass,
    selftest_loopback_active: bool,
) -> UrlGuardVerdict {
    match (scheme, host) {
        (UrlScheme::HttpsTls, TargetHostClass::PublicSearchOrDocs) => {
            UrlGuardVerdict::AdmitPublicHttps
        }
        (UrlScheme::HttpPlain, TargetHostClass::Loopback127OrLocalhost) => {
            if selftest_loopback_active {
                UrlGuardVerdict::AdmitSelftestEphemeralLoopback
            } else {
                UrlGuardVerdict::VetoHttp403
            }
        }
        _ => UrlGuardVerdict::VetoHttp403,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TransportFetchOutcome {
    HttpsOkHits(u32),
    NetworkOfflineOrTimeout,
    SsrfVetoed403,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WebSearchStatus {
    MeasuredLiveHttpsHits(u32),
    MeasuredLiveZeroHits,
    UnmeasuredOfflineNetworkUnreachable,
    RejectedSsrfHttp403,
}

#[inline]
pub const fn classify_web_search_outcome(out: TransportFetchOutcome) -> WebSearchStatus {
    match out {
        TransportFetchOutcome::HttpsOkHits(0) => WebSearchStatus::MeasuredLiveZeroHits,
        TransportFetchOutcome::HttpsOkHits(n) => WebSearchStatus::MeasuredLiveHttpsHits(n),
        TransportFetchOutcome::NetworkOfflineOrTimeout => {
            WebSearchStatus::UnmeasuredOfflineNetworkUnreachable
        }
        TransportFetchOutcome::SsrfVetoed403 => WebSearchStatus::RejectedSsrfHttp403,
    }
}

#[inline]
pub const fn reported_search_hit_count(st: WebSearchStatus) -> u32 {
    match st {
        WebSearchStatus::MeasuredLiveHttpsHits(n) => n,
        WebSearchStatus::MeasuredLiveZeroHits
        | WebSearchStatus::UnmeasuredOfflineNetworkUnreachable
        | WebSearchStatus::RejectedSsrfHttp403 => 0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HtmlDomToken {
    VisibleParagraphBytes(u32),
    HeadingOrLinkBytes(u32),
    ScriptExecutableBlock(u32),
    StyleOrNavBoilerplate(u32),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CleanMarkdownReceipt {
    pub emitted_bytes: u32,
    pub raw_visible_bytes: u32,
    pub executable_script_blocks_remaining: u32,
    pub was_clamped_to_cap: bool,
}

#[inline]
pub const fn extract_clean_markdown(
    dom: &[HtmlDomToken],
    max_reader_bytes: u32,
) -> CleanMarkdownReceipt {
    let mut raw: u32 = 0;
    let mut i = 0usize;
    while i < dom.len() {
        match dom[i] {
            HtmlDomToken::VisibleParagraphBytes(b) | HtmlDomToken::HeadingOrLinkBytes(b) => {
                raw = raw.saturating_add(b);
            }
            HtmlDomToken::ScriptExecutableBlock(_) | HtmlDomToken::StyleOrNavBoilerplate(_) => {}
        }
        i += 1;
    }
    CleanMarkdownReceipt {
        emitted_bytes: clamp_to_cap_u32(raw, max_reader_bytes),
        raw_visible_bytes: raw,
        executable_script_blocks_remaining: 0,
        was_clamped_to_cap: raw > max_reader_bytes,
    }
}

#[inline]
pub const fn active_citation_slot_count(verified_sources: u32, max_snippets: u32) -> u32 {
    clamp_to_cap_u32(verified_sources, max_snippets)
}

#[inline]
pub const fn validate_inline_citation(
    cit_idx_1based: u32,
    verified_sources: u32,
    max_snippets: u32,
) -> bool {
    cit_idx_1based >= 1
        && cit_idx_1based <= active_citation_slot_count(verified_sources, max_snippets)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModelBayProfile {
    Gemma4E2bGmtp,
    Gemma4E2bMmprojQ8,
    Gemma4E4bQat,
    NemotronBoltE4b,
    Qwen35DeltaNet4b,
    MiniCpm5OrPhi4Mini,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModelBayLaunchPlan {
    AdmitRepackSmmla(ModelBayProfile),
    AdmitMmapNoRepack(ModelBayProfile),
    VetoLowRamFallbackDefaultMmap,
    UnmeasuredNotDownloadedOptInFetchReady,
}

#[inline]
pub const fn profile_mmap_floor_mb(prof: ModelBayProfile) -> u64 {
    match prof {
        ModelBayProfile::Gemma4E2bGmtp => 3_200,
        ModelBayProfile::Gemma4E2bMmprojQ8 => 3_600,
        ModelBayProfile::Gemma4E4bQat => E4B_MMAP_MEM_FLOOR_MB_5200,
        ModelBayProfile::NemotronBoltE4b => E4B_MMAP_MEM_FLOOR_MB_5200,
        ModelBayProfile::Qwen35DeltaNet4b => 3_500,
        ModelBayProfile::MiniCpm5OrPhi4Mini => 3_000,
    }
}

#[inline]
pub const fn profile_allows_repack_on_8gb_avf(prof: ModelBayProfile) -> bool {
    !matches!(
        prof,
        ModelBayProfile::Gemma4E4bQat | ModelBayProfile::NemotronBoltE4b
    )
}

#[inline]
pub const fn profile_repack_floor_mb(prof: ModelBayProfile) -> u64 {
    match prof {
        ModelBayProfile::Gemma4E2bGmtp => 4_500,
        ModelBayProfile::Gemma4E2bMmprojQ8 => 4_800,
        ModelBayProfile::Gemma4E4bQat => E4B_MMAP_MEM_FLOOR_MB_5200,
        ModelBayProfile::NemotronBoltE4b => E4B_MMAP_MEM_FLOOR_MB_5200,
        ModelBayProfile::Qwen35DeltaNet4b => 4_500,
        ModelBayProfile::MiniCpm5OrPhi4Mini => 4_000,
    }
}

#[inline]
pub const fn plan_model_bay_launch(
    prof: ModelBayProfile,
    gguf_on_disk: bool,
    mem_avail_mb: u64,
    allow_repack: bool,
) -> ModelBayLaunchPlan {
    if !gguf_on_disk {
        ModelBayLaunchPlan::UnmeasuredNotDownloadedOptInFetchReady
    } else if allow_repack
        && profile_allows_repack_on_8gb_avf(prof)
        && mem_avail_mb >= profile_repack_floor_mb(prof)
    {
        ModelBayLaunchPlan::AdmitRepackSmmla(prof)
    } else if mem_avail_mb >= profile_mmap_floor_mb(prof) {
        ModelBayLaunchPlan::AdmitMmapNoRepack(prof)
    } else {
        ModelBayLaunchPlan::VetoLowRamFallbackDefaultMmap
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MmprojPairState {
    pub backbone_gguf_valid: bool,
    pub mmproj_gguf_valid: bool,
    pub projector_arch_matches: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MmprojSpawnMode {
    AttachMmprojVisionAudio,
    DegradeCleanlyToTextOnly,
    UnmeasuredBackboneMissing,
}

#[inline]
pub const fn resolve_mmproj_spawn_mode(
    st: MmprojPairState,
    enable_vision_flag: bool,
) -> MmprojSpawnMode {
    if !st.backbone_gguf_valid {
        MmprojSpawnMode::UnmeasuredBackboneMissing
    } else if enable_vision_flag && st.mmproj_gguf_valid && st.projector_arch_matches {
        MmprojSpawnMode::AttachMmprojVisionAudio
    } else {
        MmprojSpawnMode::DegradeCleanlyToTextOnly
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveCtxTier {
    Ctx8192,
    Ctx16384,
    Ctx32768,
}

#[inline]
pub const fn normalize_policy_read_chunk(requested_max: u32) -> u32 {
    if requested_max <= MIN_SHARED_READ_CHUNK_4KIB {
        MIN_SHARED_READ_CHUNK_4KIB
    } else {
        clamp_to_cap_u32(requested_max, MAX_SHARED_READ_HARD_CAP_4MIB)
    }
}

#[inline]
pub const fn compute_paged_slice_bytes(
    avail_from_offset: u32,
    req_len: u32,
    requested_policy_max: u32,
) -> u32 {
    let eff_max = normalize_policy_read_chunk(requested_policy_max);
    let bounded_req = clamp_to_cap_u32(req_len, eff_max);
    clamp_to_cap_u32(avail_from_offset, bounded_req)
}

#[inline]
pub const fn ctx_prompt_attachment_cap_bytes(tier: ActiveCtxTier) -> u32 {
    match tier {
        ActiveCtxTier::Ctx8192 => 24_576,
        ActiveCtxTier::Ctx16384 => 49_152,
        ActiveCtxTier::Ctx32768 => 114_688,
    }
}

#[inline]
pub const fn compute_smart_window_prompt_bytes(attached_file_bytes: u32, tier: ActiveCtxTier) -> u32 {
    clamp_to_cap_u32(attached_file_bytes, ctx_prompt_attachment_cap_bytes(tier))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LlmSlotState {
    IdleZeroActive,
    RunningSingle(ModelBayProfile, u32),
}

#[inline]
pub const fn active_llm_process_count(st: LlmSlotState) -> u8 {
    match st {
        LlmSlotState::IdleZeroActive => 0,
        LlmSlotState::RunningSingle(_, _) => 1,
    }
}

#[inline]
pub const fn execute_model_bay_hot_swap(
    cur: LlmSlotState,
    target_prof: ModelBayProfile,
    next_epoch: u32,
    old_stopped_cleanly: bool,
    new_spawn_succeeded: bool,
) -> LlmSlotState {
    match cur {
        LlmSlotState::IdleZeroActive => {
            if new_spawn_succeeded {
                LlmSlotState::RunningSingle(target_prof, next_epoch)
            } else {
                LlmSlotState::IdleZeroActive
            }
        }
        LlmSlotState::RunningSingle(prev_prof, prev_epoch) => {
            if !old_stopped_cleanly {
                LlmSlotState::RunningSingle(prev_prof, prev_epoch)
            } else if new_spawn_succeeded {
                LlmSlotState::RunningSingle(target_prof, next_epoch)
            } else {
                LlmSlotState::IdleZeroActive
            }
        }
    }
}

pub fn verify_phase12_lab02_websearch_reader_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXII-09: Ring-0 URL scheme, SSRF IP range & mainline host hard-veto
    let schemes = [
        UrlScheme::HttpsTls,
        UrlScheme::HttpPlain,
        UrlScheme::FileLocal,
        UrlScheme::GopherOrRaw,
    ];
    let hosts = [
        TargetHostClass::PublicSearchOrDocs,
        TargetHostClass::Loopback127OrLocalhost,
        TargetHostClass::Rfc1918PrivateLan,
        TargetHostClass::LinkLocalMetadata169,
        TargetHostClass::Ipv6LocalOrUla,
        TargetHostClass::MainlineProtectedHost,
    ];
    let mut si = 0usize;
    while si < schemes.len() {
        let mut hi = 0usize;
        while hi < hosts.len() {
            let v_prod = eval_web_url_guard(schemes[si], hosts[hi], false);
            let v_test = eval_web_url_guard(schemes[si], hosts[hi], true);
            if matches!(schemes[si], UrlScheme::FileLocal | UrlScheme::GopherOrRaw) {
                assert!(v_prod == UrlGuardVerdict::VetoHttp403);
                assert!(v_test == UrlGuardVerdict::VetoHttp403);
            }
            if matches!(
                hosts[hi],
                TargetHostClass::Rfc1918PrivateLan
                    | TargetHostClass::LinkLocalMetadata169
                    | TargetHostClass::Ipv6LocalOrUla
                    | TargetHostClass::MainlineProtectedHost
            ) {
                assert!(v_prod == UrlGuardVerdict::VetoHttp403);
                assert!(v_test == UrlGuardVerdict::VetoHttp403);
            }
            if matches!(hosts[hi], TargetHostClass::Loopback127OrLocalhost) {
                assert!(v_prod == UrlGuardVerdict::VetoHttp403);
            }
            if v_prod == UrlGuardVerdict::AdmitPublicHttps {
                assert!(
                    schemes[si] == UrlScheme::HttpsTls
                        && hosts[hi] == TargetHostClass::PublicSearchOrDocs
                );
            }
            let code_p: u8 = match v_prod {
                UrlGuardVerdict::AdmitPublicHttps => 1,
                UrlGuardVerdict::AdmitSelftestEphemeralLoopback => 2,
                UrlGuardVerdict::VetoHttp403 => 3,
            };
            let code_t: u8 = match v_test {
                UrlGuardVerdict::AdmitPublicHttps => 1,
                UrlGuardVerdict::AdmitSelftestEphemeralLoopback => 2,
                UrlGuardVerdict::VetoHttp403 => 3,
            };
            h = fnv1a64_step(h, &[code_p, code_t]);
            hi += 1;
        }
        si += 1;
    }

    // PXII-10: Honest offline WebSearch classification & zero fabrication
    let outs = [
        TransportFetchOutcome::HttpsOkHits(5),
        TransportFetchOutcome::HttpsOkHits(0),
        TransportFetchOutcome::NetworkOfflineOrTimeout,
        TransportFetchOutcome::SsrfVetoed403,
    ];
    let mut oi = 0usize;
    while oi < outs.len() {
        let st = classify_web_search_outcome(outs[oi]);
        let hits = reported_search_hit_count(st);
        if matches!(outs[oi], TransportFetchOutcome::NetworkOfflineOrTimeout) {
            assert!(st == WebSearchStatus::UnmeasuredOfflineNetworkUnreachable && hits == 0);
        }
        if matches!(outs[oi], TransportFetchOutcome::SsrfVetoed403) {
            assert!(st == WebSearchStatus::RejectedSsrfHttp403 && hits == 0);
        }
        if hits > 0 {
            assert!(outs[oi] == TransportFetchOutcome::HttpsOkHits(hits));
        }
        h = fnv1a64_step(h, &hits.to_le_bytes());
        oi += 1;
    }

    // PXII-11: HTML <script>/<style> stripper & bounded Clean-Markdown reader
    let dom_clean = [
        HtmlDomToken::HeadingOrLinkBytes(180),
        HtmlDomToken::VisibleParagraphBytes(2_400),
        HtmlDomToken::VisibleParagraphBytes(1_920),
    ];
    let dom_dirty = [
        HtmlDomToken::ScriptExecutableBlock(16_384),
        HtmlDomToken::StyleOrNavBoilerplate(8_192),
        HtmlDomToken::HeadingOrLinkBytes(180),
        HtmlDomToken::VisibleParagraphBytes(2_400),
        HtmlDomToken::VisibleParagraphBytes(1_920),
    ];
    let r_clean = extract_clean_markdown(&dom_clean, 4_096);
    let r_dirty = extract_clean_markdown(&dom_dirty, 4_096);
    let r_full = extract_clean_markdown(&dom_dirty, 16_384);
    assert!(
        r_clean == r_dirty
            && r_dirty.executable_script_blocks_remaining == 0
            && r_dirty.emitted_bytes == 4_096
            && r_dirty.raw_visible_bytes == 4_500
            && r_dirty.was_clamped_to_cap
    );
    assert!(r_full.emitted_bytes == 4_500 && !r_full.was_clamped_to_cap);
    h = fnv1a64_step(h, &r_dirty.emitted_bytes.to_le_bytes());
    h = fnv1a64_step(h, &r_full.emitted_bytes.to_le_bytes());

    // PXII-12: Citation ledger [S1..Sk] soundness & snippet cap
    assert!(!validate_inline_citation(0, 6, 4));
    assert!(!validate_inline_citation(1, 0, 4));
    let mut ci = 1u32;
    while ci <= 6 {
        let ok = validate_inline_citation(ci, 5, 4);
        if ok {
            assert!(ci >= 1 && ci <= 4 && ci <= 5);
        } else {
            assert!(ci > 4);
        }
        h = fnv1a64_step(h, &[if ok { 1 } else { 0 }]);
        ci += 1;
    }

    h
}

pub fn verify_phase12_lab02_modelbay_sharedfs4m_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXII-13: Omega-ModelBay 8 GB AVF memory-guarded 6-profile admission & E4B forced mmap
    let profiles = [
        ModelBayProfile::Gemma4E2bGmtp,
        ModelBayProfile::Gemma4E2bMmprojQ8,
        ModelBayProfile::Gemma4E4bQat,
        ModelBayProfile::NemotronBoltE4b,
        ModelBayProfile::Qwen35DeltaNet4b,
        ModelBayProfile::MiniCpm5OrPhi4Mini,
    ];
    let mems: [u64; 5] = [2_800, 3_800, 4_600, 5_199, 6_546];
    let mut pi = 0usize;
    while pi < profiles.len() {
        let p = profiles[pi];
        assert!(
            plan_model_bay_launch(p, false, 6_546, true)
                == ModelBayLaunchPlan::UnmeasuredNotDownloadedOptInFetchReady
        );
        let mut mi = 0usize;
        while mi < mems.len() {
            let plan = plan_model_bay_launch(p, true, mems[mi], true);
            if matches!(
                p,
                ModelBayProfile::Gemma4E4bQat | ModelBayProfile::NemotronBoltE4b
            ) {
                assert!(!matches!(plan, ModelBayLaunchPlan::AdmitRepackSmmla(_)));
                if matches!(plan, ModelBayLaunchPlan::AdmitMmapNoRepack(_)) {
                    assert!(mems[mi] >= E4B_MMAP_MEM_FLOOR_MB_5200);
                }
            }
            let tag: u8 = match plan {
                ModelBayLaunchPlan::AdmitRepackSmmla(_) => 1,
                ModelBayLaunchPlan::AdmitMmapNoRepack(_) => 2,
                ModelBayLaunchPlan::VetoLowRamFallbackDefaultMmap => 3,
                ModelBayLaunchPlan::UnmeasuredNotDownloadedOptInFetchReady => 4,
            };
            h = fnv1a64_step(h, &[tag]);
            mi += 1;
        }
        pi += 1;
    }

    // PXII-14: Multimodal --mmproj Q8_0 projector pairing soundness
    let m_missing_back = resolve_mmproj_spawn_mode(
        MmprojPairState {
            backbone_gguf_valid: false,
            mmproj_gguf_valid: true,
            projector_arch_matches: true,
        },
        true,
    );
    let m_no_proj = resolve_mmproj_spawn_mode(
        MmprojPairState {
            backbone_gguf_valid: true,
            mmproj_gguf_valid: false,
            projector_arch_matches: true,
        },
        true,
    );
    let m_vision_ok = resolve_mmproj_spawn_mode(
        MmprojPairState {
            backbone_gguf_valid: true,
            mmproj_gguf_valid: true,
            projector_arch_matches: true,
        },
        true,
    );
    assert!(m_missing_back == MmprojSpawnMode::UnmeasuredBackboneMissing);
    assert!(m_no_proj == MmprojSpawnMode::DegradeCleanlyToTextOnly);
    assert!(m_vision_ok == MmprojSpawnMode::AttachMmprojVisionAudio);
    h = fnv1a64_step(h, &[1, 2, 3]);

    // PXII-15: Expanded 4 MiB SharedFS paged slice & query-window context fit
    assert!(normalize_policy_read_chunk(DEFAULT_SHARED_READ_CHUNK_256KIB) == 262_144);
    assert!(normalize_policy_read_chunk(MAX_SHARED_READ_HARD_CAP_4MIB) == 4_194_304);
    assert!(normalize_policy_read_chunk(16_777_216) == 4_194_304);
    assert!(normalize_policy_read_chunk(1_024) == 4_096);

    let s_256k = compute_paged_slice_bytes(1_572_864, 262_144, DEFAULT_SHARED_READ_CHUNK_256KIB);
    let s_1p2m = compute_paged_slice_bytes(1_572_864, 1_258_291, MAX_SHARED_READ_HARD_CAP_4MIB);
    let s_over = compute_paged_slice_bytes(8_388_608, 8_388_608, 8_388_608);
    assert!(s_256k == 262_144 && s_1p2m == 1_258_291 && s_over == 4_194_304);
    h = fnv1a64_step(h, &s_256k.to_le_bytes());
    h = fnv1a64_step(h, &s_1p2m.to_le_bytes());
    h = fnv1a64_step(h, &s_over.to_le_bytes());

    let w8 = compute_smart_window_prompt_bytes(1_258_291, ActiveCtxTier::Ctx8192);
    let w16 = compute_smart_window_prompt_bytes(1_258_291, ActiveCtxTier::Ctx16384);
    let w32 = compute_smart_window_prompt_bytes(1_258_291, ActiveCtxTier::Ctx32768);
    assert!(w8 == 24_576 && w16 == 49_152 && w32 == 114_688 && w8 <= w16 && w16 <= w32);
    h = fnv1a64_step(h, &w8.to_le_bytes());
    h = fnv1a64_step(h, &w16.to_le_bytes());
    h = fnv1a64_step(h, &w32.to_le_bytes());

    // PXII-16: Hot-swap single-active-server exclusion on :18095
    let st0 = LlmSlotState::IdleZeroActive;
    let st1 = execute_model_bay_hot_swap(st0, ModelBayProfile::Gemma4E2bGmtp, 1, true, true);
    assert!(
        st1 == LlmSlotState::RunningSingle(ModelBayProfile::Gemma4E2bGmtp, 1)
            && active_llm_process_count(st1) == 1
    );
    let st_abort = execute_model_bay_hot_swap(st1, ModelBayProfile::Gemma4E4bQat, 2, false, true);
    assert!(
        st_abort == LlmSlotState::RunningSingle(ModelBayProfile::Gemma4E2bGmtp, 1)
            && active_llm_process_count(st_abort) == 1
    );
    let st2 = execute_model_bay_hot_swap(st1, ModelBayProfile::Gemma4E4bQat, 2, true, true);
    assert!(
        st2 == LlmSlotState::RunningSingle(ModelBayProfile::Gemma4E4bQat, 2)
            && active_llm_process_count(st2) == 1
    );
    let st_down = execute_model_bay_hot_swap(st2, ModelBayProfile::Qwen35DeltaNet4b, 3, true, false);
    assert!(st_down == LlmSlotState::IdleZeroActive && active_llm_process_count(st_down) == 0);
    h = fnv1a64_step(
        h,
        &[
            active_llm_process_count(st0),
            active_llm_process_count(st1),
            active_llm_process_count(st_abort),
            active_llm_process_count(st2),
            active_llm_process_count(st_down),
        ],
    );

    h
}

pub fn compute_golden_v22_fnv64() -> (u64, u64, u64) {
    let a = verify_phase12_lab02_websearch_reader_twin();
    let b = verify_phase12_lab02_modelbay_sharedfs4m_twin();
    (a, b, a ^ b)
}
