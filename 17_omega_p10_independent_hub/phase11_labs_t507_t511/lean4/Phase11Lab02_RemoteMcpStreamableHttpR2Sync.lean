-- Phase11Lab02_RemoteMcpStreamableHttpR2Sync.lean
-- Pure-Core Lean 4 (Init-only, 0 sorry, 0 axiom, permitted_axioms = [])
-- Mainline Allocation: Track T508 / CHAIN 522 (Phase XI Track 55: Remote MCP Streamable-HTTP + Dual-Path Failover + R2 Capsule Sync)
-- 8 Universally Quantified 0-Axiom QED Theorems (PXI-09 .. PXI-16 -> 1,787 Cumulative Mainline QED)

namespace OmegaPhase11Lab02

def natEqBool : Nat -> Nat -> Bool
  | 0, 0 => true
  | a + 1, b + 1 => natEqBool a b
  | _, _ => false

private theorem natEqBoolRefl0 : forall (n : Nat), natEqBool n n = true
  | 0 => rfl
  | n + 1 => natEqBoolRefl0 n

private theorem natSuccAdd0 : forall (a b : Nat), (a + 1) + b = (a + b) + 1
  | _, 0 => rfl
  | a, b + 1 => congrArg Nat.succ (natSuccAdd0 a b)

private theorem natZeroAdd0 : forall (a : Nat), 0 + a = a
  | 0 => rfl
  | a + 1 => congrArg Nat.succ (natZeroAdd0 a)

private theorem natAddComm0 : forall (a b : Nat), a + b = b + a
  | a, 0 => Eq.symm (natZeroAdd0 a)
  | a, b + 1 => Eq.trans (congrArg Nat.succ (natAddComm0 a b)) (Eq.symm (natSuccAdd0 b a))

private theorem natAddAssoc0 : forall (a b c : Nat), (a + b) + c = a + (b + c)
  | _, _, 0 => rfl
  | a, b, c + 1 => congrArg Nat.succ (natAddAssoc0 a b c)

private theorem natRightSwap0 (a n b : Nat) : (a + n) + b = (a + b) + n :=
  Eq.trans
    (natAddAssoc0 a n b)
    (Eq.trans
      (congrArg (Nat.add a) (natAddComm0 n b))
      (Eq.symm (natAddAssoc0 a b n)))

-- ============================================================================
-- 1. Remote MCP Streamable-HTTP Public Discovery vs RS256 Auth Split (PXI-09)
-- ============================================================================

inductive McpHttpRoute where
  | mcpInfoDiscovery : McpHttpRoute
  | mcpStreamablePost : McpHttpRoute

inductive McpAuthOutcome where
  | allowPublicDiscovery : McpAuthOutcome
  | allowAuthenticatedRpc : McpAuthOutcome
  | denyRpc32001 : McpAuthOutcome

def evaluateMcpRouteGate (route : McpHttpRoute) (rs256JwtValid : Bool) : McpAuthOutcome :=
  match route with
  | McpHttpRoute.mcpInfoDiscovery => McpAuthOutcome.allowPublicDiscovery
  | McpHttpRoute.mcpStreamablePost =>
    if rs256JwtValid then McpAuthOutcome.allowAuthenticatedRpc else McpAuthOutcome.denyRpc32001

-- Theorem 1 (PXI-09): Public /mcp-info admits read-only schema discovery regardless of deferred
-- client auth, whereas POST /mcp fails closed (-32001) unless RS256 Zero Trust JWT holds.
theorem pxi09_mcp_streamable_http_auth_split_gate (jwtValid : Bool) :
    evaluateMcpRouteGate McpHttpRoute.mcpInfoDiscovery jwtValid = McpAuthOutcome.allowPublicDiscovery /\
    evaluateMcpRouteGate McpHttpRoute.mcpStreamablePost false = McpAuthOutcome.denyRpc32001 /\
    (evaluateMcpRouteGate McpHttpRoute.mcpStreamablePost jwtValid = McpAuthOutcome.allowAuthenticatedRpc <->
      jwtValid = true) := by
  cases jwtValid with
  | false =>
    apply And.intro
    case left => rfl
    case right =>
      apply And.intro
      case left => rfl
      case right =>
        apply Iff.intro
        case mp =>
          intro h
          exact McpAuthOutcome.noConfusion h
        case mpr =>
          intro h
          exact Bool.noConfusion h
  | true =>
    apply And.intro
    case left => rfl
    case right =>
      apply And.intro
      case left => rfl
      case right =>
        apply Iff.intro
        case mp =>
          intro _
          rfl
        case mpr =>
          intro _
          rfl

-- ============================================================================
-- 2. Streamable-HTTP JSON-RPC 2.0 Method Router Determinism (PXI-10)
-- ============================================================================

inductive JsonRpcMethodTag where
  | initialize : JsonRpcMethodTag
  | initializedNotif : JsonRpcMethodTag
  | ping : JsonRpcMethodTag
  | toolsList : JsonRpcMethodTag
  | toolsCall : Nat -> JsonRpcMethodTag
  | unknownMethod : Nat -> JsonRpcMethodTag

inductive JsonRpcDispatch where
  | http200Result : Nat -> JsonRpcDispatch
  | http202AcceptedNoBody : JsonRpcDispatch
  | http200Err32601MethodNotFound : JsonRpcDispatch
  | http200Err32602UnknownTool : JsonRpcDispatch

def isValidRemoteMcpToolId : Nat -> Bool
  | 0 => true
  | 1 => true
  | 2 => true
  | 3 => true
  | 4 => true
  | 5 => true
  | _ => false

def routeMcpJsonRpc (m : JsonRpcMethodTag) : JsonRpcDispatch :=
  match m with
  | JsonRpcMethodTag.initialize => JsonRpcDispatch.http200Result 326
  | JsonRpcMethodTag.initializedNotif => JsonRpcDispatch.http202AcceptedNoBody
  | JsonRpcMethodTag.ping => JsonRpcDispatch.http200Result 1
  | JsonRpcMethodTag.toolsList => JsonRpcDispatch.http200Result 6
  | JsonRpcMethodTag.toolsCall tid =>
    if isValidRemoteMcpToolId tid then JsonRpcDispatch.http200Result (100 + tid)
    else JsonRpcDispatch.http200Err32602UnknownTool
  | JsonRpcMethodTag.unknownMethod _ => JsonRpcDispatch.http200Err32601MethodNotFound

-- Theorem 2 (PXI-10): JSON-RPC 2.0 router deterministically dispatches initialize, HTTP 202
-- notifications, tools/list (6 tools), and rejects unknown methods (-32601) and unknown tools (-32602).
theorem pxi10_jsonrpc20_method_router_total_determinism (u badTid : Nat) :
    routeMcpJsonRpc JsonRpcMethodTag.initialize = JsonRpcDispatch.http200Result 326 /\
    routeMcpJsonRpc JsonRpcMethodTag.initializedNotif = JsonRpcDispatch.http202AcceptedNoBody /\
    routeMcpJsonRpc JsonRpcMethodTag.toolsList = JsonRpcDispatch.http200Result 6 /\
    routeMcpJsonRpc (JsonRpcMethodTag.unknownMethod u) = JsonRpcDispatch.http200Err32601MethodNotFound /\
    routeMcpJsonRpc (JsonRpcMethodTag.toolsCall (badTid + 6)) = JsonRpcDispatch.http200Err32602UnknownTool :=
  And.intro rfl (And.intro rfl (And.intro rfl (And.intro rfl rfl)))

-- ============================================================================
-- 3. Dual-Path Fast-Lane to SQLite DO Mailbox Zero-Drop Failover (PXI-11)
-- ============================================================================

inductive EdgeTransportState where
  | fastLaneLive : EdgeTransportState
  | tunnelStandbyOrSleeping : EdgeTransportState

structure DualPathAccounting where
  fastLaneDelivered : Nat
  doMailboxQueued : Nat
  droppedRequests : Nat

def routeRequestStream : List EdgeTransportState -> DualPathAccounting
  | [] => { fastLaneDelivered := 0, doMailboxQueued := 0, droppedRequests := 0 }
  | EdgeTransportState.fastLaneLive :: tl =>
    let r := routeRequestStream tl
    { fastLaneDelivered := r.fastLaneDelivered + 1
      doMailboxQueued := r.doMailboxQueued
      droppedRequests := r.droppedRequests }
  | EdgeTransportState.tunnelStandbyOrSleeping :: tl =>
    let r := routeRequestStream tl
    { fastLaneDelivered := r.fastLaneDelivered
      doMailboxQueued := r.doMailboxQueued + 1
      droppedRequests := r.droppedRequests }

def streamLen : List EdgeTransportState -> Nat
  | [] => 0
  | _ :: tl => streamLen tl + 1

-- Theorem 3 (PXI-11): Dual-path edge routing (on-demand cloudflared Fast-Lane when live vs
-- SQLite P10FrankelMailboxDO queue when standby/sleeping) conserves 100% of requests with 0 drops.
theorem pxi11_dual_path_fastlane_to_do_mailbox_zero_drop_failover :
    forall (reqs : List EdgeTransportState),
      (routeRequestStream reqs).fastLaneDelivered + (routeRequestStream reqs).doMailboxQueued = streamLen reqs /\
      (routeRequestStream reqs).droppedRequests = 0
  | [] => And.intro rfl rfl
  | EdgeTransportState.fastLaneLive :: tl =>
    let ih := pxi11_dual_path_fastlane_to_do_mailbox_zero_drop_failover tl
    And.intro
      (Eq.trans
        (natRightSwap0 (routeRequestStream tl).fastLaneDelivered 1 (routeRequestStream tl).doMailboxQueued)
        (congrArg (fun z => z + 1) ih.left))
      ih.right
  | EdgeTransportState.tunnelStandbyOrSleeping :: tl =>
    let ih := pxi11_dual_path_fastlane_to_do_mailbox_zero_drop_failover tl
    And.intro
      (Eq.trans
        (Eq.symm (natAddAssoc0 (routeRequestStream tl).fastLaneDelivered (routeRequestStream tl).doMailboxQueued 1))
        (congrArg (fun z => z + 1) ih.left))
      ih.right

-- ============================================================================
-- 4. R2 .ark550 / .arkmem Capsule SHA-256 & Golay-24 Commit Gate (PXI-12)
-- ============================================================================

structure CapsuleUploadCheck where
  nonEmpty : Bool
  prefixIsolated : Bool
  golaySyndromeZero : Bool
  expectedShaTag : Nat
  computedShaTag : Nat

def verifyR2CapsuleCommit (u : CapsuleUploadCheck) : Bool :=
  u.nonEmpty && u.prefixIsolated && u.golaySyndromeZero && natEqBool u.expectedShaTag u.computedShaTag

structure R2VaultState where
  committedObjects : Nat
  quarantinedDrops : Nat

def applyR2CapsuleUpload (st : R2VaultState) (u : CapsuleUploadCheck) : R2VaultState :=
  if verifyR2CapsuleCommit u then
    { st with committedObjects := st.committedObjects + 1 }
  else
    { st with quarantinedDrops := st.quarantinedDrops + 1 }

-- Theorem 4 (PXI-12): Any R2 capsule upload with mismatched SHA-256, non-zero Golay-24 syndrome,
-- or non-isolated prefix is quarantined fail-closed with 0 R2 object mutations.
theorem pxi12_r2_capsule_sha256_and_golay_commit_gate
    (st : R2VaultState) (u : CapsuleUploadCheck)
    (hMismatch : natEqBool u.expectedShaTag u.computedShaTag = false) :
    (applyR2CapsuleUpload st u).committedObjects = st.committedObjects /\
    (applyR2CapsuleUpload st u).quarantinedDrops = st.quarantinedDrops + 1 /\
    (applyR2CapsuleUpload st { u with golaySyndromeZero := false }).committedObjects = st.committedObjects /\
    (applyR2CapsuleUpload st { u with prefixIsolated := false }).committedObjects = st.committedObjects := by
  cases u with
  | mk ne pi gs expTag compTag =>
    dsimp at hMismatch
    apply And.intro
    case left =>
      unfold applyR2CapsuleUpload verifyR2CapsuleCommit
      dsimp
      rw [hMismatch]
      cases ne <;> cases pi <;> cases gs <;> rfl
    case right =>
      apply And.intro
      case left =>
        unfold applyR2CapsuleUpload verifyR2CapsuleCommit
        dsimp
        rw [hMismatch]
        cases ne <;> cases pi <;> cases gs <;> rfl
      case right =>
        apply And.intro
        case left =>
          unfold applyR2CapsuleUpload verifyR2CapsuleCommit
          dsimp
          cases ne <;> cases pi <;> rfl
        case right =>
          unfold applyR2CapsuleUpload verifyR2CapsuleCommit
          dsimp
          cases ne <;> rfl

-- ============================================================================
-- 5. SQLite p10_r2_capsules Primary-Key Upsert Index Conservation (PXI-13)
-- ============================================================================

def memCapsule (k : Nat) : List Nat -> Bool
  | [] => false
  | h :: tl => if natEqBool k h then true else memCapsule k tl

private theorem memCapsuleHead0 (k : Nat) (tl : List Nat) : memCapsule k (k :: tl) = true := by
  unfold memCapsule
  rw [natEqBoolRefl0 k]
  rfl

def listNatLen : List Nat -> Nat
  | [] => 0
  | _ :: tl => listNatLen tl + 1

def upsertCapsuleIndex (keys : List Nat) (k : Nat) : List Nat :=
  if memCapsule k keys then keys else k :: keys

-- Theorem 5 (PXI-13): Upserting a fresh capsule name into p10_r2_capsules increments indexed
-- cardinality by 1, while re-syncing the same capsule name is idempotent on key set & count.
theorem pxi13_r2_capsule_index_monotonic_upsert_conservation
    (keys : List Nat) (k : Nat) (hFresh : memCapsule k keys = false) :
    listNatLen (upsertCapsuleIndex keys k) = listNatLen keys + 1 /\
    upsertCapsuleIndex (upsertCapsuleIndex keys k) k = upsertCapsuleIndex keys k /\
    memCapsule k (upsertCapsuleIndex keys k) = true := by
  unfold upsertCapsuleIndex
  rw [hFresh]
  dsimp
  rw [memCapsuleHead0 k keys]
  dsimp
  exact And.intro rfl (And.intro rfl rfl)

-- ============================================================================
-- 6. On-Demand ARM64 cloudflared Origin Port Guard (:8080 Only) (PXI-14)
-- ============================================================================

structure Port16 where
  hi : Nat
  lo : Nat

def port16EqBool (a b : Port16) : Bool :=
  natEqBool a.hi b.hi && natEqBool a.lo b.lo

private theorem port16EqBoolRefl0 (p : Port16) : port16EqBool p p = true := by
  unfold port16EqBool
  rw [natEqBoolRefl0 p.hi, natEqBoolRefl0 p.lo]
  rfl

def portSuperHub8080 : Port16 := { hi := 31, lo := 144 }
def portGarlock8090 : Port16 := { hi := 31, lo := 154 }
def portGarlock8091 : Port16 := { hi := 31, lo := 155 }
def portBuenosTpu19789 : Port16 := { hi := 77, lo := 77 }

def allowCloudflaredOriginPort (p : Port16) : Bool :=
  if port16EqBool p portGarlock8090 then false
  else if port16EqBool p portGarlock8091 then false
  else if port16EqBool p portBuenosTpu19789 then false
  else port16EqBool p portSuperHub8080

-- Theorem 6 (PXI-14): ARM64 cloudflared origin validator admits Super-Hub :8080 while hard-vetoing
-- host sleep-guarded ports :8090/:8091, TPU daemon :19789, and any non-8080 port.
theorem pxi14_cloudflared_origin_port_guard_blocks_8090_8091_19789
    (other : Port16) (hNot8080 : port16EqBool other portSuperHub8080 = false) :
    allowCloudflaredOriginPort portSuperHub8080 = true /\
    allowCloudflaredOriginPort portGarlock8090 = false /\
    allowCloudflaredOriginPort portGarlock8091 = false /\
    allowCloudflaredOriginPort portBuenosTpu19789 = false /\
    allowCloudflaredOriginPort other = false := by
  apply And.intro
  case left => rfl
  case right =>
    apply And.intro
    case left => rfl
    case right =>
      apply And.intro
      case left => rfl
      case right =>
        apply And.intro
        case left => rfl
        case right =>
          unfold allowCloudflaredOriginPort
          rw [hNot8080]
          cases port16EqBool other portGarlock8090 with
          | true => rfl
          | false =>
            cases port16EqBool other portGarlock8091 with
            | true => rfl
            | false =>
              cases port16EqBool other portBuenosTpu19789 <;> rfl

-- ============================================================================
-- 7. Bare-Metal Audit us vs Edge TLS Probe RTT Orthogonality (PXI-15, Fold-In #1)
-- ============================================================================

structure DecoupledProbeTelemetry where
  bareMetalAuditUs : Nat
  networkProbeUs : Nat
  wallTotalUs : Nat

def recordDecoupledProbe (siliconUs : Nat) (optNetUs : Option Nat) : DecoupledProbeTelemetry :=
  match optNetUs with
  | Option.none =>
    { bareMetalAuditUs := siliconUs, networkProbeUs := 0, wallTotalUs := siliconUs }
  | Option.some netUs =>
    { bareMetalAuditUs := siliconUs, networkProbeUs := netUs, wallTotalUs := siliconUs + netUs }

-- Theorem 7 (PXI-15): Decoupling bareMetalAuditUs from optional networkProbeUs guarantees exact
-- silicon audit latency invariance under arbitrary mobile TLS/HTTP2 RTT jitter while conserving wall time.
theorem pxi15_bare_metal_vs_network_rtt_telemetry_orthogonality
    (siliconUs : Nat) (optA optB : Option Nat) :
    (recordDecoupledProbe siliconUs optA).bareMetalAuditUs = siliconUs /\
    (recordDecoupledProbe siliconUs optA).bareMetalAuditUs =
      (recordDecoupledProbe siliconUs optB).bareMetalAuditUs /\
    (recordDecoupledProbe siliconUs optA).bareMetalAuditUs +
      (recordDecoupledProbe siliconUs optA).networkProbeUs =
      (recordDecoupledProbe siliconUs optA).wallTotalUs := by
  cases optA <;> cases optB <;> exact And.intro rfl (And.intro rfl rfl)

-- ============================================================================
-- 8. Remote MCP 6-Tool Streamable-HTTP Registry Bijection (PXI-16)
-- ============================================================================

inductive RemoteMcpTool where
  | bridgeStatus : RemoteMcpTool
  | enqueueJob : RemoteMcpTool
  | listR2Capsules : RemoteMcpTool
  | pollJobReceipt : RemoteMcpTool
  | readFrankelShadow : RemoteMcpTool
  | verifyR2CapsuleMeta : RemoteMcpTool

def encodeRemoteMcpTool : RemoteMcpTool -> Nat
  | RemoteMcpTool.bridgeStatus => 0
  | RemoteMcpTool.enqueueJob => 1
  | RemoteMcpTool.listR2Capsules => 2
  | RemoteMcpTool.pollJobReceipt => 3
  | RemoteMcpTool.readFrankelShadow => 4
  | RemoteMcpTool.verifyR2CapsuleMeta => 5

def decodeRemoteMcpTool : Nat -> Option RemoteMcpTool
  | 0 => Option.some RemoteMcpTool.bridgeStatus
  | 1 => Option.some RemoteMcpTool.enqueueJob
  | 2 => Option.some RemoteMcpTool.listR2Capsules
  | 3 => Option.some RemoteMcpTool.pollJobReceipt
  | 4 => Option.some RemoteMcpTool.readFrankelShadow
  | 5 => Option.some RemoteMcpTool.verifyR2CapsuleMeta
  | _ => Option.none

private theorem decodeEncodeRemoteMcp0 (t : RemoteMcpTool) :
    decodeRemoteMcpTool (encodeRemoteMcpTool t) = Option.some t := by
  cases t <;> rfl

-- Theorem 8 (PXI-16): The 6 Remote MCP Streamable-HTTP tools form an exact collision-free
-- bijection onto {0..5} and reject all out-of-range tool indices (n + 6).
theorem pxi16_remote_mcp_6tool_bijection_and_schema_completeness
    (t1 t2 : RemoteMcpTool) (outOfBounds : Nat) :
    decodeRemoteMcpTool (encodeRemoteMcpTool t1) = Option.some t1 /\
    (encodeRemoteMcpTool t1 = encodeRemoteMcpTool t2 -> t1 = t2) /\
    isValidRemoteMcpToolId (encodeRemoteMcpTool t1) = true /\
    decodeRemoteMcpTool (outOfBounds + 6) = Option.none := by
  apply And.intro
  case left =>
    exact decodeEncodeRemoteMcp0 t1
  case right =>
    apply And.intro
    case left =>
      intro hEq
      have hOpt : Option.some t1 = Option.some t2 :=
        Eq.trans
          (Eq.symm (decodeEncodeRemoteMcp0 t1))
          (Eq.trans (congrArg decodeRemoteMcpTool hEq) (decodeEncodeRemoteMcp0 t2))
      injection hOpt
    case right =>
      apply And.intro
      case left =>
        cases t1 <;> rfl
      case right =>
        rfl

end OmegaPhase11Lab02
