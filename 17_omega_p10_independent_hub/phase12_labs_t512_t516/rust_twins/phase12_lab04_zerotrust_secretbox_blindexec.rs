#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase12Lab04_ZeroTrustSecretBoxBlindExec.lean`
//! (`T515 / CHAIN 529`, Theorems `PXII-25..PXII-32` -> `168` Station-17 QED / `1,843` Cumulative Mainline QED).
//! Computes Cross-ISA `x86_64 == ARMv9.2` `0-ULP` Golden `V24`:
//!   `V24 = secretbox_blindexec_fnv64 ^ nemotron_cut_ext4_pull_fnv64`.

pub const MIN_GGUF_VALID_BYTES_1MIB: u64 = 1_048_576;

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
pub struct SealedCredPayload {
    pub client_id_fingerprint: u64,
    pub client_secret_fingerprint: u64,
    pub secret_byte_len: u32,
    pub seal_epoch: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SecretBoxState {
    UnconfiguredAbsent,
    RejectedInsecurePerms(u32),
    Sealed0600Ready(SealedCredPayload),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DownstreamEdgeOutcome {
    pub http_status: u16,
    pub edge_payload_digest: u64,
    pub remote_jobs_completed: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BlindExecStatusTag {
    StandbyUnconfigured,
    BlockedInsecurePerms0600Required,
    ExecutedBlindZeroEcho,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ObservableBlindReceipt {
    pub status_tag: BlindExecStatusTag,
    pub configured_bool: bool,
    pub downstream_http_status: u16,
    pub downstream_payload_digest: u64,
    pub jobs_completed: u32,
    pub leaked_box_metadata_bits: u32,
}

#[inline]
pub const fn observe_blind_exec(
    box_st: SecretBoxState,
    edge: DownstreamEdgeOutcome,
) -> ObservableBlindReceipt {
    match box_st {
        SecretBoxState::UnconfiguredAbsent => ObservableBlindReceipt {
            status_tag: BlindExecStatusTag::StandbyUnconfigured,
            configured_bool: false,
            downstream_http_status: 0,
            downstream_payload_digest: 0,
            jobs_completed: 0,
            leaked_box_metadata_bits: 0,
        },
        SecretBoxState::RejectedInsecurePerms(_) => ObservableBlindReceipt {
            status_tag: BlindExecStatusTag::BlockedInsecurePerms0600Required,
            configured_bool: false,
            downstream_http_status: 0,
            downstream_payload_digest: 0,
            jobs_completed: 0,
            leaked_box_metadata_bits: 0,
        },
        SecretBoxState::Sealed0600Ready(_) => ObservableBlindReceipt {
            status_tag: BlindExecStatusTag::ExecutedBlindZeroEcho,
            configured_bool: true,
            downstream_http_status: edge.http_status,
            downstream_payload_digest: edge.edge_payload_digest,
            jobs_completed: edge.remote_jobs_completed,
            leaked_box_metadata_bits: 0,
        },
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnixPermClass {
    StrictOwner0600In0700,
    GroupReadableOrWritable,
    WorldReadableOrWritable,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct BlindChildSpawnSpec {
    pub admitted_to_spawn: bool,
    pub argv_secret_token_count: u32,
    pub envp_secret_token_count: u32,
    pub uses_stdin_pipe_config: bool,
    pub zeroized_parent_buffer_on_drop: bool,
}

#[inline]
pub const fn build_blind_child_spec(
    perm: UnixPermClass,
    id_len_ok: bool,
    sec_len_ok: bool,
) -> BlindChildSpawnSpec {
    match perm {
        UnixPermClass::StrictOwner0600In0700 => {
            if id_len_ok && sec_len_ok {
                BlindChildSpawnSpec {
                    admitted_to_spawn: true,
                    argv_secret_token_count: 0,
                    envp_secret_token_count: 0,
                    uses_stdin_pipe_config: true,
                    zeroized_parent_buffer_on_drop: true,
                }
            } else {
                BlindChildSpawnSpec {
                    admitted_to_spawn: false,
                    argv_secret_token_count: 0,
                    envp_secret_token_count: 0,
                    uses_stdin_pipe_config: false,
                    zeroized_parent_buffer_on_drop: true,
                }
            }
        }
        UnixPermClass::GroupReadableOrWritable | UnixPermClass::WorldReadableOrWritable => {
            BlindChildSpawnSpec {
                admitted_to_spawn: false,
                argv_secret_token_count: 0,
                envp_secret_token_count: 0,
                uses_stdin_pipe_config: false,
                zeroized_parent_buffer_on_drop: true,
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RuntimeSurface {
    OmegaSharedFs,
    OmegaCodeP10,
    LlmMcpToolRouter,
    AvfTerm8080,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetPathClass {
    RegularWorkspaceOrDownloadsFile,
    OmegaSecretBoxVaultDir,
    DotSecretboxDropFile,
    LegacyCfAccessEnvFile,
    DotEnvOrPrivateKeyFile,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SurfaceAccessVerdict {
    DelegateToSurfacePolicy,
    HardVetoSecretBox403,
}

#[inline]
pub const fn eval_ring0_secret_box_guard(
    _surface: RuntimeSurface,
    target: TargetPathClass,
    _opt_in_full_root_policy: bool,
) -> SurfaceAccessVerdict {
    match target {
        TargetPathClass::RegularWorkspaceOrDownloadsFile => {
            SurfaceAccessVerdict::DelegateToSurfacePolicy
        }
        _ => SurfaceAccessVerdict::HardVetoSecretBox403,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DropFileState {
    pub present_on_shared_downloads: bool,
    pub raw_drop_bytes: u32,
    pub credentials_well_formed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PostIngestState {
    pub vault_sealed_0600: bool,
    pub drop_file_still_present: bool,
    pub remaining_plaintext_drop_bytes: u32,
    pub leaked_output_chars: u32,
}

#[inline]
pub const fn execute_silent_drop_ingest(d: DropFileState) -> PostIngestState {
    if !d.present_on_shared_downloads {
        PostIngestState {
            vault_sealed_0600: false,
            drop_file_still_present: false,
            remaining_plaintext_drop_bytes: 0,
            leaked_output_chars: 0,
        }
    } else if d.credentials_well_formed {
        PostIngestState {
            vault_sealed_0600: true,
            drop_file_still_present: false,
            remaining_plaintext_drop_bytes: 0,
            leaked_output_chars: 0,
        }
    } else {
        PostIngestState {
            vault_sealed_0600: false,
            drop_file_still_present: false,
            remaining_plaintext_drop_bytes: 0,
            leaked_output_chars: 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SealHttpRequestContext {
    pub peer_is_local_loopback_127: bool,
    pub has_cf_connecting_ip_header: bool,
    pub has_cf_ray_header: bool,
    pub has_x_forwarded_for_header: bool,
    pub has_true_client_ip_header: bool,
    pub payload_valid_creds: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LoopbackSealVerdict {
    SealedLocal0600ZeroEcho200,
    RejectedBadPayload400,
    VetoedRemoteOrProxied403,
}

#[inline]
pub const fn eval_loopback_secret_box_seal(ctx: SealHttpRequestContext) -> LoopbackSealVerdict {
    if !ctx.peer_is_local_loopback_127
        || ctx.has_cf_connecting_ip_header
        || ctx.has_cf_ray_header
        || ctx.has_x_forwarded_for_header
        || ctx.has_true_client_ip_header
    {
        LoopbackSealVerdict::VetoedRemoteOrProxied403
    } else if ctx.payload_valid_creds {
        LoopbackSealVerdict::SealedLocal0600ZeroEcho200
    } else {
        LoopbackSealVerdict::RejectedBadPayload400
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BlindEgressEndpoint {
    IsolatedP10SubdomainHttps,
    LoopbackSelfTestMock,
    MainlineApiActOmega,
    MainlineMcpActOmega,
    MainlineSovereignVpcShadow,
    GuardedHost8090Or8091Or19789,
    ThirdPartyUntrustedHost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BlindEgressVerdict {
    TransmitIsolatedAccessHeaders,
    VetoMainlineOrExfiltration403,
}

#[inline]
pub const fn eval_blind_exec_egress(ep: BlindEgressEndpoint) -> BlindEgressVerdict {
    match ep {
        BlindEgressEndpoint::IsolatedP10SubdomainHttps
        | BlindEgressEndpoint::LoopbackSelfTestMock => {
            BlindEgressVerdict::TransmitIsolatedAccessHeaders
        }
        _ => BlindEgressVerdict::VetoMainlineOrExfiltration403,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModelFamilyCandidate {
    Gemma4E2bGmtp,
    Gemma4E2bMmproj,
    Gemma4E4bQat,
    Qwen35DeltaNet4b,
    Phi4MiniSlot,
    DecommissionedNemotron,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Ext4SlotCandidate {
    pub family: ModelFamilyCandidate,
    pub source_bytes: u64,
    pub cached_ext4_bytes: u64,
    pub gguf_magic_valid: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ext4SlotAuditVerdict {
    AdmitVerifiedExt4Cache(u64),
    PurgeTruncatedOrCorruptSlot,
    PurgeDecommissionedNemotron,
}

#[inline]
pub const fn audit_ext4_active_slot(c: Ext4SlotCandidate) -> Ext4SlotAuditVerdict {
    match c.family {
        ModelFamilyCandidate::DecommissionedNemotron => {
            Ext4SlotAuditVerdict::PurgeDecommissionedNemotron
        }
        _ => {
            if c.gguf_magic_valid
                && c.source_bytes >= MIN_GGUF_VALID_BYTES_1MIB
                && c.cached_ext4_bytes == c.source_bytes
            {
                Ext4SlotAuditVerdict::AdmitVerifiedExt4Cache(c.cached_ext4_bytes)
            } else {
                Ext4SlotAuditVerdict::PurgeTruncatedOrCorruptSlot
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct AvfPullTransportHealth {
    pub git_http11_ipv4_ok: bool,
    pub curl_openssl_raw_ok: bool,
    pub curl_sha256_matches_expected: bool,
    pub shared_downloads_drive_file_present: bool,
    pub shared_downloads_sha256_matches: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AvfPullOutcome {
    DeployViaGitHttp11,
    DeployViaCurlOpenSslVerified,
    DeployViaSharedDownloadsAirGap,
    FailClosedUnverifiedOrOffline,
}

#[inline]
pub const fn resolve_avf_pull_cascade(h: AvfPullTransportHealth) -> AvfPullOutcome {
    if h.git_http11_ipv4_ok {
        AvfPullOutcome::DeployViaGitHttp11
    } else if h.curl_openssl_raw_ok && h.curl_sha256_matches_expected {
        AvfPullOutcome::DeployViaCurlOpenSslVerified
    } else if h.shared_downloads_drive_file_present && h.shared_downloads_sha256_matches {
        AvfPullOutcome::DeployViaSharedDownloadsAirGap
    } else {
        AvfPullOutcome::FailClosedUnverifiedOrOffline
    }
}

#[inline]
pub const fn pull_exec_permitted(out: AvfPullOutcome) -> bool {
    !matches!(out, AvfPullOutcome::FailClosedUnverifiedOrOffline)
}

pub fn verify_phase12_lab04_secretbox_blindexec_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXII-25: Zero-Echo Secret-Box Output Non-Interference
    let cred_a = SealedCredPayload {
        client_id_fingerprint: 0x1122_3344_5566_7788,
        client_secret_fingerprint: 0x99AA_BBCC_DDEE_FF01,
        secret_byte_len: 64,
        seal_epoch: 1,
    };
    let cred_b = SealedCredPayload {
        client_id_fingerprint: 0xFEFD_FCFB_FAF9_F8F7,
        client_secret_fingerprint: 0x0123_4567_89AB_CDEF,
        secret_byte_len: 128,
        seal_epoch: 42,
    };
    let edge_ok = DownstreamEdgeOutcome {
        http_status: 200,
        edge_payload_digest: 0x4DED_F4A5_8AAD_F694,
        remote_jobs_completed: 3,
    };
    let obs_a = observe_blind_exec(SecretBoxState::Sealed0600Ready(cred_a), edge_ok);
    let obs_b = observe_blind_exec(SecretBoxState::Sealed0600Ready(cred_b), edge_ok);
    assert!(obs_a == obs_b);
    assert!(obs_a.configured_bool && obs_a.leaked_box_metadata_bits == 0);
    let obs_unconf = observe_blind_exec(SecretBoxState::UnconfiguredAbsent, edge_ok);
    let obs_perm1 = observe_blind_exec(SecretBoxState::RejectedInsecurePerms(0o644), edge_ok);
    let obs_perm2 = observe_blind_exec(SecretBoxState::RejectedInsecurePerms(0o666), edge_ok);
    assert!(obs_perm1 == obs_perm2 && obs_perm1.leaked_box_metadata_bits == 0);
    assert!(!obs_unconf.configured_bool && obs_unconf.leaked_box_metadata_bits == 0);
    h = fnv1a64_step(h, &obs_a.downstream_http_status.to_le_bytes());
    h = fnv1a64_step(h, &obs_a.downstream_payload_digest.to_le_bytes());
    h = fnv1a64_step(h, &obs_a.jobs_completed.to_le_bytes());

    // PXII-26: Zero-argv / Zero-env Stdin Pipe Isolation & 0600 Mode Gate
    let perms = [
        UnixPermClass::StrictOwner0600In0700,
        UnixPermClass::GroupReadableOrWritable,
        UnixPermClass::WorldReadableOrWritable,
    ];
    let mut pi = 0usize;
    while pi < perms.len() {
        let sp = build_blind_child_spec(perms[pi], true, true);
        assert!(sp.argv_secret_token_count == 0 && sp.envp_secret_token_count == 0);
        assert!(sp.zeroized_parent_buffer_on_drop);
        if perms[pi] == UnixPermClass::StrictOwner0600In0700 {
            assert!(sp.admitted_to_spawn && sp.uses_stdin_pipe_config);
        } else {
            assert!(!sp.admitted_to_spawn && !sp.uses_stdin_pipe_config);
        }
        h = fnv1a64_step(h, &[sp.admitted_to_spawn as u8, sp.uses_stdin_pipe_config as u8]);
        pi += 1;
    }

    // PXII-27: Ring-0 Universal 4-Surface Secret-Box Veto
    let surfaces = [
        RuntimeSurface::OmegaSharedFs,
        RuntimeSurface::OmegaCodeP10,
        RuntimeSurface::LlmMcpToolRouter,
        RuntimeSurface::AvfTerm8080,
    ];
    let targets = [
        TargetPathClass::RegularWorkspaceOrDownloadsFile,
        TargetPathClass::OmegaSecretBoxVaultDir,
        TargetPathClass::DotSecretboxDropFile,
        TargetPathClass::LegacyCfAccessEnvFile,
        TargetPathClass::DotEnvOrPrivateKeyFile,
    ];
    let mut si = 0usize;
    while si < surfaces.len() {
        let mut ti = 0usize;
        while ti < targets.len() {
            let v = eval_ring0_secret_box_guard(surfaces[si], targets[ti], true);
            if targets[ti] == TargetPathClass::RegularWorkspaceOrDownloadsFile {
                assert!(v == SurfaceAccessVerdict::DelegateToSurfacePolicy);
                h = fnv1a64_step(h, &[1u8]);
            } else {
                assert!(v == SurfaceAccessVerdict::HardVetoSecretBox403);
                h = fnv1a64_step(h, &[2u8]);
            }
            ti += 1;
        }
        si += 1;
    }

    // PXII-28: Atomic Silent Drop-File Zeroize-and-Unlink Ingestion
    let d_good = execute_silent_drop_ingest(DropFileState {
        present_on_shared_downloads: true,
        raw_drop_bytes: 148,
        credentials_well_formed: true,
    });
    let d_bad = execute_silent_drop_ingest(DropFileState {
        present_on_shared_downloads: true,
        raw_drop_bytes: 40,
        credentials_well_formed: false,
    });
    assert!(
        d_good.vault_sealed_0600
            && !d_good.drop_file_still_present
            && d_good.remaining_plaintext_drop_bytes == 0
            && d_good.leaked_output_chars == 0
    );
    assert!(
        !d_bad.vault_sealed_0600
            && !d_bad.drop_file_still_present
            && d_bad.remaining_plaintext_drop_bytes == 0
            && d_bad.leaked_output_chars == 0
    );
    h = fnv1a64_step(h, &[d_good.vault_sealed_0600 as u8, d_bad.vault_sealed_0600 as u8]);

    // PXII-29 & PXII-30: Loopback-Only APK->AVF Sync & Mainline CF Isolation
    let good_loop = SealHttpRequestContext {
        peer_is_local_loopback_127: true,
        has_cf_connecting_ip_header: false,
        has_cf_ray_header: false,
        has_x_forwarded_for_header: false,
        has_true_client_ip_header: false,
        payload_valid_creds: true,
    };
    let spoof_cf = SealHttpRequestContext {
        has_cf_connecting_ip_header: true,
        ..good_loop
    };
    let spoof_xff = SealHttpRequestContext {
        has_x_forwarded_for_header: true,
        ..good_loop
    };
    assert!(
        eval_loopback_secret_box_seal(good_loop)
            == LoopbackSealVerdict::SealedLocal0600ZeroEcho200
    );
    assert!(
        eval_loopback_secret_box_seal(spoof_cf) == LoopbackSealVerdict::VetoedRemoteOrProxied403
    );
    assert!(
        eval_loopback_secret_box_seal(spoof_xff) == LoopbackSealVerdict::VetoedRemoteOrProxied403
    );

    let endpoints = [
        BlindEgressEndpoint::IsolatedP10SubdomainHttps,
        BlindEgressEndpoint::LoopbackSelfTestMock,
        BlindEgressEndpoint::MainlineApiActOmega,
        BlindEgressEndpoint::MainlineMcpActOmega,
        BlindEgressEndpoint::MainlineSovereignVpcShadow,
        BlindEgressEndpoint::GuardedHost8090Or8091Or19789,
        BlindEgressEndpoint::ThirdPartyUntrustedHost,
    ];
    let mut ei = 0usize;
    while ei < endpoints.len() {
        let ev = eval_blind_exec_egress(endpoints[ei]);
        let code: u8 = match ev {
            BlindEgressVerdict::TransmitIsolatedAccessHeaders => {
                assert!(matches!(
                    endpoints[ei],
                    BlindEgressEndpoint::IsolatedP10SubdomainHttps
                        | BlindEgressEndpoint::LoopbackSelfTestMock
                ));
                1
            }
            BlindEgressVerdict::VetoMainlineOrExfiltration403 => 2,
        };
        h = fnv1a64_step(h, &[code]);
        ei += 1;
    }

    h
}

pub fn verify_phase12_lab04_nemotron_cut_ext4_pull_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXII-31: Nemotron Decommission & ext4_active_slot Exact-Size Guard (1,456 MB != 2,840 MB trap!)
    let nem_full = audit_ext4_active_slot(Ext4SlotCandidate {
        family: ModelFamilyCandidate::DecommissionedNemotron,
        source_bytes: 2_837_072_864,
        cached_ext4_bytes: 2_837_072_864,
        gguf_magic_valid: true,
    });
    let nem_trunc_1456mb = audit_ext4_active_slot(Ext4SlotCandidate {
        family: ModelFamilyCandidate::DecommissionedNemotron,
        source_bytes: 2_837_072_864,
        cached_ext4_bytes: 1_526_726_656, // 1,456 MiB partial artifact spotted live on frankel!
        gguf_magic_valid: true,
    });
    let qwen_trunc = audit_ext4_active_slot(Ext4SlotCandidate {
        family: ModelFamilyCandidate::Qwen35DeltaNet4b,
        source_bytes: 2_912_109_728,
        cached_ext4_bytes: 1_526_726_656,
        gguf_magic_valid: true,
    });
    let e2b_exact = audit_ext4_active_slot(Ext4SlotCandidate {
        family: ModelFamilyCandidate::Gemma4E2bGmtp,
        source_bytes: 3_184_496_736,
        cached_ext4_bytes: 3_184_496_736,
        gguf_magic_valid: true,
    });
    let qwen_exact = audit_ext4_active_slot(Ext4SlotCandidate {
        family: ModelFamilyCandidate::Qwen35DeltaNet4b,
        source_bytes: 2_912_109_728,
        cached_ext4_bytes: 2_912_109_728,
        gguf_magic_valid: true,
    });
    assert!(nem_full == Ext4SlotAuditVerdict::PurgeDecommissionedNemotron);
    assert!(nem_trunc_1456mb == Ext4SlotAuditVerdict::PurgeDecommissionedNemotron);
    assert!(qwen_trunc == Ext4SlotAuditVerdict::PurgeTruncatedOrCorruptSlot);
    assert!(e2b_exact == Ext4SlotAuditVerdict::AdmitVerifiedExt4Cache(3_184_496_736));
    assert!(qwen_exact == Ext4SlotAuditVerdict::AdmitVerifiedExt4Cache(2_912_109_728));
    h = fnv1a64_step(h, &3_184_496_736u64.to_le_bytes());
    h = fnv1a64_step(h, &2_912_109_728u64.to_le_bytes());
    h = fnv1a64_step(h, &[3u8, 3u8, 2u8, 1u8, 1u8]);

    // PXII-32: 3-Tier AVF Git HTTP/1.1 -> OpenSSL Curl -> SharedFS Pull Cascade
    let tier1 = resolve_avf_pull_cascade(AvfPullTransportHealth {
        git_http11_ipv4_ok: true,
        curl_openssl_raw_ok: false,
        curl_sha256_matches_expected: false,
        shared_downloads_drive_file_present: false,
        shared_downloads_sha256_matches: false,
    });
    let tier2 = resolve_avf_pull_cascade(AvfPullTransportHealth {
        git_http11_ipv4_ok: false,
        curl_openssl_raw_ok: true,
        curl_sha256_matches_expected: true,
        shared_downloads_drive_file_present: false,
        shared_downloads_sha256_matches: false,
    });
    let tier3 = resolve_avf_pull_cascade(AvfPullTransportHealth {
        git_http11_ipv4_ok: false,
        curl_openssl_raw_ok: true,
        curl_sha256_matches_expected: false,
        shared_downloads_drive_file_present: true,
        shared_downloads_sha256_matches: true,
    });
    let tier_fail = resolve_avf_pull_cascade(AvfPullTransportHealth {
        git_http11_ipv4_ok: false,
        curl_openssl_raw_ok: true,
        curl_sha256_matches_expected: false,
        shared_downloads_drive_file_present: true,
        shared_downloads_sha256_matches: false,
    });
    assert!(tier1 == AvfPullOutcome::DeployViaGitHttp11 && pull_exec_permitted(tier1));
    assert!(tier2 == AvfPullOutcome::DeployViaCurlOpenSslVerified && pull_exec_permitted(tier2));
    assert!(
        tier3 == AvfPullOutcome::DeployViaSharedDownloadsAirGap && pull_exec_permitted(tier3)
    );
    assert!(
        tier_fail == AvfPullOutcome::FailClosedUnverifiedOrOffline
            && !pull_exec_permitted(tier_fail)
    );
    h = fnv1a64_step(h, &[1u8, 2u8, 3u8, 0u8]);

    h
}

pub fn compute_golden_v24_fnv64() -> (u64, u64, u64) {
    let a = verify_phase12_lab04_secretbox_blindexec_twin();
    let b = verify_phase12_lab04_nemotron_cut_ext4_pull_twin();
    (a, b, a ^ b)
}
