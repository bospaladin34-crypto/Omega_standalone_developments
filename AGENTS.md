# OmegaLabs Unified Suite & Project: Turyn (`Station 17`) -- Antigravity IDE Workspace Constitution (`AGENTS.md`)

- **Primary Author & Principal Systems Architect**: **Donevin Frownfelter** (`@bospaladin34-crypto`, commit author `Donevin Frownfelter <bospaladin34@users.noreply.github.com>`)
- **Repository**: `E:\Omega_standalone_developments` (`https://github.com/bospaladin34-crypto/Omega_standalone_developments.git`)
- **Dedicated Branch Governance**:
  - **`project_turyn`**: Dedicated mainline development branch for **OmegaLabs Station 17 — Project: Turyn (`v2.9.1+`, `17_omega_game`)** and Unified Suite `v6.9.1+` (`OmegaLabLauncher.exe` 17-Station Deck + `16_omega_glyph` `v2.9.0`).
  - **`vesper_production`**: Upstream baseline branch for prior standalone R&D suite releases (`Stations 00..15/16`). Keep `Project: Turyn` mainline development isolated on `project_turyn` until explicitly merged or tagged by the operator.
- **Strict Separation Guarantee**: Completely decoupled from `C:\sovereign_manifold_v31` so `Project: Turyn` game engine builds, Direct3D 11 / HLSL shaders, `.omlvl` maps, `.OBJ` 3D assets, `.AVI`/`.CSV` hardware telemetry recordings, and standalone OmegaLabs releases never pollute or collide with ACT-Omega mainline git history.
- **Cloud Documentation & Studio Vault (Google Drive)**:
  - **Root Studio Hub**: `G:\My Drive\Project Turyn - OmegaGame Studio` (`https://drive.google.com/drive/folders/1kOmVLLZwmcBhklgaW5ytrrfoRmcr25aa`)
  - **Master Game Design Bible & Engine Roadmap**: `https://docs.google.com/document/d/1BEjovicoDt1GIZzT1MwJ47kxxyAKx83klrDSMKKTY5w/edit`
  - **Subfolders**: `01_Concept_Art_&_PBR_Textures`, `02_World_Lore_&_Campaign_Design`, `03_Engine_Specs_&_Roadmaps`

## Non-Negotiable Engineering Laws for Station 17 (`Project: Turyn`) & Unified Suite

1. **Zero-Crate Native Rust, Zero-HTTP Attack Surface & Zero-Python Law**:
   - `17_omega_game/Cargo.toml` must maintain **strictly zero external Cargo dependencies** (`[dependencies]` empty), binding directly to Win32 (`user32`, `kernel32`, `gdi32`), Direct3D 11 / DXGI (`d3d11`, `dxgi`, `d3dcompiler_47`), `xinput1_4`, and `winmm` via `#[repr(C)]` ABI-verified structs (`G02` layout gate).
   - `ProjectTuryn.exe` (`OmegaGame.exe` compatibility alias) binds **zero HTTP/TCP ports**. `OmegaLabLauncher.cs` must track Station 17 exclusively via `Process.GetProcessesByName("ProjectTuryn")` / `"OmegaGame"`.
   - **Zero Python (`.py`)** anywhere in build, shader, asset, telemetry, or packaging pipelines.
   - Root C# launcher files (`OmegaLabLauncher.cs`, `OmegaLabManualDialog.cs`, `OmegaUnifiedChaosAndConfigDialog.cs`) compile with Windows built-in `.NET Framework 4.x` `csc.exe` (**strict C# 5.0 syntax**: no `$"..."`, no `?.`, no `nameof`, no `out var`).
   - All `.ps1` scripts (`Build-OmegaLabs.ps1`, `Package-ReleaseBundle.ps1`, `Init-OmegaHardware.ps1`, `Start-OmegaLabs.ps1`) must remain **strict 7-bit ASCII** (`UTF-8 no-BOM`) with zero backtick line continuations.

2. **1:1 CPU <-> SM5.0 HLSL Parity & Shader Instruction-Cache Discipline**:
   - Every 3D SDF biome (`CyberColosseum`, `MoltenForgeVault`, `InfiniteDysonTrenches`, `NavierFallsCity`, `EventInfinityAbyss`), 256-slot CSG operator (`RayCsgPack16` / `uint4` zero-spill scalar VGPR registers), non-Euclidean ray-portal transform, 16-layer Toksvig `Texture2DArray` PBR / Gerstner water / volumetric god-ray evaluator, and `64x26` `MenuTex` overlay must preserve **1:1 deterministic parity** between Rust CPU reference code and all 5 SM5.0 shaders (`vs_5_0`, `ps_5_0`, Pass-1 `cs_5_0` HDR world, Pass-2 `cs_5_0` `F3` Braille Visor, Pass-3 `cs_5_0` `cs_rec_downsample`).
   - Keep Pass-1 `cs_5_0` deduplicated (`<= 5` inlined `eval_base_arena` AST copies, `dcl_temps <= 64` [`0` FXC `warning X4714`], `0` `dcl_indexableTemp` local stack spills on `sm_86`, uniform pre-return `GroupMemoryBarrierWithGroupSync()`), and stream per-frame dynamic GPU buffers/textures exclusively via `D3D11_MAP_WRITE_DISCARD` (`0` steady-state `UpdateSubresource` calls).

3. **Real Hardware Measurement, Zero-Drop `.AVI` Recorder v3 & Crash-Safe Saves**:
   - Never fabricate FPS, frame-time, RAM, or VRAM metrics. Measure live hardware telemetry via `telemetry_recorder.rs` (`IDXGIAdapter3::QueryVideoMemoryInfo`, `K32GetProcessMemoryInfo`, `GetProcessTimes`, QPC frame timings) and deterministic `--benchmark-navier` A1-B-A2 runs.
   - Preserve the symmetric 8-slot `cs_rec_downsample` (`640x360`) `D3D11_MAP_FLAG_DO_NOT_WAIT` GPU staging ring + 8-buffer zero-heap-churn worker pool + `PngEncodeScratch` arena + Adaptive LZ77 Probe Governor + deferred working-set trim (`0` mid-recording `K32EmptyWorkingSet` calls).
   - Preserve IEEE CRC32 atomic save journaling (`.cfg.tmp -> .cfg` + `.cfg.bak` auto-recovery) for `saves/turyn_profile.cfg` and `saves/turyn_campaign.cfg`.
   - Keep `.gitignore` whitelisting `!17_omega_game/assets/**` and `!17_omega_game/levels/**` so Wavefront `.OBJ` meshes and `.omlvl` maps are always tracked while `recordings/`, `saves/`, and `shader_cache/` remain local-only.

4. **Mandatory Pre-Commit Verification Gate**:
   - Before committing or pushing on `project_turyn`, verify all three gates exit `0` with `0` warnings:
     1. `cargo test --release --manifest-path E:\Omega_standalone_developments\17_omega_game\Cargo.toml` (`139/139+` PASS)
     2. `E:\Omega_standalone_developments\17_omega_game\ProjectTuryn.exe --stress-test` (`200/200+` PASS)
     3. `powershell.exe -NoProfile -ExecutionPolicy Bypass -File E:\Omega_standalone_developments\Build-OmegaLabs.ps1 -SkipLaunch -RunStressSuites` (all 18 targets + all 7 Rust test suites + all 15 audited station stress suites PASS).
