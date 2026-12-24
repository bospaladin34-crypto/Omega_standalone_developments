# Track 3 (P10-C): `omega_nutuku_p10_guard v1.0.0` \-- Ring-0 `NuTuku-Kapporet` Sheaf Firewall & Tensor G5 `E8P12` KV Lab Manual

## 1. Mission & Tri-Track Completion (`3/3` Pixel 10 AVF Prototypes)

`omega_nutuku_p10_guard` (**v1.0.0**, **40/40 bare-metal ARMv9 certification gates**) completes the 3-track Pixel 10 (`frankel`, Android 18 Beta 1\) AVF prototype suite by porting **Incubator Station 18 (`T487 / CHAIN 501` Factored `E8P12` 36B KV)** and **Station 19 (`T488 / CHAIN 502` Ring-0 `NuTuku-Kapporet` Epistemic Sheaf Firewall & 128B `LucidLedger`)** natively onto your Tensor G5 ARMv9 cores.

- **Non-Destructive Local Design (`0` Host Keys, `0` Tailnet, `0` Floats)**: Leaves your sleeping `:8090` (`Mobile Gemma 4 E2B`) and `:8091` (`Accel RPC`) daemons completely undisturbed (`0 MB` idle overhead), automatically serving deterministic local Ring-0 completions when `:8090` is asleep while exposing a `Content-Length`\-framed OpenAI-compatible HTTP/1.1 proxy (`--serve-proxy` / `--serve-proxy-once` on `127.0.0.1` port `18090`).  
- **Live 7-Round `0xSero` `A1-B-A2` Silicon Benchmark on Tensor G5 (`Tab 2`)**: Measures real interleaved `A1 -> B -> A2` microsecond medians across `4,096` `128D` `E8Key128` (`36 B/tok`, `7.11x` smaller than FP16) keys using `16 KiB` L1d Factored `E8P12` sub-LUTs (`4,096/4,096` `0`\-ULP exact dot products), `OpKV` 64-bin \$O(1)\$ Fisher histogram bit-allocation, and `MatrioshkaFst4` zero-alloc SWAR prompt scanning--mirroring `bench_armv9_tensor_g5_e8p12_aba.json` straight to `/mnt/shared/Download/`.  
- **Responsive `49 x 16` Above-Gboard Mobile UX**: Matches Track 2's active-tab highlight (`>*1:FWL*<`), context-only Row 4 action buttons, Arrow/WASD/Space responsiveness, live Gboard custom prompt typing (`i`), and bottom `LAST:` plain-English confirmation bar.

## 2. One-Step Pixel 10 `/mnt/shared/Download` Launch Snippet

1. Download **`deploy_p10c_nutuku_e8p12_guard.sh`** to your Pixel 10 **Downloads** folder.  
2. Paste this case-insensitive launcher into `droid@debian:~$`:

```sh
cd "$HOME"
rm -rf "$HOME/omega_p10_proto/track3_p10c_nutuku_e8p12"
SRC=$(find /mnt/shared/Download -maxdepth 1 \( -iname '*p10c*' -o -iname '*nutuku*e8p12*' \) | head -n 1)
printf "FOUND: %s\n" "$SRC"
(tr -d '\r' < "$SRC"; printf "\n") > "$HOME/deploy_p10c_nutuku_e8p12_guard.sh"
sha256sum "$HOME/deploy_p10c_nutuku_e8p12_guard.sh"
sh "$HOME/deploy_p10c_nutuku_e8p12_guard.sh"
```

## 3. Thumb, Arrow-Toolbar & Live Gboard Controls

| Key / Tap Target | Tab | Exact Action Performed |
| ----- | ----- | ----- |
| **`<-` / `->`** or **`a` / `d`** | Tab 1 (`FWL`) | Cycles & evaluates 6 test prompts (Clean Admit, RAS 70%, Goodhart, Ring-0 Seal Bypass, Sheaf \$H^1 \\neq 0\$, p-Zombie \$\\Phi_4 \< 32\$). |
| **`[SPC:EVAL]`** or **`Space`** | Tab 1 / Tab 2 | Re-evaluates active prompt & appends a 128B `LucidLedger` record (`Tab 1`), or re-runs `A1-B-A2` (`Tab 2`). |
| **`[i:TYPE]`** or **`i`** | Tab 1 (`FWL`) | Enters **Live Custom Prompt Mode**\--type any sentence on Gboard and press **`Enter`** to audit & seal! |
| **`2`** then **`b`** | Tab 2 (`BNC`) | Opens the **Tensor G5 `E8P12` `A1-B-A2` Bar Chart** and runs a fresh 7-round benchmark (`k` exports JSON). |
| **`3`** then **`t`** / **`z`** | Tab 3 (`LDG`) | Opens the **128B `LucidLedger` Hash Chain**, injects a 1-bit disk tamper (`t`), and heals clean (`z`). |
| **`1` `2` `3` `4`** or **`Tab`** | Navigation | Switches between **`1:FWL`**, **`2:BNC`**, **`3:LDG`**, and **`4:?GD`** (`g` / `?` flips guide pages 1..4). |
| **`[0:QT]`** or **`0`** / **`Esc`** | Exit | Restores terminal state cleanly. |

