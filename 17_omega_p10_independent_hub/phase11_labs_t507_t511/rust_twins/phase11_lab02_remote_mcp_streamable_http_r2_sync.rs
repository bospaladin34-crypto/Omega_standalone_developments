#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase11Lab02_RemoteMcpStreamableHttpR2Sync.lean`
//! (`T508 / CHAIN 522`, Theorems `PXI-09..PXI-16` -> `1,787` Cumulative Mainline Lean 4.15.0 QED).

pub const MCP_PROTOCOL_TAG_2025_03_26: u32 = 20_250_326;
pub const PORT_SUPER_HUB_8080: u16 = 8080;
pub const PORT_GARLOCK_8090: u16 = 8090;
pub const PORT_GARLOCK_8091: u16 = 8091;
pub const PORT_BUENOS_TPU_19789: u16 = 19789;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum McpHttpRoute {
    McpInfoDiscovery,
    McpStreamablePost,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum McpAuthOutcome {
    AllowPublicDiscovery,
    AllowAuthenticatedRpc,
    DenyRpc32001,
}

#[inline]
pub const fn evaluate_mcp_route_gate(route: McpHttpRoute, rs256_jwt_valid: bool) -> McpAuthOutcome {
    match route {
        McpHttpRoute::McpInfoDiscovery => McpAuthOutcome::AllowPublicDiscovery,
        McpHttpRoute::McpStreamablePost => {
            if rs256_jwt_valid {
                McpAuthOutcome::AllowAuthenticatedRpc
            } else {
                McpAuthOutcome::DenyRpc32001
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RemoteMcpTool {
    BridgeStatus,
    EnqueueJob,
    ListR2Capsules,
    PollJobReceipt,
    ReadFrankelShadow,
    VerifyR2CapsuleMeta,
}

#[inline]
pub const fn encode_remote_mcp_tool(t: RemoteMcpTool) -> u8 {
    match t {
        RemoteMcpTool::BridgeStatus => 0,
        RemoteMcpTool::EnqueueJob => 1,
        RemoteMcpTool::ListR2Capsules => 2,
        RemoteMcpTool::PollJobReceipt => 3,
        RemoteMcpTool::ReadFrankelShadow => 4,
        RemoteMcpTool::VerifyR2CapsuleMeta => 5,
    }
}

#[inline]
pub const fn decode_remote_mcp_tool(id: u8) -> Option<RemoteMcpTool> {
    match id {
        0 => Some(RemoteMcpTool::BridgeStatus),
        1 => Some(RemoteMcpTool::EnqueueJob),
        2 => Some(RemoteMcpTool::ListR2Capsules),
        3 => Some(RemoteMcpTool::PollJobReceipt),
        4 => Some(RemoteMcpTool::ReadFrankelShadow),
        5 => Some(RemoteMcpTool::VerifyR2CapsuleMeta),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JsonRpcMethodTag {
    Initialize,
    InitializedNotif,
    Ping,
    ToolsList,
    ToolsCall(u8),
    UnknownMethod(u16),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum JsonRpcDispatch {
    Http200Result(u32),
    Http202AcceptedNoBody,
    Http200Err32601MethodNotFound,
    Http200Err32602UnknownTool,
}

#[inline]
pub const fn route_mcp_jsonrpc(m: JsonRpcMethodTag) -> JsonRpcDispatch {
    match m {
        JsonRpcMethodTag::Initialize => JsonRpcDispatch::Http200Result(MCP_PROTOCOL_TAG_2025_03_26),
        JsonRpcMethodTag::InitializedNotif => JsonRpcDispatch::Http202AcceptedNoBody,
        JsonRpcMethodTag::Ping => JsonRpcDispatch::Http200Result(1),
        JsonRpcMethodTag::ToolsList => JsonRpcDispatch::Http200Result(6),
        JsonRpcMethodTag::ToolsCall(tid) => match decode_remote_mcp_tool(tid) {
            Some(_) => JsonRpcDispatch::Http200Result(100 + (tid as u32)),
            None => JsonRpcDispatch::Http200Err32602UnknownTool,
        },
        JsonRpcMethodTag::UnknownMethod(_) => JsonRpcDispatch::Http200Err32601MethodNotFound,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EdgeTransportState {
    FastLaneLive,
    TunnelStandbyOrSleeping,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DualPathAccounting {
    pub fast_lane_delivered: u64,
    pub do_mailbox_queued: u64,
    pub dropped_requests: u64,
}

pub fn route_request_stream(reqs: &[EdgeTransportState]) -> DualPathAccounting {
    let mut fast_lane_delivered = 0u64;
    let mut do_mailbox_queued = 0u64;
    let dropped_requests = 0u64;
    let mut i = 0usize;
    while i < reqs.len() {
        match reqs[i] {
            EdgeTransportState::FastLaneLive => fast_lane_delivered += 1,
            EdgeTransportState::TunnelStandbyOrSleeping => do_mailbox_queued += 1,
        }
        i += 1;
    }
    DualPathAccounting {
        fast_lane_delivered,
        do_mailbox_queued,
        dropped_requests,
    }
}

#[derive(Clone, Copy)]
pub struct CapsuleUploadCheck {
    pub non_empty: bool,
    pub prefix_isolated: bool,
    pub golay_syndrome_zero: bool,
    pub expected_sha_tag: u64,
    pub computed_sha_tag: u64,
}

#[inline]
pub const fn verify_r2_capsule_commit(u: CapsuleUploadCheck) -> bool {
    u.non_empty
        && u.prefix_isolated
        && u.golay_syndrome_zero
        && (u.expected_sha_tag == u.computed_sha_tag)
}

pub struct StaticR2CapsuleIndex32 {
    pub keys: [u64; 32],
    pub sha_tags: [u64; 32],
    pub len: usize,
    pub committed_uploads: u64,
    pub quarantined_drops: u64,
}

impl StaticR2CapsuleIndex32 {
    pub const fn new() -> Self {
        Self {
            keys: [0u64; 32],
            sha_tags: [0u64; 32],
            len: 0,
            committed_uploads: 0,
            quarantined_drops: 0,
        }
    }

    pub fn commit_and_upsert(&mut self, capsule_key: u64, chk: CapsuleUploadCheck) -> bool {
        if !verify_r2_capsule_commit(chk) {
            self.quarantined_drops += 1;
            return false;
        }
        self.committed_uploads += 1;
        let mut i = 0usize;
        while i < self.len {
            if self.keys[i] == capsule_key {
                self.sha_tags[i] = chk.computed_sha_tag;
                return true;
            }
            i += 1;
        }
        if self.len < 32 {
            self.keys[self.len] = capsule_key;
            self.sha_tags[self.len] = chk.computed_sha_tag;
            self.len += 1;
        }
        true
    }
}

#[inline]
pub const fn allow_cloudflared_origin_port(port: u16) -> bool {
    if port == PORT_GARLOCK_8090 || port == PORT_GARLOCK_8091 || port == PORT_BUENOS_TPU_19789 {
        false
    } else {
        port == PORT_SUPER_HUB_8080
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DecoupledProbeTelemetry {
    pub bare_metal_audit_us: u64,
    pub network_probe_us: u64,
    pub wall_total_us: u64,
}

#[inline]
pub const fn record_decoupled_probe(silicon_us: u64, opt_net_us: Option<u64>) -> DecoupledProbeTelemetry {
    match opt_net_us {
        None => DecoupledProbeTelemetry {
            bare_metal_audit_us: silicon_us,
            network_probe_us: 0,
            wall_total_us: silicon_us,
        },
        Some(net_us) => DecoupledProbeTelemetry {
            bare_metal_audit_us: silicon_us,
            network_probe_us: net_us,
            wall_total_us: silicon_us.wrapping_add(net_us),
        },
    }
}

#[inline]
fn fnv1a64_step(mut h: u64, bytes: &[u8]) -> u64 {
    let mut i = 0usize;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
        i += 1;
    }
    h
}

pub fn self_verify_phase11_lab02_twin() -> u64 {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;

    // PXI-09: Auth split gate (/mcp-info public vs /mcp RS256 fail-closed)
    assert!(
        evaluate_mcp_route_gate(McpHttpRoute::McpInfoDiscovery, false)
            == McpAuthOutcome::AllowPublicDiscovery
    );
    assert!(
        evaluate_mcp_route_gate(McpHttpRoute::McpInfoDiscovery, true)
            == McpAuthOutcome::AllowPublicDiscovery
    );
    assert!(
        evaluate_mcp_route_gate(McpHttpRoute::McpStreamablePost, false)
            == McpAuthOutcome::DenyRpc32001
    );
    assert!(
        evaluate_mcp_route_gate(McpHttpRoute::McpStreamablePost, true)
            == McpAuthOutcome::AllowAuthenticatedRpc
    );

    // PXI-10 & PXI-16: JSON-RPC 2.0 router & 6-tool bijection
    assert!(
        route_mcp_jsonrpc(JsonRpcMethodTag::Initialize)
            == JsonRpcDispatch::Http200Result(MCP_PROTOCOL_TAG_2025_03_26)
    );
    assert!(
        route_mcp_jsonrpc(JsonRpcMethodTag::InitializedNotif)
            == JsonRpcDispatch::Http202AcceptedNoBody
    );
    assert!(route_mcp_jsonrpc(JsonRpcMethodTag::ToolsList) == JsonRpcDispatch::Http200Result(6));
    assert!(
        route_mcp_jsonrpc(JsonRpcMethodTag::UnknownMethod(99))
            == JsonRpcDispatch::Http200Err32601MethodNotFound
    );
    assert!(
        route_mcp_jsonrpc(JsonRpcMethodTag::ToolsCall(6))
            == JsonRpcDispatch::Http200Err32602UnknownTool
    );

    let all_tools = [
        RemoteMcpTool::BridgeStatus,
        RemoteMcpTool::EnqueueJob,
        RemoteMcpTool::ListR2Capsules,
        RemoteMcpTool::PollJobReceipt,
        RemoteMcpTool::ReadFrankelShadow,
        RemoteMcpTool::VerifyR2CapsuleMeta,
    ];
    let mut ti = 0usize;
    while ti < all_tools.len() {
        let code = encode_remote_mcp_tool(all_tools[ti]);
        assert!(code as usize == ti);
        assert!(decode_remote_mcp_tool(code) == Some(all_tools[ti]));
        assert!(
            route_mcp_jsonrpc(JsonRpcMethodTag::ToolsCall(code))
                == JsonRpcDispatch::Http200Result(100 + (code as u32))
        );
        h = fnv1a64_step(h, &[code]);
        ti += 1;
    }
    assert!(decode_remote_mcp_tool(6).is_none());

    // PXI-11: Dual-path Fast-Lane -> DO Mailbox zero-drop failover
    let mut stream = [EdgeTransportState::TunnelStandbyOrSleeping; 64];
    let mut si = 0usize;
    while si < 64 {
        if (si & 3) == 0 {
            stream[si] = EdgeTransportState::FastLaneLive;
        }
        si += 1;
    }
    let acct = route_request_stream(&stream);
    assert!(acct.fast_lane_delivered == 16 && acct.do_mailbox_queued == 48);
    assert!(acct.fast_lane_delivered + acct.do_mailbox_queued == 64 && acct.dropped_requests == 0);
    h = fnv1a64_step(h, &acct.fast_lane_delivered.to_le_bytes());
    h = fnv1a64_step(h, &acct.do_mailbox_queued.to_le_bytes());

    // PXI-12 & PXI-13: R2 capsule SHA-256 + Golay-24 commit gate & upsert index conservation
    let mut r2_idx = StaticR2CapsuleIndex32::new();
    let valid_ark550 = CapsuleUploadCheck {
        non_empty: true,
        prefix_isolated: true,
        golay_syndrome_zero: true,
        expected_sha_tag: 0x550A_524B_2200_F11E,
        computed_sha_tag: 0x550A_524B_2200_F11E,
    };
    assert!(r2_idx.commit_and_upsert(0xAA01, valid_ark550));
    assert!(r2_idx.len == 1 && r2_idx.committed_uploads == 1);
    // Idempotent re-sync keeps len == 1
    assert!(r2_idx.commit_and_upsert(0xAA01, valid_ark550));
    assert!(r2_idx.len == 1 && r2_idx.committed_uploads == 2);
    // SHA-256 mismatch, Golay failure, and prefix violation all fail closed with 0 index mutations
    assert!(!r2_idx.commit_and_upsert(
        0xAA02,
        CapsuleUploadCheck {
            computed_sha_tag: 0xDEAD_BEEF,
            ..valid_ark550
        }
    ));
    assert!(!r2_idx.commit_and_upsert(
        0xAA03,
        CapsuleUploadCheck {
            golay_syndrome_zero: false,
            ..valid_ark550
        }
    ));
    assert!(!r2_idx.commit_and_upsert(
        0xAA04,
        CapsuleUploadCheck {
            prefix_isolated: false,
            ..valid_ark550
        }
    ));
    assert!(r2_idx.len == 1 && r2_idx.quarantined_drops == 3);
    h = fnv1a64_step(h, &(r2_idx.len as u64).to_le_bytes());
    h = fnv1a64_step(h, &r2_idx.committed_uploads.to_le_bytes());
    h = fnv1a64_step(h, &r2_idx.quarantined_drops.to_le_bytes());

    // PXI-14: ARM64 cloudflared origin port guard
    assert!(allow_cloudflared_origin_port(PORT_SUPER_HUB_8080));
    assert!(!allow_cloudflared_origin_port(PORT_GARLOCK_8090));
    assert!(!allow_cloudflared_origin_port(PORT_GARLOCK_8091));
    assert!(!allow_cloudflared_origin_port(PORT_BUENOS_TPU_19789));
    assert!(!allow_cloudflared_origin_port(22));
    h = fnv1a64_step(h, &PORT_SUPER_HUB_8080.to_le_bytes());

    // PXI-15: Bare-metal us vs network RTT probe orthogonality (Fold-In #1)
    let p_local = record_decoupled_probe(65, None);
    let p_edge_a = record_decoupled_probe(65, Some(245_671));
    let p_edge_b = record_decoupled_probe(65, Some(182_400));
    assert!(
        p_local.bare_metal_audit_us == 65
            && p_edge_a.bare_metal_audit_us == p_edge_b.bare_metal_audit_us
            && p_edge_a.wall_total_us == 65 + 245_671
    );
    h = fnv1a64_step(h, &p_edge_a.bare_metal_audit_us.to_le_bytes());
    h = fnv1a64_step(h, &p_edge_a.wall_total_us.to_le_bytes());

    h
}
