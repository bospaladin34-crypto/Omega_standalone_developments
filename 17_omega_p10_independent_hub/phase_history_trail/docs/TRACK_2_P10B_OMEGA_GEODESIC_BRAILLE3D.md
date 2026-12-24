# Track 2 (P10-B): omega_geodesic_p10_tui -- Station 25 Braille 3D Clifford Rotor Lab, C11 Lockstep SDK & ARMv9 Golden Receipt

- **Target Environment**: Google Pixel 10 (`frankel`) Android 18 Beta 1 AVF Linux `ttyd` Terminal (`aarch64-unknown-linux-gnu`)
- **Compilers & Footprint**: Native `rustc --edition 2021 -O -C target-cpu=native` + `gcc -std=c11 -O3 -Wall -Wextra -Werror` (`0` external crates, `0` floats on physics path, `< 10 MB` RSS)
- **Host Pause Window**: December 18, 2026 -- ~January 6, 2027
- **Direct January 6 Host Plug-In**: Pre-incubates **Application 4/4 `OmegaGeodesicLab.exe` (`04_omega_geodesic_lab`, `v1.0.0 -> v5.0.0`)** and produces the **real hardware Tensor G5 ARMv9 SHA-256 golden trajectory receipt** used to prove `0`-ULP `x86_64 == ARMv9` cross-ISA parity on `garlock00`!

## Core Subsystems

1. **60 FPS Sub-Character Unicode Braille (`2x4` Dots/Cell) 3D Geodesic Viewport**:
   - Interactive zero-float 3D projection of `Cl(3,0,1)` projective geometric algebra rigid-body motors, `Gauss (119, 120, 169)` ($m=12, n=5$) & `Yetzirah` 231-gate 3-shear reversible integer spherical rotors conserving $R^2 = 28,561$ (`0.000%` norm drift across 4,096+ steps), and Palmer Niven-exact Cayley rational RoPE trajectories.
   - Live keyboard controls in `ttyd` to step, orbit, inject shear impulses, and inspect exact integer invariants.

2. **`LightSTORM` Simplicial Hodge Gate & Predictive `Stomachion` MoE Router**:
   - Live sparse CSR boundary nilpotency verifier ($B_1 \cdot B_2 = 0$ across 256 closed 2-torus faces + orientation trap injector).
   - Biorthogonal Walsh-Hadamard-32 1-step MoE trajectory predictor + credit-balanced `[3, 3, 3, 3]` (`[256, 256, 256, 256]`) `StomachionMoeRouter` + Bresenham `Bjorklund E(5, 16)` DMA pulse visualizer.

3. **Standalone C11 `omega_clifford_lockstep_v1.h` Cross-Language Harness & Golden Cross-ISA Digest**:
   - Emits and tests the exact C11 120 Hz lockstep plugin header (`CliffordLockstepFrame64`) linking a `gcc -std=c11` runner against a `#![no_std]` Rust `cdylib` (`.so`) inside AVF.
   - Mints `golden_armv9_tensor_g5_geodesic4096.json` containing SHA-256 state hashes at frames `1`, `120`, `1024`, and `4096` for direct import into `OmegaGeodesicLab v1.0.0` on `garlock00`.
