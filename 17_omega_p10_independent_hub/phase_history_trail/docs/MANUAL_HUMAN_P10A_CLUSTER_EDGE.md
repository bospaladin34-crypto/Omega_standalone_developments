# Track 1 (P10-A): `omega_cluster_edge_p10 v1.0.0` \-- Pixel 10 AVF `ttyd` Operator & Architecture Manual

## 1. Executive Summary & Maintenance-Window Alignment

`omega_cluster_edge_p10` (**v1.0.0**, **40/40 bare-metal ARMv9 certification gates**) is the first zero-throwaway prototype built specifically for your **Google Pixel 10 (`frankel`, Android 18 Beta 1\)** AVF Debian `ttyd` environment (`Linux 6.12.96 aarch64`, `rustc 1.85.1`) while `garlock00` stays powered off awaiting its Lenovo OEM cooling fan repair (\~January 6, 2027).

- **100% Local Execution (`0` Host Keys, `0` Tailnet)**: Compiles natively inside `droid@debian:~$` with zero external Rust crates (`#![deny(warnings)]`), zero Python, and under `8 MB` RSS. Any Cloudflare check is strictly an optional, unauthenticated public read-only `GET` against `https://api.act-omega-net.dev/health` (`PUBLIC_READONLY_CF_HTTP=200`).  
- **Bit-Identical Math Parity with `OmegaClusterOps v3.0.0`**: Implements the exact same `F_65537` systematic \$8 \\times 4\$ Cauchy-MDS generator matrix (`70/70` inverted 4-shard L1d submatrices), `ER=EPR` 2-bit Bell syndrome delta teleportation, `1/8` RAID-1 Genesis anti-collapse lock (`Err(10)`, exit `17`), GeoLang `[1D:FREE]` vs. `[2D:CELL]` Hexagonal 2-Cell Homology (`0x47454f4c414e4731`), Extended Golay `[24, 12, 8]` (`2,325` syndromes), 5-lane Byzantine RRNS `[7, 11, 101, 241, 251]` (`7,777` dynamic range), and 16-node Majorana BFT (`b + c + 16 <= 2q`, `c = 0`, exit `15`).  
- **Direct January 6 Plug-In**: Includes a `Content-Length`\-framed HTTP/1.1 JSON-RPC 2.0 listener (`--serve-loopback` / `--serve-loopback-once` on `127.0.0.1`, port `18098`) ready to pair directly with **Application 3/4 `OmegaClusterOps v4.0.0` (`160/160` gates)** once `garlock00` returns.

## 2. Responsive Portrait (`49`\-Col Mobile) & Wide (`108`\-Col `2x2`) `ttyd` Layout

Because mobile `ttyd` in portrait orientation on the Pixel 10 renders \~`49` character columns per line (and \~`108+` columns in landscape or desktop browser tabs), `omega_cluster_edge_p10` inspects `TIOCGWINSZ` dynamically on every frame:

1. **Portrait Mobile Deck (`cols < 96`, verified zero-wrap at `49` cols)**:  
    - Displays a two-row **SGR Touchscreen Tap Bar** at the top (`[1:P1] [2:P2] [3:HX] [4:MD] [?G] [+H6] [2D]` and `[t:EP] [r:G0] [v:SH] [p:CF] [z:FX] [0:QUIT]`), followed by the active focused pane in full 6-row detail and live 1-line status summaries of the other 3 panes below.  
2. **Wide `2x2` Workbench (`cols >= 96`, or toggle manually with `l`)**:  
    - Renders all 4 panes simultaneously side-by-side (`Pane 1` Top-Left, `Pane 2` Top-Right, `Pane 3` Bottom-Left, `Pane 4` Bottom-Right).

## 3. Touchscreen & Single-Key Operator Reference

| Tap Target / Key | Subsystem | Exact Action Performed |
| ----- | ----- | ----- |
| **`[?G]`** or **`?`** / **`g`** | Pane 2 Guide | Opens **Pane 2 Mode 1** and cycles all 4 built-in manual pages (`PG 1/4 .. PG 4/4`). |
| **`[1:P1]..[4:MD]`** or **`1..4`** / **`Tab`** | Layout Focus | Focuses Pane 1, 2, 3, or 4 (in Portrait Deck or highlights active border in Wide `2x2`). |
| **`m`** | Pane 2 Console | Cycles `Mode 0 (Golay/RRNS)` \-\> `Mode 1 (Guide)` \-\> `Mode 2 (16N BFT)` \-\> `Mode 3 (Batch-1024 + CF-RO)`. |
| **`l`** | Layout Engine | Cycles `Auto (TIOCGWINSZ)` \-\> `Forced Portrait (49-col)` \-\> `Forced Wide 2x2 (108-col)`. |
| **`[+H6]`** or **`h`** / **`+`** | Pane 3 Hex Lab | Appends a closed 6-edge hexagon (`+E -> +NE -> +NW -> -W -> -SW -> -SE`) on the active noun. |
| **`[2D]`** or **`x`** | Pane 3 Homology | Toggles **`[1D:FREE]`** (Free-Group Reidemeister-II, pinned at `6`) vs. **`[2D:CELL]`** (`0` steps, `2-CELLS: 1`). |
| **`d, e, w, a, q, s`** | Pane 3 Steps | Appends manual axial steps `+E, +NE, +NW, -W, -SW, -SE`; **`n`** cycles Noun `N0..N3`; **`u`** Undo; **`c`** Clear. |
| **`[v:SH]`** or **`v`** | Pane 4 Vault | Cycles survivor masks (`0xFF -> 0xAA -> 0xC3 -> 0x07`); **`,` / `.` \+ `Space`** toggles individual shards `S0..S7`. |
| **`[t:EP]`** or **`t`** | Pane 4 `ER=EPR` | Teleports 16 sparse 2-bit Bell deltas onto mutable Stripe 12 (`0` diff words under any 4-of-8 mask). |
| **`[r:G0]`** or **`r`** | Pane 4 RAID-1 | Attempts an `ER=EPR` overwrite against immutable Genesis Stripe 0 \-\> fires **`ERR 10` RAID-1 BLOCK**. |
| **`j`** and **`b`** | Pane 2 BFT | Moves cursor across nodes `N0..N7` (**`j`**) and cycles `HONEST -> BYZANTINE -> AMNESIC` (**`b`**). |
| **`[`** / **`]`** and **`f`** | Pane 1 CoW Ring | Scrubs the 16-epoch `PageMerkle384` time-travel ring (**`[`** / **`]`**) and forks a CoW branch (**`f`**). |
| **`[p:CF]`** or **`p`** | Edge Telemetry | Probes local loopback (`8090`/`8091`) \+ unauthenticated public read-only Cloudflare health (`0` keys). |
| **`k`** | Binary Exports | Writes `exports/p10a_stripe12.holo136` (`1,088 B`), `p10a_golay.ark224` (`224 B`), and `p10a_bft.majwal16` (`64 B`). |
| **`[z:FX]`** or **`z`** | Auto-Healer | Restores `8/8` shards, resets `16/16` honest BFT nodes, clears Genesis alerts, and clears open hex knots. |
| **`[0:QUIT]`** or **`0`** / **`Esc`** | Clean Exit | Restores terminal state, mouse tracking, and alternate screen buffer cleanly. |

## 4. Four 30-Second Hands-On Pixel 10 `ttyd` Walkthroughs

1. **Walkthrough 1 \-- 1D Free-Group Pinning vs. 2D Hex-Cell Collapse**:  
    - Tap **`[3:HX]`** (or press **`3`**), then tap **`[+H6]`** (or press **`h`**): in **`[1D:FREE]`**, `RAW: 6 -> CANON: 6` with `WIND: +1`.  
    - Tap **`[2D]`** (or press **`x`**) to switch to **`[2D:CELL]`**: the 6-edge boundary contracts immediately to **`CANON: 0`** (`2-CELLS: 1`, `DIG: 47454F4C414E4731`). Tap **`[2D]`** again and the 6-edge loop reappears!  
2. **Walkthrough 2 \-- Live `ER=EPR` 2-Bit Delta Teleportation Under `4-of-8` Erasure**:  
    - Tap **`[4:MD]`** (or press **`4`**), tap **`[t:EP]`** (**`t`**) to teleport 16 sparse 2-bit deltas onto Stripe 12, then tap **`[v:SH]`** (**`v`**) to drop 4 of 8 shards (`MASK: 0xAA` or `0xC3`) \-- Cauchy L1d recovery stays at **`DIFF: 0`**.  
3. **Walkthrough 3 \-- Trigger the `1/8` RAID-1 Genesis Anti-Collapse Trap**:  
    - Tap **`[r:G0]`** (or press **`r`**) to target Genesis Stripe 0 (`0..7`). Watch the crimson **`TRAP: GENESIS RAID-1 0..7 BLOCKED ERR10!`** banner fire with zero bytes altered, then tap **`[z:FX]`** (**`z`**) to clear.  
4. **Walkthrough 4 \-- Public Read-Only Cloudflare Sync Check (`0` Keys)**:  
    - Tap **`[p:CF]`** (or press **`p`**) and focus Pane 1 (**`1`**): `LOOPBACK 8090:SLP 8091:SLP` stays undisturbed while `CF-RO` confirms `HTTP 200 READONLY_SYNCED` (or `OFFLINE_LOCAL_OK` when offline).

## 5. Headless CLI & Loopback JSON-RPC 2.0 Verification (`7/7` Checks)

Run the bundled POSIX self-test harness anytime inside `~/omega_p10_proto/track1_p10a_cluster_edge`:

```sh
sh ~/omega_p10_proto/track1_p10a_cluster_edge/test_p10a_headless.sh
```

