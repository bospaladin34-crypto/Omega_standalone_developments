# Track 1 (P10-A): omega_cluster_edge_p10 -- ARM64 Cluster Edge TUI, 2D Hex-Cell Homology & Cloudflare/Tailnet Peer

- **Target Environment**: Google Pixel 10 (`frankel`) Android 18 Beta 1 AVF Linux `ttyd` Terminal (`aarch64-unknown-linux-gnu`)
- **Compiler & Footprint**: Native `rustc --edition 2021 -O -C target-cpu=native` (`#![deny(warnings)]`, `0` external crates, `0` Python, `< 12 MB` RSS)
- **Host Pause Window**: December 18, 2026 -- ~January 6, 2027 (while `garlock00` undergoes Lenovo OEM right cooling fan replacement)
- **Direct January 6 Host Plug-In**: Serves as the live remote ARM64 network responder for **Application 3/4 `OmegaClusterOps v4.0.0` (`160/160` gates)** on `garlock00`

## Core Subsystems

1. **4-Pane TrueColor ANSI Terminal Workbench + Unified 4-Page Built-In Manual (`?` / `Ctrl+G`)**:
   - **Pane 1**: Pixel 10 Tensor G5 (`S48..S63`) Edge Telemetry, 16-Epoch Copy-on-Write Time-Travel Ring, and Local `:8090` / `:8091` Health Monitor.
   - **Pane 2**: 4-Mode Console (`Mode 0` Golay `[24,12,8]` + 5-Lane RRNS Garner Healer, `Mode 1` 4-Page Built-In Guide, `Mode 2` 16-Node Majorana BFT Sculptor, `Mode 3` Cloudflare Edge `api.act-omega-net.dev` + Optional Tailnet Peer Probe).
   - **Pane 3**: Interactive GeoLang 1D Free-Group vs. 2D Hex-Cell Homology Lab (`[1D:FREE]` <-> `[2D:CELL]` + `[+HEX6]` closed hexagon builder) rendered in Unicode Braille/ASCII hex coordinates.
   - **Pane 4**: Interactive 8-Shard `F_65537` Cauchy-MDS Vault (`70/70` L1d subsets), `ER=EPR` 2-Bit Syndrome Delta Teleportation, and `1/8` RAID-1 Genesis Anti-Collapse Guard (`Err(10)`, CLI exit `17`).

2. **Zero-Secret Cloudflare & Tailnet Integration Contract**:
   - All URLs, peer addresses, and optional auth tokens are read strictly from runtime environment variables (`OMEGA_CF_EDGE_URL`, `OMEGA_CF_AUTH_HEADER`, `OMEGA_CF_TOKEN`, `OMEGA_TAILNET_PEER`) -- **0 hardcoded CGNAT IPs, 0 UUIDs, and 0 tokens in source files**.
   - Exposes a lightweight local JSON-RPC 2.0 / HTTP listener (`127.0.0.1:18098` or configurable bind) ready to pair directly with `OmegaClusterOps v4.0.0` on `garlock00` in January.

3. **Deliverables & Self-Tests**:
   - Single-paste POSIX `sh` installer (`deploy_p10a_cluster_edge.sh`, `< 48 KiB` paste-safe for Android 18 Beta 1 `ttyd`), `MANUAL_HUMAN_P10A.md`, `MANUAL_MACHINE_P10A.json`, 40/40 bare-metal ARMv9 certification gates, and signed JSON receipt (`receipt_p10a_cluster_edge.json`).
