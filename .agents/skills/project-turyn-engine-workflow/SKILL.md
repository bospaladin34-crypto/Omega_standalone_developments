---
name: project-turyn-engine-workflow
description: Build, benchmark, stress-audit, record/analyze hardware telemetry (.AVI/.CSV/.LOG), sync Google Drive Design Bible docs, and ship OmegaLabs Station 17 (Project: Turyn) zero-crate Rust + D3D11 SM5.0 HLSL milestones on the project_turyn branch.
---

# Project: Turyn (`17_omega_game`) Mainline Engine Workflow

Use this skill whenever developing, profiling, debugging, testing, or packaging **Station 17 — Project: Turyn** (`E:\Omega_standalone_developments\17_omega_game`) on the dedicated `project_turyn` branch.

## 1. Architecture & Invariants Checklist

- **Crate & Binaries**: `E:\Omega_standalone_developments\17_omega_game\Cargo.toml` (`omega_game`, **0 external crates**). `Build-OmegaLabs.ps1` copies `target\release\omega_game.exe` to both `ProjectTuryn.exe` and backwards-compatible `OmegaGame.exe`.
- **5-Shader SM5.0 Direct3D 11 Pipeline (`src/d3d11_swapchain.rs`)**:
  1. **Pass 0A (`vs_5_0` + `ps_5_0`, depth `[0.12, 1.00]`)**: World `.OBJ` meshes, 120 Hz C1-continuous kinematic moving platforms / Navier Monorail Convoys (`VtxDynTex` `t1`), 6-archetype articulated 2-layer enemy AI, bosses, projectiles, and pickups (`VtxStaticTex` `t0` + `MAP_WRITE_DISCARD` `VtxDynTex` `t1`, 16-layer Toksvig `Texture2DArray` PBR).
  2. **Pass 0B (`vs_5_0` + `ps_5_0`, depth `[0.00, 0.12)`)**: Foreground dual-hand `.OBJ` weapon + somatic spellhand viewmodels (`MeshGbuf.w = 0.04`, skipping Pass-1 SDF raymarching behind hands/weapons).
  3. **Pass 1 (`cs_5_0`)**: 5 analytic 3D SDF biomes + 4-band depth-stratified 256-CSG tile culling + `TileAddMask[8]` zero-poisoning `AddBox` separation + near-first `uint4` (`16`-brush) zero-spill VGPR ray/local pruning + single-pass non-Euclidean ray-portals + contact-hardening shadows (with sun-backface early-out) + analytic volumetric god-rays + `Ctrl+V` Warp-Compacted `4/8` & `6/8` Reflex DRS bilateral reconstruction (`<= 5` `eval_base_arena` AST copies, `< 520 KB` SPIR-V, `0` `dcl_indexableTemp` stack spills).
  4. **Pass 2 (`cs_5_0`)**: Diegetic `F3` ISO `2x4` TrueColor Braille Cognitive Visor + `64x26` `MenuTex` Pause / Manual / Upgrade Forge / `F12` Frame-Time Sparkline (`P50/P95/P99` + active DRS warps) Telemetry Deck.
  5. **Pass 3 (`cs_5_0`, `cs_rec_downsample`)**: `1280x720 -> 640x360` GPU `2x2` box downsampler feeding the symmetric 8-slot `D3D11_MAP_FLAG_DO_NOT_WAIT` `.AVI` staging ring.
- **Git Asset Protection**: Never remove `!17_omega_game/assets/**` or `!17_omega_game/levels/**` from `.gitignore` (required to override the root `*.obj` rule). Keep `recordings/`, `saves/`, and `shader_cache/` gitignored.

## 2. Standard Build, Benchmark & Verification Commands (PowerShell 5.1)

Run all commands in Windows PowerShell 5.1 (no `&&` or `||`, zero Python):

```powershell
# 1. Fast Station 17 release compile + unit tests (0 warnings)
$env:RUSTFLAGS = "-Dwarnings"
cargo test --release --manifest-path 'E:\Omega_standalone_developments\17_omega_game\Cargo.toml'
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue

# 2. Rebuild release binary & sync ProjectTuryn.exe + OmegaGame.exe
cargo build --release --manifest-path 'E:\Omega_standalone_developments\17_omega_game\Cargo.toml'
Copy-Item 'E:\Omega_standalone_developments\17_omega_game\target\release\omega_game.exe' 'E:\Omega_standalone_developments\17_omega_game\ProjectTuryn.exe' -Force
Copy-Item 'E:\Omega_standalone_developments\17_omega_game\target\release\omega_game.exe' 'E:\Omega_standalone_developments\17_omega_game\OmegaGame.exe' -Force

# 3. Run Station 17 headless stress suite + deterministic Navier Falls A1-B-A2 profiler
Push-Location 'E:\Omega_standalone_developments\17_omega_game'
.\ProjectTuryn.exe --stress-test
.\ProjectTuryn.exe --benchmark-navier
Pop-Location

# 4. Full 17-Station OmegaLabs Suite verification gate (required before git push)
powershell.exe -NoProfile -ExecutionPolicy Bypass -File 'E:\Omega_standalone_developments\Build-OmegaLabs.ps1' -SkipLaunch -RunStressSuites
```

## 3. Hardware Telemetry & `.AVI` Session Forensics

Recorded gameplay sessions in `E:\Omega_standalone_developments\17_omega_game\recordings\` emit paired triplets:
- `turyn_rec_NNN.avi` (`640x360 @ 30 FPS` Motion-PNG RIFF `.avi` with burned-in 5x7 telemetry ribbon)
- `turyn_rec_NNN_telemetry.csv` (`frame,elapsed_s,fps,frame_ms,p99_ms,one_pct_low_fps,ram_ws_mb,ram_peak_mb,ram_private_mb,cpu_pct,vram_used_mb,vram_budget_mb,d3d11_engine_mb,biome,pos_x,pos_y,pos_z,speed_ups,csg_brushes,obj_verts,enemies,particles,decals,lights,armor_shatters,astral_extractions`)
- `turyn_rec_NNN_session.log` (timestamped `[BOOT]`, `[PERF]`, `[REC ]`, `[CMBT]`, `[WRLD]`, `[FORG]` ring log)

Analyze any new recording via PowerShell `Import-Csv` to extract `p50`/`p95`/`p99` frame times, `1% low` FPS, active CSG density, `.OBJ` vertex load, CPU %, working-set/private RAM, and discrete VRAM before designing optimizations.

## 4. Cloud Studio & Branch Release Protocol

- **Google Drive Sync**: Export or inspect the cloud Master Game Design Bible (`1BEjovicoDt1GIZzT1MwJ47kxxyAKx83klrDSMKKTY5w`) via `gdrive readonly export 1BEjovicoDt1GIZzT1MwJ47kxxyAKx83klrDSMKKTY5w <scratch_path> --format md` and inspect `G:\My Drive\Project Turyn - OmegaGame Studio\03_Engine_Specs_&_Roadmaps` for milestone installers.
- **Branch & Authorship**: Commit and push exclusively on `project_turyn` (unless explicitly instructed to merge to `vesper_production`) as `Donevin Frownfelter <bospaladin34@users.noreply.github.com>`.
