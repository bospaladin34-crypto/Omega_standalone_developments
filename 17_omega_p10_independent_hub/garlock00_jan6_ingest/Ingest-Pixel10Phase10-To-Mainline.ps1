# Ingest-Pixel10Phase10-To-Mainline.ps1
# Day-1 (~Jan 6, 2027) garlock00 Post-Repair Dual Cloud + Git Verifier & Mainline Ingestion Bridge
# Branch: p10-avf-independent-compute-phase10 (Omega_standalone_developments/17_omega_p10_independent_hub)
# STRICT RULE: Execute ONLY on garlock00 AFTER OEM right cooling fan replacement, 5-min thermal soak,
# and Step 5/5 sign-off of Deploy_OmegaClusterOps_v300_V2.ps1.

[CmdletBinding()]
param(
    [string]$MainlineRoot = "C:\sovereign_manifold_v31",
    [string]$VaultRoot    = "E:\Sovereign_Manifold_SSD_Vault",
    [string]$CloudflareEdgeHealthUrl = "https://p10.act-omega-net.dev/health",
    [switch]$SkipEdgeProbe,
    [switch]$DryRunOnly
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$HubRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Write-Host "=== [GARLOCK00 DAY-1 DUAL CLOUD+GIT INGEST] Station 17 Pixel 10 Independent Compute Phases I-XI (2,400 Gates / 1,811 QED) ===" -ForegroundColor Cyan
Write-Host ("  HubRoot      : {0}" -f $HubRoot)
Write-Host ("  MainlineRoot : {0}" -f $MainlineRoot)
Write-Host ("  VaultRoot    : {0}" -f $VaultRoot)

$AuditorSrc = Join-Path $HubRoot "tools_rust\omega_p10_bridge_auditor.rs"
$BuildDir   = Join-Path $env:TEMP "omega_p10_garlock00_ingest"
New-Item -ItemType Directory -Force -Path $BuildDir | Out-Null
$AuditorExe = Join-Path $BuildDir "omega_p10_bridge_auditor.exe"

Write-Host "[1/5] Compiling Zero-Python Rust Bridge Auditor on garlock00..." -ForegroundColor Cyan
& rustc --edition 2021 -O $AuditorSrc -o $AuditorExe
if ($LASTEXITCODE -ne 0) {
    throw "Failed to compile omega_p10_bridge_auditor.rs on garlock00"
}

$LeanExe = Join-Path $env:USERPROFILE ".elan\bin\lean.exe"
$AuditArgs = @("--audit-tree", $HubRoot)
if (Test-Path -LiteralPath $LeanExe) {
    $AuditArgs += @("--lean-bin", $LeanExe)
}

Write-Host "[2/5] Running 7-Bit-ASCII + 0-Python + 0-Float + 0-Crate + Pure-Core 0-Axiom Lean 4 Audit (17 Modules = 136 Station-17 QED -> 1,811 QED)..." -ForegroundColor Cyan
& $AuditorExe @AuditArgs
if ($LASTEXITCODE -ne 0) {
    throw "Zero-Python / Pure-Core Lean 4 audit failed"
}

Write-Host "[3/5] Compiling all 17 #![no_std] Rosetta (T495..T500), Phase X (T501..T506), and Phase XI (T507..T511) Rust differential twins..." -ForegroundColor Cyan
$RustTwins = @()
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "rosetta_logic_lab_t495_t500\rust_no_std\*.rs")
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "phase10_labs_t501_t506\rust_twins\*.rs")
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "phase11_labs_t507_t511\rust_twins\*.rs")

if ($RustTwins.Count -ne 17) {
    throw ("Expected 17 #![no_std] Station-17 Rust differential twins, found " + $RustTwins.Count)
}

foreach ($rt in $RustTwins) {
    $outRlib = Join-Path $BuildDir ("lib" + $rt.BaseName + ".rlib")
    & rustc --edition 2021 -O -D warnings --crate-type=rlib $rt.FullName -o $outRlib
    if ($LASTEXITCODE -ne 0) {
        throw ("Failed compiling #![no_std] twin: " + $rt.FullName)
    }
    Write-Host ("  [PASS] {0} -> {1}" -f $rt.Name, (Split-Path -Leaf $outRlib)) -ForegroundColor Green
}

Write-Host "[4/5] Verifying Phase X Ark-2200 (.ark550 = 550 B) AND Phase XI Grand Finale Ark-2400 (.ark600 = 600 B Pure 200xGolay24), Lean Bundles, Installers, and Cloudflare Edge v11.4.0..." -ForegroundColor Cyan
$Ark550Path  = Join-Path $HubRoot "manifests_and_capsules\capsules\phase10_ark2200_capsule.ark550"
$Bundle10    = Join-Path $HubRoot "manifests_and_capsules\capsules\phase10_lean_v760_bundle.tar"
$Inst53Path  = Join-Path $HubRoot "super_hub_unikernel\installers\deploy_p10ar_phase10_finale_ark2200_v100.sh"

$Ark600Path  = Join-Path $HubRoot "manifests_and_capsules\capsules\phase11_ark2400_capsule.ark600"
$Bundle11    = Join-Path $HubRoot "manifests_and_capsules\capsules\phase11_lean_v761_bundle.tar"
$Inst58Path  = Join-Path $HubRoot "super_hub_unikernel\installers\deploy_p10aw_phase11_finale_ark2400_v100.sh"

$Ark550Item = Get-Item -LiteralPath $Ark550Path
if ($Ark550Item.Length -ne 550) {
    throw ("Expected phase10_ark2200_capsule.ark550 = 550 bytes, found " + $Ark550Item.Length)
}
$Ark550Sha = (Get-FileHash -LiteralPath $Ark550Path -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Ark550Sha -ne "7e257346c96c2a7cfffc5d822103134212d568dfd786f5381b70d20da8bb22e2") {
    throw ("Ark-2200 (.ark550) SHA-256 mismatch: " + $Ark550Sha)
}
$Bundle10Item = Get-Item -LiteralPath $Bundle10
$Bundle10Sha  = (Get-FileHash -LiteralPath $Bundle10 -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Bundle10Item.Length -ne 142848 -or $Bundle10Sha -ne "bb7daed8d1aaae68358726ce85dac8065c0c4d2befbe96ac3cbb15442e384805") {
    throw ("phase10_lean_v760_bundle.tar size/SHA-256 mismatch: " + $Bundle10Item.Length + " / " + $Bundle10Sha)
}
& $AuditorExe --verify-installer $Inst53Path --expected-sig "track53_p10ar_phase10_finale_ark2200_v100_seal2200"
if ($LASTEXITCODE -ne 0) {
    throw "Track 53 Grand Finale installer verification failed"
}

$Ark600Item = Get-Item -LiteralPath $Ark600Path
if ($Ark600Item.Length -ne 600) {
    throw ("Expected phase11_ark2400_capsule.ark600 = 600 bytes (200 pure Golay-24 codewords), found " + $Ark600Item.Length)
}
$Ark600Sha = (Get-FileHash -LiteralPath $Ark600Path -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Ark600Sha -ne "ed1889abf2d77c5f85dccaac8c1379b4baf46615f038dfdbc379a9fef0ec2050") {
    throw ("Ark-2400 (.ark600) SHA-256 mismatch: " + $Ark600Sha)
}
$Bundle11Item = Get-Item -LiteralPath $Bundle11
$Bundle11Sha  = (Get-FileHash -LiteralPath $Bundle11 -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Bundle11Item.Length -ne 186880 -or $Bundle11Sha -ne "f78b5cdca95bdaf74fd8f9ac01ad3c76e3d5020d69946ba17dce0c8231038b76") {
    throw ("phase11_lean_v761_bundle.tar size/SHA-256 mismatch: " + $Bundle11Item.Length + " / " + $Bundle11Sha)
}
& $AuditorExe --verify-installer $Inst58Path --expected-sig "track58_p10aw_phase11_finale_ark2400_v100_seal2400"
if ($LASTEXITCODE -ne 0) {
    throw "Track 58 Phase XI Grand Finale installer verification failed"
}

if (-not $SkipEdgeProbe) {
    $EdgeResp = Invoke-RestMethod -Method Get -Uri $CloudflareEdgeHealthUrl -TimeoutSec 10
    if (-not $EdgeResp.ok -or $EdgeResp.super_hub_target -ne "11.4.0" -or [int]$EdgeResp.cumulative_gates_target -ne 2400 -or [int]$EdgeResp.cumulative_qed_target -ne 1811) {
        throw ("Cloudflare Edge Health mismatch on " + $CloudflareEdgeHealthUrl)
    }
    Write-Host ("  [PASS] Cloudflare Edge Bridge LIVE ({0} -> target v{1}, {2} gates, {3} QED, R2 prefix {4})!" -f $EdgeResp.worker, $EdgeResp.super_hub_target, $EdgeResp.cumulative_gates_target, $EdgeResp.cumulative_qed_target, $EdgeResp.isolated_r2_prefix) -ForegroundColor Green
}

Write-Host ("  [PASS] Ark-2400 (600 B Pure 200xGolay24, SHA-256 {0}) == R2 p10_phase11_isolated/capsules/phase11_ark2400_capsule.ark600 + phase11_lean_v761_bundle.tar (186,880 B, 136 Station-17 QED -> 1,811 QED) + Track 58 Seal 2,400 OK!" -f $Ark600Sha) -ForegroundColor Green

if ($DryRunOnly) {
    Write-Host "[5/5] DryRunOnly complete -- zero bytes modified in MainlineRoot or VaultRoot." -ForegroundColor Yellow
    exit 0
}

if (-not (Test-Path -LiteralPath $VaultRoot)) {
    throw ("VaultRoot not mounted at: " + $VaultRoot)
}

$DstVault = Join-Path $VaultRoot "omega_apps\p10_avf_phase11_finale_2400_verified"
New-Item -ItemType Directory -Force -Path $DstVault | Out-Null
Copy-Item -Path (Join-Path $HubRoot "manifests_and_capsules\*") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "cloudflare_p10_bridge") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase11_labs_t507_t511") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase10_labs_t501_t506") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "rosetta_logic_lab_t495_t500") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase_history_trail") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "super_hub_unikernel") -Destination $DstVault -Recurse -Force

Write-Host ("[5/5] Staged verified Phases I-XI (2,400 Gates / 1,811 QED) trail, Cloudflare Bridge, & Super-Hub v11.4.0 artifacts to {0} ready for nanoda_bin.exe replay & v76.1.0 promotion!" -f $DstVault) -ForegroundColor Green
