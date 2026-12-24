# Ingest-Pixel10Phase10-To-Mainline.ps1
# Day-1 (~Jan 6, 2027) garlock00 Post-Repair Verifier & Mainline Ingestion Bridge
# Branch: p10-avf-independent-compute-phase10 (Omega_standalone_developments/17_omega_p10_independent_hub)
# STRICT RULE: Execute ONLY on garlock00 AFTER OEM right cooling fan replacement, 5-min thermal soak,
# and Step 5/5 sign-off of Deploy_OmegaClusterOps_v300_V2.ps1.

[CmdletBinding()]
param(
    [string]$MainlineRoot = "C:\sovereign_manifold_v31",
    [string]$VaultRoot    = "E:\Sovereign_Manifold_SSD_Vault",
    [switch]$DryRunOnly
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$HubRoot = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
Write-Host "=== [GARLOCK00 DAY-1 INGEST] Station 17 Pixel 10 Independent Compute Phase X ===" -ForegroundColor Cyan
Write-Host ("  HubRoot      : {0}" -f $HubRoot)
Write-Host ("  MainlineRoot : {0}" -f $MainlineRoot)
Write-Host ("  VaultRoot    : {0}" -f $VaultRoot)

$AuditorSrc = Join-Path $HubRoot "tools_rust\omega_p10_bridge_auditor.rs"
$BuildDir   = Join-Path $env:TEMP "omega_p10_garlock00_ingest"
New-Item -ItemType Directory -Force -Path $BuildDir | Out-Null
$AuditorExe = Join-Path $BuildDir "omega_p10_bridge_auditor.exe"

Write-Host "[1/4] Compiling Zero-Python Rust Bridge Auditor on garlock00..." -ForegroundColor Cyan
& rustc --edition 2021 -O $AuditorSrc -o $AuditorExe
if ($LASTEXITCODE -ne 0) {
    throw "Failed to compile omega_p10_bridge_auditor.rs on garlock00"
}

$LeanExe = Join-Path $env:USERPROFILE ".elan\bin\lean.exe"
$AuditArgs = @("--audit-tree", $HubRoot)
if (Test-Path -LiteralPath $LeanExe) {
    $AuditArgs += @("--lean-bin", $LeanExe)
}

Write-Host "[2/4] Running 7-Bit-ASCII + 0-Python + 0-Float + 0-Crate + Pure-Core 0-Axiom Lean 4 Audit..." -ForegroundColor Cyan
& $AuditorExe @AuditArgs
if ($LASTEXITCODE -ne 0) {
    throw "Zero-Python / Pure-Core Lean 4 audit failed"
}

Write-Host "[3/4] Compiling all #![no_std] Rosetta (T495..T500) and Phase X (T501+) Rust differential twins..." -ForegroundColor Cyan
$RustTwins = @()
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "rosetta_logic_lab_t495_t500\rust_no_std\*.rs")
$RustTwins += Get-ChildItem -Path (Join-Path $HubRoot "phase10_labs_t501_t506\rust_twins\*.rs")

foreach ($rt in $RustTwins) {
    $outRlib = Join-Path $BuildDir ("lib" + $rt.BaseName + ".rlib")
    & rustc --edition 2021 -O --crate-type=rlib $rt.FullName -o $outRlib
    if ($LASTEXITCODE -ne 0) {
        throw ("Failed compiling #![no_std] twin: " + $rt.FullName)
    }
    Write-Host ("  [PASS] {0} -> {1}" -f $rt.Name, (Split-Path -Leaf $outRlib)) -ForegroundColor Green
}

Write-Host "[3.5/4] Verifying Phase X Grand Finale Ark-2200 (.ark550 = 550 B), v76.0.0 Lean Promotion Bundle, and Track 53 Installer..." -ForegroundColor Cyan
$Ark550Path = Join-Path $HubRoot "manifests_and_capsules\capsules\phase10_ark2200_capsule.ark550"
$BundlePath = Join-Path $HubRoot "manifests_and_capsules\capsules\phase10_lean_v760_bundle.tar"
$Inst53Path = Join-Path $HubRoot "super_hub_unikernel\installers\deploy_p10ar_phase10_finale_ark2200_v100.sh"

$Ark550Item = Get-Item -LiteralPath $Ark550Path
if ($Ark550Item.Length -ne 550) {
    throw ("Expected phase10_ark2200_capsule.ark550 = 550 bytes, found " + $Ark550Item.Length)
}
$Ark550Sha = (Get-FileHash -LiteralPath $Ark550Path -Algorithm SHA256).Hash.ToLowerInvariant()
if ($Ark550Sha -ne "7e257346c96c2a7cfffc5d822103134212d568dfd786f5381b70d20da8bb22e2") {
    throw ("Ark-2200 (.ark550) SHA-256 mismatch: " + $Ark550Sha)
}
$BundleItem = Get-Item -LiteralPath $BundlePath
$BundleSha  = (Get-FileHash -LiteralPath $BundlePath -Algorithm SHA256).Hash.ToLowerInvariant()
if ($BundleItem.Length -ne 142848 -or $BundleSha -ne "bb7daed8d1aaae68358726ce85dac8065c0c4d2befbe96ac3cbb15442e384805") {
    throw ("phase10_lean_v760_bundle.tar size/SHA-256 mismatch: " + $BundleItem.Length + " / " + $BundleSha)
}
& $AuditorExe --verify-installer $Inst53Path --expected-sig "track53_p10ar_phase10_finale_ark2200_v100_seal2200"
if ($LASTEXITCODE -ne 0) {
    throw "Track 53 Grand Finale installer verification failed"
}
Write-Host ("  [PASS] Ark-2200 (550 B, SHA-256 {0}) + phase10_lean_v760_bundle.tar (142,848 B, 96 New QED -> 1,771 QED) + Track 53 Seal 2,200 OK!" -f $Ark550Sha) -ForegroundColor Green

if ($DryRunOnly) {
    Write-Host "[4/4] DryRunOnly complete -- zero bytes modified in MainlineRoot or VaultRoot." -ForegroundColor Yellow
    exit 0
}

if (-not (Test-Path -LiteralPath $VaultRoot)) {
    throw ("VaultRoot not mounted at: " + $VaultRoot)
}

$DstVault = Join-Path $VaultRoot "omega_apps\p10_avf_phase10_verified"
New-Item -ItemType Directory -Force -Path $DstVault | Out-Null
Copy-Item -Path (Join-Path $HubRoot "manifests_and_capsules\*") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase10_labs_t501_t506") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "rosetta_logic_lab_t495_t500") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "phase_history_trail") -Destination $DstVault -Recurse -Force
Copy-Item -Path (Join-Path $HubRoot "super_hub_unikernel") -Destination $DstVault -Recurse -Force

Write-Host ("[4/4] Staged verified Phases I-X trail & Phase X Unikernel/Lean4 artifacts to {0} ready for nanoda_bin.exe replay & v75.5.0/v76.0.0 promotion!" -f $DstVault) -ForegroundColor Green
