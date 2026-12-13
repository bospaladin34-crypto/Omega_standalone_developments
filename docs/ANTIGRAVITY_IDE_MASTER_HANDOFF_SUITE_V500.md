# Google Antigravity IDE Master Handoff — ACT-Omega Standalone Suite `v5.0.0` (Unifying Stations 16 `OmegaGlyph v2.9.0` & 17 `OmegaGame v1.0.0` into `00_launcher` `:19800`)

## 1. Executive Summary & Verified Baseline (`vesper_production`)

- **Repository**: [bospaladin34-crypto/Omega_standalone_developments](https://github.com/bospaladin34-crypto/Omega_standalone_developments) (branch `vesper_production`, local root `E:\Omega_standalone_developments`, portable mirror `E:\Omega_Standalone_Labs_Portable`)
- **Suite Version**: **`Suite v5.0.0`** (`18` compiled Windows x64 targets, **`65/65` zero-crate Rust unit tests**, **`15/15` audited stations passing `100%`**)
- **Hardware-Verified Stations Ready for Unified Deck (`:19800`) Integration**:
  1. **Station 15 — `15_omega_engine` (`OmegaEngine v1.9.1`, `:19795`)**: `46/46 PASS | 6,255,786 trials | 1.14 MB trimmed CLI RAM` (Skyrim AE Phase 2 ReShade 6.8 + SKSE64 world-space bridge intact; Phase 3 paused by design).
  2. **Station 16 — `16_omega_glyph` (`OmegaGlyph v2.9.0`, `:19796`)**: `38/38 PASS | 1,963,882 trials | 7/7 unit tests` (128 3D SDF worlds, `cs_5_0` Pass 1+2 VRAM cell ping-pong `32x` PCIe cut, Dual-Kawase HDR bloom, planar 3D reflections & god-rays, 3D topological morph DSL `=~>`, interactive 6DoF mouse-orbit viewport, 4-shot Storyboard Co-Pilot, and `48 kHz` 2-stream stereo `.AVI`/`.APNG`/`.WAV` export).
  3. **Station 17 — `17_omega_game` (`OmegaGame v1.0.0`, Pure Native Win32 + D3D11 + XInput, `0` HTTP Ports)**: `40/40 PASS | 490,912 trials | 16/16 unit tests` (`vs_5_0`/`ps_5_0` + `D32_FLOAT` hardware `.OBJ` rasterizer + 32B SAH `BvhNode32` collider depth-merged with `cs_5_0` 3D SDFs & `groupshared ActiveMask[8]` `firstbitlow` `16x16` tile-culled 256-slot real-time CSG, `120 Hz` DOOM-speed air-strafe/dash/grapple physics, 3-weapon arsenal, 4 `.OBJ` Enemy AI archetypes, 4-port Xbox XInput + dual-motor rumble, in-window `Tab`/Xbox `View` 3D Forge World Editor with `.omlvl` live `0.5s` hot-reload, 3-Stage `.omlvl` Campaign Gauntlet, and in-window `64x26` `MenuTex` GPU Pause & 4-Tab Controls/Help Command Deck).

| Station / Audit Target | Binary / Path | Port / Surface | Unit Tests | Stress Vectors | Hardware Status on `garlock00` (`RTX 3050 6GB`) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **00. `OmegaLabLauncher`** | `OmegaLabLauncher.exe` | `:19800` + WinForms Deck | `10/10` (`00_core_rust_audit`) | `8/8 PASS` (`255,398` trials) | Live (`18.1 MB` CLI RAM) — **Unify Tiles 16 & 17 Here** |
| **01–14. Core R&D Stations** | `01_..14_\Omega*.exe` | `:19777..:19794` (`:9778` WB) | `9/9` (`14_omega_braid_re`) | All `PASS` (`8/8`, `10/10`, `18/18`) | Live & regression-verified |
| **15. `OmegaEngine` 3D** | `15_omega_engine\OmegaEngine.exe` | `:19795` + WinForms/D3D11 | `23/23` (`3` `#![no_std]` crates) | `46/46 PASS` (`6,255,786` trials) | Live (`636 KB` `.exe`, `1.14 MB` trimmed RAM) |
| **16. `OmegaGlyph` Studio** | `16_omega_glyph\OmegaGlyph.exe` | `:19796` (`serve --port 19796`) | `7/7` (`omega_glyph`) | `38/38 PASS` (`1,963,882` trials) | Live (`1,379.5 KB` `.exe`, RTX Pass 1+2 verified) |
| **17. `OmegaGame` Engine** | `17_omega_game\OmegaGame.exe` | Native Win32+D3D11 (`0` HTTP) | `16/16` (`omega_game`) | `40/40 PASS` (`490,912` trials) | Live (`60 FPS` VSync locked, Xbox XInput verified) |

## 2. Antigravity IDE Execution Checklist — Unifying Stations 16 & 17 into `00_launcher` (`:19800`)

`Build-OmegaLabs.ps1` **already** compiles, unit-tests (`65/65`), and stress-audits (`15/15` stations) both `16_omega_glyph\OmegaGlyph.exe` and `17_omega_game\OmegaGame.exe`. Antigravity IDE only needs to wire the two station cards, icons, health/process probes, and manual entries into the C# 5.0 root launcher files:

1. **Procedural `.ico` Assets (`OmegaLabLauncher.cs` -> `--make-icons`)**:
   - Extend the icon generator in `OmegaLabLauncher.cs` so `OmegaLabLauncher.exe --make-icons` emits:
     - `icons\omega_glyph.ico` (electric cyan/magenta `2x4` Braille matrix glyph emblem).
     - `icons\omega_game.ico` (cyber-gold 3D crosshair + prism reticle emblem).
   - Note: `OmegaGame.exe` and `OmegaGlyph.exe` are pure zero-crate Rust PE32+ binaries (`cargo build --release`), so their `.ico` files are consumed by the `OmegaLabLauncher` deck cards and tray menu (do not pass `/win32icon:` to `cargo`).

2. **Station 16 Card & `:19796` Lifecycle (`OmegaLabLauncher.cs` + `OmegaUnifiedChaosAndConfigDialog.cs`)**:
   - **Executable**: `Path.Combine(repoRoot, @"16_omega_glyph\OmegaGlyph.exe")`
   - **Working Directory**: `Path.Combine(repoRoot, "16_omega_glyph")`
   - **Launch Arguments**: `serve --port 19796` (launches headless/minimized HTTP + DirectCompute studio server, then opens `http://127.0.0.1:19796` once `/api/status` responds HTTP `200`).
   - **Health Probe**: `GET http://127.0.0.1:19796/api/status` (returns JSON with `version: "2.9.0"`, `archetypes: 128`, `gpu_adapter`, `pass1_ok`, `pass2_ok`).
   - **Headless Audit Action**: `OmegaGlyph.exe --stress-test` (assert exit code `0` and stdout substring `38/38 PASS`).

3. **Station 17 Card & Zero-HTTP Process Lifecycle (`OmegaLabLauncher.cs`)**:
   - **Critical Architectural Constraint**: Station 17 (`OmegaGame.exe`) intentionally binds **zero HTTP ports** (`Pure Native Win32 + D3D11 SwapChain + XInput`). Never probe an HTTP port for Station 17; track live status via `Process.GetProcessesByName("OmegaGame")`!
   - **Executable**: `Path.Combine(repoRoot, @"17_omega_game\OmegaGame.exe")`
   - **Working Directory**: `Path.Combine(repoRoot, "17_omega_game")` (required so `assets\*.obj`, `levels\*.omlvl`, `shader_cache\*.dxbc`, and `exports\*.png` resolve relative to `17_omega_game\`).
   - **Deck Card Quick-Action Buttons**:
     - **`Launch Game` (Default)**: `OmegaGame.exe` (Play Mode with instant `Esc` / Xbox `Start` Pause & 4-Tab Controls Deck).
     - **`3-Stage Campaign`**: `OmegaGame.exe --campaign` (starts `levels\campaign_1_citadel.omlvl` -> `campaign_2_molten_core.omlvl` -> `campaign_3_dyson_overlord.omlvl`).
     - **`3D Forge Editor`**: `OmegaGame.exe --editor` (launches straight into 6DoF `Tab` / Xbox `View` 3D Forge World Editor).
   - **Headless Audit Action**: `OmegaGame.exe --stress-test` (assert exit code `0` and stdout substring `40/40 PASS`).

4. **In-App Manual & Portable Bundle Sync (`OmegaLabManualDialog.cs` & `Package-ReleaseBundle.ps1`)**:
   - Add Station 16 (`OmegaGlyph v2.9.0` `:19796`) and Station 17 (`OmegaGame v1.0.0` Native Win32+D3D11+XInput) sections to `OmegaLabManualDialog.cs`.
   - Ensure `Package-ReleaseBundle.ps1` includes `16_omega_glyph\OmegaGlyph.exe`, `17_omega_game\OmegaGame.exe`, `17_omega_game\assets\*.obj`, and `17_omega_game\levels\*.omlvl` in `Omega_Standalone_Labs_v5.0.0_win-x64_Prebuilt.zip` + `SHA256SUMS.txt`.

5. **C# 5.0 & PowerShell 5.1 Guardrails**:
   - `OmegaLabLauncher.cs` compiles with Windows built-in `.NET Framework 4.x` `csc.exe` (**C# 5.0 syntax only**: no `$"..."` string interpolation, no `?.` null-conditional operators, no `nameof(...)`, no `out var`, and no C# 7 tuple syntax).
   - All `.ps1` scripts must remain strict 7-bit ASCII (`< 0x80`), zero backticks, zero `#Requires`, and CRLF line endings.

## 3. Station 17 (`17_omega_game` `v1.0.0`) Module Map for Post-Handoff Game Engine Evolution

All 10 zero-crate Rust modules in `17_omega_game\src\` are structured for rapid post-`v1.0.0` expansion:

| Module | Responsibility & Clean Extension Hooks |
| :--- | :--- |
| `src/math3d.rs` | `Vec3`, `Mat4` (`perspective_lh_zo`), `Ray3`, `Aabb3`, analytic SDF primitives, `smin_poly` / `smax_sub` smooth CSG. |
| `src/sdf_csg_world.rs` | 3 analytic 3D SDF arenas + 256-slot `CsgBrush` buffer with exact O(1) Chebyshev skip bounds + shared `HLSL_SDF_CSG_WORLD`. |
| `src/obj_mesh_bvh.rs` | Wavefront `.OBJ` parser/exporter (`assets\custom.obj` auto-loader), 32-byte stackless SAH `BvhNode32` ray/sphere collider, zero-alloc `2048x64` `RGBA32F` vertex-pull packer. |
| `src/physics_boomer.rs` | `120 Hz` fixed-timestep capsule controller, Quake air-strafe + auto-bhop, 2-charge dash, 3D SDF+`.OBJ` pendulum grapple. |
| `src/combat_ecs_ai.rs` | 3-weapon arsenal (`1:RAIL`, `2:SHOT`, `3:CSG` 1-bounce grenade), 4 `.OBJ` Enemy AI FSMs (`Drone`, `Striker`, `Turret`, `Overlord`), projectiles, magnetic `150 HP` Overcharge crystals, Xbox aim magnetism & rumble events. |
| `src/editor_omlvl.rs` | In-window `Tab` / Xbox `View` 6DoF 3D Forge World Editor, 5 authoring tools, 3D RGB gizmo ray-picking & telekinetic drag, `0.5m..2.0m` grid snap, 64-step Undo/Redo, PIE snapshot, `.omlvl` v1 serializer/parser & `0.5s` live disk hot-reload. |
| `src/pause_and_campaign.rs` | `64x26` `MenuTex` GPU Pause & Tactical Command Deck, 4-Tab Controls & Engine Reference Manual, Mouse/KB/Xbox navigation, and 3-Stage `.omlvl` Campaign Director (`RANK S/A/B`). |
| `src/audio_winmm.rs` | Zero-crate `winmm.dll` `48,000 Hz` stereo double-buffered `waveOutWrite` mixer, 18 procedural 3D spatial SFX voices + adaptive darksynth BGM. |
| `src/win32_window.rs` | Raw `WM_INPUT` mouse + center-clipped cursor lock, `F11` borderless fullscreen, 4-port Xbox XInput hotplug, radial dual-zone stick curves & `XInputSetState` dual-motor rumble. |
| `src/d3d11_swapchain.rs` | Discrete-GPU DXGI adapter selector, Pass-0 `vs_5_0`/`ps_5_0` + `D32_FLOAT` `.OBJ` hardware rasterizer, Pass-1 `cs_5_0` `groupshared ActiveMask[8]` `firstbitlow` 256-CSG raymarcher + 3 viewmodels + 3D RGB gizmos + `MenuTex` modal, Pass-2 `F3` Braille-Glyph `cs_5_0`, SHA-256 `.dxbc` cache, and 1:1 CPU software verifier. |

## 4. One-Command Verification Gate After Launcher Unification

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File E:\Omega_standalone_developments\Build-OmegaLabs.ps1 -SkipLaunch -RunStressSuites
```

Expected clean exit (`$LASTEXITCODE -eq 0`): all **18** targets compiled, **65/65** zero-crate Rust unit tests green, and all **15** audited station stress suites green (`8/8` Deck `:19800`, `46/46` Station 15, `38/38` Station 16, and `40/40` Station 17 `OmegaGame v1.0.0`).
