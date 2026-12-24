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
