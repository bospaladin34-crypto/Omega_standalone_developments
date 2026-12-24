# Track 2 (P10-B): `omega_geodesic_p10_tui v1.0.0` \-- Station 25 Braille 3D Clifford Rotor & C11 Lockstep Manual

## 1. Mission & Zero-Throwaway Application 4 (`OmegaGeodesicLab`) Pre-Incubation

`omega_geodesic_p10_tui` (**v1.0.0**, **40/40 bare-metal ARMv9 certification gates** \+ **`gcc -std=c11` FFI verification**) brings **Incubator Station 25 (`T494 / CHAIN 508`)** to life inside your Pixel 10 (`frankel`) Android 18 Beta 1 AVF `droid@debian` terminal while pre-minting the exact **Tensor G5 ARMv9 4,096-frame SHA-256 golden trajectory receipt** (`golden_armv9_tensor_g5_geodesic4096.json`) for **Application 4/4 `OmegaGeodesicLab.exe`** when `garlock00` returns (\~January 6, 2027).

- **100% Zero-Float 3D Physics & Sub-Character Braille Projection (`G34` Verified)**: Zero `f32` and zero `f64` tokens exist anywhere in the crate. Every 3D rotation steps across the 20 exact Pythagorean lattice points \$x^2 \+ y^2 \= 169^2 \= 28,561\$ (`Gauss (119, 120, 169)` \+ reversible `Yetzirah` 3-shear integer twist) and projects into a `90 x 28` sub-pixel Unicode Braille (`2 x 4` dots/cell) canvas that fits completely above your Android on-screen keyboard (`49` cols \$\\times\$ `16` rows, zero line wrapping).  
- **Upgraded Mobile Navigation UX (From Your Track 1 Feedback)**:  
    1. **Boots directly onto the live 3D Braille Viewport (`>*1:3D*<`)** so you immediately see the 3D wireframe respond to your Arrow keys or `Space`.  
    2. **Highlighted Active-Tab Pill (`>*1:3D*<`) \+ Context-Only Row 4 Buttons**: Row 3 always highlights which of the 4 screens you are on, and Row 4 shows only the 4-5 clear actions for that specific tab.  
    3. **Live `LAST:` Plain-English Feedback Row**: Every key or touchscreen tap explains exactly what just changed right above the bottom border.  
- **Native `gcc -std=c11` \<-\> Rust `cdylib` (`omega_clifford_lockstep_v1.h`) Verification**: Compiles `libomega_clifford_lockstep_p10.so` and links `c11_lockstep_verify` (`gcc -std=c11 -O3 -Wall -Wextra -Werror`) against the exact 64-byte aligned `CliffordLockstepFrame64` C11 header, proving `R^2 = 28,561`, Kelvin vorticity circulation `== 0`, and identical `chain64` digests across C11 and Rust.

## 2. One-Step Pixel 10 `/mnt/shared/Download` Launch Snippet

1. Download **`deploy_p10b_geodesic_braille3d.sh`** to your Pixel 10 **Downloads** folder.  
2. Paste this case-insensitive launcher into `droid@debian:~$` (handles Title-Case/space-separated filenames automatically):

```sh
cd "$HOME"
rm -rf "$HOME/omega_p10_proto/track2_p10b_geodesic_braille3d"
SRC=$(find /mnt/shared/Download -maxdepth 1 -iname '*p10b*' -o -iname '*geodesic*braille*' | head -n 1)
printf "FOUND: %s\n" "$SRC"
(tr -d '\r' < "$SRC"; printf "\n") > "$HOME/deploy_p10b_geodesic_braille3d.sh"
sha256sum "$HOME/deploy_p10b_geodesic_braille3d.sh"
sh "$HOME/deploy_p10b_geodesic_braille3d.sh"
```

## 3. Thumb, Arrow-Toolbar & Touchscreen Controls

| Key / Tap Target | Tab | Exact Action Performed |
| ----- | ----- | ----- |
| **`<-` `->` `^` `v`** or **`a/d/w/x`** (or tap 3D canvas) | Tab 1 (`3D`) | Orbits 3D Yaw & Pitch by 1 exact `Gauss (119,120,169)` lattice step (`R^2 = 28,561`, `0` floats). |
| **`[SPC:SPIN]`** or **`Space`** | Tab 1 (`3D`) | Toggles continuous live **3D Auto-Spin** (`ON` / `OFF`). |
| **`[s:MESH]`** or **`s`** | Tab 1 (`3D`) | Cycles 4 integer 3D meshes: **`ICOS-30`** \-\> **`OCTA+GAUSS20`** \-\> **`CUBE-14`** \-\> **`TORUS-50`**. |
| **`[y:SH]`** or **`y`** | Tab 1 (`3D`) | Cycles reversible `Yetzirah` 3-shear Q8 twist (`0 -> +48 -> +96 -> -48 -> 0`). |
| **`b`** / **`l`** | Display | **`b`** toggles `2x4` Unicode Braille vs. 7-bit ASCII dots; **`l`** toggles Portrait (`49`) / Wide (`108`). |
| **`1` `2` `3` `4`** or **`Tab`** (or tap Row 3\) | Navigation | Switches between **`1:3D`**, **`2:HDG`** (Hodge), **`3:MOE`** (Stomachion/Golden), and **`4:?GD`** (Guide). |
| **`[t:TRAP42]`** or **`t`** | Tab 2 (`HDG`) | Flips orientation of Torus 2-Face `#42` \-\> catches \$B_1 \\cdot B_2 \\neq 0\$ coboundary tear (`z` heals). |
| **`[k:GOLDEN]`** or **`k`** | Tab 3 (`MOE`) | Re-mints `golden_armv9_tensor_g5_geodesic4096.json` and mirrors a copy to `/mnt/shared/Download/`. |
| **`?`** or **`g`** | Tab 4 (`?GD`) | Opens or advances the 4-Page Built-In Manual (`PG 1/4 .. PG 4/4`). |
| **`[0:QT]`** or **`0`** / **`Esc`** | Exit | Restores terminal state cleanly. |

