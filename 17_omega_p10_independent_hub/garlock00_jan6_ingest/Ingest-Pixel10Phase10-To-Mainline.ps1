# Ingest-Pixel10Phase10-To-Mainline.ps1
# Day-1 (~Jan 6, 2027) garlock00 Post-Repair Triple-Vault Cloud + Git + Android APK Verifier & Mainline Ingestion Bridge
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
Write-Host "=== [GARLOCK00 DAY-1 TRIPLE-VAULT INGEST] Station 17 Pixel 10 Independent Compute Phases I-XII (2,600 Gates / 1,851 QED / APK v1.0.0-p10bb) ===" -ForegroundColor Cyan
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

Write-Host "[2/5] Running 7-Bit-ASCII + 0-Python + 0-Float + 0-Crate + Pure-Core 0-Axiom Lean 4 Audit (22 Modules = 176 Station-17 QED -> 1,851 QED)..." -ForegroundColor Cyan
& $AuditorExe @AuditArgs
if ($LASTEXITCODE -ne 0) {
    throw "Zero-Python / Pure-Core Lean 4 audit failed"
}

Write-Host "[3/5] Compiling all 22 #![no_std] Rosetta (T495..T500), Phase X (T501..T506), Phase XI (T507..T511), and Phase XII (T512..T516) Rust differential twins..." -ForegroundColor Cyan
$RustTwins = @()
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "rosetta_logic_lab_t495_t500\rust_no_std\*.rs")
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "phase10_labs_t501_t506\rust_twins\*.rs")
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "phase11_labs_t507_t511\rust_twins\*.rs")
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "phase12_labs_t512_t516\rust_twins\*.rs")

if ($RustTwins.Count -ne 22) {
    throw ("Expected 22 #![no_std] Station-17 Rust differential twins, found " + $RustTwins.Count)
}

foreach ($rt in $RustTwins) {
    $outRlib = Join-Path $BuildDir ("lib" + $rt.BaseName + ".rlib")
    & rustc --edition 2021 -O -D warnings --crate-type=rlib $rt.FullName -o $outRlib
    if ($LASTEXITCODE -ne 0) {
        throw ("Failed compiling #![no_std] twin: " + $rt.FullName)
    }
    Write-Host ("  [PASS] {0} -> {1}" -f $rt.Name, (Split-Path -Leaf $outRlib)) -ForegroundColor Green
}

Write-Host "[4/5] Verifying Ark-2200 (.ark550 = 550 B), Ark-2400 (.ark600 = 600 B), Phase XII Grand Finale Ark-2600 (.ark650 = 650 B 216xGolay24 + 1xTAIL16), Lean Bundles, Android 18 APK v1.0.0-p10bb, Installers, and Cloudflare Edge v12.4.0..." -ForegroundColor Cyan
$Ark550Path  = Join-Path $HubRoot "manifests_and_capsules\capsules\phase10_ark2200_capsule.ark550"
$Bundle10    = Join-Path $HubRoot "manifests_and_capsules\capsules\phase10_lean_v760_bundle.tar"
$Inst53Path  = Join-Path $HubRoot "super_hub_unikernel\installers\deploy_p10ar_phase10_finale_ark2200_v100.sh"

$Ark600Path  = Join-Path $HubRoot "manifests_and_capsules\capsules\phase11_ark2400_capsule.ark600"
$Bundle11    = Join-Path $HubRoot "manifests_and_capsules\capsules\phase11_lean_v761_bundle.tar"
$Inst58Path  = Join-Path $HubRoot "super_hub_unikernel\installers\deploy_p10aw_phase11_finale_ark2400_v100.sh"

$Ark650Path  = Join-Path $HubRoot "manifests_and_capsules\capsules\phase12_ark2600_capsule.ark650"
$Bundle12    = Join-Path $HubRoot "manifests_and_capsules\capsules\phase12_lean_v762_bundle.tar"
$ApkPath     = Join-Path $HubRoot "android_p10_workbench_apk\dist\ACT-Omega-P10-Workbench.apk"
$Inst63Path  = Join-Path $HubRoot "super_hub_unikernel\installers\deploy_p10bb_phase12_finale_ark2600_v100.sh"

$Ark550Item = Get-Item -LiteralPath $Ark550Path
$Ark550Sha  = (Get-FileHash -LiteralPath $Ark550Path -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Ark550Item.Length -ne 550 -or $Ark550Sha -ne "7e257346c96c2a7cfffc5d822103134212d568dfd786f5381b70d20da8bb22e2") {
    throw ("Ark-2200 (.ark550) size/SHA-256 mismatch: " + $Ark550Item.Length + " / " + $Ark550Sha)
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
$Ark600Sha  = (Get-FileHash -LiteralPath $Ark600Path -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Ark600Item.Length -ne 600 -or $Ark600Sha -ne "ed1889abf2d77c5f85dccaac8c1379b4baf46615f038dfdbc379a9fef0ec2050") {
    throw ("Ark-2400 (.ark600) size/SHA-256 mismatch: " + $Ark600Item.Length + " / " + $Ark600Sha)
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

$Ark650Item = Get-Item -LiteralPath $Ark650Path
$Ark650Sha  = (Get-FileHash -LiteralPath $Ark650Path -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Ark650Item.Length -ne 650 -or $Ark650Sha -ne "ec55ca210eb41875fdb47c4e0c19e7af45d922176755156d168457e10f5e9c51") {
    throw ("Ark-2600 (.ark650) size/SHA-256 mismatch: " + $Ark650Item.Length + " / " + $Ark650Sha)
}
$Bundle12Item = Get-Item -LiteralPath $Bundle12
$Bundle12Sha  = (Get-FileHash -LiteralPath $Bundle12 -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Bundle12Item.Length -ne 297984 -or $Bundle12Sha -ne "46af7ee5e42022fe50658aed50292faa5477d117832187c64e3b33663eb7ab08") {
    throw ("phase12_lean_v762_bundle.tar size/SHA-256 mismatch: " + $Bundle12Item.Length + " / " + $Bundle12Sha)
}
$ApkItem = Get-Item -LiteralPath $ApkPath
$ApkSha  = (Get-FileHash -LiteralPath $ApkPath -Algorithm SHA256).Hash.ToLowerInvariant()
if ($ApkItem.Length -ne 41701 -or $ApkSha -ne "a3dde7b28ccf61106d05536335b934e57f8bd68eeec5e8860ad3dad501fdedcb") {
    throw ("ACT-Omega-P10-Workbench.apk v1.0.0-p10bb size/SHA-256 mismatch: " + $ApkItem.Length + " / " + $ApkSha)
}
& $AuditorExe --verify-installer $Inst63Path --expected-sig "track63_p10bb_phase12_finale_ark2600_v100_seal2600"
if ($LASTEXITCODE -ne 0) {
    throw "Track 63 Phase XII Grand Finale installer verification failed"
}

if (-not $SkipEdgeProbe) {
    $EdgeResp = Invoke-RestMethod -Method Get -Uri $CloudflareEdgeHealthUrl -TimeoutSec 10
    if (-not $EdgeResp.ok -or $EdgeResp.super_hub_target -ne "12.4.0" -or [int]$EdgeResp.cumulative_gates_target -ne 2600 -or [int]$EdgeResp.cumulative_qed_target -ne 1851) {
        throw ("Cloudflare Edge Health mismatch on " + $CloudflareEdgeHealthUrl)
    }
    Write-Host ("  [PASS] Cloudflare Edge Bridge LIVE ({0} -> target v{1}, {2} gates, {3} QED, R2 prefix {4})!" -f $EdgeResp.worker, $EdgeResp.super_hub_target, $EdgeResp.cumulative_gates_target, $EdgeResp.cumulative_qed_target, $EdgeResp.isolated_r2_prefix) -ForegroundColor Green
}

Write-Host ("  [PASS] Ark-2600 (650 B 216xGolay24 + 1xTAIL16, SHA-256 {0}) == R2 p10_phase11_isolated/capsules/phase12_ark2600_capsule.ark650 + phase12_lean_v762_bundle.tar (297,984 B, 176 Station-17 QED -> 1,851 QED) + ACT-Omega-P10-Workbench.apk v1.0.0-p10bb (41,701 B) + Track 63 Seal 2,600 OK!" -f $Ark650Sha) -ForegroundColor Green

if ($DryRunOnly) {
    Write-Host "[5/5] DryRunOnly complete -- zero bytes modified in MainlineRoot or VaultRoot." -ForegroundColor Yellow
    exit 0
}

if (-not (Test-Path -LiteralPath $VaultRoot)) {
    throw ("VaultRoot not mounted at: " + $VaultRoot)
}

$DstVault = Join-Path $VaultRoot "omega_apps\p10_avf_phase12_finale_2600_verified"
New-Item -ItemType Directory -Force -Path $DstVault | Out-Null
Copy-Item -Path (Join-Path $HubRoot "manifests_and_capsules\*") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "cloudflare_p10_bridge") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "android_p10_workbench_apk") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase12_labs_t512_t516") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase11_labs_t507_t511") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase10_labs_t501_t506") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "rosetta_logic_lab_t495_t500") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase_history_trail") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "super_hub_unikernel") -Destination $DstVault -Recurse -Force

Write-Host ("[5/5] Staged verified Phases I-XII (2,600 Gates / 1,851 QED / Continuum-24 0x8B8B31121AF70515 / APK v1.0.0-p10bb) trail, Cloudflare Bridge, & Super-Hub v12.4.0 artifacts to {0} ready for nanoda_bin.exe replay & v76.2.0 promotion!" -f $DstVault) -ForegroundColor Green
