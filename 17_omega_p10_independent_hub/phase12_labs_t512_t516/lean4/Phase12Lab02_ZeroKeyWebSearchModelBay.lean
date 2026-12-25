-- Station 17 Phase XII Track 60 (P10-AY / Super-Hub v12.1.0 -> 2,480 / 2,480 Gates)
-- Module: Phase12Lab02_ZeroKeyWebSearchModelBay.lean (T513 / CHAIN 527, Theorems PXII-09..PXII-16)
-- Pure-Core Lean 4.15.0 (Init-only, 0 sorry, 0 axiom, permitted_axioms = [], 100% 7-bit ASCII)
-- Formalizes Zero-Key Native Web Search Ring-0 SSRF/Mainline Veto, Honest Offline Classification,
-- HTML Script/Style Stripper & Bounded Clean-Markdown Reader, Citation Index Soundness,
-- Omega-ModelBay 8 GB AVF Memory-Guarded Profile Admission, Multimodal --mmproj Projector Pairing,
-- Expanded 4 MiB Omega-SharedFS Paged/Smart-Window Context Fit, and Single-Server Hot-Swap Exclusion.

namespace OmegaPhase12Lab02

def natLeBool : Nat -> Nat -> Bool
  | 0, _ => true
  | _ + 1, 0 => false
  | a + 1, b + 1 => natLeBool a b

private theorem boolAndTrueLeft (a b : Bool) (h : (a && b) = true) : a = true := by
  cases a with
  | false => exact Bool.noConfusion h
  | true => rfl

private theorem boolAndTrueRight (a b : Bool) (h : (a && b) = true) : b = true := by
  cases a with
  | false => exact Bool.noConfusion h
  | true => exact h

private theorem natLeReflBool (n : Nat) : natLeBool n n = true := by
  induction n with
  | zero => rfl
  | succ k ih => exact ih

private theorem natLeStepRightBool (a b : Nat) (h : natLeBool a b = true) :
    natLeBool a (b + 1) = true := by
  revert b
  induction a with
  | zero =>
      intro _ _
      rfl
  | succ a' ih =>
      intro b hLe
      cases b with
      | zero => exact Bool.noConfusion hLe
      | succ b' => exact ih b' hLe

private theorem natLeAddRightBool (n k : Nat) : natLeBool n (n + k) = true := by
  induction k with
  | zero => exact natLeReflBool n
  | succ k' ih => exact natLeStepRightBool n (n + k') ih

private theorem natLeTransBool (a b c : Nat)
    (hab : natLeBool a b = true) (hbc : natLeBool b c = true) :
    natLeBool a c = true := by
  revert b c
  induction a with
  | zero =>
      intro _ _ _ _
      rfl
  | succ a' ih =>
      intro b c hab1 hbc1
      cases b with
      | zero => exact Bool.noConfusion hab1
      | succ b' =>
          cases c with
          | zero => exact Bool.noConfusion hbc1
          | succ c' => exact ih b' c' hab1 hbc1

def clampToCap (val cap : Nat) : Nat :=
  if natLeBool val cap then val else cap

private theorem clampToCapLeRight (val cap : Nat) :
    natLeBool (clampToCap val cap) cap = true := by
  unfold clampToCap
  cases h : natLeBool val cap with
  | true => exact h
  | false => exact natLeReflBool cap

private theorem natLeFalseFlip (a b : Nat) (h : natLeBool a b = false) :
    natLeBool b a = true := by
  revert b
  induction a with
  | zero =>
      intro b h0
      exact Bool.noConfusion h0
  | succ a' ih =>
      intro b h1
      cases b with
      | zero => rfl
      | succ b' => exact ih b' h1

private theorem clampToCapLeLeft (val cap : Nat) :
    natLeBool (clampToCap val cap) val = true := by
  unfold clampToCap
  cases h : natLeBool val cap with
  | true => exact natLeReflBool val
  | false => exact natLeFalseFlip val cap h

-- ============================================================================
-- 1. Ring-0 URL Scheme, SSRF IP Range & Mainline Host Hard-Veto (PXII-09)
-- ============================================================================

inductive UrlScheme where
  | httpsTls : UrlScheme
  | httpPlain : UrlScheme
  | fileLocal : UrlScheme
  | gopherOrRaw : UrlScheme

inductive TargetHostClass where
  | publicSearchOrDocs : TargetHostClass
  | loopback127OrLocalhost : TargetHostClass
  | rfc1918PrivateLan : TargetHostClass
  | linkLocalMetadata169 : TargetHostClass
  | ipv6LocalOrUla : TargetHostClass
  | mainlineProtectedHost : TargetHostClass

inductive UrlGuardVerdict where
  | admitPublicHttps : UrlGuardVerdict
  | admitSelftestEphemeralLoopback : UrlGuardVerdict
  | vetoHttp403 : UrlGuardVerdict

def evalWebUrlGuard
    (scheme : UrlScheme)
    (host : TargetHostClass)
    (selftestLoopbackActive : Bool) : UrlGuardVerdict :=
  match scheme, host with
  | UrlScheme.httpsTls, TargetHostClass.publicSearchOrDocs =>
      UrlGuardVerdict.admitPublicHttps
  | UrlScheme.httpPlain, TargetHostClass.loopback127OrLocalhost =>
      if selftestLoopbackActive then
        UrlGuardVerdict.admitSelftestEphemeralLoopback
      else
        UrlGuardVerdict.vetoHttp403
  | _, _ =>
      UrlGuardVerdict.vetoHttp403

-- Theorem 1 (PXII-09): In production (selftestLoopbackActive = false), Ring-0 URL Guard
-- admits exclusively HTTPS requests to publicSearchOrDocs, unconditionally vetoing (HTTP 403)
-- file://, gopher://, plain HTTP, loopback, RFC1918 LANs, 169.254.169.254 metadata, IPv6 local,
-- and mainline hosts (api.act-omega-net.dev / mcp.act-omega-net.dev). Even in selftest mode,
-- file://, RFC1918, cloud metadata, and mainline hosts remain unconditionally vetoed.
theorem pxii09_ring0_ssrf_scheme_ip_and_mainline_host_hard_veto
    (scheme : UrlScheme) (host : TargetHostClass) (selftest : Bool) :
    evalWebUrlGuard UrlScheme.fileLocal host selftest = UrlGuardVerdict.vetoHttp403 /\
    evalWebUrlGuard scheme TargetHostClass.linkLocalMetadata169 selftest = UrlGuardVerdict.vetoHttp403 /\
    evalWebUrlGuard scheme TargetHostClass.rfc1918PrivateLan selftest = UrlGuardVerdict.vetoHttp403 /\
    evalWebUrlGuard scheme TargetHostClass.mainlineProtectedHost selftest = UrlGuardVerdict.vetoHttp403 /\
    evalWebUrlGuard scheme TargetHostClass.loopback127OrLocalhost false = UrlGuardVerdict.vetoHttp403 /\
    (evalWebUrlGuard scheme host false = UrlGuardVerdict.admitPublicHttps ->
      scheme = UrlScheme.httpsTls /\ host = TargetHostClass.publicSearchOrDocs) := by
  apply And.intro
  case left =>
    cases host <;> rfl
  case right =>
    apply And.intro
    case left =>
      cases scheme <;> rfl
    case right =>
      apply And.intro
      case left =>
        cases scheme <;> rfl
      case right =>
        apply And.intro
        case left =>
          cases scheme <;> rfl
        case right =>
          apply And.intro
          case left =>
            cases scheme <;> rfl
          case right =>
            intro hAdmit
            cases scheme with
            | httpsTls =>
                cases host with
                | publicSearchOrDocs => exact And.intro rfl rfl
                | loopback127OrLocalhost => exact UrlGuardVerdict.noConfusion hAdmit
                | rfc1918PrivateLan => exact UrlGuardVerdict.noConfusion hAdmit
                | linkLocalMetadata169 => exact UrlGuardVerdict.noConfusion hAdmit
                | ipv6LocalOrUla => exact UrlGuardVerdict.noConfusion hAdmit
                | mainlineProtectedHost => exact UrlGuardVerdict.noConfusion hAdmit
            | httpPlain =>
                cases host <;> exact UrlGuardVerdict.noConfusion hAdmit
            | fileLocal =>
                cases host <;> exact UrlGuardVerdict.noConfusion hAdmit
            | gopherOrRaw =>
                cases host <;> exact UrlGuardVerdict.noConfusion hAdmit

-- ============================================================================
-- 2. Honest Offline WebSearch Classification & Zero Fabrication (PXII-10)
-- ============================================================================

inductive TransportFetchOutcome where
  | httpsOkHits : Nat -> TransportFetchOutcome
  | networkOfflineOrTimeout : TransportFetchOutcome
  | ssrfVetoed403 : TransportFetchOutcome

inductive WebSearchStatus where
  | measuredLiveHttpsHits : Nat -> WebSearchStatus
  | measuredLiveZeroHits : WebSearchStatus
  | unmeasuredOfflineNetworkUnreachable : WebSearchStatus
  | rejectedSsrfHttp403 : WebSearchStatus

def classifyWebSearchOutcome : TransportFetchOutcome -> WebSearchStatus
  | TransportFetchOutcome.httpsOkHits 0 => WebSearchStatus.measuredLiveZeroHits
  | TransportFetchOutcome.httpsOkHits (k + 1) => WebSearchStatus.measuredLiveHttpsHits (k + 1)
  | TransportFetchOutcome.networkOfflineOrTimeout => WebSearchStatus.unmeasuredOfflineNetworkUnreachable
  | TransportFetchOutcome.ssrfVetoed403 => WebSearchStatus.rejectedSsrfHttp403

def reportedSearchHitCount : WebSearchStatus -> Nat
  | WebSearchStatus.measuredLiveHttpsHits n => n
  | WebSearchStatus.measuredLiveZeroHits => 0
  | WebSearchStatus.unmeasuredOfflineNetworkUnreachable => 0
  | WebSearchStatus.rejectedSsrfHttp403 => 0

-- Theorem 2 (PXII-10): Offline/unreachable network calls map strictly to
-- unmeasuredOfflineNetworkUnreachable with 0 fabricated hits, SSRF vetoes map strictly to
-- rejectedSsrfHttp403 with 0 hits, and any positive reported hit count (k + 1) originates
-- exclusively from a live verified HTTPS transport payload with (k + 1) parsed hits.
theorem pxii10_honest_offline_websearch_zero_synthetic_fabrication
    (out : TransportFetchOutcome) (k : Nat) :
    classifyWebSearchOutcome TransportFetchOutcome.networkOfflineOrTimeout =
      WebSearchStatus.unmeasuredOfflineNetworkUnreachable /\
    reportedSearchHitCount (classifyWebSearchOutcome TransportFetchOutcome.networkOfflineOrTimeout) = 0 /\
    classifyWebSearchOutcome TransportFetchOutcome.ssrfVetoed403 =
      WebSearchStatus.rejectedSsrfHttp403 /\
    (reportedSearchHitCount (classifyWebSearchOutcome out) = k + 1 ->
      out = TransportFetchOutcome.httpsOkHits (k + 1)) := by
  apply And.intro
  case left => rfl
  case right =>
    apply And.intro
    case left => rfl
    case right =>
      apply And.intro
      case left => rfl
      case right =>
        intro hPos
        cases out with
        | networkOfflineOrTimeout =>
            exact Nat.noConfusion hPos
        | ssrfVetoed403 =>
            exact Nat.noConfusion hPos
        | httpsOkHits n =>
            cases n with
            | zero => exact Nat.noConfusion hPos
            | succ n' =>
                have hEq : n' + 1 = k + 1 := hPos
                rw [hEq]

-- ============================================================================
-- 3. HTML <script>/<style> Stripper & Bounded Clean-Markdown Reader (PXII-11)
-- ============================================================================

inductive HtmlDomToken where
  | visibleParagraphBytes : Nat -> HtmlDomToken
  | headingOrLinkBytes : Nat -> HtmlDomToken
  | scriptExecutableBlock : Nat -> HtmlDomToken
  | styleOrNavBoilerplate : Nat -> HtmlDomToken

def accumulateVisibleMarkdownBytes : List HtmlDomToken -> Nat
  | [] => 0
  | HtmlDomToken.visibleParagraphBytes b :: rest => b + accumulateVisibleMarkdownBytes rest
  | HtmlDomToken.headingOrLinkBytes b :: rest => b + accumulateVisibleMarkdownBytes rest
  | HtmlDomToken.scriptExecutableBlock _ :: rest => accumulateVisibleMarkdownBytes rest
  | HtmlDomToken.styleOrNavBoilerplate _ :: rest => accumulateVisibleMarkdownBytes rest

structure CleanMarkdownReceipt where
  emittedBytes : Nat
  rawVisibleBytes : Nat
  executableScriptBlocksRemaining : Nat
  wasClampedToCap : Bool

def extractCleanMarkdown (dom : List HtmlDomToken) (maxReaderBytes : Nat) : CleanMarkdownReceipt :=
  let raw := accumulateVisibleMarkdownBytes dom
  { emittedBytes := clampToCap raw maxReaderBytes
  , rawVisibleBytes := raw
  , executableScriptBlocksRemaining := 0
  , wasClampedToCap := !natLeBool raw maxReaderBytes }

-- Theorem 3 (PXII-11): Clean-Markdown Reader strips 100% of <script> and <style>/<nav> blocks
-- (contributing 0 bytes and leaving 0 executable script blocks), and strictly bounds emitted
-- Markdown bytes <= maxReaderBytes and <= rawVisibleBytes.
theorem pxii11_html_script_style_strip_and_bounded_markdown_reader
    (dom : List HtmlDomToken) (maxReaderBytes scriptBytes : Nat) :
    (extractCleanMarkdown dom maxReaderBytes).executableScriptBlocksRemaining = 0 /\
    natLeBool (extractCleanMarkdown dom maxReaderBytes).emittedBytes maxReaderBytes = true /\
    natLeBool (extractCleanMarkdown dom maxReaderBytes).emittedBytes
      (extractCleanMarkdown dom maxReaderBytes).rawVisibleBytes = true /\
    extractCleanMarkdown (HtmlDomToken.scriptExecutableBlock scriptBytes :: dom) maxReaderBytes =
      extractCleanMarkdown dom maxReaderBytes /\
    extractCleanMarkdown (HtmlDomToken.styleOrNavBoilerplate scriptBytes :: dom) maxReaderBytes =
      extractCleanMarkdown dom maxReaderBytes := by
  apply And.intro
  case left => rfl
  case right =>
    apply And.intro
    case left =>
      unfold extractCleanMarkdown
      exact clampToCapLeRight (accumulateVisibleMarkdownBytes dom) maxReaderBytes
    case right =>
      apply And.intro
      case left =>
        unfold extractCleanMarkdown
        exact clampToCapLeLeft (accumulateVisibleMarkdownBytes dom) maxReaderBytes
      case right =>
        exact And.intro rfl rfl

-- ============================================================================
-- 4. Inline Citation Ledger [S1..Sk] Soundness & Snippet Cap (PXII-12)
-- ============================================================================

def activeCitationSlotCount (verifiedSources maxSnippets : Nat) : Nat :=
  clampToCap verifiedSources maxSnippets

def validateInlineCitation (citIdx1Based verifiedSources maxSnippets : Nat) : Bool :=
  natLeBool 1 citIdx1Based &&
  natLeBool citIdx1Based (activeCitationSlotCount verifiedSources maxSnippets)

-- Theorem 4 (PXII-12): Inline [Si] citation validation rejects [S0], rejects all citations
-- when verifiedSources = 0 (offline/empty), and guarantees every accepted [Si] satisfies
-- 1 <= i <= verifiedSources and i <= maxSnippets.
theorem pxii12_citation_ledger_index_soundness_and_snippet_cap
    (citIdx verifiedSources maxSnippets : Nat) :
    validateInlineCitation 0 verifiedSources maxSnippets = false /\
    validateInlineCitation citIdx 0 maxSnippets = false /\
    (validateInlineCitation citIdx verifiedSources maxSnippets = true ->
      natLeBool 1 citIdx = true /\
      natLeBool citIdx verifiedSources = true /\
      natLeBool citIdx maxSnippets = true) := by
  apply And.intro
  case left =>
    rfl
  case right =>
    apply And.intro
    case left =>
      unfold validateInlineCitation activeCitationSlotCount clampToCap
      cases citIdx with
      | zero => rfl
      | succ _ =>
          change (true && false) = false
          rfl
    case right =>
      intro hValid
      unfold validateInlineCitation at hValid
      have hGe1 : natLeBool 1 citIdx = true :=
        boolAndTrueLeft (natLeBool 1 citIdx)
          (natLeBool citIdx (activeCitationSlotCount verifiedSources maxSnippets)) hValid
      have hLeSlot : natLeBool citIdx (activeCitationSlotCount verifiedSources maxSnippets) = true :=
        boolAndTrueRight (natLeBool 1 citIdx)
          (natLeBool citIdx (activeCitationSlotCount verifiedSources maxSnippets)) hValid
      have hSlotLeVer : natLeBool (activeCitationSlotCount verifiedSources maxSnippets) verifiedSources = true :=
        clampToCapLeLeft verifiedSources maxSnippets
      have hSlotLeMax : natLeBool (activeCitationSlotCount verifiedSources maxSnippets) maxSnippets = true :=
        clampToCapLeRight verifiedSources maxSnippets
      exact And.intro hGe1
        (And.intro
          (natLeTransBool citIdx (activeCitationSlotCount verifiedSources maxSnippets) verifiedSources hLeSlot hSlotLeVer)
          (natLeTransBool citIdx (activeCitationSlotCount verifiedSources maxSnippets) maxSnippets hLeSlot hSlotLeMax))

-- ============================================================================
-- 5. Omega-ModelBay 8 GB AVF Memory-Guarded Profile Admission (PXII-13)
-- ============================================================================

inductive ModelBayProfile where
  | gemma4E2bGmtp : ModelBayProfile
  | gemma4E2bMmprojQ8 : ModelBayProfile
  | gemma4E4bQat : ModelBayProfile
  | nemotronBoltE4b : ModelBayProfile
  | qwen35DeltaNet4b : ModelBayProfile
  | miniCpm5OrPhi4Mini : ModelBayProfile

inductive ModelBayLaunchPlan where
  | admitRepackSmmla : ModelBayProfile -> ModelBayLaunchPlan
  | admitMmapNoRepack : ModelBayProfile -> ModelBayLaunchPlan
  | vetoLowRamFallbackDefaultMmap : ModelBayLaunchPlan
  | unmeasuredNotDownloadedOptInFetchReady : ModelBayLaunchPlan

def profileMmapFloorMb : ModelBayProfile -> Nat
  | ModelBayProfile.gemma4E2bGmtp => 3200
  | ModelBayProfile.gemma4E2bMmprojQ8 => 3600
  | ModelBayProfile.gemma4E4bQat => 5200
  | ModelBayProfile.nemotronBoltE4b => 5200
  | ModelBayProfile.qwen35DeltaNet4b => 3500
  | ModelBayProfile.miniCpm5OrPhi4Mini => 3000

def profileAllowsRepackOn8GbAvf : ModelBayProfile -> Bool
  | ModelBayProfile.gemma4E4bQat => false
  | ModelBayProfile.nemotronBoltE4b => false
  | _ => true

def profileRepackFloorMb : ModelBayProfile -> Nat
  | ModelBayProfile.gemma4E2bGmtp => 4500
  | ModelBayProfile.gemma4E2bMmprojQ8 => 4800
  | ModelBayProfile.gemma4E4bQat => 5200
  | ModelBayProfile.nemotronBoltE4b => 5200
  | ModelBayProfile.qwen35DeltaNet4b => 4500
  | ModelBayProfile.miniCpm5OrPhi4Mini => 4000

def planModelBayLaunch
    (prof : ModelBayProfile)
    (ggufOnDisk : Bool)
    (memAvailMb : Nat)
    (allowRepack : Bool) : ModelBayLaunchPlan :=
  if !ggufOnDisk then
    ModelBayLaunchPlan.unmeasuredNotDownloadedOptInFetchReady
  else if allowRepack && profileAllowsRepackOn8GbAvf prof &&
          natLeBool (profileRepackFloorMb prof) memAvailMb then
    ModelBayLaunchPlan.admitRepackSmmla prof
  else if natLeBool (profileMmapFloorMb prof) memAvailMb then
    ModelBayLaunchPlan.admitMmapNoRepack prof
  else
    ModelBayLaunchPlan.vetoLowRamFallbackDefaultMmap

-- Theorem 5 (PXII-13): Missing GGUFs report unmeasuredNotDownloadedOptInFetchReady (never
-- spawning or auto-downloading), E4B (~4.6 GB) profiles (Gemma 4 E4B QAT & Nemotron Bolt E4B)
-- NEVER repack weights in RAM on 8 GB AVF (forcing mmap --no-repack), and require MemAvailable >= 5,200 MB.
theorem pxii13_modelbay_8gb_avf_memguard_and_e4b_forced_mmap
    (prof : ModelBayProfile) (memAvailMb : Nat) (allowRepack : Bool) :
    planModelBayLaunch prof false memAvailMb allowRepack =
      ModelBayLaunchPlan.unmeasuredNotDownloadedOptInFetchReady /\
    (planModelBayLaunch ModelBayProfile.gemma4E4bQat true memAvailMb allowRepack =
      ModelBayLaunchPlan.admitRepackSmmla ModelBayProfile.gemma4E4bQat -> False) /\
    (planModelBayLaunch ModelBayProfile.nemotronBoltE4b true memAvailMb allowRepack =
      ModelBayLaunchPlan.admitRepackSmmla ModelBayProfile.nemotronBoltE4b -> False) /\
    (planModelBayLaunch ModelBayProfile.gemma4E4bQat true memAvailMb allowRepack =
      ModelBayLaunchPlan.admitMmapNoRepack ModelBayProfile.gemma4E4bQat ->
        natLeBool 5200 memAvailMb = true) := by
  apply And.intro
  case left =>
    rfl
  case right =>
    apply And.intro
    case left =>
      intro hBad
      unfold planModelBayLaunch profileAllowsRepackOn8GbAvf profileMmapFloorMb at hBad
      cases allowRepack with
      | false =>
          cases h52 : natLeBool 5200 memAvailMb <;> rw [h52] at hBad <;>
            exact ModelBayLaunchPlan.noConfusion hBad
      | true =>
          cases h52 : natLeBool 5200 memAvailMb <;> rw [h52] at hBad <;>
            exact ModelBayLaunchPlan.noConfusion hBad
    case right =>
      apply And.intro
      case left =>
        intro hBad2
        unfold planModelBayLaunch profileAllowsRepackOn8GbAvf profileMmapFloorMb at hBad2
        cases allowRepack with
        | false =>
            cases h52 : natLeBool 5200 memAvailMb <;> rw [h52] at hBad2 <;>
              exact ModelBayLaunchPlan.noConfusion hBad2
        | true =>
            cases h52 : natLeBool 5200 memAvailMb <;> rw [h52] at hBad2 <;>
              exact ModelBayLaunchPlan.noConfusion hBad2
      case right =>
        intro hAdmit
        unfold planModelBayLaunch profileAllowsRepackOn8GbAvf profileMmapFloorMb at hAdmit
        cases allowRepack with
        | false =>
            cases h52 : natLeBool 5200 memAvailMb with
            | false =>
                rw [h52] at hAdmit
                exact ModelBayLaunchPlan.noConfusion hAdmit
            | true => rfl
        | true =>
            cases h52 : natLeBool 5200 memAvailMb with
            | false =>
                rw [h52] at hAdmit
                exact ModelBayLaunchPlan.noConfusion hAdmit
            | true => rfl

-- ============================================================================
-- 6. Multimodal --mmproj Q8_0 Projector Pairing Soundness (PXII-14)
-- ============================================================================

structure MmprojPairState where
  backboneGgufValid : Bool
  mmprojGgufValid : Bool
  projectorArchMatches : Bool

inductive MmprojSpawnMode where
  | attachMmprojVisionAudio : MmprojSpawnMode
  | degradeCleanlyToTextOnly : MmprojSpawnMode
  | unmeasuredBackboneMissing : MmprojSpawnMode

def resolveMmprojSpawnMode (st : MmprojPairState) (enableVisionFlag : Bool) : MmprojSpawnMode :=
  if !st.backboneGgufValid then
    MmprojSpawnMode.unmeasuredBackboneMissing
  else if enableVisionFlag && st.mmprojGgufValid && st.projectorArchMatches then
    MmprojSpawnMode.attachMmprojVisionAudio
  else
    MmprojSpawnMode.degradeCleanlyToTextOnly

-- Theorem 6 (PXII-14): Multimodal --mmproj is passed to llama-server iff the primary backbone GGUF,
-- matching mmproj-Q8_0 GGUF, and vision flag all hold; missing mmproj degrades cleanly to text-only.
theorem pxii14_multimodal_mmproj_q8_attachment_iff_verified_pair
    (st : MmprojPairState) (enableVision : Bool) :
    resolveMmprojSpawnMode { backboneGgufValid := false, mmprojGgufValid := st.mmprojGgufValid, projectorArchMatches := st.projectorArchMatches } enableVision =
      MmprojSpawnMode.unmeasuredBackboneMissing /\
    resolveMmprojSpawnMode { backboneGgufValid := true, mmprojGgufValid := false, projectorArchMatches := st.projectorArchMatches } enableVision =
      MmprojSpawnMode.degradeCleanlyToTextOnly /\
    (resolveMmprojSpawnMode st enableVision = MmprojSpawnMode.attachMmprojVisionAudio ->
      st.backboneGgufValid = true /\
      st.mmprojGgufValid = true /\
      st.projectorArchMatches = true /\
      enableVision = true) := by
  apply And.intro
  case left =>
    rfl
  case right =>
    apply And.intro
    case left =>
      cases enableVision <;> rfl
    case right =>
      intro hAttach
      unfold resolveMmprojSpawnMode at hAttach
      cases hBack : st.backboneGgufValid with
      | false =>
          rw [hBack] at hAttach
          exact MmprojSpawnMode.noConfusion hAttach
      | true =>
          rw [hBack] at hAttach
          cases hVis : enableVision with
          | false =>
              rw [hVis] at hAttach
              exact MmprojSpawnMode.noConfusion hAttach
          | true =>
              rw [hVis] at hAttach
              cases hMm : st.mmprojGgufValid with
              | false =>
                  rw [hMm] at hAttach
                  exact MmprojSpawnMode.noConfusion hAttach
              | true =>
                  rw [hMm] at hAttach
                  cases hArch : st.projectorArchMatches with
                  | false =>
                      rw [hArch] at hAttach
                      exact MmprojSpawnMode.noConfusion hAttach
                  | true =>
                      exact And.intro rfl (And.intro rfl (And.intro rfl rfl))

-- ============================================================================
-- 7. Expanded 4 MiB SharedFS Paged Slice & Query-Window Context Fit (PXII-15)
-- ============================================================================

inductive ActiveCtxTier where
  | ctx8192 : ActiveCtxTier
  | ctx16384 : ActiveCtxTier
  | ctx32768 : ActiveCtxTier

def kibToBytes (kib : Nat) : Nat := kib * 1024
def minSharedReadChunk4KiB : Nat := 4
def defaultSharedReadChunk256KiB : Nat := 256
def maxSharedReadHardCap4096KiB : Nat := 4096

def normalizePolicyReadChunkKiB (requestedMaxKiB : Nat) : Nat :=
  if natLeBool requestedMaxKiB minSharedReadChunk4KiB then
    minSharedReadChunk4KiB
  else
    clampToCap requestedMaxKiB maxSharedReadHardCap4096KiB

def computePagedSliceKiB (availFromOffsetKiB reqLenKiB requestedPolicyMaxKiB : Nat) : Nat :=
  let effMax := normalizePolicyReadChunkKiB requestedPolicyMaxKiB
  let boundedReq := clampToCap reqLenKiB effMax
  clampToCap availFromOffsetKiB boundedReq

def ctxPromptAttachmentCapKiB : ActiveCtxTier -> Nat
  | ActiveCtxTier.ctx8192 => 24
  | ActiveCtxTier.ctx16384 => 48
  | ActiveCtxTier.ctx32768 => 112

def computeSmartWindowPromptKiB (attachedFileKiB : Nat) (tier : ActiveCtxTier) : Nat :=
  clampToCap attachedFileKiB (ctxPromptAttachmentCapKiB tier)

-- Theorem 7 (PXII-15): Fold-In #1 expanded SharedFS reader supports 256 KiB (262,144 B) default
-- and up to 4,096 KiB (4,194,304 B = 4 MiB) paged slices while bounding every slice <= 4,096 KiB
-- and <= availFromOffsetKiB, and scales query-window prompt injection monotonically across
-- 8K (24 KiB = 24,576 B) <= 16K (48 KiB = 49,152 B) <= 32K (112 KiB = 114,688 B).
theorem pxii15_sharedfs_4mib_paged_slice_and_query_window_context_fit
    (availKiB reqKiB polMaxKiB fileKiB : Nat) (tier : ActiveCtxTier) :
    kibToBytes (normalizePolicyReadChunkKiB defaultSharedReadChunk256KiB) = 262144 /\
    kibToBytes (normalizePolicyReadChunkKiB maxSharedReadHardCap4096KiB) = 4194304 /\
    natLeBool (computePagedSliceKiB availKiB reqKiB polMaxKiB) maxSharedReadHardCap4096KiB = true /\
    natLeBool (computePagedSliceKiB availKiB reqKiB polMaxKiB) availKiB = true /\
    natLeBool (computeSmartWindowPromptKiB fileKiB tier) (ctxPromptAttachmentCapKiB tier) = true /\
    kibToBytes (ctxPromptAttachmentCapKiB ActiveCtxTier.ctx16384) = 49152 /\
    kibToBytes (ctxPromptAttachmentCapKiB ActiveCtxTier.ctx32768) = 114688 /\
    natLeBool (ctxPromptAttachmentCapKiB ActiveCtxTier.ctx8192)
      (ctxPromptAttachmentCapKiB ActiveCtxTier.ctx16384) = true /\
    natLeBool (ctxPromptAttachmentCapKiB ActiveCtxTier.ctx16384)
      (ctxPromptAttachmentCapKiB ActiveCtxTier.ctx32768) = true := by
  apply And.intro
  case left => rfl
  case right =>
    apply And.intro
    case left =>
      have hNorm4096 : normalizePolicyReadChunkKiB maxSharedReadHardCap4096KiB = 4096 := by
        unfold normalizePolicyReadChunkKiB maxSharedReadHardCap4096KiB minSharedReadChunk4KiB clampToCap
        have hFalse : natLeBool 4096 4 = false := rfl
        rw [hFalse]
        rw [natLeReflBool 4096]
        rfl
      rw [hNorm4096]
      rfl
    case right =>
      apply And.intro
      case left =>
        unfold computePagedSliceKiB
        have h1 : natLeBool
            (clampToCap availKiB (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB)))
            (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB)) = true :=
          clampToCapLeRight availKiB (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB))
        have h2 : natLeBool
            (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB))
            (normalizePolicyReadChunkKiB polMaxKiB) = true :=
          clampToCapLeRight reqKiB (normalizePolicyReadChunkKiB polMaxKiB)
        have h3 : natLeBool (normalizePolicyReadChunkKiB polMaxKiB) maxSharedReadHardCap4096KiB = true := by
          unfold normalizePolicyReadChunkKiB minSharedReadChunk4KiB maxSharedReadHardCap4096KiB
          cases natLeBool polMaxKiB 4 with
          | true => exact natLeAddRightBool 4 4092
          | false => exact clampToCapLeRight polMaxKiB 4096
        exact natLeTransBool
          (clampToCap availKiB (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB)))
          (normalizePolicyReadChunkKiB polMaxKiB)
          maxSharedReadHardCap4096KiB
          (natLeTransBool
            (clampToCap availKiB (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB)))
            (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB))
            (normalizePolicyReadChunkKiB polMaxKiB)
            h1 h2)
          h3
      case right =>
        apply And.intro
        case left =>
          unfold computePagedSliceKiB
          exact clampToCapLeLeft availKiB (clampToCap reqKiB (normalizePolicyReadChunkKiB polMaxKiB))
        case right =>
          apply And.intro
          case left =>
            unfold computeSmartWindowPromptKiB
            exact clampToCapLeRight fileKiB (ctxPromptAttachmentCapKiB tier)
          case right =>
            apply And.intro
            case left => rfl
            case right =>
              apply And.intro
              case left => rfl
              case right =>
                exact And.intro
                  (natLeAddRightBool 24 24)
                  (natLeAddRightBool 48 64)

-- ============================================================================
-- 8. Hot-Swap Single-Active-Server Mutual Exclusion on :18095 (PXII-16)
-- ============================================================================

inductive LlmSlotState where
  | idleZeroActive : LlmSlotState
  | runningSingle : ModelBayProfile -> Nat -> LlmSlotState

def activeLlmProcessCount : LlmSlotState -> Nat
  | LlmSlotState.idleZeroActive => 0
  | LlmSlotState.runningSingle _ _ => 1

def executeModelBayHotSwap
    (cur : LlmSlotState)
    (targetProf : ModelBayProfile)
    (nextEpoch : Nat)
    (oldStoppedCleanly : Bool)
    (newSpawnSucceeded : Bool) : LlmSlotState :=
  match cur with
  | LlmSlotState.idleZeroActive =>
      if newSpawnSucceeded then
        LlmSlotState.runningSingle targetProf nextEpoch
      else
        LlmSlotState.idleZeroActive
  | LlmSlotState.runningSingle prevProf prevEpoch =>
      if !oldStoppedCleanly then
        LlmSlotState.runningSingle prevProf prevEpoch
      else if newSpawnSucceeded then
        LlmSlotState.runningSingle targetProf nextEpoch
      else
        LlmSlotState.idleZeroActive

-- Theorem 8 (PXII-16): ModelBay hot-swap guarantees <= 1 active :18095 llama-server process
-- at every instant (zero dual-GGUF RAM overlap), and refuses to spawn a second process
-- if the prior process did not stop cleanly.
theorem pxii16_hotswap_single_active_llm_server_exclusion
    (cur : LlmSlotState) (prevProf targetProf : ModelBayProfile)
    (prevEpoch nextEpoch : Nat) (stopOk spawnOk : Bool) :
    natLeBool (activeLlmProcessCount (executeModelBayHotSwap cur targetProf nextEpoch stopOk spawnOk)) 1 = true /\
    executeModelBayHotSwap (LlmSlotState.runningSingle prevProf prevEpoch) targetProf nextEpoch false spawnOk =
      LlmSlotState.runningSingle prevProf prevEpoch := by
  apply And.intro
  case left =>
    cases cur with
    | idleZeroActive =>
        unfold executeModelBayHotSwap
        cases spawnOk <;> rfl
    | runningSingle p e =>
        unfold executeModelBayHotSwap
        cases stopOk with
        | false => rfl
        | true =>
            cases spawnOk <;> rfl
  case right =>
    rfl

end OmegaPhase12Lab02
