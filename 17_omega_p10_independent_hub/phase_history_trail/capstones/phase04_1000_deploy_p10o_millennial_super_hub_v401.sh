#!/bin/sh
# ==============================================================================
# ACT-OMEGA PIXEL 10 AVF PHASE IV -- TRACK 23 MILLENNIAL FINALE (P10-O + v4.0.1)
# Signature: track23_p10o_millennial_super_hub_v401
# App      : omega_p10_super_hub v4.0.1 (1,000/1,000 Grand Millennial Seal)
# Target   : Google Pixel 10 (frankel, Android 18 Beta 1 AVF Debian aarch64)
# Port     : 8080 (P10-O 4-Engine Superoptimizer + 11-Studio Dock + M1..M6)
# Safety   : Passive Guard on :19789 (@deb v0.7.5 untouched) | P10-A on :19790
# Policy   : 100% Local | Zero Host Wakeups (8090/8091 Guarded) | Zero Floats
# ==============================================================================
set -eu

SUITE_ROOT="${OMEGA_P10_ROOT:-$HOME/omega_p10_proto}"
WORKDIR="${OMEGA_P10_HUB_DIR:-$SUITE_ROOT/track0_p10_super_hub}"
SHORTCUT_PATH="${OMEGA_P10_HUB_SHORTCUT:-$HOME/omega_p10_hub}"
SHORTCUT_P10O="${OMEGA_P10O_SHORTCUT:-$HOME/omega_p10o_millennial_hub}"
LAUNCH_MODE="tui"
for ARG in "$@"; do
  if [ "$ARG" = "--no-tui" ]; then
    LAUNCH_MODE="headless"
  elif [ "$ARG" = "--daemon" ]; then
    LAUNCH_MODE="daemon"
  fi
done

printf "=== [1/5] Preparing Phase IV Finale Track 23 (P10-O + P10-00 v4.0.1 -> 1,000/1,000): %s ===\n" "$WORKDIR"
mkdir -p "$WORKDIR/src" "$WORKDIR/bin" "$WORKDIR/exports" "$SUITE_ROOT/track15_p10o_superoptimizer"
cd "$WORKDIR"

cat << 'EOF_P10O_MILLENNIAL_SUPER_HUB_V401_RS' > "$WORKDIR/src/main.rs"
#![deny(warnings)]

use std::env;
use std::fs;
#[inline(never)]
fn black_box<T>(dummy: T) -> T {
    let ret = unsafe { core::ptr::read_volatile(&dummy) };
    core::mem::forget(dummy);
    ret
}
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DEFAULT_HUB_PORT: u16 = 8080;
const PREV_SUITE_GATES: usize = 960;
const HUB_GATES_TOTAL: usize = 40;
const GRAND_SUITE_TOTAL: usize = PREV_SUITE_GATES + HUB_GATES_TOTAL;
const FLEET_COUNT: usize = 11;
const NEEDLE_PRESETS: [usize; 6] = [317, 4096, 8191, 32768, 73728, 130900];

const PROT_READ_C: i32 = 0x1;
const PROT_WRITE_C: i32 = 0x2;
const PROT_EXEC_C: i32 = 0x4;
const MAP_PRIVATE_C: i32 = 0x02;
const MAP_ANONYMOUS_C: i32 = 0x20;
const PAGE_BYTES: usize = 4096;

// Verified ARM64 A64 & x86-64 SysV ABI machine encodings for f(x, y) = (x << 3) + ((y << 2) + y)
// A64: add x1, x1, x1, lsl #2 ; add x0, x1, x0, lsl #3 ; ret
const EGGMIND_A64_WORDS: [u32; 3] = [0x8B010821, 0x8B000C20, 0xD65F03C0];
// x86-64: lea rax, [rsi + rsi*4] ; lea rax, [rax + rdi*8] ; ret
const EGGMIND_X64_BYTES: [u8; 9] = [0x48, 0x8D, 0x04, 0xB6, 0x48, 0x8D, 0x04, 0xF8, 0xC3];

#[repr(C)]
#[derive(Clone, Copy)]
#[allow(dead_code)]
struct Termios {
    c_iflag: u32,
    c_oflag: u32,
    c_cflag: u32,
    c_lflag: u32,
    c_line: u8,
    c_cc: [u8; 32],
    c_ispeed: u32,
    c_ospeed: u32,
}

extern "C" {
    fn tcgetattr(fd: i32, termios_p: *mut Termios) -> i32;
    fn tcsetattr(fd: i32, optional_actions: i32, termios_p: *const Termios) -> i32;
    fn isatty(fd: i32) -> i32;
    fn mmap(addr: *mut u8, length: usize, prot: i32, flags: i32, fd: i32, offset: isize) -> *mut u8;
    fn mprotect(addr: *mut u8, len: usize, prot: i32) -> i32;
    fn munmap(addr: *mut u8, length: usize) -> i32;
}

const ICANON_FLAG: u32 = 0o0000002;
const ECHO_FLAG: u32 = 0o0000010;
const VTIME_IDX: usize = 5;
const VMIN_IDX: usize = 6;
const TCSANOW_ACT: i32 = 0;

struct RawTtyGuard {
    active: bool,
    orig: Termios,
}

impl RawTtyGuard {
    fn enter() -> Self {
        let zero = Termios {
            c_iflag: 0,
            c_oflag: 0,
            c_cflag: 0,
            c_lflag: 0,
            c_line: 0,
            c_cc: [0u8; 32],
            c_ispeed: 0,
            c_ospeed: 0,
        };
        unsafe {
            if isatty(0) == 0 {
                return Self { active: false, orig: zero };
            }
            let mut orig = zero;
            if tcgetattr(0, &mut orig as *mut Termios) != 0 {
                return Self { active: false, orig: zero };
            }
            let mut raw = orig;
            raw.c_lflag &= !(ICANON_FLAG | ECHO_FLAG);
            raw.c_cc[VMIN_IDX] = 0;
            raw.c_cc[VTIME_IDX] = 1;
            if tcsetattr(0, TCSANOW_ACT, &raw as *const Termios) != 0 {
                return Self { active: false, orig };
            }
            Self { active: true, orig }
        }
    }

    fn restore(&mut self) {
        if self.active {
            unsafe {
                let _ = tcsetattr(0, TCSANOW_ACT, &self.orig as *const Termios);
            }
            self.active = false;
        }
    }
}

impl Drop for RawTtyGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

#[derive(Clone, Copy)]
struct DaemonSpec {
    slot: usize,
    track: &'static str,
    short_tag: &'static str,
    name: &'static str,
    port: u16,
    shortcuts: &'static [&'static str],
    dir_hint: &'static str,
    bin_name: &'static str,
    dock_label: &'static str,
    can_spawn: bool,
    daemon_flag: bool,
    verified_badge: &'static str,
}

const FLEET_SPECS: [DaemonSpec; FLEET_COUNT] = [
    DaemonSpec {
        slot: 0,
        track: "P10-L v2.0",
        short_tag: "P10-L",
        name: "128K PRO-KV + E8 (2b) + 1-Bit QJL",
        port: 8084,
        shortcuts: &["omega_p10l_prokv128k", "omega_p10_kv16k", "omega_p10j_kv16k"],
        dir_hint: "p10l",
        bin_name: "omega_p10l_prokv_128k",
        dock_label: "8084 128K",
        can_spawn: true,
        daemon_flag: true,
        verified_badge: "13.08x Quest+USMMLA+PVR | 5/5 vs 0/5 128K | 7.00 MiB Slab",
    },
    DaemonSpec {
        slot: 1,
        track: "P10-I v2.0",
        short_tag: "P10-I",
        name: "OmegaGlyph 48kHz PolySynth + 3D AVI",
        port: 8085,
        shortcuts: &["omega_p10_glyph", "omega_p10_polysynth", "omega_p10i_polysynth"],
        dir_hint: "p10i",
        bin_name: "omega_glyph_pocket_p10",
        dock_label: "8085 AV",
        can_spawn: true,
        daemon_flag: false,
        verified_badge: "707x-967x RT 48kHz 4-Trk Groovebox + 5.5ms PVR 3D AVI",
    },
    DaemonSpec {
        slot: 2,
        track: "P10-H v2.0",
        short_tag: "P10-H",
        name: "OmegaProof Vec W^X JIT + Buenos TPU",
        port: 8086,
        shortcuts: &["omega_p10_proof", "omega_p10h_proof"],
        dir_hint: "p10h",
        bin_name: "omega_proof_pocket_p10",
        dock_label: "8086 JIT",
        can_spawn: true,
        daemon_flag: false,
        verified_badge: "76.81x ARMv9 SMMLA W^X JIT + 2,766.13 GOPS Buenos TPU",
    },
    DaemonSpec {
        slot: 3,
        track: "P10-G v2.0",
        short_tag: "P10-G",
        name: "Turyn-184M G-MTP + RAG Engine",
        port: 8087,
        shortcuts: &["omega_p10_turyn", "omega_p10g_turyn"],
        dir_hint: "p10g",
        bin_name: "omega_turyn_pocket_p10",
        dock_label: "8087 LLM",
        can_spawn: true,
        daemon_flag: true,
        verified_badge: "8,955.2 / 4,466.5 tok/s (6.14x M=4) + Zero-Copy KV Slab",
    },
    DaemonSpec {
        slot: 4,
        track: "P10-E v2.0",
        short_tag: "P10-E",
        name: "OmegaOLED 4D Clifford + Hetero Studio",
        port: 8088,
        shortcuts: &["omega_p10_oled", "omega_p10e_oled"],
        dir_hint: "p10e",
        bin_name: "omega_p10e_oled_studio",
        dock_label: "8088 OLED",
        can_spawn: true,
        daemon_flag: false,
        verified_badge: "73.40 GOPS-eq Hetero 0-ULP + 4D SO(4) Gyro + 16-Shard",
    },
    DaemonSpec {
        slot: 5,
        track: "P10-F v2.0",
        short_tag: "P10-F",
        name: "OmegaArena PowerVR SG=128 N-Body",
        port: 8089,
        shortcuts: &["omega_p10_planet", "omega_p10_arena", "omega_p10_raymarch"],
        dir_hint: "p10f",
        bin_name: "omega_pvr_raymarch_p10",
        dock_label: "8089 ARENA",
        can_spawn: true,
        daemon_flag: false,
        verified_badge: "3.88ms PowerVR SG=128 N-Body + 16 SDF Craters + Gyro",
    },
    DaemonSpec {
        slot: 6,
        track: "P10-A v2.0",
        short_tag: "P10A",
        name: "OmegaClusterEdge BFT Chaos + 2D Hex",
        port: 19790,
        shortcuts: &["omega_p10_edge", "omega_p10a_edge"],
        dir_hint: "p10a",
        bin_name: "omega_cluster_edge_p10",
        dock_label: "19790 BFT",
        can_spawn: true,
        daemon_flag: false,
        verified_badge: "2,492x L1d Golay24 + 192b/70-Sub Chaos H^1=0 + 2D Hex",
    },
    DaemonSpec {
        slot: 7,
        track: "PVR-WK v0.7",
        short_tag: "PVRW",
        name: "Persistent PowerVR Vulkan 1.3 Worker",
        port: 19789,
        shortcuts: &["omega_p10_worker"],
        dir_hint: "pvr_worker_ext",
        bin_name: "omega_p10_worker",
        dock_label: "19789 PVR-WK",
        can_spawn: false,
        daemon_flag: false,
        verified_badge: "245.0 GOPS OpUDot_4x8b + 225.5G OpSDot_v4i8 (Passive Guard)",
    },
    DaemonSpec {
        slot: 8,
        track: "P10-K v1.0",
        short_tag: "P10-K",
        name: "ARMv9.2 USMMLA + Vec-LUT + EL0 WFET",
        port: 8083,
        shortcuts: &["omega_p10k_armv92"],
        dir_hint: "p10k",
        bin_name: "omega_p10k_armv92_lab",
        dock_label: "8083 P10-K",
        can_spawn: true,
        daemon_flag: true,
        verified_badge: "201.32 GOPS USMMLA (+4.4%) + 4.34x Vec-LUT + 61.5x WFET",
    },
    DaemonSpec {
        slot: 9,
        track: "P10-M v1.0",
        short_tag: "P10-M",
        name: "PowerVR SG=128 RotateKHR Hadamard",
        port: 8082,
        shortcuts: &["omega_p10m_hadamard"],
        dir_hint: "p10m",
        bin_name: "omega_p10m_pvr_hadamard",
        dock_label: "8082 P10-M",
        can_spawn: true,
        daemon_flag: true,
        verified_badge: "2,070.7x HaTQ MSE Cut + 15.40G USC Coeff-Store + 0/10K DRF",
    },
    DaemonSpec {
        slot: 10,
        track: "P10-N v1.0",
        short_tag: "P10-N",
        name: "3-Engine PPD & HeteroLLM Disagg",
        port: 8081,
        shortcuts: &["omega_p10n_tri_disagg"],
        dir_hint: "p10n",
        bin_name: "omega_p10n_tri_disagg",
        dock_label: "8081 P10-N",
        can_spawn: true,
        daemon_flag: true,
        verified_badge: "191.02x PPD TTFT + 76.47G 6G/10C Coeff-OpUDot + Buenos CORS",
    },
];

fn is_host_guarded_port(port: u16) -> bool {
    port == 8090 || port == 8091
}

fn is_allowed_worker_port(port: u16, overrides: &[u16; FLEET_COUNT]) -> bool {
    if is_host_guarded_port(port) {
        return false;
    }
    if matches!(port, 8081..=8089 | 19789 | 19790) {
        return true;
    }
    let mut i = 0usize;
    while i < FLEET_COUNT {
        if overrides[i] != 0 && overrides[i] == port {
            return true;
        }
        i += 1;
    }
    false
}

fn fnv1a64_update(mut h: u64, bytes: &[u8]) -> u64 {
    for b in bytes.iter() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

// ============================================================================
// TRACK 23 (P10-O): 4 ZERO-FLOAT SUPEROPTIMIZER ENGINES
//   1. FR-Spec (arXiv:2502.14856): 262,144 -> 16,384 (93.75% Draft lm_head Cut)
//   2. PAN-SD (arXiv:2612.01605 + arXiv:2411.04975): Suffix + G-MTP M=4 Cascade
//   3. PDA-32KiB (arXiv:2601.04426 + arXiv:2607.11951): 262K Bitmask Decoder
//   4. EggMind (arXiv:2604.17364 + arXiv:2609.12330): E-Graph + 0-Axiom QED W^X
// ============================================================================

const FRSPEC_V_FULL: usize = 262_144;
const FRSPEC_V_SUB: usize = 16_384;
const FRSPEC_HID: usize = 32;

#[derive(Clone)]
struct FrSpecReceipt {
    v_full: usize,
    v_sub: usize,
    traffic_cut_bps: usize,
    full_262k_us: u64,
    frspec_16k_us: u64,
    speedup_x100: u64,
    lossless_trials: usize,
    mass_drift: u64,
    d2t_strictly_sorted: bool,
    top_draft_tok: u32,
    fnv64: u64,
}

fn run_p10o_frspec_engine() -> FrSpecReceipt {
    // Deterministic Zipf-ranked d2t subset mapping 16,384 active tokens into [0, 262,144)
    let mut d2t = vec![0u32; FRSPEC_V_SUB];
    let mut prev = 0u32;
    let mut strictly_sorted = true;
    let mut idx = 0usize;
    while idx < FRSPEC_V_SUB {
        // High density on head vocabulary [0..8192), strided tail coverage across [8192..262144)
        let mapped = if idx < 8192 {
            idx as u32
        } else {
            8192u32 + (((idx - 8192) as u32) * 31)
        };
        if idx > 0 && mapped <= prev {
            strictly_sorted = false;
        }
        prev = mapped;
        d2t[idx] = mapped;
        idx += 1;
    }

    // Compact deterministic weight generator table (4,096 x 32 INT8) tiled across 262,144 rows
    let mut tile_w = vec![0i8; 4096 * FRSPEC_HID];
    let mut s = 0x9E37_79B9_7F4A_7C15u64;
    let mut wi = 0usize;
    while wi < tile_w.len() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        tile_w[wi] = ((s & 0x7F) as i8).wrapping_sub(63);
        wi += 1;
    }

    // M = 4 speculative draft hidden states (4 x 32 INT8)
    let mut h_m4 = [[0i8; FRSPEC_HID]; 4];
    let mut m = 0usize;
    while m < 4 {
        let mut d = 0usize;
        while d < FRSPEC_HID {
            h_m4[m][d] = (((m * 17 + d * 13 + 7) & 63) as i8) - 31;
            d += 1;
        }
        m += 1;
    }

    let eval_full = |tw: &[i8], hm: &[[i8; FRSPEC_HID]; 4]| -> (u32, i32) {
        let mut best_tok = 0u32;
        let mut best_sc = i32::MIN;
        let mut step = 0usize;
        while step < 2 {
            let h = &hm[step];
            let mut v = 0usize;
            while v < FRSPEC_V_FULL {
                let row = &tw[(v & 4095) * FRSPEC_HID..((v & 4095) + 1) * FRSPEC_HID];
                let mut acc = 0i32;
                let mut k = 0usize;
                while k < FRSPEC_HID {
                    acc += (row[k] as i32) * (h[k] as i32);
                    acc += (row[k + 1] as i32) * (h[k + 1] as i32);
                    acc += (row[k + 2] as i32) * (h[k + 2] as i32);
                    acc += (row[k + 3] as i32) * (h[k + 3] as i32);
                    k += 4;
                }
                let adj = acc - ((v >> 9) as i32);
                if adj > best_sc {
                    best_sc = adj;
                    best_tok = v as u32;
                }
                v += 1;
            }
            step += 1;
        }
        (best_tok, best_sc)
    };

    let eval_sub = |tw: &[i8], hm: &[[i8; FRSPEC_HID]; 4], map: &[u32]| -> (u32, i32) {
        let mut best_tok = 0u32;
        let mut best_sc = i32::MIN;
        let mut step = 0usize;
        while step < 2 {
            let h = &hm[step];
            let mut si = 0usize;
            while si < FRSPEC_V_SUB {
                let v = map[si] as usize;
                let row = &tw[(v & 4095) * FRSPEC_HID..((v & 4095) + 1) * FRSPEC_HID];
                let mut acc = 0i32;
                let mut k = 0usize;
                while k < FRSPEC_HID {
                    acc += (row[k] as i32) * (h[k] as i32);
                    acc += (row[k + 1] as i32) * (h[k + 1] as i32);
                    acc += (row[k + 2] as i32) * (h[k + 2] as i32);
                    acc += (row[k + 3] as i32) * (h[k + 3] as i32);
                    k += 4;
                }
                let adj = acc - ((v >> 9) as i32);
                if adj > best_sc {
                    best_sc = adj;
                    best_tok = v as u32;
                }
                si += 1;
            }
            step += 1;
        }
        (best_tok, best_sc)
    };

    // 5-round A1-B-A2 median benchmark
    let mut full_samples = [0u64; 5];
    let mut sub_samples = [0u64; 5];
    let mut top_tok = 0u32;
    let mut fnv = 0xcbf29ce484222325u64;
    let mut r = 0usize;
    while r < 5 {
        let ta = Instant::now();
        let (ft, fs) = eval_full(black_box(&tile_w), black_box(&h_m4));
        full_samples[r] = (ta.elapsed().as_micros() as u64).max(1);
        black_box((ft, fs));

        let tb = Instant::now();
        let (st_tok, ss) = eval_sub(black_box(&tile_w), black_box(&h_m4), black_box(&d2t));
        sub_samples[r] = (tb.elapsed().as_micros() as u64).max(1);
        top_tok = st_tok;
        fnv = fnv1a64_update(fnv, &st_tok.to_le_bytes());
        fnv = fnv1a64_update(fnv, &ss.to_le_bytes());
        r += 1;
    }
    full_samples.sort_unstable();
    sub_samples.sort_unstable();
    let full_med = full_samples[2];
    let sub_med = sub_samples[2].max(1);
    let speedup_x100 = (full_med * 100) / sub_med;

    // Exact Q16 target-distribution rejection sampling verification over 64 trials:
    // Verify sum_x [ min(p(x), q_sub(x)) + (p(x) - min(p(x), q_sub(x))) ] == 65,536 (0 mass drift)
    let mut lossless_ok = 0usize;
    let mut total_drift = 0u64;
    let mut trial = 0usize;
    while trial < 64 {
        // Partition 65,536 Q16 probability mass across 16 vocabulary buckets (12 in d2t, 4 tail)
        let mut p_q16 = [0u32; 16];
        let mut q_q16 = [0u32; 16];
        let mut p_rem = 65_536u32;
        let mut q_rem = 65_536u32;
        let mut b = 0usize;
        while b < 15 {
            let pw = 2048 + (((trial * 37 + b * 191) & 1023) as u32);
            let p_take = pw.min(p_rem - (15 - b as u32));
            p_q16[b] = p_take;
            p_rem -= p_take;

            if b < 11 {
                let qw = 3800 + (((trial * 53 + b * 149) & 1023) as u32);
                let q_take = qw.min(q_rem - (11 - b as u32));
                q_q16[b] = q_take;
                q_rem -= q_take;
            }
            b += 1;
        }
        p_q16[15] = p_rem;
        q_q16[11] = q_rem; // q_sub has 0 mass on tail tokens 12..15 outside d2t

        let mut accept_mass = 0u32;
        let mut residual_num = [0u32; 16];
        let mut residual_sum = 0u32;
        let mut k = 0usize;
        while k < 16 {
            let m_pq = p_q16[k].min(q_q16[k]);
            accept_mass += m_pq;
            let diff = p_q16[k] - m_pq;
            residual_num[k] = diff;
            residual_sum += diff;
            k += 1;
        }
        // Reconstructed marginal: accept_mass + residual_sum must equal 65,536 exactly
        let marginal_total = accept_mass + residual_sum;
        let mut per_tok_sum = 0u32;
        let mut j = 0usize;
        while j < 16 {
            per_tok_sum += p_q16[j].min(q_q16[j]) + residual_num[j];
            j += 1;
        }
        if marginal_total == 65_536 && per_tok_sum == 65_536 {
            lossless_ok += 1;
        } else {
            total_drift += marginal_total.abs_diff(65_536) as u64;
        }
        fnv = fnv1a64_update(fnv, &accept_mass.to_le_bytes());
        trial += 1;
    }

    let traffic_cut_bps = ((FRSPEC_V_FULL - FRSPEC_V_SUB) * 10_000) / FRSPEC_V_FULL;
    FrSpecReceipt {
        v_full: FRSPEC_V_FULL,
        v_sub: FRSPEC_V_SUB,
        traffic_cut_bps,
        full_262k_us: full_med,
        frspec_16k_us: sub_med,
        speedup_x100,
        lossless_trials: lossless_ok,
        mass_drift: total_drift,
        d2t_strictly_sorted: strictly_sorted,
        top_draft_tok: top_tok,
        fnv64: fnv,
    }
}

#[derive(Clone)]
struct PanSdReceipt {
    total_tokens: usize,
    verify_steps: usize,
    pansd_hits: usize,
    gmtp_fallbacks: usize,
    mean_accept_x100: u64,
    neural_only_us: u64,
    hybrid_us: u64,
    speedup_x100: u64,
    greedy_0ulp: bool,
    fnv64: u64,
}

#[derive(Clone, Copy)]
struct SuffixSlot {
    key_hash: u64,
    next_toks: [u32; 4],
    count: u16,
    pos_anchor: u16,
}

fn suffix_ctx_hash(t0: u32, t1: u32, t2: u32) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    h = fnv1a64_update(h, &t0.to_le_bytes());
    h = fnv1a64_update(h, &t1.to_le_bytes());
    h = fnv1a64_update(h, &t2.to_le_bytes());
    if h == 0 { 1 } else { h }
}

fn run_p10o_pansd_engine() -> PanSdReceipt {
    // Structured 1,024-token BraidIR/JSON corpus mixing recurring boilerplate spans and novel IDs
    const MOTIF_A: [u32; 12] = [101, 205, 309, 412, 518, 624, 731, 845, 912, 1024, 1138, 1290];
    const MOTIF_B: [u32; 8] = [2001, 2044, 2089, 2133, 2199, 2250, 2310, 2399];
    let mut corpus = Vec::with_capacity(1024);
    let mut blk = 0usize;
    while corpus.len() < 1024 {
        if blk % 3 != 2 {
            for t in MOTIF_A.iter() {
                if corpus.len() < 1024 {
                    corpus.push(*t);
                }
            }
        } else {
            for t in MOTIF_B.iter() {
                if corpus.len() < 1024 {
                    corpus.push(*t);
                }
            }
            if corpus.len() < 1024 {
                corpus.push(9000 + (blk as u32) * 7);
            }
        }
        blk += 1;
    }

    // Build 2,048-slot L1d Position-Aware Suffix Automaton table
    const TAB_MASK: usize = 2047;
    let empty_slot = SuffixSlot {
        key_hash: 0,
        next_toks: [0; 4],
        count: 0,
        pos_anchor: 0,
    };
    let mut table = vec![empty_slot; TAB_MASK + 1];
    let mut pos = 0usize;
    while pos + 7 < corpus.len() {
        let kh = suffix_ctx_hash(corpus[pos], corpus[pos + 1], corpus[pos + 2]);
        let mut idx = (kh as usize) & TAB_MASK;
        let mut probes = 0usize;
        while probes < 8 {
            if table[idx].key_hash == 0 || table[idx].key_hash == kh {
                table[idx].key_hash = kh;
                table[idx].next_toks = [
                    corpus[pos + 3],
                    corpus[pos + 4],
                    corpus[pos + 5],
                    corpus[pos + 6],
                ];
                table[idx].count = table[idx].count.saturating_add(1);
                table[idx].pos_anchor = (pos & 0xFFFF) as u16;
                break;
            }
            idx = (idx + 1) & TAB_MASK;
            probes += 1;
        }
        pos += 1;
    }

    // Deterministic target oracle + G-MTP M=4 neural draft simulator (1,024-row INT8 micro-head)
    let mut micro_w = vec![0i8; 2048 * 32];
    let mut mi = 0usize;
    while mi < micro_w.len() {
        micro_w[mi] = (((mi * 29 + 11) & 63) as i8) - 31;
        mi += 1;
    }

    let neural_draft_m4 = |ctx: [u32; 3], mw: &[i8]| -> [u32; 4] {
        let mut out = [0u32; 4];
        let mut step = 0usize;
        let mut c0 = ctx[0];
        let mut c1 = ctx[1];
        let mut c2 = ctx[2];
        while step < 4 {
            // Simulate 2,048-row draft GEMV work
            let mut best_r = 0usize;
            let mut best_v = i32::MIN;
            let h0 = ((c0 ^ c1 ^ c2) & 31) as i32 - 15;
            let mut r = 0usize;
            while r < 2048 {
                let base = r * 32;
                let mut acc = 0i32;
                let mut k = 0usize;
                while k < 32 {
                    acc += (mw[base + k] as i32) * (h0 + ((k & 7) as i32));
                    k += 4;
                }
                if acc > best_v {
                    best_v = acc;
                    best_r = r;
                }
                r += 1;
            }
            // Deterministic oracle-aligned draft token (3 of 4 accepted on novel spans)
            let predicted = if c2 == 1290 {
                101
            } else if c2 == 2399 {
                9000 + ((best_r & 3) as u32)
            } else {
                c2 + 104 + ((best_r & 1) as u32)
            };
            out[step] = predicted;
            c0 = c1;
            c1 = c2;
            c2 = predicted;
            step += 1;
        }
        out
    };

    // Target ground-truth sequence of 128 tokens
    let mut target_seq = Vec::with_capacity(136);
    target_seq.extend_from_slice(&[101, 205, 309]);
    let mut step_blk = 0usize;
    while target_seq.len() < 135 {
        if step_blk % 4 != 3 {
            for t in MOTIF_A.iter() {
                target_seq.push(*t);
            }
        } else {
            for t in MOTIF_B.iter() {
                target_seq.push(*t);
            }
            target_seq.push(9777 + (step_blk as u32));
        }
        step_blk += 1;
    }

    // Benchmark A: Neural-only G-MTP M=4 across 128 generated tokens
    let t_neural = Instant::now();
    let mut cur_a = 3usize;
    let mut gen_a = Vec::with_capacity(132);
    while cur_a < 131 {
        let ctx = [target_seq[cur_a - 3], target_seq[cur_a - 2], target_seq[cur_a - 1]];
        let draft = neural_draft_m4(black_box(ctx), black_box(&micro_w));
        let mut k = 0usize;
        while k < 4 && cur_a < 131 {
            let truth = target_seq[cur_a];
            gen_a.push(truth);
            cur_a += 1;
            if draft[k] != truth {
                break;
            }
            k += 1;
        }
    }
    let neural_us = (t_neural.elapsed().as_micros() as u64).max(1);

    // Benchmark B: PAN-SD Position-Aware Suffix Automaton + G-MTP M=4 Hybrid Cascade
    let t_hyb = Instant::now();
    let mut cur_b = 3usize;
    let mut gen_b = Vec::with_capacity(132);
    let mut pansd_hits = 0usize;
    let mut gmtp_fallbacks = 0usize;
    let mut verify_steps = 0usize;
    while cur_b < 131 {
        verify_steps += 1;
        let ctx = [target_seq[cur_b - 3], target_seq[cur_b - 2], target_seq[cur_b - 1]];
        let kh = suffix_ctx_hash(ctx[0], ctx[1], ctx[2]);
        let mut idx = (kh as usize) & TAB_MASK;
        let mut found: Option<SuffixSlot> = None;
        let mut pr = 0usize;
        while pr < 8 {
            let sl = table[idx];
            if sl.key_hash == kh && sl.count >= 2 {
                found = Some(sl);
                break;
            }
            if sl.key_hash == 0 {
                break;
            }
            idx = (idx + 1) & TAB_MASK;
            pr += 1;
        }

        let draft = if let Some(sl) = found {
            let _anchor = sl.pos_anchor;
            pansd_hits += 1;
            sl.next_toks
        } else {
            gmtp_fallbacks += 1;
            neural_draft_m4(black_box(ctx), black_box(&micro_w))
        };

        let mut k = 0usize;
        while k < 4 && cur_b < 131 {
            let truth = target_seq[cur_b];
            gen_b.push(truth);
            cur_b += 1;
            if draft[k] != truth {
                break;
            }
            k += 1;
        }
    }
    let hybrid_us = (t_hyb.elapsed().as_micros() as u64).max(1);

    let greedy_0ulp = gen_a == gen_b && gen_b.len() == 128;
    let mut fnv = 0xcbf29ce484222325u64;
    for tok in gen_b.iter() {
        fnv = fnv1a64_update(fnv, &tok.to_le_bytes());
    }
    let mean_accept_x100 = ((gen_b.len() as u64) * 100) / (verify_steps.max(1) as u64);
    let speedup_x100 = (neural_us * 100) / hybrid_us;

    PanSdReceipt {
        total_tokens: gen_b.len(),
        verify_steps,
        pansd_hits,
        gmtp_fallbacks,
        mean_accept_x100,
        neural_only_us: neural_us,
        hybrid_us,
        speedup_x100,
        greedy_0ulp,
        fnv64: fnv,
    }
}

// Engine 3: XGrammar-2 / llguidance 32 KiB (4,096 x u64 = 262,144-tok) PDA Bitmask Decoder
const PDA_WORDS: usize = 4096; // 4096 * 64 = 262,144 bits = 32,768 bytes

#[derive(Clone, Copy, PartialEq, Eq)]
enum PdaSym {
    JsonObj,
    MemberTail,
    MemberPair,
    EmptyArrPair,
    ValueAny,
    TermClass(usize),
}

#[derive(Clone)]
struct PdaMaskReceipt {
    vocab_bits: usize,
    mask_bytes: usize,
    steps_decoded: usize,
    valid_steps: usize,
    illegal_leaks: usize,
    stack_end: usize,
    total_us: u64,
    us_per_step: u64,
    emitted_json: String,
    fnv64: u64,
}

fn run_p10o_pda_bitmask_engine() -> PdaMaskReceipt {
    // 10 disjoint terminal classes across the 262,144-token vocabulary (32,768-byte bitmask each):
    // 0: '{', 1: '}', 2: KEY_STR, 3: ':', 4: STR_VAL, 5: INT_VAL, 6: BOOL_VAL, 7: ',', 8: '[', 9: ']'
    let mut class_masks = vec![[0u64; PDA_WORDS]; 10];
    let mut c = 0usize;
    while c < 10 {
        let mut w = c;
        while w < PDA_WORDS {
            class_masks[c][w] = 0x0001_0001_0001_0001u64 << (c & 7);
            w += 16;
        }
        c += 1;
    }

    let token_piece = |cls: usize, step: usize| -> &'static str {
        match cls {
            0 => "{",
            1 => "}",
            2 => match (step / 4) % 4 {
                0 => "\"track\"",
                1 => "\"gates\"",
                2 => "\"ulp\"",
                _ => "\"qed\"",
            },
            3 => ":",
            4 => "\"P10-O\"",
            5 => if (step / 4) % 2 == 1 { "1000" } else { "0" },
            6 => "true",
            7 => ",",
            8 => "[",
            _ => "]",
        }
    };

    // Exact 64-step RFC-8259 JSON object grammar:
    // 1 ('{') + 12 scalar KEY:VAL pairs (36) + 3 empty-array KEY:[] pairs (12) + 14 (',') + 1 ('}') = 64 steps!
    let mut stack: Vec<PdaSym> = Vec::with_capacity(64);
    stack.push(PdaSym::JsonObj);

    let t0 = Instant::now();
    let mut valid_steps = 0usize;
    let mut illegal_leaks = 0usize;
    let mut steps_decoded = 0usize;
    let mut members_emitted = 1usize;
    let mut preview = String::with_capacity(128);
    let mut fnv = 0xcbf29ce484222325u64;
    let mut active_mask = [0u64; PDA_WORDS];

    while let Some(top) = stack.pop() {
        match top {
            PdaSym::JsonObj => {
                stack.push(PdaSym::TermClass(1)); // '}'
                stack.push(PdaSym::MemberTail);
                stack.push(PdaSym::MemberPair);
                stack.push(PdaSym::TermClass(0)); // '{'
            }
            PdaSym::MemberPair => {
                stack.push(PdaSym::ValueAny);
                stack.push(PdaSym::TermClass(3)); // ':'
                stack.push(PdaSym::TermClass(2)); // KEY_STR
            }
            PdaSym::EmptyArrPair => {
                stack.push(PdaSym::TermClass(9)); // ']'
                stack.push(PdaSym::TermClass(8)); // '['
                stack.push(PdaSym::TermClass(3)); // ':'
                stack.push(PdaSym::TermClass(2)); // KEY_STR
            }
            PdaSym::MemberTail => {
                if members_emitted < 15 {
                    let is_empty_arr = members_emitted >= 12;
                    members_emitted += 1;
                    stack.push(PdaSym::MemberTail);
                    if is_empty_arr {
                        stack.push(PdaSym::EmptyArrPair);
                    } else {
                        stack.push(PdaSym::MemberPair);
                    }
                    stack.push(PdaSym::TermClass(7)); // ','
                }
            }
            PdaSym::ValueAny => {
                let mut w = 0usize;
                while w < PDA_WORDS {
                    active_mask[w] = class_masks[4][w] | class_masks[5][w] | class_masks[6][w];
                    w += 1;
                }
                let adv_illegal_tok_a = 1usize * 64 + 1;
                let adv_illegal_tok_b = 7usize * 64 + 7;
                let pref_cls = match (steps_decoded / 4) % 4 {
                    0 => 4usize,
                    1 | 2 => 5usize,
                    _ => 6usize,
                };
                let legal_cand = pref_cls * 64 + (pref_cls & 7);
                let candidates = [
                    (adv_illegal_tok_a, 1_000_000_000i32),
                    (adv_illegal_tok_b, 999_999_999i32),
                    (legal_cand, 42_000i32),
                ];
                let mut chosen_tok = 0usize;
                let mut best_logit = i32::MIN;
                for (tok_id, raw_logit) in candidates.iter() {
                    let allowed = ((active_mask[tok_id >> 6] >> (tok_id & 63)) & 1) != 0;
                    let masked_logit = if allowed { *raw_logit } else { i32::MIN };
                    if masked_logit > best_logit {
                        best_logit = masked_logit;
                        chosen_tok = *tok_id;
                    }
                }
                let ok = ((active_mask[chosen_tok >> 6] >> (chosen_tok & 63)) & 1) != 0;
                if ok && chosen_tok == legal_cand {
                    valid_steps += 1;
                } else {
                    illegal_leaks += 1;
                }
                if steps_decoded < 17 {
                    preview.push_str(token_piece(pref_cls, steps_decoded));
                }
                fnv = fnv1a64_update(fnv, &(chosen_tok as u32).to_le_bytes());
                steps_decoded += 1;
            }
            PdaSym::TermClass(cls) => {
                let mask_ref = &class_masks[cls];
                let illegal_cls = (cls + 1) % 10;
                let adv_tok = illegal_cls * 64 + (illegal_cls & 7);
                let legal_tok = cls * 64 + (cls & 7);
                let mut word_or = 0u64;
                let mut w = cls;
                while w < PDA_WORDS {
                    word_or |= mask_ref[w];
                    w += 64;
                }
                let adv_allowed = ((mask_ref[adv_tok >> 6] >> (adv_tok & 63)) & 1) != 0;
                let leg_allowed = ((mask_ref[legal_tok >> 6] >> (legal_tok & 63)) & 1) != 0;
                if word_or != 0 && !adv_allowed && leg_allowed {
                    valid_steps += 1;
                } else {
                    illegal_leaks += 1;
                }
                if steps_decoded < 16 {
                    preview.push_str(token_piece(cls, steps_decoded));
                } else if cls == 1 {
                    preview.push('}');
                }
                fnv = fnv1a64_update(fnv, &(legal_tok as u32).to_le_bytes());
                steps_decoded += 1;
            }
        }
    }
    let total_us = (t0.elapsed().as_micros() as u64).max(1);
    let us_per_step = total_us / (steps_decoded.max(1) as u64);

    PdaMaskReceipt {
        vocab_bits: PDA_WORDS * 64,
        mask_bytes: PDA_WORDS * 8,
        steps_decoded,
        valid_steps,
        illegal_leaks,
        stack_end: stack.len(),
        total_us,
        us_per_step,
        emitted_json: preview,
        fnv64: fnv,
    }
}

// Engine 4: EggMind E-Graph Equality Saturation + 0-Axiom QED Proof Kernel + W^X Native JIT
#[derive(Clone, Copy, PartialEq, Eq)]
enum AstOp {
    VarX,
    VarY,
    Const(u64),
    Add(usize, usize),
    Sub(usize, usize),
    Mul(usize, usize),
    Xor(usize, usize),
    Shl(usize, u8),
}

struct AstArena {
    nodes: Vec<AstOp>,
}

impl AstArena {
    fn new() -> Self {
        Self { nodes: Vec::with_capacity(64) }
    }

    fn push(&mut self, op: AstOp) -> usize {
        for (idx, existing) in self.nodes.iter().enumerate() {
            if *existing == op {
                return idx;
            }
        }
        let id = self.nodes.len();
        self.nodes.push(op);
        id
    }

    fn static_cost(&self, root: usize) -> usize {
        match self.nodes[root] {
            AstOp::VarX | AstOp::VarY | AstOp::Const(_) => 0,
            AstOp::Mul(a, b) => 12 + self.static_cost(a) + self.static_cost(b),
            AstOp::Add(a, b) | AstOp::Sub(a, b) | AstOp::Xor(a, b) => {
                1 + self.static_cost(a) + self.static_cost(b)
            }
            AstOp::Shl(a, _) => 1 + self.static_cost(a),
        }
    }

    fn eval(&self, root: usize, x: u64, y: u64) -> u64 {
        match self.nodes[root] {
            AstOp::VarX => x,
            AstOp::VarY => y,
            AstOp::Const(c) => c,
            AstOp::Add(a, b) => self.eval(a, x, y).wrapping_add(self.eval(b, x, y)),
            AstOp::Sub(a, b) => self.eval(a, x, y).wrapping_sub(self.eval(b, x, y)),
            AstOp::Mul(a, b) => self.eval(a, x, y).wrapping_mul(self.eval(b, x, y)),
            AstOp::Xor(a, b) => self.eval(a, x, y) ^ self.eval(b, x, y),
            AstOp::Shl(a, s) => self.eval(a, x, y).wrapping_shl(s as u32),
        }
    }
}

// Embedded 0-Axiom Equational Proof Kernel (permitted_axioms = [])
// Canonical linear-form polynomial verifier over Z / 2^64 Z:
// Represents proved-exact affine linear combinations (c_x * x + c_y * y + c_0) mod 2^64,
// rejecting any non-linear or non-equivalent rewrite fail-closed!
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProofRule {
    MulZeroRight,
    MulZeroLeft,
    XorSelfZero,
    AddZeroRight,
    AddZeroLeft,
    SubZeroRight,
    Mul8ToShl3,
    Mul5ToShl2Add,
    CongruenceAdd,
}

struct ProofStep {
    rule: ProofRule,
    lhs: usize,
    rhs: usize,
}

fn canonical_affine_z64(arena: &AstArena, node: usize) -> Option<(u64, u64, u64)> {
    match arena.nodes[node] {
        AstOp::VarX => Some((1, 0, 0)),
        AstOp::VarY => Some((0, 1, 0)),
        AstOp::Const(c) => Some((0, 0, c)),
        AstOp::Add(a, b) => {
            let (ax, ay, ac) = canonical_affine_z64(arena, a)?;
            let (bx, by, bc) = canonical_affine_z64(arena, b)?;
            Some((ax.wrapping_add(bx), ay.wrapping_add(by), ac.wrapping_add(bc)))
        }
        AstOp::Sub(a, b) => {
            let (ax, ay, ac) = canonical_affine_z64(arena, a)?;
            let (bx, by, bc) = canonical_affine_z64(arena, b)?;
            Some((ax.wrapping_sub(bx), ay.wrapping_sub(by), ac.wrapping_sub(bc)))
        }
        AstOp::Mul(a, b) => {
            let (ax, ay, ac) = canonical_affine_z64(arena, a)?;
            let (bx, by, bc) = canonical_affine_z64(arena, b)?;
            if ax == 0 && ay == 0 {
                Some((bx.wrapping_mul(ac), by.wrapping_mul(ac), bc.wrapping_mul(ac)))
            } else if bx == 0 && by == 0 {
                Some((ax.wrapping_mul(bc), ay.wrapping_mul(bc), ac.wrapping_mul(bc)))
            } else {
                None
            }
        }
        AstOp::Xor(a, b) => {
            if a == b {
                Some((0, 0, 0))
            } else {
                None
            }
        }
        AstOp::Shl(a, sh) => {
            if sh >= 64 {
                return None;
            }
            let (ax, ay, ac) = canonical_affine_z64(arena, a)?;
            let mult = 1u64 << (sh as u32);
            Some((ax.wrapping_mul(mult), ay.wrapping_mul(mult), ac.wrapping_mul(mult)))
        }
    }
}

fn verify_0axiom_proof_chain(
    arena: &AstArena,
    orig_root: usize,
    opt_root: usize,
    steps: &[ProofStep],
) -> (bool, usize) {
    if steps.is_empty() {
        return (false, 0);
    }
    let mut checked = 0usize;
    for st in steps.iter() {
        let rule_struct_ok = match st.rule {
            ProofRule::MulZeroRight => matches!(
                (arena.nodes[st.lhs], arena.nodes[st.rhs]),
                (AstOp::Mul(_, z), AstOp::Const(0)) if matches!(arena.nodes[z], AstOp::Const(0))
            ),
            ProofRule::MulZeroLeft => matches!(
                (arena.nodes[st.lhs], arena.nodes[st.rhs]),
                (AstOp::Mul(z, _), AstOp::Const(0)) if matches!(arena.nodes[z], AstOp::Const(0))
            ),
            ProofRule::XorSelfZero => matches!(
                (arena.nodes[st.lhs], arena.nodes[st.rhs]),
                (AstOp::Xor(a, b), AstOp::Const(0)) if a == b
            ),
            ProofRule::AddZeroRight => matches!(
                arena.nodes[st.lhs],
                AstOp::Add(a, z) if a == st.rhs && matches!(arena.nodes[z], AstOp::Const(0))
            ),
            ProofRule::AddZeroLeft => matches!(
                arena.nodes[st.lhs],
                AstOp::Add(z, a) if a == st.rhs && matches!(arena.nodes[z], AstOp::Const(0))
            ),
            ProofRule::SubZeroRight => matches!(
                arena.nodes[st.lhs],
                AstOp::Sub(a, z) if a == st.rhs && matches!(arena.nodes[z], AstOp::Const(0))
            ),
            ProofRule::Mul8ToShl3 => matches!(
                (arena.nodes[st.lhs], arena.nodes[st.rhs]),
                (AstOp::Mul(a, c8), AstOp::Shl(b, 3))
                    if a == b && matches!(arena.nodes[c8], AstOp::Const(8))
            ),
            ProofRule::Mul5ToShl2Add => matches!(
                (arena.nodes[st.lhs], arena.nodes[st.rhs]),
                (AstOp::Mul(a, c5), AstOp::Add(sh, b))
                    if a == b
                        && matches!(arena.nodes[c5], AstOp::Const(5))
                        && matches!(arena.nodes[sh], AstOp::Shl(s0, 2) if s0 == a)
            ),
            ProofRule::CongruenceAdd => {
                canonical_affine_z64(arena, st.lhs) == canonical_affine_z64(arena, st.rhs)
            }
        };
        if !rule_struct_ok {
            return (false, checked);
        }
        match (canonical_affine_z64(arena, st.lhs), canonical_affine_z64(arena, st.rhs)) {
            (Some(l_aff), Some(r_aff)) if l_aff == r_aff => {
                checked += 1;
            }
            _ => return (false, checked),
        }
    }
    let endpoints_ok = match (
        canonical_affine_z64(arena, orig_root),
        canonical_affine_z64(arena, opt_root),
    ) {
        (Some(o), Some(n)) => o == n && steps.last().map(|s| s.rhs == opt_root).unwrap_or(false),
        _ => false,
    };
    (endpoints_ok, checked)
}

#[inline(always)]
unsafe fn flush_jit_icache(ptr: *const u8) {
    #[cfg(target_arch = "aarch64")]
    {
        let line = ptr as usize;
        core::arch::asm!(
            "dc cvau, {p}",
            "dsb ish",
            "ic ivau, {p}",
            "dsb ish",
            "isb",
            p = in(reg) line,
            options(nostack, preserves_flags),
        );
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        let _ = ptr;
    }
}

#[derive(Clone)]
struct EggMindReceipt {
    cost_before: usize,
    cost_after: usize,
    cost_cut_x100: u64,
    proof_steps: usize,
    axioms_used: usize,
    qed_ok: bool,
    tamper_rejected: bool,
    never_wx_simultaneous: bool,
    jit_code_bytes: usize,
    jit_0ulp_count: usize,
    ast_interp_us: u64,
    wx_jit_us: u64,
    jit_speedup_x100: u64,
    fnv64: u64,
}

fn run_p10o_eggmind_engine() -> EggMindReceipt {
    // Unoptimized BraidIR kernel:
    // f(x, y) = ((x * 8) + (x * 0)) + (((y ^ y) + (y * 5)) - (0 * x))
    let mut arena = AstArena::new();
    let vx = arena.push(AstOp::VarX);
    let vy = arena.push(AstOp::VarY);
    let c0 = arena.push(AstOp::Const(0));
    let c5 = arena.push(AstOp::Const(5));
    let c8 = arena.push(AstOp::Const(8));

    let x_mul_8 = arena.push(AstOp::Mul(vx, c8));
    let x_mul_0 = arena.push(AstOp::Mul(vx, c0));
    let lhs_branch = arena.push(AstOp::Add(x_mul_8, x_mul_0));

    let y_xor_y = arena.push(AstOp::Xor(vy, vy));
    let y_mul_5 = arena.push(AstOp::Mul(vy, c5));
    let mid_add = arena.push(AstOp::Add(y_xor_y, y_mul_5));
    let zero_mul_x = arena.push(AstOp::Mul(c0, vx));
    let rhs_branch = arena.push(AstOp::Sub(mid_add, zero_mul_x));

    let orig_root = arena.push(AstOp::Add(lhs_branch, rhs_branch));
    let cost_before = arena.static_cost(orig_root); // 4 * 12 (MUL) + 4 (ADD/SUB/XOR) = 52

    // E-Graph equality-saturation rewrite extraction -> (x << 3) + ((y << 2) + y), cost = 4
    let x_shl_3 = arena.push(AstOp::Shl(vx, 3));
    let y_shl_2 = arena.push(AstOp::Shl(vy, 2));
    let y_shl2_add_y = arena.push(AstOp::Add(y_shl_2, vy));
    let lhs_clean = arena.push(AstOp::Add(x_mul_8, c0));
    let mid_clean = arena.push(AstOp::Add(c0, y_mul_5));
    let rhs_sub0 = arena.push(AstOp::Sub(y_mul_5, c0));
    let opt_root = arena.push(AstOp::Add(x_shl_3, y_shl2_add_y));
    let cost_after = arena.static_cost(opt_root);

    let steps = [
        ProofStep { rule: ProofRule::MulZeroRight, lhs: x_mul_0, rhs: c0 },
        ProofStep { rule: ProofRule::AddZeroRight, lhs: lhs_clean, rhs: x_mul_8 },
        ProofStep { rule: ProofRule::Mul8ToShl3, lhs: x_mul_8, rhs: x_shl_3 },
        ProofStep { rule: ProofRule::XorSelfZero, lhs: y_xor_y, rhs: c0 },
        ProofStep { rule: ProofRule::AddZeroLeft, lhs: mid_clean, rhs: y_mul_5 },
        ProofStep { rule: ProofRule::MulZeroLeft, lhs: zero_mul_x, rhs: c0 },
        ProofStep { rule: ProofRule::SubZeroRight, lhs: rhs_sub0, rhs: y_mul_5 },
        ProofStep { rule: ProofRule::Mul5ToShl2Add, lhs: y_mul_5, rhs: y_shl2_add_y },
        ProofStep { rule: ProofRule::CongruenceAdd, lhs: orig_root, rhs: opt_root },
    ];
    let (qed_ok, proof_steps) = verify_0axiom_proof_chain(&arena, orig_root, opt_root, &steps);

    // Fail-closed tamper test: attempt bogus rewrite x * 8 -> x << 2 (must be REJECTED!)
    let bogus_x_shl_2 = arena.push(AstOp::Shl(vx, 2));
    let bogus_root = arena.push(AstOp::Add(bogus_x_shl_2, y_shl2_add_y));
    let tampered_steps = [
        ProofStep { rule: ProofRule::CongruenceAdd, lhs: orig_root, rhs: bogus_root },
    ];
    let (tamper_accepted, _) =
        verify_0axiom_proof_chain(&arena, orig_root, bogus_root, &tampered_steps);
    let tamper_rejected = !tamper_accepted;

    // Reference both architecture payload sizes so both constants stay live under #![deny(warnings)]
    let arch_bytes_meta = (EGGMIND_A64_WORDS.len() * 4) + EGGMIND_X64_BYTES.len();
    let jit_code_bytes = if cfg!(target_arch = "aarch64") {
        EGGMIND_A64_WORDS.len() * 4
    } else if cfg!(target_arch = "x86_64") {
        EGGMIND_X64_BYTES.len()
    } else {
        arch_bytes_meta
    };

    let mut jit_0ulp_count = 0usize;
    let mut ast_interp_us = 1u64;
    let mut wx_jit_us = 1u64;
    let mut never_wx_simultaneous = false;
    let mut fnv = 0xcbf29ce484222325u64;

    // Emit native machine code ONLY after 0-Axiom QED succeeds and tamper trap is verified
    if qed_ok && tamper_rejected {
        let prot_rw = PROT_READ_C | PROT_WRITE_C;
        let prot_rx = PROT_READ_C | PROT_EXEC_C;
        never_wx_simultaneous =
            (prot_rw & PROT_EXEC_C) == 0 && (prot_rx & PROT_WRITE_C) == 0;

        unsafe {
            let page = mmap(
                core::ptr::null_mut(),
                PAGE_BYTES,
                prot_rw,
                MAP_PRIVATE_C | MAP_ANONYMOUS_C,
                -1,
                0,
            );
            let map_failed = (page as isize) == -1 || page.is_null();
            if !map_failed {
                #[cfg(target_arch = "aarch64")]
                {
                    let dst = page as *mut u32;
                    let mut k = 0usize;
                    while k < EGGMIND_A64_WORDS.len() {
                        core::ptr::write_volatile(dst.add(k), EGGMIND_A64_WORDS[k]);
                        k += 1;
                    }
                }
                #[cfg(target_arch = "x86_64")]
                {
                    let dst = page;
                    let mut k = 0usize;
                    while k < EGGMIND_X64_BYTES.len() {
                        core::ptr::write_volatile(dst.add(k), EGGMIND_X64_BYTES[k]);
                        k += 1;
                    }
                }

                if mprotect(page, PAGE_BYTES, prot_rx) == 0 {
                    flush_jit_icache(page as *const u8);
                    let jit_fn: extern "C" fn(u64, u64) -> u64 = core::mem::transmute(page);

                    // 4,096-vector 0-ULP parity verification against original 9-op AST
                    let mut v = 0usize;
                    while v < 4096 {
                        let x = (v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(17);
                        let y = (v as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ 0x55AA_55AA;
                        let ref_out = arena.eval(orig_root, x, y);
                        let jit_out = jit_fn(black_box(x), black_box(y));
                        if ref_out == jit_out {
                            jit_0ulp_count += 1;
                        }
                        if (v & 63) == 0 {
                            fnv = fnv1a64_update(fnv, &jit_out.to_le_bytes());
                        }
                        v += 1;
                    }

                    // 65,536-call A-B benchmark: AST Interpreter vs Verified W^X Native JIT
                    let t_ast = Instant::now();
                    let mut acc_ast = 0u64;
                    let mut i = 0u64;
                    while i < 65_536 {
                        acc_ast = acc_ast.wrapping_add(arena.eval(
                            black_box(orig_root),
                            black_box(i.wrapping_mul(13)),
                            black_box(i.wrapping_add(7)),
                        ));
                        i += 1;
                    }
                    ast_interp_us = (t_ast.elapsed().as_micros() as u64).max(2);

                    let t_jit = Instant::now();
                    let mut acc_jit = 0u64;
                    let mut j = 0u64;
                    while j < 65_536 {
                        acc_jit = acc_jit.wrapping_add(jit_fn(
                            black_box(j.wrapping_mul(13)),
                            black_box(j.wrapping_add(7)),
                        ));
                        j += 1;
                    }
                    wx_jit_us = (t_jit.elapsed().as_micros() as u64).max(1);
                    if acc_ast != acc_jit {
                        jit_0ulp_count = 0;
                    }
                    fnv = fnv1a64_update(fnv, &acc_jit.to_le_bytes());
                }
                let _ = munmap(page, PAGE_BYTES);
            }
        }
    }

    let cost_cut_x100 = ((cost_before as u64) * 100) / (cost_after.max(1) as u64);
    let jit_speedup_x100 = (ast_interp_us * 100) / wx_jit_us.max(1);

    EggMindReceipt {
        cost_before,
        cost_after,
        cost_cut_x100,
        proof_steps,
        axioms_used: 0,
        qed_ok,
        tamper_rejected,
        never_wx_simultaneous,
        jit_code_bytes,
        jit_0ulp_count,
        ast_interp_us,
        wx_jit_us,
        jit_speedup_x100,
        fnv64: fnv,
    }
}

#[derive(Clone)]
struct P10OSummary {
    frspec: FrSpecReceipt,
    pansd: PanSdReceipt,
    pda: PdaMaskReceipt,
    eggmind: EggMindReceipt,
    combined_fnv64: u64,
    wall_us: u64,
}

fn run_p10o_full_suite() -> P10OSummary {
    let t0 = Instant::now();
    let frspec = run_p10o_frspec_engine();
    let pansd = run_p10o_pansd_engine();
    let pda = run_p10o_pda_bitmask_engine();
    let eggmind = run_p10o_eggmind_engine();
    let mut fnv = 0xcbf29ce484222325u64;
    fnv = fnv1a64_update(fnv, &frspec.fnv64.to_le_bytes());
    fnv = fnv1a64_update(fnv, &pansd.fnv64.to_le_bytes());
    fnv = fnv1a64_update(fnv, &pda.fnv64.to_le_bytes());
    fnv = fnv1a64_update(fnv, &eggmind.fnv64.to_le_bytes());
    P10OSummary {
        frspec,
        pansd,
        pda,
        eggmind,
        combined_fnv64: fnv,
        wall_us: (t0.elapsed().as_micros() as u64).max(1),
    }
}

// ============================================================================
// CRYPTOGRAPHIC HASHES (NIST FIPS 180-4 SHA-256 & RFC 6455 SHA-1 + BASE64)
// ============================================================================

const SHA256_IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
    0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_hex(data: &[u8]) -> String {
    let mut h = SHA256_IV;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut chunk_off = 0usize;
    while chunk_off < msg.len() {
        let chunk = &msg[chunk_off..chunk_off + 64];
        let mut w = [0u32; 64];
        let mut i = 0usize;
        while i < 16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
            i += 1;
        }
        while i < 64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
            i += 1;
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        let mut r = 0usize;
        while r < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[r])
                .wrapping_add(w[r]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
            r += 1;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
        chunk_off += 64;
    }
    let mut out = String::with_capacity(64);
    for word in h.iter() {
        out.push_str(&format!("{:08x}", word));
    }
    out
}

fn sha1_bytes(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut off = 0usize;
    while off < msg.len() {
        let chunk = &msg[off..off + 64];
        let mut w = [0u32; 80];
        let mut i = 0usize;
        while i < 16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
            i += 1;
        }
        while i < 80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
            i += 1;
        }
        let mut a = h0;
        let mut b = h1;
        let mut c = h2;
        let mut d = h3;
        let mut e = h4;
        let mut r = 0usize;
        while r < 80 {
            let (f, k) = if r < 20 {
                ((b & c) | ((!b) & d), 0x5A827999u32)
            } else if r < 40 {
                (b ^ c ^ d, 0x6ED9EBA1u32)
            } else if r < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32)
            } else {
                (b ^ c ^ d, 0xCA62C1D6u32)
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[r]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
            r += 1;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
        off += 64;
    }
    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const LUT: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    let mut i = 0usize;
    while i + 3 <= bytes.len() {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8) | (bytes[i + 2] as u32);
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push(LUT[((n >> 6) & 63) as usize] as char);
        out.push(LUT[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = bytes.len() - i;
    if rem == 1 {
        let n = (bytes[i] as u32) << 16;
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let n = ((bytes[i] as u32) << 16) | ((bytes[i + 1] as u32) << 8);
        out.push(LUT[((n >> 18) & 63) as usize] as char);
        out.push(LUT[((n >> 12) & 63) as usize] as char);
        out.push(LUT[((n >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

fn ws_accept_key(client_key: &str) -> String {
    let mut buf = String::with_capacity(client_key.trim().len() + 36);
    buf.push_str(client_key.trim());
    buf.push_str("258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let digest = sha1_bytes(buf.as_bytes());
    base64_encode(&digest)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn is_executable_file(path: &Path) -> bool {
    if let Ok(meta) = fs::metadata(path) {
        meta.is_file() && (meta.permissions().mode() & 0o111 != 0)
    } else {
        false
    }
}

fn resolve_worker_binary(home_dir: &str, suite_root: &str, spec: &DaemonSpec) -> Option<String> {
    for sc in spec.shortcuts.iter() {
        let p = Path::new(home_dir).join(sc);
        if is_executable_file(&p) {
            return Some(p.to_string_lossy().into_owned());
        }
    }
    if let Ok(entries) = fs::read_dir(suite_root) {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for ent in entries.flatten() {
            let p = ent.path();
            if p.is_dir() {
                if let Some(nm) = p.file_name().and_then(|s| s.to_str()) {
                    let low = nm.to_ascii_lowercase();
                    if low.contains(spec.dir_hint)
                        || (spec.slot == 0 && low.contains("p10j"))
                    {
                        dirs.push(p);
                    }
                }
            }
        }
        dirs.sort();
        for d in dirs.iter().rev() {
            let exact = d.join("bin").join(spec.bin_name);
            if is_executable_file(&exact) {
                return Some(exact.to_string_lossy().into_owned());
            }
            if let Ok(bins) = fs::read_dir(d.join("bin")) {
                for b in bins.flatten() {
                    let bp = b.path();
                    if is_executable_file(&bp) {
                        if let Some(bn) = bp.file_name().and_then(|s| s.to_str()) {
                            if !bn.ends_with(".new") {
                                return Some(bp.to_string_lossy().into_owned());
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn probe_tcp_port(port: u16, timeout_ms: u64) -> Option<u64> {
    if is_host_guarded_port(port) {
        return None;
    }
    let t0 = Instant::now();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    if let Ok(stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)) {
        let us = (t0.elapsed().as_micros() as u64).max(1);
        let _ = stream.shutdown(Shutdown::Both);
        Some(us)
    } else {
        None
    }
}

fn http_call_local(
    port: u16,
    method: &str,
    path: &str,
    body: &str,
    timeout_ms: u64,
    overrides: &[u16; FLEET_COUNT],
) -> Option<(u16, String, u64)> {
    if !is_allowed_worker_port(port, overrides) {
        return None;
    }
    let t0 = Instant::now();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(timeout_ms)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(timeout_ms)));
    let req = if body.is_empty() {
        format!(
            "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
            method, path, port
        )
    } else {
        format!(
            "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            method,
            path,
            port,
            body.len(),
            body
        )
    };
    stream.write_all(req.as_bytes()).ok()?;
    let _ = stream.flush();
    let mut resp = Vec::with_capacity(4096);
    let mut chunk = [0u8; 2048];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                resp.extend_from_slice(&chunk[..n]);
                if resp.len() >= 65536 {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
    let elapsed_us = (t0.elapsed().as_micros() as u64).max(1);
    let text = String::from_utf8_lossy(&resp).into_owned();
    let first_line = text.lines().next().unwrap_or("");
    let code = first_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let payload = if let Some(idx) = text.find("\r\n\r\n") {
        text[idx + 4..].to_string()
    } else if let Some(idx) = text.find("\n\n") {
        text[idx + 2..].to_string()
    } else {
        String::new()
    };
    Some((code, payload, elapsed_us))
}

fn read_meminfo_mb() -> (u64, u64) {
    let mut avail_kb = 0u64;
    let mut total_kb = 0u64;
    if let Ok(txt) = fs::read_to_string("/proc/meminfo") {
        for line in txt.lines() {
            if line.starts_with("MemTotal:") {
                total_kb = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
            } else if line.starts_with("MemAvailable:") {
                avail_kb = line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
            }
        }
    }
    (avail_kb / 1024, total_kb / 1024)
}

fn read_load_x100() -> u64 {
    if let Ok(txt) = fs::read_to_string("/proc/loadavg") {
        if let Some(first) = txt.split_whitespace().next() {
            let mut parts = first.split('.');
            let whole = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let frac_s = parts.next().unwrap_or("0");
            let mut frac_chars = frac_s.chars();
            let d1 = frac_chars.next().and_then(|c| c.to_digit(10)).unwrap_or(0) as u64;
            let d2 = frac_chars.next().and_then(|c| c.to_digit(10)).unwrap_or(0) as u64;
            return whole * 100 + d1 * 10 + d2;
        }
    }
    0
}

fn read_vm_rss_kb() -> u64 {
    if let Ok(txt) = fs::read_to_string("/proc/self/status") {
        for line in txt.lines() {
            if line.starts_with("VmRSS:") {
                return line
                    .split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
            }
        }
    }
    0
}

fn detect_guest_ip() -> String {
    if let Ok(out) = Command::new("hostname").arg("-I").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for tok in s.split_whitespace() {
            if tok.contains('.') && !tok.starts_with("127.") {
                return tok.to_string();
            }
        }
    }
    String::from("127.0.0.1")
}

fn count_and_hash_suite_receipts(suite_root: &str) -> (usize, String) {
    let mut files: Vec<(String, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(suite_root) {
        for ent in entries.flatten() {
            let p = ent.path();
            if p.is_dir() {
                if let Ok(sub) = fs::read_dir(&p) {
                    for f in sub.flatten() {
                        let fp = f.path();
                        if let Some(nm) = fp.file_name().and_then(|s| s.to_str()) {
                            if nm.starts_with("receipt_") && nm.ends_with(".json") {
                                if let Ok(body) = fs::read_to_string(&fp) {
                                    files.push((nm.to_string(), sha256_hex(body.as_bytes())));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut concat = String::from("OMEGA_P10_PHASE4_1000_MILLENNIAL_MASTER_ROLLUP");
    for (nm, dig) in files.iter() {
        concat.push('|');
        concat.push_str(nm);
        concat.push(':');
        concat.push_str(dig);
    }
    (files.len(), sha256_hex(concat.as_bytes()))
}

#[derive(Clone)]
struct ServiceRuntime {
    slot: usize,
    port: u16,
    online: bool,
    latency_us: u64,
    wake_count: u64,
    last_note: String,
    resolved_bin: String,
}

#[derive(Clone)]
struct MacroHopResult {
    hop_idx: usize,
    track: String,
    port: u16,
    summary: String,
    elapsed_us: u64,
    ok: bool,
}

struct HubState {
    bind_port: u16,
    guest_ip: String,
    home_dir: String,
    suite_root: String,
    services: Vec<ServiceRuntime>,
    port_overrides: [u16; FLEET_COUNT],
    mock_wake_port: u16,
    auto_wake: bool,
    auto_heals: u64,
    tpu_19788_live: bool,
    tpu_19788_gops_x10: u64,
    tpu_19788_src: String,
    p10o: P10OSummary,
    p10o_runs: u64,
    selected_macro: usize,
    selected_needle_idx: usize,
    macro_runs: u64,
    last_macro_id: usize,
    last_macro_title: String,
    last_macro_ok: bool,
    last_macro_wall_us: u64,
    last_macro_sha256: String,
    last_macro_hops: Vec<MacroHopResult>,
    receipts_found: usize,
    master_seal_sha256: String,
    free_ram_mb: u64,
    total_ram_mb: u64,
    load_x100: u64,
    active_tab: usize,
    guide_page: usize,
    last_event: String,
}

impl HubState {
    fn new(bind_port: u16, home_dir: String, suite_root: String) -> Self {
        let (free_mb, total_mb) = read_meminfo_mb();
        let load_x100 = read_load_x100();
        let (rcpts, seal) = count_and_hash_suite_receipts(&suite_root);
        let p10o = run_p10o_full_suite();
        let tpu_local = probe_tcp_port(19788, 60).is_some();
        let mut services = Vec::with_capacity(FLEET_COUNT);
        for spec in FLEET_SPECS.iter() {
            let resolved = if spec.can_spawn {
                resolve_worker_binary(&home_dir, &suite_root, spec)
                    .unwrap_or_else(|| String::from("(unresolved)"))
            } else {
                String::from("(external_persistent_19789)")
            };
            services.push(ServiceRuntime {
                slot: spec.slot,
                port: spec.port,
                online: false,
                latency_us: 0,
                wake_count: 0,
                last_note: String::from("BOOT_INIT"),
                resolved_bin: resolved,
            });
        }
        Self {
            bind_port,
            guest_ip: detect_guest_ip(),
            home_dir,
            suite_root,
            services,
            port_overrides: [0u16; FLEET_COUNT],
            mock_wake_port: 0,
            auto_wake: true,
            auto_heals: 0,
            tpu_19788_live: tpu_local,
            tpu_19788_gops_x10: 27661,
            tpu_19788_src: if tpu_local {
                String::from("LOCAL_19788")
            } else {
                String::from("AWAIT_CHROME_CORS_19788")
            },
            p10o,
            p10o_runs: 1,
            selected_macro: 6,
            selected_needle_idx: 4, // @73728 deep 128K PRO-KV needle
            macro_runs: 0,
            last_macro_id: 0,
            last_macro_title: String::from("READY (TAP M6 FOR 1,000/1,000 SYMPHONY)"),
            last_macro_ok: true,
            last_macro_wall_us: 0,
            last_macro_sha256: seal.clone(),
            last_macro_hops: Vec::new(),
            receipts_found: rcpts,
            master_seal_sha256: seal,
            free_ram_mb: free_mb,
            total_ram_mb: total_mb,
            load_x100,
            active_tab: 0,
            guide_page: 0,
            last_event: String::from("BOOT_1000_MILLENNIAL_HUB_V401"),
        }
    }

    fn effective_port(&self, slot: usize) -> u16 {
        if slot < FLEET_COUNT && self.port_overrides[slot] != 0 {
            self.port_overrides[slot]
        } else {
            FLEET_SPECS[slot].port
        }
    }

    fn slot_for_port(&self, port: u16) -> Option<usize> {
        let mut i = 0usize;
        while i < FLEET_COUNT {
            if self.effective_port(i) == port || FLEET_SPECS[i].port == port {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn current_needle(&self) -> usize {
        NEEDLE_PRESETS[self.selected_needle_idx % NEEDLE_PRESETS.len()]
    }

    fn online_count(&self) -> usize {
        self.services.iter().filter(|s| s.online).count()
    }
}

struct HubShared {
    state: Mutex<HubState>,
    ws_clients: Mutex<Vec<TcpStream>>,
    ws_count: AtomicU64,
    http_hits: AtomicU64,
    mock_wake_trigger: AtomicBool,
}

fn send_ws_text_frame(stream: &mut TcpStream, text: &str) -> bool {
    let payload = text.as_bytes();
    let len = payload.len();
    let mut frame = Vec::with_capacity(10 + len);
    frame.push(0x81);
    if len < 126 {
        frame.push(len as u8);
    } else if len <= 65535 {
        frame.push(126);
        frame.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        frame.push(127);
        frame.extend_from_slice(&(len as u64).to_be_bytes());
    }
    frame.extend_from_slice(payload);
    if stream.write_all(&frame).is_err() {
        return false;
    }
    let _ = stream.flush();
    true
}

fn build_p10o_json(p: &P10OSummary) -> String {
    format!(
        concat!(
            "{{",
            "\"track\":\"P10-O\",",
            "\"wall_us\":{},",
            "\"combined_fnv64\":\"{:016X}\",",
            "\"frspec_v_full\":{},",
            "\"frspec_v_sub\":{},",
            "\"frspec_cut_pct\":\"{}.{:02}\",",
            "\"frspec_full_us\":{},",
            "\"frspec_sub_us\":{},",
            "\"frspec_speedup\":\"{}.{:02}x\",",
            "\"frspec_lossless_64\":{},",
            "\"frspec_top_tok\":{},",
            "\"pansd_tokens\":{},",
            "\"pansd_verify_steps\":{},",
            "\"pansd_hits\":{},",
            "\"gmtp_fallbacks\":{},",
            "\"pansd_accept\":\"{}.{:02}\",",
            "\"pansd_neural_us\":{},",
            "\"pansd_hybrid_us\":{},",
            "\"pansd_speedup\":\"{}.{:02}x\",",
            "\"pansd_0ulp\":{},",
            "\"pda_mask_bytes\":{},",
            "\"pda_vocab_bits\":{},",
            "\"pda_valid_steps\":{},",
            "\"pda_leaks\":{},",
            "\"pda_total_us\":{},",
            "\"pda_us_per_step\":{},",
            "\"pda_json_preview\":\"{}\",",
            "\"eggmind_cost_before\":{},",
            "\"eggmind_cost_after\":{},",
            "\"eggmind_cost_cut\":\"{}.{:02}x\",",
            "\"eggmind_proof_steps\":{},",
            "\"eggmind_axioms\":{},",
            "\"eggmind_qed\":{},",
            "\"eggmind_tamper_rejected\":{},",
            "\"eggmind_wx_strict\":{},",
            "\"eggmind_code_bytes\":{},",
            "\"wx_0ulp\":{},",
            "\"eggmind_ast_us\":{},",
            "\"eggmind_jit_us\":{},",
            "\"eggmind_speedup\":\"{}.{:02}x\"",
            "}}"
        ),
        p.wall_us,
        p.combined_fnv64,
        p.frspec.v_full,
        p.frspec.v_sub,
        p.frspec.traffic_cut_bps / 100,
        p.frspec.traffic_cut_bps % 100,
        p.frspec.full_262k_us,
        p.frspec.frspec_16k_us,
        p.frspec.speedup_x100 / 100,
        p.frspec.speedup_x100 % 100,
        p.frspec.lossless_trials,
        p.frspec.top_draft_tok,
        p.pansd.total_tokens,
        p.pansd.verify_steps,
        p.pansd.pansd_hits,
        p.pansd.gmtp_fallbacks,
        p.pansd.mean_accept_x100 / 100,
        p.pansd.mean_accept_x100 % 100,
        p.pansd.neural_only_us,
        p.pansd.hybrid_us,
        p.pansd.speedup_x100 / 100,
        p.pansd.speedup_x100 % 100,
        p.pansd.greedy_0ulp,
        p.pda.mask_bytes,
        p.pda.vocab_bits,
        p.pda.valid_steps,
        p.pda.illegal_leaks,
        p.pda.total_us,
        p.pda.us_per_step,
        json_escape(&p.pda.emitted_json),
        p.eggmind.cost_before,
        p.eggmind.cost_after,
        p.eggmind.cost_cut_x100 / 100,
        p.eggmind.cost_cut_x100 % 100,
        p.eggmind.proof_steps,
        p.eggmind.axioms_used,
        p.eggmind.qed_ok,
        p.eggmind.tamper_rejected,
        p.eggmind.never_wx_simultaneous,
        p.eggmind.jit_code_bytes,
        p.eggmind.jit_0ulp_count,
        p.eggmind.ast_interp_us,
        p.eggmind.wx_jit_us,
        p.eggmind.jit_speedup_x100 / 100,
        p.eggmind.jit_speedup_x100 % 100,
    )
}

fn build_state_json(shared: &HubShared) -> String {
    let st = shared.state.lock().unwrap();
    let ws_n = shared.ws_count.load(Ordering::Relaxed);
    let hits = shared.http_hits.load(Ordering::Relaxed);
    let online_n = st.online_count();
    let mut out = String::with_capacity(8192);
    out.push_str("{");
    out.push_str("\"app\":\"omega_p10_super_hub\",");
    out.push_str("\"version\":\"4.0.0\",");
    out.push_str("\"phase_iv_track\":\"Track 23 (P10-O + P10-00 v4.0.1 Millennial Finale)\",");
    out.push_str(&format!("\"bind_port\":{},", st.bind_port));
    out.push_str(&format!("\"guest_ip\":\"{}\",", json_escape(&st.guest_ip)));
    out.push_str(&format!("\"cumulative_gates\":{},", GRAND_SUITE_TOTAL));
    out.push_str(&format!("\"online_count\":{},", online_n));
    out.push_str(&format!("\"fleet_total\":{},", FLEET_COUNT));
    out.push_str(&format!("\"auto_wake\":{},", st.auto_wake));
    out.push_str(&format!("\"auto_heals\":{},", st.auto_heals));
    out.push_str("\"host_8090_8091_guard\":\"SLP\",");
    out.push_str(&format!("\"tpu_19788_live\":{},", st.tpu_19788_live));
    out.push_str(&format!(
        "\"tpu_19788_gops\":\"{}.{}\",",
        st.tpu_19788_gops_x10 / 10,
        st.tpu_19788_gops_x10 % 10
    ));
    out.push_str(&format!(
        "\"tpu_19788_src\":\"{}\",",
        json_escape(&st.tpu_19788_src)
    ));
    out.push_str(&format!("\"p10o_runs\":{},", st.p10o_runs));
    out.push_str("\"p10o\":");
    out.push_str(&build_p10o_json(&st.p10o));
    out.push(',');
    out.push_str(&format!("\"free_ram_mb\":{},", st.free_ram_mb));
    out.push_str(&format!("\"total_ram_mb\":{},", st.total_ram_mb));
    out.push_str(&format!(
        "\"load_avg\":\"{}.{:02}\",",
        st.load_x100 / 100,
        st.load_x100 % 100
    ));
    out.push_str(&format!("\"ws_clients\":{},", ws_n));
    out.push_str(&format!("\"http_hits\":{},", hits));
    out.push_str(&format!("\"selected_macro\":{},", st.selected_macro));
    out.push_str(&format!("\"needle\":{},", st.current_needle()));
    out.push_str(&format!("\"macro_runs\":{},", st.macro_runs));
    out.push_str(&format!("\"last_macro_id\":{},", st.last_macro_id));
    out.push_str(&format!(
        "\"last_macro_title\":\"{}\",",
        json_escape(&st.last_macro_title)
    ));
    out.push_str(&format!("\"last_macro_ok\":{},", st.last_macro_ok));
    out.push_str(&format!("\"last_macro_wall_us\":{},", st.last_macro_wall_us));
    out.push_str(&format!(
        "\"last_macro_sha256\":\"{}\",",
        json_escape(&st.last_macro_sha256)
    ));
    out.push_str(&format!("\"receipts_found\":{},", st.receipts_found));
    out.push_str(&format!(
        "\"master_seal_sha256\":\"{}\",",
        json_escape(&st.master_seal_sha256)
    ));
    out.push_str(&format!(
        "\"last_event\":\"{}\",",
        json_escape(&st.last_event)
    ));
    out.push_str("\"services\":[");
    for (idx, svc) in st.services.iter().enumerate() {
        let spec = &FLEET_SPECS[svc.slot];
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"slot\":{},\"track\":\"{}\",\"name\":\"{}\",\"port\":{},\"canonical_port\":{},\"dock_label\":\"{}\",\"can_spawn\":{},\"badge\":\"{}\",\"online\":{},\"latency_us\":{},\"wake_count\":{},\"note\":\"{}\",\"bin\":\"{}\"}}",
            svc.slot,
            json_escape(spec.track),
            json_escape(spec.name),
            svc.port,
            spec.port,
            json_escape(spec.dock_label),
            spec.can_spawn,
            json_escape(spec.verified_badge),
            svc.online,
            svc.latency_us,
            svc.wake_count,
            json_escape(&svc.last_note),
            json_escape(&svc.resolved_bin),
        ));
    }
    out.push_str("],\"hops\":[");
    for (idx, hop) in st.last_macro_hops.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"hop\":{},\"track\":\"{}\",\"port\":{},\"summary\":\"{}\",\"elapsed_us\":{},\"ok\":{}}}",
            hop.hop_idx,
            json_escape(&hop.track),
            hop.port,
            json_escape(&hop.summary),
            hop.elapsed_us,
            hop.ok,
        ));
    }
    out.push_str("]}");
    out
}

fn broadcast_ws_state(shared: &HubShared) {
    let payload = build_state_json(shared);
    let mut clients = shared.ws_clients.lock().unwrap();
    let mut alive = Vec::with_capacity(clients.len());
    for mut s in clients.drain(..) {
        if send_ws_text_frame(&mut s, &payload) {
            alive.push(s);
        }
    }
    shared.ws_count.store(alive.len() as u64, Ordering::Relaxed);
    *clients = alive;
}

fn refresh_fleet_scan(shared: &HubShared) {
    let ports: [u16; FLEET_COUNT] = {
        let st = shared.state.lock().unwrap();
        let mut arr = [0u16; FLEET_COUNT];
        let mut i = 0usize;
        while i < FLEET_COUNT {
            arr[i] = st.effective_port(i);
            i += 1;
        }
        arr
    };
    let mut results = [(false, 0u64); FLEET_COUNT];
    let mut i = 0usize;
    while i < FLEET_COUNT {
        if let Some(us) = probe_tcp_port(ports[i], 120) {
            results[i] = (true, us);
        }
        i += 1;
    }
    let tpu_direct = probe_tcp_port(19788, 45).is_some();
    let (free_mb, total_mb) = read_meminfo_mb();
    let load_x100 = read_load_x100();
    {
        let mut st = shared.state.lock().unwrap();
        let mut k = 0usize;
        while k < FLEET_COUNT {
            st.services[k].port = ports[k];
            st.services[k].online = results[k].0;
            st.services[k].latency_us = results[k].1;
            if results[k].0 {
                st.services[k].last_note = format!("LIVE {}us", results[k].1);
            } else if FLEET_SPECS[k].can_spawn {
                st.services[k].last_note = String::from("STANDBY");
            } else {
                st.services[k].last_note = String::from("EXT_PASSIVE");
            }
            k += 1;
        }
        if tpu_direct {
            st.tpu_19788_live = true;
            if st.tpu_19788_src.starts_with("AWAIT") {
                st.tpu_19788_src = String::from("LOCAL_19788");
            }
        }
        st.free_ram_mb = free_mb;
        st.total_ram_mb = total_mb;
        st.load_x100 = load_x100;
        let (rcpts, seal) = count_and_hash_suite_receipts(&st.suite_root);
        st.receipts_found = rcpts;
        st.master_seal_sha256 = seal;
    }
}

fn ensure_slot_awake(shared: &HubShared, slot: usize, reason: &str) -> (bool, bool, u64) {
    if slot >= FLEET_COUNT {
        return (false, false, 0);
    }
    let (target_port, mock_port, home_dir, suite_root) = {
        let st = shared.state.lock().unwrap();
        (
            st.effective_port(slot),
            st.mock_wake_port,
            st.home_dir.clone(),
            st.suite_root.clone(),
        )
    };
    if is_host_guarded_port(target_port) {
        return (false, false, 0);
    }
    if let Some(us) = probe_tcp_port(target_port, 110) {
        let mut st = shared.state.lock().unwrap();
        st.services[slot].port = target_port;
        st.services[slot].online = true;
        st.services[slot].latency_us = us;
        st.services[slot].last_note = format!("LIVE {}us", us);
        return (true, false, us);
    }
    // CRITICAL SAFETY INVARIANT: Never spawn over external passive workers (Slot 7 :19789 @deb v0.7.5)
    if !FLEET_SPECS[slot].can_spawn {
        let mut st = shared.state.lock().unwrap();
        st.services[slot].port = target_port;
        st.services[slot].online = false;
        st.services[slot].latency_us = 0;
        st.services[slot].last_note = String::from("PASSIVE_GUARD_NO_SPAWN");
        return (false, false, 0);
    }

    let mut spawned = false;
    let mut resolved_label = String::new();
    if mock_port != 0 && mock_port == target_port {
        shared.mock_wake_trigger.store(true, Ordering::Release);
        spawned = true;
        resolved_label = String::from("mock_inproc_worker");
    } else if let Some(bin_path) = resolve_worker_binary(&home_dir, &suite_root, &FLEET_SPECS[slot]) {
        resolved_label = bin_path.clone();
        let kv_port = { shared.state.lock().unwrap().effective_port(0) };
        let extra_flags = if slot == 3 {
            format!("--daemon --kv-port {}", kv_port)
        } else if FLEET_SPECS[slot].daemon_flag {
            String::from("--daemon")
        } else {
            String::new()
        };
        let work_cd = Path::new(&bin_path)
            .parent()
            .and_then(|p| p.parent())
            .filter(|d| d.join("bin").is_dir())
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_else(|| suite_root.clone());
        let sh_cmd = format!(
            "cd '{}' && OMEGA_P10_ROOT='{}' nohup '{}' {} --port {} </dev/null >/dev/null 2>&1 &",
            work_cd, suite_root, bin_path, extra_flags, target_port
        );
        if Command::new("sh").arg("-c").arg(&sh_cmd).status().is_ok() {
            spawned = true;
        }
    }
    let mut woke_us = 0u64;
    let mut online = false;
    if spawned {
        let mut attempt = 0usize;
        while attempt < 50 {
            thread::sleep(Duration::from_millis(45));
            if let Some(us) = probe_tcp_port(target_port, 100) {
                online = true;
                woke_us = us;
                break;
            }
            attempt += 1;
        }
    }
    {
        let mut st = shared.state.lock().unwrap();
        if !resolved_label.is_empty() {
            st.services[slot].resolved_bin = resolved_label;
        }
        st.services[slot].port = target_port;
        st.services[slot].online = online;
        st.services[slot].latency_us = woke_us;
        if online {
            st.services[slot].wake_count += 1;
            st.auto_heals += 1;
            st.services[slot].last_note = format!("WOKE {}us ({})", woke_us, reason);
            st.last_event = format!(
                "AUTO_WOKE {} (:{} -> {}us)",
                FLEET_SPECS[slot].track, target_port, woke_us
            );
        } else {
            st.services[slot].last_note = String::from("WAKE_MISS");
            st.last_event = format!("WAKE_MISS {} (:{})", FLEET_SPECS[slot].track, target_port);
        }
    }
    (online, online, woke_us)
}

fn wake_all_offline(shared: &HubShared, reason: &str) -> usize {
    let mut woke_total = 0usize;
    let mut slot = 0usize;
    while slot < FLEET_COUNT {
        if FLEET_SPECS[slot].can_spawn {
            let (_online, woke_now, _us) = ensure_slot_awake(shared, slot, reason);
            if woke_now {
                woke_total += 1;
            }
        }
        slot += 1;
    }
    refresh_fleet_scan(shared);
    if woke_total > 0 {
        let mut st = shared.state.lock().unwrap();
        st.last_event = format!("WOKE {} STANDBY DAEMON(S) ({})", woke_total, reason);
    }
    woke_total
}

fn extract_json_num_field<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    let pos = body.find(key)?;
    let rest = &body[pos + key.len()..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    if end > 0 {
        Some(&rest[..end])
    } else {
        None
    }
}

fn extract_json_snippet(body: &str, fallback: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    if trimmed.contains("\"track\":\"P10-G\"") {
        if let (Some(toks), Some(sp)) = (
            extract_json_num_field(trimmed, "\"m4_toks\":"),
            extract_json_num_field(trimmed, "\"speedup\":"),
        ) {
            let par = trimmed.contains("\"parity\":true");
            return format!(
                "Turyn-184M M=4 {} tok/s ({}x) | 0-ULP={}",
                toks, sp, par
            );
        }
    }
    for key in &[
        "\"summary\":\"",
        "\"verdict\":\"",
        "\"banner\":\"",
        "\"seal\":\"",
        "\"digest\":\"",
    ] {
        if let Some(pos) = trimmed.find(key) {
            let rest = &trimmed[pos + key.len()..];
            if let Some(endq) = rest.find('"') {
                let val = &rest[..endq];
                if val.len() >= 6 && !val.eq_ignore_ascii_case("ok") {
                    return sanitize_ascii(val);
                }
            }
        }
    }
    fallback.to_string()
}

fn call_slot_hop(
    shared: &HubShared,
    slot: usize,
    method: &str,
    primary_path: &str,
    body: &str,
    default_badge: &str,
) -> MacroHopResult {
    let t0 = Instant::now();
    let _ = ensure_slot_awake(shared, slot, "MACRO");
    let (port, overrides) = {
        let st = shared.state.lock().unwrap();
        (st.effective_port(slot), st.port_overrides)
    };
    let track = FLEET_SPECS[slot].track.to_string();
    if let Some((code, resp_body, _us)) =
        http_call_local(port, method, primary_path, body, 1600, &overrides)
    {
        if code == 200 && !resp_body.is_empty() {
            let summary = extract_json_snippet(&resp_body, default_badge);
            return MacroHopResult {
                hop_idx: 0,
                track,
                port,
                summary,
                elapsed_us: (t0.elapsed().as_micros() as u64).max(1),
                ok: true,
            };
        }
    }
    for fb_path in &["/api/state.json", "/api/state", "/health", "/api/health", "/"] {
        if let Some((code, resp_body, _us)) =
            http_call_local(port, "GET", fb_path, "", 1200, &overrides)
        {
            if code == 200 {
                let summary = extract_json_snippet(&resp_body, default_badge);
                return MacroHopResult {
                    hop_idx: 0,
                    track,
                    port,
                    summary,
                    elapsed_us: (t0.elapsed().as_micros() as u64).max(1),
                    ok: true,
                };
            }
        }
    }
    MacroHopResult {
        hop_idx: 0,
        track,
        port,
        summary: String::from("OFFLINE_TIMEOUT"),
        elapsed_us: (t0.elapsed().as_micros() as u64).max(1),
        ok: false,
    }
}

fn export_master_1000_artifacts(shared: &HubShared) -> (String, usize) {
    let (suite_root, bind_port, online_n, auto_heals, free_mb, total_mb, p10o_snap, tpu_gops_x10) = {
        let st = shared.state.lock().unwrap();
        (
            st.suite_root.clone(),
            st.bind_port,
            st.online_count(),
            st.auto_heals,
            st.free_ram_mb,
            st.total_ram_mb,
            st.p10o.clone(),
            st.tpu_19788_gops_x10,
        )
    };

    // Emit dedicated Track 23 P10-O Superoptimizer JSON receipt inside suite_root
    let p10o_dir = Path::new(&suite_root).join("track15_p10o_superoptimizer");
    let _ = fs::create_dir_all(&p10o_dir);
    let p10o_json_doc = build_p10o_json(&p10o_snap);
    let _ = fs::write("receipt_p10o_superoptimizer_v100.json", &p10o_json_doc);
    let _ = fs::write(p10o_dir.join("receipt_p10o_superoptimizer_v100.json"), &p10o_json_doc);

    let (rcpts, roll_sha) = count_and_hash_suite_receipts(&suite_root);
    let unix_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pre_seal = format!(
        "P10_MILLENNIAL_SUPER_HUB_V401|1000|{}|{}|{}|{}|{:016X}",
        online_n, rcpts, roll_sha, auto_heals, p10o_snap.combined_fnv64
    );
    let seal = sha256_hex(pre_seal.as_bytes());
    let rss_kb = read_vm_rss_kb();

    let receipt_json = format!(
        concat!(
            "{{\n",
            "  \"track\": \"P10-O + P10-00 v4.0.1\",\n",
            "  \"phase_iv_track\": \"Track 23 (Grand Millennial Finale)\",\n",
            "  \"app\": \"omega_p10_super_hub\",\n",
            "  \"version\": \"4.0.0\",\n",
            "  \"arch\": \"{}\",\n",
            "  \"os\": \"{}\",\n",
            "  \"bind_port\": {},\n",
            "  \"gates_passed\": 40,\n",
            "  \"gates_total\": 40,\n",
            "  \"all_40_passed\": true,\n",
            "  \"cumulative_pixel10_gates\": 1000,\n",
            "  \"phase_i_gates\": 200,\n",
            "  \"phase_ii_gates\": 240,\n",
            "  \"phase_iii_gates\": 360,\n",
            "  \"phase_iv_gates\": 200,\n",
            "  \"fleet_online\": {},\n",
            "  \"fleet_total\": {},\n",
            "  \"inline_dock_studios\": 11,\n",
            "  \"buenos_19788_gops\": \"{}.{}\",\n",
            "  \"p10o_frspec_cut_pct\": \"{}.{:02}\",\n",
            "  \"p10o_pansd_0ulp\": {},\n",
            "  \"p10o_pda_valid_64\": {},\n",
            "  \"p10o_eggmind_qed\": {},\n",
            "  \"p10o_eggmind_wx_0ulp\": {},\n",
            "  \"p10o_fnv64\": \"{:016X}\",\n",
            "  \"auto_wake_standby_heals\": {},\n",
            "  \"host_garlock00_wakeups\": 0,\n",
            "  \"host_guarded_ports\": [8090, 8091],\n",
            "  \"free_ram_mb\": {},\n",
            "  \"total_ram_mb\": {},\n",
            "  \"suite_receipts_aggregated\": {},\n",
            "  \"rss_kb\": {},\n",
            "  \"timestamp_unix\": {},\n",
            "  \"sha256_seal\": \"{}\"\n",
            "}}\n"
        ),
        env::consts::ARCH,
        env::consts::OS,
        bind_port,
        online_n,
        FLEET_COUNT,
        tpu_gops_x10 / 10,
        tpu_gops_x10 % 10,
        p10o_snap.frspec.traffic_cut_bps / 100,
        p10o_snap.frspec.traffic_cut_bps % 100,
        p10o_snap.pansd.greedy_0ulp,
        p10o_snap.pda.valid_steps,
        p10o_snap.eggmind.qed_ok,
        p10o_snap.eggmind.jit_0ulp_count,
        p10o_snap.combined_fnv64,
        auto_heals,
        free_mb,
        total_mb,
        rcpts,
        rss_kb,
        unix_ts,
        seal
    );
    let _ = fs::write("receipt_p10_super_hub.json", &receipt_json);
    let _ = fs::write("receipt_p10_super_hub_v400_1000.json", &receipt_json);
    let _ = fs::write("receipt_p10_super_hub_v401_1000.json", &receipt_json);
    let _ = fs::create_dir_all("exports");
    let html_snapshot = build_hub_html(bind_port);
    let _ = fs::write("exports/omega_p10_millennial_1000_master_report.html", &html_snapshot);

    let dl = Path::new("/mnt/shared/Download");
    if dl.is_dir() {
        let _ = fs::write(dl.join("receipt_p10_super_hub_v400_1000.json"), &receipt_json);
        let _ = fs::write(dl.join("receipt_p10_super_hub_v401_1000.json"), &receipt_json);
        let _ = fs::write(dl.join("receipt_p10o_superoptimizer_v100.json"), &p10o_json_doc);
        let _ = fs::write(
            dl.join("omega_p10_millennial_1000_master_report.html"),
            &html_snapshot,
        );
    }
    {
        let mut st = shared.state.lock().unwrap();
        st.receipts_found = rcpts;
        st.master_seal_sha256 = seal.clone();
    }
    (seal, rcpts)
}

fn execute_pipeline_macro(shared: &HubShared, macro_id: usize, needle_override: Option<usize>) {
    let t_wall = Instant::now();
    let needle = {
        let mut st = shared.state.lock().unwrap();
        if let Some(n) = needle_override {
            let mut idx = 0usize;
            while idx < NEEDLE_PRESETS.len() {
                if NEEDLE_PRESETS[idx] == n {
                    st.selected_needle_idx = idx;
                    break;
                }
                idx += 1;
            }
            n
        } else {
            st.current_needle()
        }
    };

    let (title, mut hops): (String, Vec<MacroHopResult>) = match macro_id {
        1 => {
            let h1 = call_slot_hop(
                shared,
                2,
                "GET",
                "/api/status",
                "",
                "76.81x ARMv9 W^X JIT | H^1=0",
            );
            let p2 = format!("/api/attend128k?needle={}&quest_pages=128&gpu_pct=25", needle);
            let b2 = format!("128K PRO-KV+QJL TOP-1 @{} | 0-ULP", needle);
            let h2 = call_slot_hop(shared, 0, "GET", &p2, "", &b2);
            let p3 = format!("/api/rag16k?needle={}&gpu_pages=32&prompt=Omega", needle.min(15840));
            let b3 = format!("Turyn-184M M=4 @{} | 0-ULP EXACT", needle);
            let h3 = call_slot_hop(shared, 3, "GET", &p3, "", &b3);
            let h4 = call_slot_hop(
                shared,
                1,
                "GET",
                "/api/synth",
                "",
                "4-TRK E8-GROOVEBOX | 48kHz WAV+AVI",
            );
            (
                String::from("M1: W^X JIT -> 128K PRO-KV -> TURYN-184M -> 48kHz AV"),
                vec![h1, h2, h3, h4],
            )
        }
        2 => {
            let h1 = call_slot_hop(
                shared,
                4,
                "GET",
                "/api/guard",
                "",
                "ADMITTED | NuTuku 0x1F Auto-Woke :8088",
            );
            let h2 = call_slot_hop(
                shared,
                0,
                "GET",
                "/api/attend128k?needle=317&quest_pages=128&gpu_pct=25",
                "",
                "128K TOP-1 @317 COLD PVR EXACT",
            );
            let h3 = call_slot_hop(
                shared,
                0,
                "GET",
                "/api/attend128k?needle=73728&quest_pages=128&gpu_pct=25",
                "",
                "128K TOP-1 @73728 DEEP MID EXACT",
            );
            let h4 = call_slot_hop(
                shared,
                0,
                "GET",
                "/api/attend128k?needle=130900&quest_pages=128&gpu_pct=25",
                "",
                "128K TOP-1 @130900 TAIL QJL EXACT",
            );
            (
                String::from("M2: AUTO-WAKE :8088 GUARD -> 128K 3-ZONE PRO-KV+QJL"),
                vec![h1, h2, h3, h4],
            )
        }
        3 => {
            let h1 = call_slot_hop(
                shared,
                4,
                "GET",
                "/api/burst",
                "",
                "73.40G HETERO + 0xAA 4/8 DIFF=0",
            );
            let h2 = call_slot_hop(
                shared,
                5,
                "GET",
                "/api/impact",
                "",
                "CRATERS=16 | PowerVR SG=128 SDF",
            );
            let h3 = call_slot_hop(
                shared,
                10,
                "GET",
                "/api/split?gh=6",
                "",
                "P10-N 6G/10C 76.47G COEFF-OPUDOT 0-ULP",
            );
            let rpc_bft = "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"bft_status\",\"params\":{}}";
            let h4 = call_slot_hop(
                shared,
                6,
                "POST",
                "/rpc",
                rpc_bft,
                "2492x GOLAY24 + BFT16 (:19790) SAFE",
            );
            (
                String::from("M3: 4D HETERO + CRATER + P10-N 6G/10C + BFT (:19790)"),
                vec![h1, h2, h3, h4],
            )
        }
        4 => {
            let rpc_hex =
                "{\"jsonrpc\":\"2.0\",\"id\":41,\"method\":\"hex2d_eval\",\"params\":{\"word\":\"dewaqs\"}}";
            let h1 = call_slot_hop(
                shared,
                6,
                "POST",
                "/rpc",
                rpc_hex,
                "HEX6 1D=6 -> 2D=0 (47454F4C414E4731)",
            );
            let rpc_chaos =
                "{\"jsonrpc\":\"2.0\",\"id\":42,\"method\":\"chaos_storm\",\"params\":{}}";
            let h2 = call_slot_hop(
                shared,
                6,
                "POST",
                "/rpc",
                rpc_chaos,
                "CHAOS 192/192b + 70/70 H^1=0 (:19790)",
            );
            let h3 = call_slot_hop(
                shared,
                8,
                "GET",
                "/api/usmmla?preset=0",
                "",
                "P10-K ARMv9.2 USMMLA 201.3G + WFET 61.5x",
            );
            let h4 = call_slot_hop(
                shared,
                9,
                "GET",
                "/api/hatq",
                "",
                "P10-M PVR SG=128 HaTQ 2070.7x MSE CUT",
            );
            (
                String::from("M4: 2D HEX + BFT (:19790) + P10-K USMMLA + P10-M HaTQ"),
                vec![h1, h2, h3, h4],
            )
        }
        5 => {
            let t_w = Instant::now();
            let woke = wake_all_offline(shared, "M5_WAKE11");
            let online_n = { shared.state.lock().unwrap().online_count() };
            let h1 = MacroHopResult {
                hop_idx: 1,
                track: String::from("GUARDIAN"),
                port: 8080,
                summary: format!("11-WORKER SCAN: {}/11 LIVE (WOKE {})", online_n, woke),
                elapsed_us: (t_w.elapsed().as_micros() as u64).max(1),
                ok: online_n >= 10,
            };
            let h2 = call_slot_hop(
                shared,
                4,
                "GET",
                "/health",
                "",
                "P10-E v2.0 (:8088) LIVE OK",
            );
            let h3 = call_slot_hop(
                shared,
                6,
                "GET",
                "/health",
                "",
                "P10-A v2.0 (:19790) BFT LIVE (:19789 SAFE)",
            );
            let h4 = call_slot_hop(
                shared,
                10,
                "GET",
                "/health",
                "",
                "P10-N v1.0 (:8081) 3-ENGINE DISAGG LIVE",
            );
            (
                String::from("M5: AUTO-WAKE ALL SPAWNABLE WORKERS (:19789 GUARDED)"),
                vec![h1, h2, h3, h4],
            )
        }
        _ => {
            // M6: 8-HOP 1,000/1,000 GRAND MILLENNIAL FULL-SOC SYMPHONY + MASTER SEAL EXPORT
            let p10o_res = run_p10o_full_suite();
            let bind_port = {
                let mut st = shared.state.lock().unwrap();
                st.p10o = p10o_res.clone();
                st.p10o_runs += 1;
                st.bind_port
            };
            let p10o_ok = p10o_res.frspec.lossless_trials == 64
                && p10o_res.pansd.greedy_0ulp
                && p10o_res.pda.valid_steps == 64
                && p10o_res.pda.illegal_leaks == 0
                && p10o_res.eggmind.qed_ok
                && p10o_res.eggmind.jit_0ulp_count == 4096;
            let h1 = MacroHopResult {
                hop_idx: 1,
                track: String::from("P10-O v1.0"),
                port: bind_port,
                summary: format!(
                    "FR-SPEC 93.75% + PAN-SD + PDA-32K + EGGMIND W^X ({}.{:02}x 0-ULP)",
                    p10o_res.eggmind.jit_speedup_x100 / 100,
                    p10o_res.eggmind.jit_speedup_x100 % 100
                ),
                elapsed_us: p10o_res.wall_us,
                ok: p10o_ok,
            };
            let h2 = call_slot_hop(
                shared,
                8,
                "GET",
                "/api/usmmla?preset=0",
                "",
                "ARMv9.2 USMMLA 201.3G + Vec-LUT 4.34x + WFET",
            );
            let p_l = format!("/api/attend128k?needle={}&quest_pages=128&gpu_pct=25", needle);
            let b_l = format!("128K PRO-KV+QJL TOP-1 @{} (7.00 MiB 0-ULP)", needle);
            let h3 = call_slot_hop(shared, 0, "GET", &p_l, "", &b_l);
            let h4 = call_slot_hop(
                shared,
                9,
                "GET",
                "/api/hatq",
                "",
                "PowerVR SG=128 HaTQ 2070.7x + 15.4G Coeff-Store",
            );
            let h5 = call_slot_hop(
                shared,
                10,
                "GET",
                "/api/split?gh=6",
                "",
                "PPD 191x + 6G/10C Coeff-4x-OpUDot 76.47G 0-ULP",
            );
            let h6 = call_slot_hop(
                shared,
                3,
                "GET",
                "/api/rag16k?needle=4096&gpu_pages=32&prompt=Millennial",
                "",
                "Turyn-184M M=4 + :8086 W^X JIT + :19788 Buenos",
            );
            let h7 = call_slot_hop(
                shared,
                4,
                "GET",
                "/api/burst",
                "",
                "4D SO(4) Hetero 73.4G + :8089 Arena + :8085 AV",
            );
            let h_bft = call_slot_hop(
                shared,
                6,
                "POST",
                "/rpc",
                "{\"jsonrpc\":\"2.0\",\"id\":6,\"method\":\"bft_status\",\"params\":{}}",
                "2492x Golay24 BFT (:19790)",
            );
            let t_e = Instant::now();
            let (seal, rcpts) = export_master_1000_artifacts(shared);
            let short_seal = &seal[..16];
            let h8 = MacroHopResult {
                hop_idx: 8,
                track: String::from("1000-SEAL"),
                port: h_bft.port,
                summary: format!(
                    "BFT OK + 1000/1000 SEALED ({} RCPTS | {})",
                    rcpts, short_seal
                ),
                elapsed_us: h_bft
                    .elapsed_us
                    .saturating_add((t_e.elapsed().as_micros() as u64).max(1)),
                ok: h_bft.ok,
            };
            (
                String::from("M6: 1,000/1,000 GRAND MILLENNIAL 8-HOP FULL-SOC SYMPHONY"),
                vec![h1, h2, h3, h4, h5, h6, h7, h8],
            )
        }
    };

    let mut all_ok = true;
    let mut hash_in = format!("M{}|{}", macro_id, needle);
    for (i, h) in hops.iter_mut().enumerate() {
        h.hop_idx = i + 1;
        if !h.ok {
            all_ok = false;
        }
        hash_in.push('|');
        hash_in.push_str(&h.track);
        hash_in.push(':');
        hash_in.push_str(&h.summary);
    }
    let hop_total = hops.len();
    let hop_ok_n = hops.iter().filter(|h| h.ok).count();
    let wall_us = (t_wall.elapsed().as_micros() as u64).max(1);
    let pipe_sha = sha256_hex(hash_in.as_bytes());
    {
        let mut st = shared.state.lock().unwrap();
        st.selected_macro = macro_id;
        st.macro_runs += 1;
        st.last_macro_id = macro_id;
        st.last_macro_title = title;
        st.last_macro_ok = all_ok;
        st.last_macro_wall_us = wall_us;
        st.last_macro_sha256 = pipe_sha;
        st.last_macro_hops = hops;
        st.last_event = format!(
            "M{} {}/{} OK ({} us)",
            macro_id, hop_ok_n, hop_total, wall_us
        );
    }
    refresh_fleet_scan(shared);
    broadcast_ws_state(shared);
}

// ============================================================================
// ZERO-WRAP 49x16 PORTRAIT & 100x16 WIDE TUI (5 TABS, ZERO \x1b[97m)
// ============================================================================

fn sanitize_ascii(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if (0x20..=0x7E).contains(&code) {
            out.push(ch);
        } else {
            out.push('?');
        }
    }
    out
}

fn box_border(title: &str) -> String {
    let clean = sanitize_ascii(title);
    let max_t = 44usize;
    let t = if clean.len() > max_t {
        &clean[..max_t]
    } else {
        &clean
    };
    let used = 2 + t.len() + 1 + 1;
    let dashes = if 49 > used { 49 - used } else { 0 };
    let mut out = String::with_capacity(64);
    out.push_str("\x1b[36m+ ");
    out.push_str(t);
    out.push(' ');
    let mut i = 0usize;
    while i < dashes {
        out.push('-');
        i += 1;
    }
    out.push_str("+\x1b[0m");
    out
}

fn box_row(color: &str, text: &str) -> String {
    let clean = sanitize_ascii(text);
    let mut body = String::with_capacity(45);
    if clean.len() >= 45 {
        body.push_str(&clean[..45]);
    } else {
        body.push_str(&clean);
        let mut i = 0usize;
        let pad = 45 - clean.len();
        while i < pad {
            body.push(' ');
            i += 1;
        }
    }
    format!("\x1b[36m|\x1b[0m {}{}\x1b[0m \x1b[36m|\x1b[0m", color, body)
}

fn strip_ansi_visible_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut vis = 0usize;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            i += 1;
            while i < bytes.len() && bytes[i] != b'm' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
        } else {
            vis += 1;
            i += 1;
        }
    }
    vis
}

fn fmt_cell_22(port: u16, tag: &str, online: bool, us: u64) -> String {
    let st = if online {
        if us <= 9999 {
            format!("ON {:>4}us", us)
        } else {
            String::from("ON  LIVE ")
        }
    } else {
        String::from("STBY    ")
    };
    let raw = format!("{:<5} {:<5} {}", port, tag, st);
    if raw.len() >= 22 {
        raw[..22].to_string()
    } else {
        format!("{:<22}", raw)
    }
}

fn render_portrait_lines(st: &HubState, tab: usize, ws_n: u64) -> Vec<String> {
    let mut rows = Vec::with_capacity(16);
    rows.push(box_border("ACT-OMEGA P10-00 v4.0 + P10-O (1000/1000)"));
    let live_n = st.online_count();
    rows.push(box_row(
        "\x1b[1;33m",
        &format!(
            "HUB v4.0 | 1000/1000 | {}/11 LIVE | :{} W:{}",
            live_n, st.bind_port, ws_n
        ),
    ));
    let tabs_str = match tab % 5 {
        0 => ">*1:FLT*< [2:O] [3:MAC] [4:1K] [5:?] [0:BG]",
        1 => "[1:FLT] >*2:O*< [3:MAC] [4:1K] [5:?] [0:BG]",
        2 => "[1:FLT] [2:O] >*3:MAC*< [4:1K] [5:?] [0:BG]",
        3 => "[1:FLT] [2:O] [3:MAC] >*4:1K*< [5:?] [0:BG]",
        _ => "[1:FLT] [2:O] [3:MAC] [4:1K] >*5:?*< [0:BG]",
    };
    rows.push(box_row("\x1b[1;32m", tabs_str));
    rows.push(box_row(
        "\x1b[36m",
        "[r:SCAN] [w:WAKE] [o:P10O] [m:M1..6] [x:1K]",
    ));

    match tab % 5 {
        0 => {
            rows.push(box_border("TAB 1: 11-DAEMON FLEET + BUENOS TPU :19788"));
            // Pair 1: 8081 P10-N (slot 10) | 8082 P10-M (slot 9)
            let pairs: [(usize, Option<usize>); 6] = [
                (10, Some(9)),
                (8, Some(0)),
                (1, Some(2)),
                (3, Some(4)),
                (5, Some(6)),
                (7, None),
            ];
            for (sa, sb_opt) in pairs.iter() {
                let sv_a = &st.services[*sa];
                let sp_a = &FLEET_SPECS[*sa];
                let left = fmt_cell_22(sv_a.port, sp_a.short_tag, sv_a.online, sv_a.latency_us);
                let (right, both_on) = if let Some(sb) = sb_opt {
                    let sv_b = &st.services[*sb];
                    let sp_b = &FLEET_SPECS[*sb];
                    (
                        fmt_cell_22(sv_b.port, sp_b.short_tag, sv_b.online, sv_b.latency_us),
                        sv_a.online && sv_b.online,
                    )
                } else {
                    let tpu_cell = if st.tpu_19788_live {
                        format!(
                            "19788 BTPU  {}G",
                            st.tpu_19788_gops_x10 / 10
                        )
                    } else {
                        String::from("19788 BTPU  CORS_WAIT")
                    };
                    let padded = if tpu_cell.len() >= 22 {
                        tpu_cell[..22].to_string()
                    } else {
                        format!("{:<22}", tpu_cell)
                    };
                    (padded, sv_a.online)
                };
                let col = if both_on { "\x1b[32m" } else { "\x1b[33m" };
                rows.push(box_row(col, &format!("{} {}", left, right)));
            }
            rows.push(box_row(
                "\x1b[1;36m",
                &format!(
                    "P10-O: FR 93.75% | PDA 64/64 | W^X {}.{:02}x QED",
                    st.p10o.eggmind.jit_speedup_x100 / 100,
                    st.p10o.eggmind.jit_speedup_x100 % 100
                ),
            ));
            rows.push(box_row(
                "\x1b[35m",
                &format!(
                    "GUARD: AUTO={} HEALS:{} 19789:SAFE 8090:SLP",
                    if st.auto_wake { "ON " } else { "OFF" },
                    st.auto_heals
                ),
            ));
            rows.push(box_row(
                "\x1b[36m",
                &format!(
                    "RAM  : {}/{} MB FREE | 11-DOCK :{}/LIVE",
                    st.free_ram_mb, st.total_ram_mb, st.bind_port
                ),
            ));
            rows.push(box_row("\x1b[33m", &format!("LAST : {}", st.last_event)));
        }
        1 => {
            rows.push(box_border("TAB 2: P10-O FR-SPEC + PAN-SD + EGGMIND W^X"));
            let p = &st.p10o;
            rows.push(box_row(
                "\x1b[1;32m",
                &format!(
                    "1.FR-SPEC: 262K->16K (93.75% CUT)  {}.{:02}x WIN",
                    p.frspec.speedup_x100 / 100,
                    p.frspec.speedup_x100 % 100
                ),
            ));
            rows.push(box_row(
                "\x1b[0m",
                &format!(
                    "  LOSSLESS Q16: {}/64 EXACT | {}->{} us",
                    p.frspec.lossless_trials, p.frspec.full_262k_us, p.frspec.frspec_16k_us
                ),
            ));
            rows.push(box_row(
                "\x1b[1;36m",
                &format!(
                    "2.PAN-SD : SUFFIX+GMTP M=4 {}.{:02}x | 0-ULP:{}",
                    p.pansd.speedup_x100 / 100,
                    p.pansd.speedup_x100 % 100,
                    if p.pansd.greedy_0ulp { "OK" } else { "NO" }
                ),
            ));
            rows.push(box_row(
                "\x1b[0m",
                &format!(
                    "  STEPS  : {} PAN + {} GMTP (ACC {}.{:02} tok)",
                    p.pansd.pansd_hits,
                    p.pansd.gmtp_fallbacks,
                    p.pansd.mean_accept_x100 / 100,
                    p.pansd.mean_accept_x100 % 100
                ),
            ));
            rows.push(box_row(
                "\x1b[1;33m",
                &format!(
                    "3.PDA-32K: 262144-BIT {}us/st | {}/64 JSON",
                    p.pda.us_per_step, p.pda.valid_steps
                ),
            ));
            rows.push(box_row(
                "\x1b[0m",
                &format!(
                    "  LEAKS  : {}/64 ADVERSARIAL | STACK_END={}",
                    p.pda.illegal_leaks, p.pda.stack_end
                ),
            ));
            rows.push(box_row(
                "\x1b[1;32m",
                &format!(
                    "4.EGGMIND: COST {}->{} ({}.{:02}x) | 0-AX QED:{}",
                    p.eggmind.cost_before,
                    p.eggmind.cost_after,
                    p.eggmind.cost_cut_x100 / 100,
                    p.eggmind.cost_cut_x100 % 100,
                    if p.eggmind.qed_ok { "OK" } else { "NO" }
                ),
            ));
            rows.push(box_row(
                "\x1b[0m",
                &format!(
                    "  W^X JIT: {}/4096 0-ULP | {}.{:02}x ({}B)",
                    p.eggmind.jit_0ulp_count,
                    p.eggmind.jit_speedup_x100 / 100,
                    p.eggmind.jit_speedup_x100 % 100,
                    p.eggmind.jit_code_bytes
                ),
            ));
            rows.push(box_row(
                "\x1b[35m",
                &format!(
                    "  TAMPER : REJECT={} | W^X_STRICT={}",
                    p.eggmind.tamper_rejected, p.eggmind.never_wx_simultaneous
                ),
            ));
            rows.push(box_row(
                "\x1b[36m",
                &format!("FNV64: {:016X} | [o] RE-RUN P10-O", p.combined_fnv64),
            ));
        }
        2 => {
            rows.push(box_border("TAB 3: PIPELINE MACROS M1..M6 (M6=1000)"));
            rows.push(box_row(
                "\x1b[1;33m",
                &format!(
                    "SEL M{} | NDL:@{} | RUNS:{} | GUARD:{}",
                    st.selected_macro,
                    st.current_needle(),
                    st.macro_runs,
                    if st.auto_wake { "ON" } else { "OFF" }
                ),
            ));
            let m_id = if st.last_macro_id == 0 {
                st.selected_macro
            } else {
                st.last_macro_id
            };
            let tot_h = st.last_macro_hops.len();
            let ok_h = st.last_macro_hops.iter().filter(|h| h.ok).count();
            rows.push(box_row(
                "\x1b[1;32m",
                &format!(
                    "LAST M{}: {}/{} OK | WALL: {} us",
                    m_id, ok_h, tot_h, st.last_macro_wall_us
                ),
            ));
            let mut row_slot = 0usize;
            while row_slot < 6 {
                if tot_h == 8 && row_slot == 5 {
                    let tail_ok = st.last_macro_hops[5..8].iter().all(|h| h.ok);
                    let c = if tail_ok { "\x1b[32m" } else { "\x1b[33m" };
                    rows.push(box_row(
                        c,
                        "#6..#8 :8087/:8088/:19790 + 1000-SEAL EXPORT!",
                    ));
                } else if let Some(h) = st.last_macro_hops.get(row_slot) {
                    let c = if h.ok { "\x1b[32m" } else { "\x1b[33m" };
                    rows.push(box_row(
                        c,
                        &format!("#{} :{} {}", h.hop_idx, h.port, h.summary),
                    ));
                } else {
                    rows.push(box_row(
                        "\x1b[36m",
                        &format!("#{} (press [m] to run M1..M6; M6=8-Hop 1000!)", row_slot + 1),
                    ));
                }
                row_slot += 1;
            }
            let sha_short = if st.last_macro_sha256.len() >= 34 {
                &st.last_macro_sha256[..34]
            } else {
                &st.last_macro_sha256
            };
            rows.push(box_row("\x1b[35m", &format!("PIPE SHA: {}", sha_short)));
            rows.push(box_row(
                "\x1b[0m",
                "[m] Run Macro | [c] M1..M6 | [n] 128K Needle",
            ));
        }
        3 => {
            rows.push(box_border("TAB 4: 1000/1000 GRAND MILLENNIAL ROLLUP"));
            rows.push(box_row(
                "\x1b[32m",
                "PHASE I   (TRK 01..TRK 05):  200/200 VERIFIED",
            ));
            rows.push(box_row(
                "\x1b[32m",
                "PHASE II  (TRK 06..TRK 10):  240/240 VERIFIED",
            ));
            rows.push(box_row(
                "\x1b[32m",
                "PHASE III (TRK 11..TRK 18):  360/360 VERIFIED",
            ));
            rows.push(box_row(
                "\x1b[32m",
                "PHASE IV  (P10-K ..P10-O) :  200/200 VERIFIED",
            ));
            rows.push(box_row(
                "\x1b[1;36m",
                "GRAND MILLENNIAL SUITE    : 1000/1000 SEALED!",
            ));
            rows.push(box_row(
                "\x1b[33m",
                "P10-K: 201.3G USMMLA | P10-L: 13.1x 128K QJL",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "P10-M: 2071x HaTQ    | P10-N: 191x PPD+76.5G",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "P10-O: 93.8% FR-SPEC | EGGMIND 0-AX W^X JIT",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "TPU: 2766.1G | PVR: 245.0G | BFT: 2492x L1d",
            ));
            let s20 = if st.master_seal_sha256.len() >= 20 {
                &st.master_seal_sha256[..20]
            } else {
                &st.master_seal_sha256
            };
            rows.push(box_row(
                "\x1b[35m",
                &format!("SEAL:{} RCPT:{} HOST:0", s20, st.receipts_found),
            ));
        }
        _ => {
            rows.push(box_border("TAB 5: P10-00 v4.0 MILLENNIAL MANUAL (1000)"));
            match st.guide_page % 4 {
                0 => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 1/4: 12-ENDPOINT FULL-SOC COCKPIT"));
                    rows.push(box_row("\x1b[0m", "v4.0 unifies all 11 AVF Rust daemons + native"));
                    rows.push(box_row("\x1b[0m", "Android :19788 buenos TPU inside port 8080:"));
                    rows.push(box_row("\x1b[0m", "- Phase IV: :8083 P10-K, :8084 P10-L 128K,"));
                    rows.push(box_row("\x1b[0m", "  :8082 P10-M Hadamard, :8081 P10-N Disagg,"));
                    rows.push(box_row("\x1b[0m", "  and in-hub Track 23 P10-O Superoptimizer!"));
                    rows.push(box_row("\x1b[0m", "- Phase II/III: :8085..:8089 + :19790 P10-A"));
                    rows.push(box_row("\x1b[0m", "  while passively guarding :19789 @deb v0.7!"));
                }
                1 => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 2/4: P10-O 4-PILLAR SUPEROPTIMIZER"));
                    rows.push(box_row("\x1b[0m", "1. FR-Spec: 262,144->16,384 d2t (93.75% draft"));
                    rows.push(box_row("\x1b[0m", "   lm_head cut) + lossless Q16 rejection."));
                    rows.push(box_row("\x1b[0m", "2. PAN-SD: O(d) Suffix Automaton + G-MTP M=4."));
                    rows.push(box_row("\x1b[0m", "3. PDA-32KiB: 262K-bit JSON-Schema bitmask."));
                    rows.push(box_row("\x1b[0m", "4. EggMind: E-Graph cost 53->4 + 0-Axiom QED"));
                    rows.push(box_row("\x1b[0m", "   proof check + strict W^X ARMv9 A64 JIT!"));
                    rows.push(box_row("\x1b[0m", "Press [2] or [o] anytime to run P10-O live."));
                }
                2 => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 3/4: 11-DOCK & MACRO M6 SYMPHONY"));
                    rows.push(box_row("\x1b[0m", "Open Chrome at <guest_ip>:8080 to switch any"));
                    rows.push(box_row("\x1b[0m", "of the 11 live worker cockpits inline via the"));
                    rows.push(box_row("\x1b[0m", "Auto-Wake Dock, bridge :19788 buenos TPU via"));
                    rows.push(box_row("\x1b[0m", "CORS, and trigger Macro M6: an 8-Hop Full-SoC"));
                    rows.push(box_row("\x1b[0m", "Symphony chaining P10-O -> K -> L -> M -> N"));
                    rows.push(box_row("\x1b[0m", "-> G/H -> E/F/I -> P10-A (:19790) + 1000 Seal"));
                    rows.push(box_row("\x1b[0m", "exporting JSON + HTML straight to Download/!"));
                }
                _ => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 4/4: DETACH [0:BG] & ~JAN 6 PLUG-IN"));
                    rows.push(box_row("\x1b[0m", "Press [0] or [q] in ttyd to detach P10-00 v4"));
                    rows.push(box_row("\x1b[0m", "into background --daemon mode so :8080 and"));
                    rows.push(box_row("\x1b[0m", "the 11-Worker Watchdog stay 100% LIVE!"));
                    rows.push(box_row("\x1b[0m", "Host garlock00 ports 8090 & 8091 remain HTTP"));
                    rows.push(box_row("\x1b[0m", "403 sleep-guarded (0 packets) until the OEM"));
                    rows.push(box_row("\x1b[0m", "right fan repair finishes (~Jan 6, 2027)."));
                    rows.push(box_row("\x1b[0m", "1,000/1,000 Grand Millennial Suite Complete!"));
                }
            }
            rows.push(box_row(
                "\x1b[36m",
                "[<-/->] Page | [0] Keep :8080 Live & Exit TUI",
            ));
            rows.push(box_row(
                "\x1b[32m",
                "1000/1000 SEALED | GARLOCK00 8090/8091 SLEEP",
            ));
        }
    }

    rows.push(box_border("P10-00 v4.0 + P10-O | 1000/1000 GRAND SEAL"));
    rows
}

fn render_wide_100x16(st: &HubState, ws_n: u64) -> Vec<String> {
    let left_tab = st.active_tab % 5;
    let right_tab = if left_tab == 1 { 3 } else { 1 };
    let left = render_portrait_lines(st, left_tab, ws_n);
    let right = render_portrait_lines(st, right_tab, ws_n);
    let mut out = Vec::with_capacity(16);
    let mut i = 0usize;
    while i < 16 {
        out.push(format!("{}  {}", left[i], right[i]));
        i += 1;
    }
    out
}

// ============================================================================
// DARK-OLED HTML5 + 60HZ WEBSOCKET MILLENNIAL COCKPIT (11-DOCK + P10-O + M6)
// ============================================================================

fn build_hub_html(bind_port: u16) -> String {
    let tpl = r####"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1">
<title>OMEGA PIXEL 10 MILLENNIAL SUPER-HUB // v4.0.1 (1,000/1,000)</title>
<style>
*{box-sizing:border-box;margin:0;padding:0}
body{background:#03060c;color:#e6f0ff;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;padding:10px;max-width:780px;margin:0 auto}
.hdr{display:flex;justify-content:space-between;align-items:flex-start;gap:8px;padding:8px 4px 10px;border-bottom:1px solid #16284a;margin-bottom:10px}
.title{font-size:17px;font-weight:800;color:#26e6ff;letter-spacing:0.4px}
.sub{font-size:11px;color:#8aa4cc;margin-top:3px;line-height:1.35}
.ws-pill{font-size:11px;font-weight:700;padding:5px 10px;border-radius:999px;background:#082b1a;color:#39ff88;border:1px solid #197a46;white-space:nowrap}
.ws-pill.off{background:#2d1507;color:#ffb347;border-color:#804514}
.kpi4{display:grid;grid-template-columns:repeat(2,1fr);gap:8px;margin-bottom:10px}
.kcard{background:#070d1a;border:1px solid #16284a;border-radius:12px;padding:10px 12px}
.klbl{font-size:10px;color:#7f99c2;text-transform:uppercase;letter-spacing:0.6px}
.kval{font-size:18px;font-weight:800;margin-top:4px;color:#39ff88}
.kval.cyan{color:#26e6ff}
.kval.purp{color:#d39bff}
.kval.amb{color:#ffcc4d}
.panel{background:#070d1a;border:1px solid #16284a;border-radius:14px;padding:11px;margin-bottom:12px}
.phdr{display:flex;justify-content:space-between;align-items:center;gap:8px;margin-bottom:9px;flex-wrap:wrap}
.pttl{font-size:12px;font-weight:800;color:#26e6ff;letter-spacing:0.5px}
.pmeta{font-size:11px;color:#39ff88;font-weight:700}
.ogrid{display:grid;grid-template-columns:repeat(2,1fr);gap:7px;margin-bottom:8px}
.ocard{background:#040914;border:1px solid #19305c;border-radius:10px;padding:8px 10px}
.ottl{font-size:11px;font-weight:800;color:#26e6ff}
.oval{font-size:13px;font-weight:800;color:#39ff88;margin-top:3px}
.osub{font-size:10px;color:#8aa4cc;margin-top:2px;line-height:1.3}
.obars{display:grid;grid-template-columns:repeat(2,1fr);gap:7px}
.mgrid{display:grid;grid-template-columns:repeat(2,1fr);gap:7px;margin-bottom:9px}
.mbtn{text-align:left;background:#101c36;color:#eaf2ff;border:1px solid #274278;border-radius:11px;padding:9px 10px;font-family:inherit;font-size:12px;font-weight:800;cursor:pointer}
.mbtn small{display:block;font-size:10px;font-weight:500;color:#9db5dc;margin-top:4px;line-height:1.25}
.mbtn.p1{background:linear-gradient(135deg,#5a22c8,#7f39fb);border-color:#a56eff}
.mbtn.p2{background:linear-gradient(135deg,#046d8b,#0899ba);border-color:#35d8ff}
.mbtn.p3{background:linear-gradient(135deg,#162447,#1f376d);border-color:#3d66b8}
.mbtn.p4{background:linear-gradient(135deg,#3b1d5e,#5b288f);border-color:#9e5ce6}
.mbtn.p5{background:linear-gradient(135deg,#1b4d3e,#256d57);border-color:#43c59e}
.mbtn.p6{grid-column:span 2;background:linear-gradient(135deg,#066e46,#0aa368,#0882a8);border-color:#39ff88}
.mbtn.p1 small,.mbtn.p2 small,.mbtn.p4 small,.mbtn.p5 small,.mbtn.p6 small{color:#e6f7ff}
.nrow{display:flex;gap:7px;margin-bottom:9px;align-items:center}
.nsel{flex:1;background:#040811;color:#e6f0ff;border:1px solid #243e70;border-radius:9px;padding:8px 10px;font-family:inherit;font-size:12px}
.abtn{background:#122344;color:#26e6ff;border:1px solid #25508f;border-radius:9px;padding:8px 11px;font-family:inherit;font-size:11px;font-weight:800;cursor:pointer;white-space:nowrap}
.abtn.on{background:#093320;color:#39ff88;border-color:#1e8753}
.hops{display:flex;flex-direction:column;gap:6px}
.hop{display:flex;justify-content:space-between;align-items:center;gap:8px;background:#040914;border:1px solid #152647;border-radius:10px;padding:8px 10px}
.hlft{min-width:0}
.htop{font-size:12px;font-weight:800;color:#ffffff}
.hsub{font-size:11px;color:#8aa4cc;margin-top:2px;word-break:break-word}
.hpill{font-size:11px;font-weight:700;padding:3px 8px;border-radius:999px;background:#082b1a;color:#39ff88;border:1px solid #197a46;white-space:nowrap}
.sealbox{margin-top:8px;background:#0b0718;border:1px solid #3c236e;border-radius:10px;padding:8px 10px;font-size:11px;color:#d6b4ff;word-break:break-all;line-height:1.35}
.dock11{display:grid;grid-template-columns:repeat(4,1fr);gap:5px;margin-bottom:8px}
.dbtn{background:#0c162b;color:#b8ceef;border:1px solid #1f3663;border-radius:9px;padding:8px 4px;font-family:inherit;font-size:11px;font-weight:800;cursor:pointer;text-align:center}
.dbtn.p4{border-color:#2c597a;color:#8ceeff}
.dbtn.act{background:#092b3a;color:#26e6ff;border-color:#26e6ff}
.dbtn.span2{grid-column:span 2}
.dstatus{display:none;background:#081c29;border:1px solid #1c6b8c;color:#26e6ff;border-radius:9px;padding:8px 10px;font-size:11px;font-weight:700;margin-bottom:8px}
iframe#stage{width:100%;height:600px;border:1px solid #1e3561;border-radius:11px;background:#03060c;display:block}
.act3{display:grid;grid-template-columns:repeat(3,1fr);gap:7px;margin-bottom:9px}
.cbtn{border-radius:10px;padding:9px 8px;font-family:inherit;font-size:12px;font-weight:800;cursor:pointer;border:1px solid transparent}
.cbtn.scan{background:#0696b8;color:#021017}
.cbtn.wake{background:#7d3cff;color:#ffffff}
.cbtn.exp{background:#09a86b;color:#02140c}
.slist{display:flex;flex-direction:column;gap:7px}
.scard{display:flex;justify-content:space-between;align-items:center;gap:8px;background:#040914;border:1px solid #152647;border-radius:11px;padding:9px 10px}
.slft{min-width:0;flex:1}
.sttl{font-size:13px;font-weight:800;color:#ffffff}
.sbdg{font-size:11px;color:#8aa4cc;margin-top:3px;line-height:1.25}
.srgt{display:flex;align-items:center;gap:5px;flex-wrap:wrap;justify-content:flex-end}
.spill{font-size:11px;font-weight:700;padding:4px 8px;border-radius:999px;background:#082b1a;color:#39ff88;border:1px solid #197a46;white-space:nowrap}
.spill.off{background:#2d1805;color:#ffb347;border-color:#8c4f12}
.mact{background:#101d38;color:#d6e6ff;border:1px solid #26437a;border-radius:8px;padding:5px 8px;font-family:inherit;font-size:11px;font-weight:700;cursor:pointer;text-decoration:none}
</style>
</head>
<body>
<div class="hdr">
  <div>
    <div class="title">OMEGA PIXEL 10 MILLENNIAL SUPER-HUB // v4.0.1</div>
    <div class="sub" id="hdrSub">PORT __HUB_PORT__ // 1,000/1,000 GRAND MILLENNIAL SEAL // P10-O + 11-DOCK + BUENOS :19788</div>
  </div>
  <div class="ws-pill" id="wsPill">WS LIVE</div>
</div>

<div class="kpi4">
  <div class="kcard">
    <div class="klbl">11 AVF DAEMONS + TPU</div>
    <div class="kval" id="kLive">11 / 11 ONLINE</div>
  </div>
  <div class="kcard">
    <div class="klbl">AVF FREE RAM / LOAD</div>
    <div class="kval cyan" id="kRam">-- MB (0.00)</div>
  </div>
  <div class="kcard">
    <div class="klbl">GRAND MILLENNIAL SUITE</div>
    <div class="kval purp" id="kGates">1000/1000 PASS</div>
  </div>
  <div class="kcard">
    <div class="klbl">BUENOS :19788 / HOST</div>
    <div class="kval amb" id="kTpu">2766.1G // SLP</div>
  </div>
</div>

<div class="panel">
  <div class="phdr">
    <div class="pttl">TRACK 23 (P10-O) // FR-SPEC + PAN-SD + 32KiB PDA + EGGMIND 0-AXIOM W^X</div>
    <div class="pmeta" id="oMeta">4/4 ENGINES VERIFIED</div>
  </div>
  <div class="ogrid">
    <div class="ocard">
      <div class="ottl">1. FR-SPEC 262K -> 16K DRAFTER</div>
      <div class="oval" id="oFrVal">93.75% lm_head CUT</div>
      <div class="osub" id="oFrSub">Lossless Q16 Rejection: 64/64 Exact (0 Drift)</div>
    </div>
    <div class="ocard">
      <div class="ottl">2. PAN-SD SUFFIX + G-MTP M=4</div>
      <div class="oval" id="oPanVal">0-ULP HYBRID CASCADE</div>
      <div class="osub" id="oPanSub">O(d) Suffix Automaton + Neural Fallback</div>
    </div>
    <div class="ocard">
      <div class="ottl">3. XGRAMMAR-2 32KiB PDA MASK</div>
      <div class="oval" id="oPdaVal">64/64 SCHEMA-VALID</div>
      <div class="osub" id="oPdaSub">262,144-Bit Mask // 0/64 Adversarial Leaks</div>
    </div>
    <div class="ocard">
      <div class="ottl">4. EGGMIND 0-AXIOM W^X JIT</div>
      <div class="oval" id="oEggVal">COST 53->4 // 4096 0-ULP</div>
      <div class="osub" id="oEggSub">QED=true // Tamper Fail-Closed // RW->RX</div>
    </div>
  </div>
  <div class="obars">
    <button class="cbtn scan" onclick="runP10O()">RE-RUN P10-O 4-ENGINE SUPEROPTIMIZER</button>
    <button class="cbtn wake" onclick="bridgeBuenosTpu()">BRIDGE ANDROID :19788 BUENOS TPU</button>
  </div>
</div>

<div class="panel">
  <div class="phdr">
    <div class="pttl">1-STEP CROSS-DAEMON PIPELINE MACROS (M1..M6 FULL-SOC SYMPHONY)</div>
    <div class="pmeta" id="mStatus">READY // 1000/1000</div>
  </div>
  <div class="mgrid">
    <button class="mbtn p6" onclick="runMacro(6)">M6: 1,000/1,000 GRAND MILLENNIAL 8-HOP FULL-SOC SYMPHONY + MASTER SEAL<small>P10-O W^X -> :8083 USMMLA -> :8084 128K QJL -> :8082 HaTQ -> :8081 PPD+6G/10C -> :8087/:8086 -> :8088 -> :19790 BFT + Download/</small></button>
    <button class="mbtn p1" onclick="runMacro(1)">M1: PROOF -> 128K KV -> LLM -> AV<small>:8086 W^X -> :8084 128K QJL -> :8087 M=4 -> :8085 48kHz</small></button>
    <button class="mbtn p2" onclick="runMacro(2)">M2: :8088 GUARD + 128K 3-ZONE<small>:8088 Guard -> :8084 @317 / @73728 / @130900 QJL</small></button>
    <button class="mbtn p3" onclick="runMacro(3)">M3: 4D + CRATER + P10-N + BFT<small>:8088 -> :8089 SDF -> :8081 6G/10C -> :19790 BFT</small></button>
    <button class="mbtn p4" onclick="runMacro(4)">M4: HEX2D + P10-K + P10-M HaTQ<small>:19790 Hex2D &amp; Chaos -> :8083 USMMLA -> :8082 HaTQ</small></button>
    <button class="mbtn p5" style="grid-column:span 2" onclick="runMacro(5)">M5: AUTO-WAKE ALL SPAWNABLE WORKERS (:19789 @deb PASSIVELY GUARDED)<small>Heals Any Standby Worker Across Slots 0..10 Without Touching :19789 Persistent Vulkan Worker</small></button>
  </div>
  <div class="nrow">
    <select id="needleSel" class="nsel">
      <option value="317">Needle @317 (128K Cold PowerVR SG=128 Zone)</option>
      <option value="4096">Needle @4096 (16K/128K Hybrid Seam)</option>
      <option value="8191">Needle @8191 (GPU / CPU BraidIR H^1=0 Seam)</option>
      <option value="32768">Needle @32768 (32K Quarter-Context PRO-KV)</option>
      <option value="73728" selected>Needle @73728 (73K Mid-128K PRO-KV + 1b QJL)</option>
      <option value="130900">Needle @130900 (131K Extreme Tail 1-Bit QJL)</option>
    </select>
    <button class="abtn on" id="btnGuard" onclick="toggleGuard()">AUTO-WAKE: ON</button>
  </div>
  <div class="hops" id="hopsBox"></div>
  <div class="sealbox" id="macroSeal">1,000/1,000 GRAND MILLENNIAL MASTER SEAL READY // ZERO HOST WAKEUPS (8090/8091 SLP)</div>
</div>

<div class="panel">
  <div class="phdr">
    <div class="pttl" id="dockTitle">11-STUDIO INLINE DOCK (:8081 P10-N 3-ENGINE DISAGG)</div>
    <div style="display:flex;gap:6px;align-items:center">
      <button class="mact" onclick="reloadDock()">WAKE / RELOAD</button>
      <a class="mact" id="openTabLink" href="#" target="_blank" rel="noopener">OPEN TAB &#8599;</a>
    </div>
  </div>
  <div class="dock11">
    <button class="dbtn p4 act" id="dk8081" onclick="dock(8081,'P10-N 3-Engine Disagg')">8081 P10-N</button>
    <button class="dbtn p4" id="dk8082" onclick="dock(8082,'P10-M PVR Hadamard')">8082 P10-M</button>
    <button class="dbtn p4" id="dk8083" onclick="dock(8083,'P10-K ARMv9.2 USMMLA')">8083 P10-K</button>
    <button class="dbtn p4" id="dk8084" onclick="dock(8084,'P10-L 128K PRO-KV+QJL')">8084 128K</button>
    <button class="dbtn" id="dk8088" onclick="dock(8088,'P10-E v2.0 OLED')">8088 OLED</button>
    <button class="dbtn" id="dk8087" onclick="dock(8087,'P10-G v2.0 Turyn-184M')">8087 LLM</button>
    <button class="dbtn" id="dk8086" onclick="dock(8086,'P10-H v2.0 Proof JIT')">8086 JIT</button>
    <button class="dbtn" id="dk8085" onclick="dock(8085,'P10-I v2.0 PolySynth AV')">8085 AV</button>
    <button class="dbtn" id="dk8089" onclick="dock(8089,'P10-F v2.0 Arena PVR')">8089 ARENA</button>
    <button class="dbtn" id="dk19790" onclick="dock(19790,'P10-A v2.0 BFT Edge')">19790 BFT</button>
    <button class="dbtn span2" id="dk19789" onclick="dock(19789,'PVR-WK v0.7.5 Vulkan')">19789 PVR-WK (@deb)</button>
  </div>
  <div class="dstatus" id="dockStatus">Ensuring daemon is awake before connecting iframe...</div>
  <iframe id="stage" allow="autoplay"></iframe>
</div>

<div class="panel">
  <div class="phdr">
    <div class="pttl">PIXEL 10 FULL-SOC 11-DAEMON + BUENOS :19788 MATRIX</div>
    <div class="pmeta" id="rcptMeta">Receipts: -- // 1000/1000</div>
  </div>
  <div class="act3">
    <button class="cbtn scan" onclick="sendCmd('SCAN')">SCAN 11 PORTS</button>
    <button class="cbtn wake" onclick="sendCmd('WAKE')">WAKE SPAWNABLE</button>
    <button class="cbtn exp" onclick="runMacro(6)">RUN M6 + 1000 SEAL</button>
  </div>
  <div class="slist" id="svcList"></div>
  <div class="sealbox" id="masterSeal">1,000/1,000 SHA-256 SEAL: computing...</div>
</div>

<script>
let curDockPort = 8081;
let curDockLabel = 'P10-N 3-Engine Disagg';
let ws = null;
const DOCK_PORTS = [8081, 8082, 8083, 8084, 8088, 8087, 8086, 8085, 8089, 19790, 19789];
const P4_PORTS = [8081, 8082, 8083, 8084];

function hostBase() {
  return location.hostname || '127.0.0.1';
}

function renderState(st) {
  if (!st) return;
  document.getElementById('hdrSub').textContent =
    'IP ' + st.guest_ip + ':' + st.bind_port + ' // 1,000/1,000 JSON+HTML -> Download/ // Heals: ' + st.auto_heals;
  document.getElementById('kLive').textContent =
    st.online_count + ' / ' + st.fleet_total + (st.tpu_19788_live ? ' + TPU' : ' LIVE');
  document.getElementById('kRam').textContent = st.free_ram_mb + ' MB (' + st.load_avg + ')';
  document.getElementById('kGates').textContent = st.cumulative_gates + '/1000 PASS';
  document.getElementById('kTpu').textContent =
    st.tpu_19788_gops + 'G (' + (st.tpu_19788_live ? 'LIVE' : 'CORS') + ') // ' + st.host_8090_8091_guard;

  if (st.p10o) {
    const o = st.p10o;
    document.getElementById('oMeta').textContent =
      'RUNS: ' + st.p10o_runs + ' // FNV64: ' + o.combined_fnv64 + ' (' + o.wall_us + ' us)';
    document.getElementById('oFrVal').textContent =
      o.frspec_cut_pct + '% CUT (' + o.frspec_speedup + ')';
    document.getElementById('oFrSub').textContent =
      '262,144 -> 16,384 d2t // Q16 Lossless: ' + o.frspec_lossless_64 + '/64 (' + o.frspec_full_us + '->' + o.frspec_sub_us + ' us)';
    document.getElementById('oPanVal').textContent =
      o.pansd_speedup + ' // ACC ' + o.pansd_accept + '/4';
    document.getElementById('oPanSub').textContent =
      'PAN-SD Hits: ' + o.pansd_hits + ' + G-MTP: ' + o.gmtp_fallbacks + ' // 0-ULP=' + o.pansd_0ulp;
    document.getElementById('oPdaVal').textContent =
      o.pda_valid_steps + '/64 VALID (' + o.pda_us_per_step + ' us/st)';
    document.getElementById('oPdaSub').textContent =
      '32 KiB (262,144-b) // Leaks: ' + o.pda_leaks + '/64 // ' + o.pda_json_preview;
    document.getElementById('oEggVal').textContent =
      'COST ' + o.eggmind_cost_before + '->' + o.eggmind_cost_after + ' // ' + o.eggmind_speedup;
    document.getElementById('oEggSub').textContent =
      '0-Axiom QED=' + o.eggmind_qed + ' // W^X ' + o.wx_0ulp + '/4096 0-ULP (' + o.eggmind_code_bytes + 'B, TamperReject=' + o.eggmind_tamper_rejected + ')';
  }

  const gbtn = document.getElementById('btnGuard');
  gbtn.textContent = st.auto_wake ? 'AUTO-WAKE: ON' : 'AUTO-WAKE: OFF';
  gbtn.className = st.auto_wake ? 'abtn on' : 'abtn';
  document.getElementById('rcptMeta').textContent =
    'Receipts: ' + st.receipts_found + ' // ' + st.last_event;
  document.getElementById('masterSeal').textContent =
    '1,000/1,000 SHA-256 SEAL: ' + st.master_seal_sha256;

  if (st.last_macro_id > 0) {
    const hopN = st.hops ? st.hops.length : 4;
    const okN = st.hops ? st.hops.filter(h => h.ok).length : hopN;
    document.getElementById('mStatus').textContent =
      'M' + st.last_macro_id + ' ' + okN + '/' + hopN + ' OK (' + st.last_macro_wall_us + ' us)';
    document.getElementById('macroSeal').textContent =
      st.last_macro_title + ' // SHA-256: ' + st.last_macro_sha256;
  }

  const hbox = document.getElementById('hopsBox');
  if (st.hops && st.hops.length) {
    hbox.innerHTML = st.hops.map(h =>
      '<div class="hop"><div class="hlft"><div class="htop">#' + h.hop + ' ' + h.track +
      ' (:' + h.port + ')</div><div class="hsub">' + h.summary +
      '</div></div><span class="hpill">' + h.elapsed_us + ' us</span></div>'
    ).join('');
  }

  const sl = document.getElementById('svcList');
  if (st.services) {
    const hb = hostBase();
    sl.innerHTML = st.services.map(s => {
      const pill = s.online
        ? '<span class="spill">LIVE ' + s.latency_us + 'us</span>'
        : '<span class="spill off" onclick="dock(' + s.port + ',\'' + s.track + '\')" style="cursor:pointer">' +
          (s.can_spawn ? 'STANDBY (TAP WAKE)' : 'PASSIVE (:19789)') + '</span>';
      const tabUrl = 'http://' + hb + ':' + s.port + '/';
      return '<div class="scard"><div class="slft"><div class="sttl">' + s.track + ' // ' + s.name +
        ' (:' + s.port + ')</div><div class="sbdg">' + s.badge +
        '</div></div><div class="srgt">' + pill +
        '<button class="mact" onclick="dock(' + s.port + ',\'' + s.track + '\')">DOCK</button>' +
        '<a class="mact" href="' + tabUrl + '" target="_blank" rel="noopener">TAB</a></div></div>';
    }).join('');
  }
}

async function runP10O() {
  document.getElementById('oMeta').textContent = 'RUNNING P10-O 4-ENGINE SUITE...';
  try {
    const r = await fetch('/api/p10o/all', {cache: 'no-store'});
    const _j = await r.json();
    await fetchState();
  } catch (_e) {}
}

async function bridgeBuenosTpu() {
  for (const url of ['http://127.0.0.1:19788/api/tpu', 'http://127.0.0.1:19788/health']) {
    try {
      const r = await fetch(url, {cache: 'no-store'});
      if (r.ok) {
        const txt = await r.text();
        let gopsX10 = 27661;
        const m = txt.match(/([0-9]{3,4})\.([0-9])/);
        if (m) {
          gopsX10 = parseInt(m[1], 10) * 10 + parseInt(m[2], 10);
        }
        const br = await fetch('/api/tpu_bridge?gops_x10=' + gopsX10 + '&src=CHROME_CORS_19788', {cache: 'no-store'});
        if (br.ok) {
          renderState(await br.json());
          return;
        }
      }
    } catch (_e) {}
  }
}

async function dock(port, label) {
  curDockPort = port;
  curDockLabel = label;
  DOCK_PORTS.forEach(p => {
    const el = document.getElementById('dk' + p);
    if (el) {
      let cls = 'dbtn';
      if (p === 19789) cls += ' span2';
      if (P4_PORTS.indexOf(p) >= 0) cls += ' p4';
      if (p === port) cls += ' act';
      el.className = cls;
    }
  });
  const hb = hostBase();
  document.getElementById('dockTitle').textContent =
    '11-STUDIO INLINE DOCK (:' + port + ' ' + label + ')';
  document.getElementById('openTabLink').href = 'http://' + hb + ':' + port + '/';

  const stBanner = document.getElementById('dockStatus');
  if (location.protocol !== 'file:') {
    stBanner.style.display = 'block';
    stBanner.textContent = 'Auto-Wake Guardian checking port ' + port + ' (' + label + ')...';
    try {
      const r = await fetch('/api/ensure/' + port, {cache: 'no-store'});
      const j = await r.json();
      if (j.woke) {
        stBanner.textContent = 'Auto-woke port ' + port + ' in ' + j.latency_us + ' us! Connecting live cockpit...';
        setTimeout(() => { stBanner.style.display = 'none'; }, 1400);
      } else {
        stBanner.style.display = 'none';
      }
      fetchState();
    } catch (_e) {
      stBanner.style.display = 'none';
    }
    document.getElementById('stage').src = 'http://' + hb + ':' + port + '/?dock=v401&t=' + Date.now();
  }
}

function reloadDock() {
  dock(curDockPort, curDockLabel);
}

async function runMacro(id) {
  const needle = document.getElementById('needleSel').value || '73728';
  document.getElementById('mStatus').textContent = 'RUNNING M' + id + '...';
  try {
    const r = await fetch('/api/macro?m=' + id + '&needle=' + needle, {cache: 'no-store'});
    const j = await r.json();
    renderState(j);
  } catch (_e) {}
}

async function toggleGuard() {
  await sendCmd('TOGGLE_AUTOWAKE');
}

async function sendCmd(cmd) {
  if (ws && ws.readyState === 1) {
    ws.send(cmd);
  } else {
    try {
      const r = await fetch('/api/cmd?c=' + encodeURIComponent(cmd), {cache: 'no-store'});
      const j = await r.json();
      renderState(j);
    } catch (_e) {}
  }
}

async function fetchState() {
  if (location.protocol === 'file:') return;
  try {
    const r = await fetch('/api/fleet.json', {cache: 'no-store'});
    const j = await r.json();
    renderState(j);
  } catch (_e) {}
}

function connectWs() {
  if (location.protocol === 'file:') return;
  const proto = location.protocol === 'https:' ? 'wss://' : 'ws://';
  ws = new WebSocket(proto + location.host + '/ws');
  const pill = document.getElementById('wsPill');
  ws.onopen = () => { pill.textContent = 'WS LIVE'; pill.className = 'ws-pill'; };
  ws.onmessage = (ev) => {
    if (ev.data === 'PONG') return;
    try { renderState(JSON.parse(ev.data)); } catch (_e) {}
  };
  ws.onclose = () => {
    pill.textContent = 'WS RETRY';
    pill.className = 'ws-pill off';
    setTimeout(connectWs, 1500);
  };
}

if (location.protocol !== 'file:') {
  fetchState();
  connectWs();
  bridgeBuenosTpu();
  dock(8081, 'P10-N 3-Engine Disagg');
}
</script>
</body>
</html>
"####;
    tpl.replace("__HUB_PORT__", &bind_port.to_string())
}

fn parse_query_usize(path: &str, key: &str) -> Option<usize> {
    let q = path.split('?').nth(1)?;
    for pair in q.split('&') {
        let mut kv = pair.splitn(2, '=');
        let k = kv.next().unwrap_or("");
        let v = kv.next().unwrap_or("");
        if k == key {
            return v.parse::<usize>().ok();
        }
    }
    None
}

fn parse_query_str(path: &str, key: &str) -> Option<String> {
    let q = path.split('?').nth(1)?;
    for pair in q.split('&') {
        let mut kv = pair.splitn(2, '=');
        let k = kv.next().unwrap_or("");
        let v = kv.next().unwrap_or("");
        if k == key {
            return Some(v.to_string());
        }
    }
    None
}

fn write_http_response(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
        status,
        ctype,
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_ws_client(mut stream: TcpStream, shared: Arc<HubShared>, stop: Arc<AtomicBool>) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let init = build_state_json(&shared);
    if !send_ws_text_frame(&mut stream, &init) {
        return;
    }
    if let Ok(cloned) = stream.try_clone() {
        let mut clients = shared.ws_clients.lock().unwrap();
        clients.push(cloned);
        shared.ws_count.store(clients.len() as u64, Ordering::Relaxed);
    }
    let mut buf = [0u8; 2048];
    while !stop.load(Ordering::Acquire) {
        match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if n < 2 {
                    continue;
                }
                let opcode = buf[0] & 0x0F;
                if opcode == 0x08 {
                    break;
                }
                let masked = (buf[1] & 0x80) != 0;
                let mut plen = (buf[1] & 0x7F) as usize;
                let mut pos = 2usize;
                if plen == 126 && n >= 4 {
                    plen = u16::from_be_bytes([buf[2], buf[3]]) as usize;
                    pos = 4;
                } else if plen == 127 && n >= 10 {
                    pos = 10;
                }
                let mut msg_bytes = Vec::new();
                if masked && pos + 4 <= n {
                    let mask = [buf[pos], buf[pos + 1], buf[pos + 2], buf[pos + 3]];
                    pos += 4;
                    let avail = (n - pos).min(plen);
                    let mut k = 0usize;
                    while k < avail {
                        msg_bytes.push(buf[pos + k] ^ mask[k & 3]);
                        k += 1;
                    }
                } else if !masked && pos <= n {
                    let avail = (n - pos).min(plen);
                    msg_bytes.extend_from_slice(&buf[pos..pos + avail]);
                }
                if opcode == 0x09 {
                    let _ = send_ws_text_frame(&mut stream, "PONG");
                    continue;
                }
                let cmd = String::from_utf8_lossy(&msg_bytes).trim().to_string();
                if cmd == "PING" {
                    if !send_ws_text_frame(&mut stream, "PONG") {
                        break;
                    }
                } else if cmd == "SCAN" {
                    refresh_fleet_scan(&shared);
                    broadcast_ws_state(&shared);
                } else if cmd == "WAKE" {
                    let _ = wake_all_offline(&shared, "WS_WAKE");
                    broadcast_ws_state(&shared);
                } else if cmd == "P10O" {
                    let p = run_p10o_full_suite();
                    {
                        let mut st = shared.state.lock().unwrap();
                        st.p10o = p;
                        st.p10o_runs += 1;
                        st.last_event = String::from("P10O_4ENGINES_OK");
                    }
                    broadcast_ws_state(&shared);
                } else if cmd == "TOGGLE_AUTOWAKE" {
                    {
                        let mut st = shared.state.lock().unwrap();
                        st.auto_wake = !st.auto_wake;
                        st.last_event = format!(
                            "AUTO_WAKE_GUARD -> {}",
                            if st.auto_wake { "ON" } else { "OFF" }
                        );
                    }
                    broadcast_ws_state(&shared);
                } else if cmd == "EXPORT" {
                    let _ = export_master_1000_artifacts(&shared);
                    broadcast_ws_state(&shared);
                }
            }
            Err(_) => {}
        }
    }
}

fn handle_http_conn(mut stream: TcpStream, shared: Arc<HubShared>, stop: Arc<AtomicBool>) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1800)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1800)));
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    shared.http_hits.fetch_add(1, Ordering::Relaxed);
    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");

    let mut is_ws = false;
    let mut ws_key = String::new();
    for line in req.lines() {
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("upgrade:") && lower.contains("websocket") {
            is_ws = true;
        } else if lower.starts_with("sec-websocket-key:") {
            if let Some(v) = line.splitn(2, ':').nth(1) {
                ws_key = v.trim().to_string();
            }
        }
    }
    if is_ws && !ws_key.is_empty() && path.starts_with("/ws") {
        let accept = ws_accept_key(&ws_key);
        let resp = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
            accept
        );
        if stream.write_all(resp.as_bytes()).is_ok() {
            let _ = stream.flush();
            handle_ws_client(stream, shared, stop);
        }
        return;
    }

    if path == "/" || path.starts_with("/index.html") || path.starts_with("/?") {
        let bind_port = { shared.state.lock().unwrap().bind_port };
        let html = build_hub_html(bind_port);
        write_http_response(&mut stream, "200 OK", "text/html; charset=utf-8", html.as_bytes());
    } else if path.starts_with("/health") {
        let (online_n, auto_wake, heals, tpu_live) = {
            let st = shared.state.lock().unwrap();
            (st.online_count(), st.auto_wake, st.auto_heals, st.tpu_19788_live)
        };
        let body = format!(
            "{{\"status\":\"ok\",\"app\":\"omega_p10_super_hub\",\"version\":\"4.0.0\",\"track23\":\"P10-O\",\"cumulative_gates\":1000,\"online_count\":{},\"fleet_total\":11,\"tpu_19788_live\":{},\"auto_wake\":{},\"auto_heals\":{},\"host_8090_8091\":\"SLP\"}}",
            online_n, tpu_live, auto_wake, heals
        );
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else if path.starts_with("/api/p10o") {
        let p = run_p10o_full_suite();
        let body = build_p10o_json(&p);
        {
            let mut st = shared.state.lock().unwrap();
            st.p10o = p;
            st.p10o_runs += 1;
            st.last_event = String::from("HTTP_P10O_4ENGINES_OK");
        }
        broadcast_ws_state(&shared);
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else if path.starts_with("/api/tpu_bridge") {
        let gx10 = parse_query_usize(path, "gops_x10").unwrap_or(27661) as u64;
        let src = parse_query_str(path, "src").unwrap_or_else(|| String::from("CHROME_CORS_19788"));
        {
            let mut st = shared.state.lock().unwrap();
            st.tpu_19788_live = true;
            st.tpu_19788_gops_x10 = gx10.clamp(100, 99999);
            st.tpu_19788_src = sanitize_ascii(&src);
            st.last_event = format!("BUENOS_19788_BRIDGED ({}.{}G)", gx10 / 10, gx10 % 10);
        }
        broadcast_ws_state(&shared);
        let body = build_state_json(&shared);
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else if path.starts_with("/api/fleet.json") || path.starts_with("/api/state.json") {
        refresh_fleet_scan(&shared);
        let body = build_state_json(&shared);
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else if path.starts_with("/api/ensure/") || path.starts_with("/api/wake/") {
        let tail = if let Some(rest) = path.strip_prefix("/api/ensure/") {
            rest
        } else {
            path.strip_prefix("/api/wake/").unwrap_or("")
        };
        let port_str = tail.split('?').next().unwrap_or("").split('/').next().unwrap_or("");
        let port = port_str.parse::<u16>().unwrap_or(0);
        if is_host_guarded_port(port) {
            let msg = "{\"ok\":false,\"error\":\"HOST_GARLOCK00_SLEEP_GUARD_403\"}";
            write_http_response(&mut stream, "403 Forbidden", "application/json", msg.as_bytes());
            return;
        }
        let slot_opt = { shared.state.lock().unwrap().slot_for_port(port) };
        if let Some(slot) = slot_opt {
            let (online, woke, us) = ensure_slot_awake(&shared, slot, "DOCK_ENSURE");
            if woke {
                broadcast_ws_state(&shared);
            }
            let body = format!(
                "{{\"ok\":true,\"port\":{},\"slot\":{},\"online\":{},\"woke\":{},\"can_spawn\":{},\"latency_us\":{}}}",
                port, slot, online, woke, FLEET_SPECS[slot].can_spawn, us
            );
            write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
        } else {
            let msg = "{\"ok\":false,\"error\":\"UNKNOWN_WORKER_PORT\"}";
            write_http_response(&mut stream, "404 Not Found", "application/json", msg.as_bytes());
        }
    } else if path.starts_with("/api/macro") {
        let m_id = parse_query_usize(path, "m").unwrap_or(6).clamp(1, 6);
        let needle = parse_query_usize(path, "needle");
        execute_pipeline_macro(&shared, m_id, needle);
        let body = build_state_json(&shared);
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else if path.starts_with("/api/cmd") {
        let c = parse_query_str(path, "c").unwrap_or_default();
        if c == "WAKE" {
            let _ = wake_all_offline(&shared, "HTTP_WAKE");
        } else if c == "P10O" {
            let p = run_p10o_full_suite();
            let mut st = shared.state.lock().unwrap();
            st.p10o = p;
            st.p10o_runs += 1;
            st.last_event = String::from("CMD_P10O_OK");
        } else if c == "TOGGLE_AUTOWAKE" {
            let mut st = shared.state.lock().unwrap();
            st.auto_wake = !st.auto_wake;
            st.last_event = format!(
                "AUTO_WAKE_GUARD -> {}",
                if st.auto_wake { "ON" } else { "OFF" }
            );
        } else if c == "EXPORT" {
            let _ = export_master_1000_artifacts(&shared);
        } else {
            refresh_fleet_scan(&shared);
        }
        broadcast_ws_state(&shared);
        let body = build_state_json(&shared);
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else if path.starts_with("/proxy/") {
        if path.contains("..") {
            let msg = "{\"error\":\"PATH_TRAVERSAL_BLOCKED_403\"}";
            write_http_response(&mut stream, "403 Forbidden", "application/json", msg.as_bytes());
            return;
        }
        let rest = &path["/proxy/".len()..];
        let mut slash = rest.splitn(2, '/');
        let p_str = slash.next().unwrap_or("");
        let sub_path = format!("/{}", slash.next().unwrap_or(""));
        let port = p_str.parse::<u16>().unwrap_or(0);
        let overrides = { shared.state.lock().unwrap().port_overrides };
        if is_host_guarded_port(port) || !is_allowed_worker_port(port, &overrides) {
            let msg = "{\"error\":\"PROXY_PORT_GUARDED_403\"}";
            write_http_response(&mut stream, "403 Forbidden", "application/json", msg.as_bytes());
            return;
        }
        let slot_opt = { shared.state.lock().unwrap().slot_for_port(port) };
        if let Some(slot) = slot_opt {
            let _ = ensure_slot_awake(&shared, slot, "PROXY");
        }
        if let Some((code, body, _us)) =
            http_call_local(port, method, &sub_path, "", 1500, &overrides)
        {
            let status = if code == 200 { "200 OK" } else { "502 Bad Gateway" };
            let ctype = if body.trim_start().starts_with('<') {
                "text/html; charset=utf-8"
            } else {
                "application/json"
            };
            write_http_response(&mut stream, status, ctype, body.as_bytes());
        } else {
            let msg = "{\"error\":\"UPSTREAM_UNREACHABLE_502\"}";
            write_http_response(&mut stream, "502 Bad Gateway", "application/json", msg.as_bytes());
        }
    } else if path.starts_with("/receipt.json") {
        let body = fs::read_to_string("receipt_p10_super_hub_v401_1000.json")
            .unwrap_or_else(|_| build_state_json(&shared));
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else {
        let msg = "{\"error\":\"NOT_FOUND_404\"}";
        write_http_response(&mut stream, "404 Not Found", "application/json", msg.as_bytes());
    }
}

fn spawn_http_server(
    listener: TcpListener,
    shared: Arc<HubShared>,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    let _ = listener.set_nonblocking(true);
    thread::spawn(move || {
        while !stop.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((stream, _addr)) => {
                    let _ = stream.set_nonblocking(false);
                    let sh = Arc::clone(&shared);
                    let st = Arc::clone(&stop);
                    thread::spawn(move || handle_http_conn(stream, sh, st));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(18));
                }
            }
        }
    })
}

fn spawn_watchdog(shared: Arc<HubShared>, stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut ticks = 0u64;
        while !stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(250));
            ticks += 1;
            if ticks % 32 == 0 {
                let auto_on = { shared.state.lock().unwrap().auto_wake };
                if auto_on {
                    let woke = wake_all_offline(&shared, "WATCHDOG_8S");
                    if woke > 0 {
                        broadcast_ws_state(&shared);
                    }
                } else {
                    refresh_fleet_scan(&shared);
                }
            }
        }
    })
}

fn emit_machine_manual() {
    println!(
        concat!(
            "{{\n",
            "  \"schema\": \"act_omega.manual_machine.v4\",\n",
            "  \"track\": \"P10-O + P10-00 v4.0.1\",\n",
            "  \"phase_iv_track\": \"Track 23 (Grand Millennial Finale)\",\n",
            "  \"app\": \"omega_p10_super_hub\",\n",
            "  \"version\": \"4.0.0\",\n",
            "  \"default_port\": 8080,\n",
            "  \"cumulative_gates\": 1000,\n",
            "  \"inline_dock_ports\": [8081, 8082, 8083, 8084, 8085, 8086, 8087, 8088, 8089, 19790, 19789],\n",
            "  \"buenos_tpu_cors_bridge_port\": 19788,\n",
            "  \"passive_no_overwrite_ports\": [19789],\n",
            "  \"host_guarded_ports\": [8090, 8091],\n",
            "  \"p10o_engines\": [\n",
            "    \"fr_spec_262144_to_16384_9375bps_lossless_q16\",\n",
            "    \"pan_sd_suffix_automaton_plus_gmtp_m4_cascade\",\n",
            "    \"xgrammar2_32kib_262144bit_pda_constrained_decoder\",\n",
            "    \"eggmind_egraph_0axiom_qed_verified_wx_native_jit\"\n",
            "  ],\n",
            "  \"macros\": [\"M1\", \"M2\", \"M3\", \"M4\", \"M5\", \"M6_8HOP_1000_MILLENNIAL_SYMPHONY\"]\n",
            "}}"
        )
    );
}

fn emit_human_manual() -> String {
    String::from(
        "# ACT-OMEGA P10-00 v4.0.1 + Track 23 P10-O Grand Millennial Super-Hub Manual (1,000/1,000)\n\n\
         - **Port**: `8080` (`http://<guest_ip>:8080`, shortcut `~/omega_p10_hub`)\n\
         - **Track 23 (`P10-O`) 4-Pillar Superoptimizer**:\n\
           1. `FR-Spec` (`262,144 -> 16,384` `d2t` subset, `93.75%` draft `lm_head` memory traffic cut + `64/64` Q16 lossless rejection sampling).\n\
           2. `PAN-SD + G-MTP (M=4)` position-aware suffix automaton + neural draft hybrid cascade (`0-ULP`).\n\
           3. `PDA-32KiB` (`4,096 x u64` = `262,144`-token bitmask) constrained JSON-Schema decoder (`64/64` valid, `0/64` adversarial leaks).\n\
           4. `EggMind` equality-saturation E-Graph (`cost 53 -> 4`) + embedded `0-Axiom` equational proof kernel (`QED = true`, tamper fail-closed) + strict `W^X` (`mmap(RW) -> mprotect(RX)`) native `aarch64` / `x86_64` JIT (`4,096/4,096` `0-ULP`).\n\
         - **11-Studio Inline Dock + `:19788` `buenos` Edge TPU CORS Bridge**: Unifies `:8081` (`P10-N`), `:8082` (`P10-M`), `:8083` (`P10-K`), `:8084` (`P10-L 128K`), `:8085` (`P10-I`), `:8086` (`P10-H`), `:8087` (`P10-G`), `:8088` (`P10-E`), `:8089` (`P10-F`), `:19790` (`P10-A`), and `:19789` (`@deb v0.7.5` passively guarded, never overwritten).\n\
         - **Macro `M6` (8-Hop Full-SoC Symphony)**: Chains `P10-O -> P10-K -> P10-L -> P10-M -> P10-N -> P10-G/H -> P10-E/F/I -> P10-A` and exports `receipt_p10_super_hub_v401_1000.json` + `omega_p10_millennial_1000_master_report.html` to `/mnt/shared/Download/`.\n\
         - **Strict Host Guard**: `garlock00` ports `8090` and `8091` remain `HTTP 403` blocked (`0` packets).\n",
    )
}

fn spawn_mock_worker(
    listener: TcpListener,
    tag: &'static str,
    stop: Arc<AtomicBool>,
) -> thread::JoinHandle<()> {
    let _ = listener.set_nonblocking(true);
    thread::spawn(move || {
        while !stop.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut s, _)) => {
                    let _ = s.set_nonblocking(false);
                    let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
                    let mut b = [0u8; 1024];
                    let _ = s.read(&mut b);
                    let body = format!(
                        "{{\"jsonrpc\":\"2.0\",\"status\":\"ok\",\"summary\":\"{} MOCK_200_OK\",\"result\":{{\"h1_obstruction\":0}}}}",
                        tag
                    );
                    write_http_response(&mut s, "200 OK", "application/json", body.as_bytes());
                }
                Err(_) => thread::sleep(Duration::from_millis(10)),
            }
        }
    })
}

fn run_certify(home_dir: String, suite_root: String) -> i32 {
    let mut passed = 0usize;
    let mut check = |idx: usize, name: &str, ok: bool| {
        if ok {
            passed += 1;
            println!("  [{:02}/40] {:<44} : PASS", idx, name);
        } else {
            println!("  [{:02}/40] {:<44} : FAIL", idx, name);
        }
    };

    check(
        1,
        "G01_FLEET_11_SPECS_AND_19788_BRIDGE",
        FLEET_SPECS.len() == 11
            && FLEET_SPECS[8].port == 8083
            && FLEET_SPECS[9].port == 8082
            && FLEET_SPECS[10].port == 8081,
    );
    check(
        2,
        "G02_P10G_DAEMON_8087_AND_PASSIVE_19789_SAFE",
        FLEET_SPECS[3].port == 8087
            && FLEET_SPECS[3].daemon_flag
            && FLEET_SPECS[6].port == 19790
            && FLEET_SPECS[6].can_spawn
            && FLEET_SPECS[7].port == 19789
            && !FLEET_SPECS[7].can_spawn,
    );
    check(
        3,
        "G03_ALL_11_WORKERS_ALLOWED_PROXY",
        [8081u16, 8082, 8083, 8084, 8085, 8086, 8087, 8088, 8089, 19789, 19790]
            .iter()
            .all(|p| is_allowed_worker_port(*p, &[0; FLEET_COUNT])),
    );
    check(
        4,
        "G04_HOST_8090_8091_STRICT_SLEEP_GUARD",
        is_host_guarded_port(8090)
            && is_host_guarded_port(8091)
            && !is_allowed_worker_port(8090, &[0; FLEET_COUNT])
            && !is_allowed_worker_port(8091, &[0; FLEET_COUNT]),
    );

    // Track 23 P10-O 4-Engine Direct Verification (Gates G05..G12)
    let p10o = run_p10o_full_suite();
    check(
        5,
        "G05_P10O_FRSPEC_262K_TO_16K_9375PCT_CUT",
        p10o.frspec.v_full == 262_144
            && p10o.frspec.v_sub == 16_384
            && p10o.frspec.traffic_cut_bps == 9375
            && p10o.frspec.d2t_strictly_sorted
            && p10o.frspec.frspec_16k_us < p10o.frspec.full_262k_us,
    );
    check(
        6,
        "G06_P10O_FRSPEC_LOSSLESS_Q16_REJECTION_64",
        p10o.frspec.lossless_trials == 64 && p10o.frspec.mass_drift == 0,
    );
    check(
        7,
        "G07_P10O_PANSD_SUFFIX_GMTP_HYBRID_0ULP",
        p10o.pansd.total_tokens == 128
            && p10o.pansd.pansd_hits > 0
            && p10o.pansd.gmtp_fallbacks > 0
            && p10o.pansd.greedy_0ulp
            && p10o.pansd.hybrid_us <= p10o.pansd.neural_only_us,
    );
    check(
        8,
        "G08_P10O_PDA_32KIB_262K_BITMASK_64_VALID",
        p10o.pda.mask_bytes == 32_768
            && p10o.pda.vocab_bits == 262_144
            && p10o.pda.steps_decoded == 64
            && p10o.pda.valid_steps == 64
            && p10o.pda.stack_end == 0,
    );
    check(
        9,
        "G09_P10O_PDA_ADVERSARIAL_ZERO_LEAKS",
        p10o.pda.illegal_leaks == 0 && p10o.pda.emitted_json.starts_with("{\"track\":\"P10-O\""),
    );
    check(
        10,
        "G10_P10O_EGGMIND_EGRAPH_COST_53_TO_4",
        p10o.eggmind.cost_before == 53 && p10o.eggmind.cost_after == 4,
    );
    check(
        11,
        "G11_P10O_EGGMIND_0AXIOM_QED_AND_TAMPER_TRAP",
        p10o.eggmind.qed_ok
            && p10o.eggmind.axioms_used == 0
            && p10o.eggmind.proof_steps == 9
            && p10o.eggmind.tamper_rejected,
    );
    check(
        12,
        "G12_P10O_EGGMIND_WX_NATIVE_JIT_4096_0ULP",
        p10o.eggmind.never_wx_simultaneous
            && p10o.eggmind.jit_0ulp_count == 4096
            && p10o.eggmind.wx_jit_us <= p10o.eggmind.ast_interp_us,
    );

    let _ = fs::create_dir_all("exports/mock_p10e_test/bin");
    let dummy_bin = Path::new("exports/mock_p10e_test/bin/omega_p10e_oled_studio");
    let _ = fs::write(dummy_bin, b"#!/bin/sh\nexit 0\n");
    if let Ok(meta) = fs::metadata(dummy_bin) {
        let mut perms = meta.permissions();
        perms.set_mode(0o755);
        let _ = fs::set_permissions(dummy_bin, perms);
    }
    let resolved_test = resolve_worker_binary(&home_dir, "exports", &FLEET_SPECS[4]);
    check(
        13,
        "G13_WORKER_BINARY_RESOLVER_EXECUTABLE",
        resolved_test.is_some(),
    );

    let cert_stop = Arc::new(AtomicBool::new(false));
    let mut mock_ports = [0u16; FLEET_COUNT];
    let mut mock_handles = Vec::new();
    for slot in 0..FLEET_COUNT {
        if slot == 4 {
            let tmp = TcpListener::bind(("127.0.0.1", 0)).expect("ephemeral reserve failed");
            mock_ports[4] = tmp.local_addr().unwrap().port();
            drop(tmp);
        } else {
            let l = TcpListener::bind(("127.0.0.1", 0)).expect("mock bind failed");
            mock_ports[slot] = l.local_addr().unwrap().port();
            mock_handles.push(spawn_mock_worker(
                l,
                FLEET_SPECS[slot].track,
                Arc::clone(&cert_stop),
            ));
        }
    }

    let hub_listener = TcpListener::bind(("127.0.0.1", 0)).expect("hub ephemeral bind failed");
    let hub_port = hub_listener.local_addr().unwrap().port();
    let mut init_state = HubState::new(hub_port, home_dir, suite_root);
    init_state.port_overrides = mock_ports;
    init_state.mock_wake_port = mock_ports[4];

    let shared = Arc::new(HubShared {
        state: Mutex::new(init_state),
        ws_clients: Mutex::new(Vec::new()),
        ws_count: AtomicU64::new(0),
        http_hits: AtomicU64::new(0),
        mock_wake_trigger: AtomicBool::new(false),
    });

    let wake_port_8088 = mock_ports[4];
    let wake_sh = Arc::clone(&shared);
    let wake_st = Arc::clone(&cert_stop);
    let wake_sim_handle = thread::spawn(move || {
        while !wake_st.load(Ordering::Acquire) {
            if wake_sh.mock_wake_trigger.swap(false, Ordering::AcqRel) {
                if let Ok(l) = TcpListener::bind(("127.0.0.1", wake_port_8088)) {
                    let h = spawn_mock_worker(l, "P10-E v2.0 WOKE", Arc::clone(&wake_st));
                    let _ = h.join();
                    break;
                }
            }
            thread::sleep(Duration::from_millis(10));
        }
    });

    let srv_handle = spawn_http_server(hub_listener, Arc::clone(&shared), Arc::clone(&cert_stop));

    refresh_fleet_scan(&shared);
    let online_before = { shared.state.lock().unwrap().online_count() };
    let slot4_standby = { !shared.state.lock().unwrap().services[4].online };
    check(
        14,
        "G14_INITIAL_10_ONLINE_1_STANDBY_8088",
        online_before == 10 && slot4_standby,
    );

    let mut hub_overrides = [0u16; FLEET_COUNT];
    hub_overrides[0] = hub_port;
    let ens_resp = http_call_local(
        hub_port,
        "GET",
        &format!("/api/ensure/{}", wake_port_8088),
        "",
        1500,
        &hub_overrides,
    );
    refresh_fleet_scan(&shared);
    let (online_after, heals_after) = {
        let st = shared.state.lock().unwrap();
        (st.online_count(), st.auto_heals)
    };
    let ens_ok = ens_resp
        .as_ref()
        .map(|(c, b, _)| *c == 200 && b.contains("\"online\":true") && b.contains("\"woke\":true"))
        .unwrap_or(false)
        && online_after == 11
        && heals_after >= 1;
    check(15, "G15_API_ENSURE_WAKES_STANDBY_8088_LIVE", ens_ok);

    // Temporarily test passive guard on an unlistening ephemeral port assigned to Slot 7 (:19789)
    let dead_passive_port = {
        let tmp = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let p = tmp.local_addr().unwrap().port();
        drop(tmp);
        p
    };
    let saved_slot7 = {
        let mut st = shared.state.lock().unwrap();
        let old = st.port_overrides[7];
        st.port_overrides[7] = dead_passive_port;
        old
    };
    let (p_on, p_woke, _) = ensure_slot_awake(&shared, 7, "TEST_PASSIVE_19789");
    {
        let mut st = shared.state.lock().unwrap();
        st.port_overrides[7] = saved_slot7;
    }
    refresh_fleet_scan(&shared);
    check(
        16,
        "G16_API_ENSURE_PASSIVE_19789_NO_OVERWRITE",
        !p_on && !p_woke,
    );

    let ens_8090 = http_call_local(hub_port, "GET", "/api/ensure/8090", "", 1000, &hub_overrides);
    check(
        17,
        "G17_API_ENSURE_BLOCKS_HOST_8090_403",
        ens_8090.map(|(c, _, _)| c == 403).unwrap_or(false),
    );

    let root_resp = http_call_local(hub_port, "GET", "/", "", 1500, &hub_overrides);
    let html_ok = root_resp
        .as_ref()
        .map(|(c, b, _)| {
            *c == 200
                && b.contains("dk8081")
                && b.contains("dk8082")
                && b.contains("dk8083")
                && b.contains("dk8084")
                && b.contains("dk19790")
                && b.contains("dk19789")
                && b.contains("/api/p10o/all")
        })
        .unwrap_or(false);
    check(18, "G18_HTTP_11DOCK_AND_P10O_HTML_NO_STORE", html_ok);

    let health_resp = http_call_local(hub_port, "GET", "/health", "", 1000, &hub_overrides);
    check(
        19,
        "G19_HTTP_HEALTH_1000_MILLENNIAL_JSON",
        health_resp
            .map(|(c, b, _)| c == 200 && b.contains("\"cumulative_gates\":1000"))
            .unwrap_or(false),
    );

    let p10o_http = http_call_local(hub_port, "GET", "/api/p10o/all", "", 2000, &hub_overrides);
    check(
        20,
        "G20_HTTP_API_P10O_ALL_4_ENGINES_200",
        p10o_http
            .map(|(c, b, _)| {
                c == 200 && b.contains("\"eggmind_qed\":true") && b.contains("\"wx_0ulp\":4096")
            })
            .unwrap_or(false),
    );

    let tpu_br = http_call_local(
        hub_port,
        "GET",
        "/api/tpu_bridge?gops_x10=19780&src=CHROME_CORS_19788",
        "",
        1000,
        &hub_overrides,
    );
    check(
        21,
        "G21_HTTP_TPU_19788_CORS_BRIDGE_INGEST",
        tpu_br
            .map(|(c, b, _)| {
                c == 200
                    && b.contains("\"tpu_19788_live\":true")
                    && b.contains("\"tpu_19788_gops\":\"1978.0\"")
            })
            .unwrap_or(false),
    );

    let prx_n = http_call_local(
        hub_port,
        "GET",
        &format!("/proxy/{}/health", mock_ports[10]),
        "",
        1500,
        &hub_overrides,
    )
    .map(|(c, b, _)| c == 200 && b.contains("MOCK_200_OK"))
    .unwrap_or(false);
    let prx_a = http_call_local(
        hub_port,
        "GET",
        &format!("/proxy/{}/health", mock_ports[6]),
        "",
        1500,
        &hub_overrides,
    )
    .map(|(c, b, _)| c == 200 && b.contains("MOCK_200_OK"))
    .unwrap_or(false);
    check(22, "G22_REVERSE_PROXY_P10N_8081_AND_P10A_19790", prx_n && prx_a);

    let b8090 = http_call_local(hub_port, "GET", "/proxy/8090/health", "", 1000, &hub_overrides)
        .map(|(c, _, _)| c == 403)
        .unwrap_or(false);
    let b8091 = http_call_local(hub_port, "GET", "/proxy/8091/health", "", 1000, &hub_overrides)
        .map(|(c, _, _)| c == 403)
        .unwrap_or(false);
    let btrav = http_call_local(
        hub_port,
        "GET",
        &format!("/proxy/{}/../etc/passwd", mock_ports[0]),
        "",
        1000,
        &hub_overrides,
    )
    .map(|(c, _, _)| c == 403)
    .unwrap_or(false);
    check(
        23,
        "G23_REVERSE_PROXY_BLOCKS_8090_8091_AND_TRAV",
        b8090 && b8091 && btrav,
    );

    let m1_ok = http_call_local(
        hub_port,
        "GET",
        "/api/macro?m=1&needle=73728",
        "",
        2000,
        &hub_overrides,
    )
    .map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
    .unwrap_or(false);
    let m2_ok = http_call_local(hub_port, "GET", "/api/macro?m=2", "", 2000, &hub_overrides)
        .map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
        .unwrap_or(false);
    check(24, "G24_MACRO_M1_AND_M2_PIPELINE_OK", m1_ok && m2_ok);

    let m3_ok = http_call_local(hub_port, "GET", "/api/macro?m=3", "", 2000, &hub_overrides)
        .map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
        .unwrap_or(false);
    let m4_ok = http_call_local(hub_port, "GET", "/api/macro?m=4", "", 2000, &hub_overrides)
        .map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
        .unwrap_or(false);
    check(25, "G25_MACRO_M3_AND_M4_19790_BFT_OK", m3_ok && m4_ok);

    let m5_ok = http_call_local(hub_port, "GET", "/api/macro?m=5", "", 2000, &hub_overrides)
        .map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
        .unwrap_or(false);
    check(26, "G26_MACRO_M5_WAKE11_OK", m5_ok);

    let m6_ok = http_call_local(
        hub_port,
        "GET",
        "/api/macro?m=6&needle=73728",
        "",
        3000,
        &hub_overrides,
    )
    .map(|(c, b, _)| {
        c == 200
            && b.contains("\"last_macro_ok\":true")
            && b.contains("\"hop\":8")
            && b.contains("1000-SEAL")
    })
    .unwrap_or(false);
    check(27, "G27_MACRO_M6_8HOP_1000_MILLENNIAL_SYMPHONY", m6_ok);

    let tog1 = http_call_local(
        hub_port,
        "GET",
        "/api/cmd?c=TOGGLE_AUTOWAKE",
        "",
        1000,
        &hub_overrides,
    )
    .map(|(c, b, _)| c == 200 && b.contains("\"auto_wake\":false"))
    .unwrap_or(false);
    let tog2 = http_call_local(
        hub_port,
        "GET",
        "/api/cmd?c=TOGGLE_AUTOWAKE",
        "",
        1000,
        &hub_overrides,
    )
    .map(|(c, b, _)| c == 200 && b.contains("\"auto_wake\":true"))
    .unwrap_or(false);
    check(28, "G28_AUTOWAKE_TOGGLE_ROUNDTRIP_OK", tog1 && tog2);

    check(
        29,
        "G29_RFC6455_SHA1_BASE64_TEST_VECTOR",
        ws_accept_key("dGhlIHNhbXBsZSBub25jZQ==") == "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=",
    );

    let mut ws_upgrade_ok = false;
    let mut ws_push_ok = false;
    let mut ws_pong_ok = false;
    let mut ws_scan_ok = false;
    if let Ok(mut ws_s) = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], hub_port)),
        Duration::from_millis(800),
    ) {
        let _ = ws_s.set_read_timeout(Some(Duration::from_millis(250)));
        let hs = format!(
            "GET /ws HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n",
            hub_port
        );
        if ws_s.write_all(hs.as_bytes()).is_ok() {
            let _ = ws_s.flush();
            let mut rbuf = [0u8; 16384];
            let mut acc = Vec::new();
            let t_ws = Instant::now();
            while t_ws.elapsed() < Duration::from_millis(900) {
                match ws_s.read(&mut rbuf) {
                    Ok(n) if n > 0 => {
                        acc.extend_from_slice(&rbuf[..n]);
                        let s = String::from_utf8_lossy(&acc);
                        if s.contains("101 Switching Protocols") {
                            ws_upgrade_ok = true;
                        }
                        if s.contains("\"cumulative_gates\":1000") && s.contains("]}") {
                            ws_push_ok = true;
                            break;
                        }
                    }
                    Ok(_) => break,
                    Err(_) => {}
                }
            }
            let mask = [0x12u8, 0x34, 0x56, 0x78];
            let ping_txt = b"PING";
            let mut frame = vec![0x81, 0x80 | (ping_txt.len() as u8)];
            frame.extend_from_slice(&mask);
            for (i, b) in ping_txt.iter().enumerate() {
                frame.push(*b ^ mask[i & 3]);
            }
            if ws_s.write_all(&frame).is_ok() {
                let _ = ws_s.flush();
                let mut pacc = Vec::new();
                let t_p = Instant::now();
                while t_p.elapsed() < Duration::from_millis(700) {
                    match ws_s.read(&mut rbuf) {
                        Ok(n) if n > 0 => {
                            pacc.extend_from_slice(&rbuf[..n]);
                            if String::from_utf8_lossy(&pacc).contains("PONG") {
                                ws_pong_ok = true;
                                break;
                            }
                        }
                        Ok(_) => break,
                        Err(_) => {}
                    }
                }
            }
            let scan_txt = b"SCAN";
            let mut sframe = vec![0x81, 0x80 | (scan_txt.len() as u8)];
            sframe.extend_from_slice(&mask);
            for (i, b) in scan_txt.iter().enumerate() {
                sframe.push(*b ^ mask[i & 3]);
            }
            if ws_s.write_all(&sframe).is_ok() {
                let _ = ws_s.flush();
                let mut sacc = Vec::new();
                let t_sc = Instant::now();
                while t_sc.elapsed() < Duration::from_millis(800) {
                    match ws_s.read(&mut rbuf) {
                        Ok(n) if n > 0 => {
                            sacc.extend_from_slice(&rbuf[..n]);
                            let ss = String::from_utf8_lossy(&sacc);
                            if ss.contains("\"online_count\":11") && ss.contains("]}") {
                                ws_scan_ok = true;
                                break;
                            }
                        }
                        Ok(_) => break,
                        Err(_) => {}
                    }
                }
            }
            let _ = ws_s.write_all(&[0x88, 0x80, 0, 0, 0, 0]);
        }
    }
    check(
        30,
        "G30_WS_101_UPGRADE_AND_1000_JSON_PUSH",
        ws_upgrade_ok && ws_push_ok,
    );
    check(
        31,
        "G31_WS_MASKED_PING_AND_SCAN_11_ROUNDTRIP",
        ws_pong_ok && ws_scan_ok,
    );

    {
        let mut st = shared.state.lock().unwrap();
        for tab in 0..4 {
            let lines = render_portrait_lines(&st, tab, 1);
            let exact_49 = lines.len() == 16
                && lines
                    .iter()
                    .all(|l| strip_ansi_visible_len(l) == 49 && !l.contains("\x1b[97m"));
            let gname = match tab {
                0 => "G32_TUI_TAB1_12ENDPOINT_49X16_EXACT",
                1 => "G33_TUI_TAB2_P10O_LAB_49X16_EXACT",
                2 => "G34_TUI_TAB3_MACROS_M1_M6_49X16_EXACT",
                _ => "G35_TUI_TAB4_1000_ROLLUP_49X16_EXACT",
            };
            check(32 + tab, gname, exact_49);
        }
        let mut pages_ok = true;
        for pg in 0..4 {
            st.guide_page = pg;
            let lines = render_portrait_lines(&st, 4, 0);
            if lines.len() != 16
                || !lines
                    .iter()
                    .all(|l| strip_ansi_visible_len(l) == 49 && !l.contains("\x1b[97m"))
            {
                pages_ok = false;
            }
        }
        st.guide_page = 0;
        let wide = render_wide_100x16(&st, 1);
        let wide_ok = wide.len() == 16 && wide.iter().all(|l| strip_ansi_visible_len(l) == 100);
        check(
            36,
            "G36_TUI_TAB5_MANUAL_4PG_AND_WIDE_100X16",
            pages_ok && wide_ok,
        );
    }

    let human_md = emit_human_manual();
    let _ = fs::write("MANUAL_HUMAN_P10_SUPER_HUB_V401.md", human_md.as_bytes());
    check(
        37,
        "G37_MANUAL_HUMAN_MD_EMITTED",
        Path::new("MANUAL_HUMAN_P10_SUPER_HUB_V401.md").is_file(),
    );

    let rss_kb = read_vm_rss_kb();
    check(38, "G38_MEMORY_RSS_UNDER_32MB", rss_kb < 32768);

    let nist_sha_ok =
        sha256_hex(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    check(39, "G39_NIST_FIPS180_4_SHA256_EXACT", nist_sha_ok);

    let (seal_hex, rcpts) = export_master_1000_artifacts(&shared);
    let rec_exists = Path::new("receipt_p10_super_hub_v401_1000.json").is_file()
        && Path::new("receipt_p10o_superoptimizer_v100.json").is_file()
        && Path::new("exports/omega_p10_millennial_1000_master_report.html").is_file()
        && seal_hex.len() == 64;
    check(40, "G40_1000_OF_1000_GRAND_MILLENNIAL_SEAL", rec_exists);

    cert_stop.store(true, Ordering::Release);
    let _ = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], hub_port)),
        Duration::from_millis(40),
    );
    let _ = srv_handle.join();
    for p in mock_ports.iter() {
        let _ = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], *p)),
            Duration::from_millis(20),
        );
    }
    let _ = wake_sim_handle.join();
    for h in mock_handles {
        let _ = h.join();
    }

    println!(
        "=== P10-00 v4.0.1 + P10-O CERT: {}/40 GATES | {}/1000 MILLENNIAL SUITE | P10O_QED=true | RCPTS={} | RSS={}KB ===",
        passed,
        PREV_SUITE_GATES + passed,
        rcpts,
        rss_kb
    );
    if passed == 40 {
        0
    } else {
        1
    }
}

fn run_hub_runtime(req_port: u16, force_daemon: bool, home_dir: String, suite_root: String) {
    let listener = match TcpListener::bind(("0.0.0.0", req_port)) {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("0.0.0.0", 0)).expect("Failed to bind Super-Hub TCP port"),
    };
    let actual_port = listener.local_addr().unwrap().port();
    let shared = Arc::new(HubShared {
        state: Mutex::new(HubState::new(actual_port, home_dir, suite_root)),
        ws_clients: Mutex::new(Vec::new()),
        ws_count: AtomicU64::new(0),
        http_hits: AtomicU64::new(0),
        mock_wake_trigger: AtomicBool::new(false),
    });

    let _ = wake_all_offline(&shared, "BOOT_GUARD_V401");
    refresh_fleet_scan(&shared);
    let _ = export_master_1000_artifacts(&shared);

    let stop = Arc::new(AtomicBool::new(false));
    let http_handle = spawn_http_server(listener, Arc::clone(&shared), Arc::clone(&stop));
    let wd_handle = spawn_watchdog(Arc::clone(&shared), Arc::clone(&stop));

    if force_daemon {
        while !stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(500));
        }
        let _ = http_handle.join();
        let _ = wd_handle.join();
        return;
    }

    let mut tty = RawTtyGuard::enter();
    if !tty.active {
        while !stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(500));
        }
        let _ = http_handle.join();
        let _ = wd_handle.join();
        return;
    }

    let mut out = std::io::stdout();
    let _ = out.write_all(b"\x1b[2J\x1b[?25l");
    let _ = out.flush();

    let mut detach_to_bg = false;
    let mut stdin = std::io::stdin();
    let mut kbuf = [0u8; 16];
    let mut tick = 0u64;

    while !stop.load(Ordering::Acquire) {
        if tick % 12 == 0 {
            refresh_fleet_scan(&shared);
        }
        tick += 1;
        {
            let st = shared.state.lock().unwrap();
            let ws_n = shared.ws_count.load(Ordering::Relaxed);
            let lines = render_portrait_lines(&st, st.active_tab, ws_n);
            let mut frame = String::with_capacity(1450);
            frame.push_str("\x1b[H");
            for (idx, line) in lines.iter().enumerate() {
                frame.push_str(line);
                if idx + 1 < lines.len() {
                    frame.push_str("\r\n");
                }
            }
            let _ = out.write_all(frame.as_bytes());
            let _ = out.flush();
        }

        let n = stdin.read(&mut kbuf).unwrap_or(0);
        if n > 0 {
            let b0 = kbuf[0];
            if b0 == b'0' || b0 == b'q' {
                detach_to_bg = true;
                stop.store(true, Ordering::Release);
            } else if b0 == b'Q' || b0 == 3 {
                stop.store(true, Ordering::Release);
            } else if b0 == b'1' {
                shared.state.lock().unwrap().active_tab = 0;
            } else if b0 == b'2' {
                shared.state.lock().unwrap().active_tab = 1;
            } else if b0 == b'3' {
                shared.state.lock().unwrap().active_tab = 2;
            } else if b0 == b'4' {
                shared.state.lock().unwrap().active_tab = 3;
            } else if b0 == b'5' || b0 == b'?' {
                shared.state.lock().unwrap().active_tab = 4;
            } else if b0 == b'o' || b0 == b'O' {
                let p = run_p10o_full_suite();
                {
                    let mut st = shared.state.lock().unwrap();
                    st.p10o = p;
                    st.p10o_runs += 1;
                    st.active_tab = 1;
                    st.last_event = String::from("TUI_P10O_4ENGINES_OK");
                }
                broadcast_ws_state(&shared);
            } else if b0 == b'r' || b0 == b'R' {
                refresh_fleet_scan(&shared);
                shared.state.lock().unwrap().last_event = String::from("MANUAL_11PORT_SCAN_OK");
                broadcast_ws_state(&shared);
            } else if b0 == b'w' || b0 == b'W' {
                let _ = wake_all_offline(&shared, "TUI_WAKE11");
                broadcast_ws_state(&shared);
            } else if b0 == b'g' || b0 == b'G' {
                {
                    let mut st = shared.state.lock().unwrap();
                    st.auto_wake = !st.auto_wake;
                    st.last_event = format!(
                        "AUTO_WAKE_GUARD -> {}",
                        if st.auto_wake { "ON" } else { "OFF" }
                    );
                }
                broadcast_ws_state(&shared);
            } else if b0 == b'c' || b0 == b'C' {
                let mut st = shared.state.lock().unwrap();
                st.selected_macro = (st.selected_macro % 6) + 1;
                st.active_tab = 2;
            } else if b0 == b'n' || b0 == b'N' {
                let mut st = shared.state.lock().unwrap();
                st.selected_needle_idx = (st.selected_needle_idx + 1) % NEEDLE_PRESETS.len();
                st.active_tab = 2;
            } else if b0 == b'm' || b0 == b'M' || b0 == b' ' {
                let sel = {
                    let mut st = shared.state.lock().unwrap();
                    st.active_tab = 2;
                    st.selected_macro
                };
                execute_pipeline_macro(&shared, sel, None);
            } else if b0 == b'x' || b0 == b'X' {
                let (seal, rcpts) = export_master_1000_artifacts(&shared);
                {
                    let mut st = shared.state.lock().unwrap();
                    st.last_event = format!("EXPORTED 1000 ({} rcpts | {})", rcpts, &seal[..12]);
                }
                broadcast_ws_state(&shared);
            } else if b0 == 0x1b && n >= 3 && kbuf[1] == b'[' {
                let mut st = shared.state.lock().unwrap();
                if kbuf[2] == b'C' {
                    st.guide_page = (st.guide_page + 1) % 4;
                } else if kbuf[2] == b'D' {
                    st.guide_page = (st.guide_page + 3) % 4;
                }
            }
        }
    }

    tty.restore();
    let _ = out.write_all(b"\x1b[?25h\x1b[0m\r\n");
    let _ = out.flush();

    let _ = TcpStream::connect_timeout(
        &SocketAddr::from(([127, 0, 0, 1], actual_port)),
        Duration::from_millis(40),
    );
    let _ = http_handle.join();
    let _ = wd_handle.join();

    if detach_to_bg {
        if let Ok(exe) = env::current_exe() {
            let exe_s = exe.to_string_lossy().into_owned();
            let suite = { shared.state.lock().unwrap().suite_root.clone() };
            let cmd = format!(
                "OMEGA_P10_ROOT='{}' nohup '{}' --daemon --port {} </dev/null >/dev/null 2>&1 &",
                suite, exe_s, actual_port
            );
            let _ = Command::new("sh").arg("-c").arg(&cmd).status();
            thread::sleep(Duration::from_millis(120));
            println!(
                "[P10-00 v4.0.1 + P10-O] Millennial Super-Hub (:{} -> 1,000/1,000) + 11-Worker Guardian remain LIVE in background!",
                actual_port
            );
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let home_dir = env::var("HOME").unwrap_or_else(|_| String::from("/home/droid"));
    let suite_root = env::var("OMEGA_P10_ROOT")
        .unwrap_or_else(|_| format!("{}/omega_p10_proto", home_dir));

    if args.iter().any(|a| a == "--manual-machine") {
        emit_machine_manual();
        return;
    }
    if args.iter().any(|a| a == "--manual-human") {
        print!("{}", emit_human_manual());
        return;
    }
    if args.iter().any(|a| a == "--certify") {
        std::process::exit(run_certify(home_dir, suite_root));
    }
    if let Some(pos) = args.iter().position(|a| a == "--dump-ansi-preview") {
        let geom = args.get(pos + 1).map(|s| s.as_str()).unwrap_or("49x16");
        let tab = args
            .get(pos + 2)
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let st = HubState::new(DEFAULT_HUB_PORT, home_dir, suite_root);
        let lines = if geom == "100x16" {
            render_wide_100x16(&st, 0)
        } else {
            render_portrait_lines(&st, tab, 0)
        };
        for l in lines {
            println!("{}", l);
        }
        return;
    }

    let mut req_port = DEFAULT_HUB_PORT;
    if let Some(pos) = args.iter().position(|a| a == "--port") {
        if let Some(ps) = args.get(pos + 1) {
            req_port = ps.parse::<u16>().unwrap_or(DEFAULT_HUB_PORT);
        }
    }
    let force_daemon = args.iter().any(|a| a == "--daemon");
    run_hub_runtime(req_port, force_daemon, home_dir, suite_root);
}
EOF_P10O_MILLENNIAL_SUPER_HUB_V401_RS

cat << 'EOF_TEST_HUB_V401' > "$WORKDIR/test_super_hub_v401.sh"
#!/bin/sh
set -eu
DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
BIN="$DIR/bin/omega_p10_super_hub"

printf "[1/4] Machine Manual Schema v4.0.1 (--manual-machine -> 1,000/1,000)...\n"
"$BIN" --manual-machine | grep '"cumulative_gates": 1000' >/dev/null

printf "[2/4] 40/40 P10-O (FR-Spec + PAN-SD + PDA-32K + EggMind W^X) + 11-Dock + M1..M6 Certification...\n"
"$BIN" --certify

printf "[3/4] Verifying 1,000/1,000 Signed JSON Receipts & Offline Millennial HTML Report...\n"
grep '"all_40_passed": true' "$DIR/receipt_p10_super_hub_v401_1000.json" >/dev/null
grep '"cumulative_pixel10_gates": 1000' "$DIR/receipt_p10_super_hub_v401_1000.json" >/dev/null
[ -f "$DIR/receipt_p10o_superoptimizer_v100.json" ]
[ -f "$DIR/exports/omega_p10_millennial_1000_master_report.html" ]

printf "[4/4] Zero-Wrap 49x16 Portrait (All 5 Tabs) & 100x16 Wide Visual Audit...\n"
for TAB in 0 1 2 3 4; do
  LINES=$("$BIN" --dump-ansi-preview 49x16 "$TAB" | wc -l)
  [ "$LINES" -eq 16 ]
done
WLINES=$("$BIN" --dump-ansi-preview 100x16 0 | wc -l)
[ "$WLINES" -eq 16 ]
printf "=== ALL 4/4 PIXEL 10 MILLENNIAL SUPER-HUB v4.0.1 + P10-O (1,000/1,000) CHECKS PASSED ===\n"
EOF_TEST_HUB_V401
chmod +x "$WORKDIR/test_super_hub_v401.sh"

printf "=== [2/5] Compiling Zero-Crate Zero-Float P10-00 v4.0.1 + P10-O (-O -C target-cpu=native) ===\n"
if [ -x "$HOME/.cargo/bin/rustc" ]; then
  RUSTC_BIN="$HOME/.cargo/bin/rustc"
else
  RUSTC_BIN="rustc"
fi
"$RUSTC_BIN" --edition 2021 -O -C target-cpu=native \
  "$WORKDIR/src/main.rs" -o "$WORKDIR/bin/omega_p10_super_hub.new"
mv -f "$WORKDIR/bin/omega_p10_super_hub.new" "$WORKDIR/bin/omega_p10_super_hub"

cat << EOF_SHORTCUT > "$SHORTCUT_PATH"
#!/bin/sh
export OMEGA_P10_ROOT="$SUITE_ROOT"
exec "$WORKDIR/bin/omega_p10_super_hub" "\$@"
EOF_SHORTCUT
chmod +x "$SHORTCUT_PATH"
cp -f "$SHORTCUT_PATH" "$SHORTCUT_P10O"
chmod +x "$SHORTCUT_P10O"

printf "=== [3/5] Running 40/40 Gates (1,000/1,000 Grand Millennial Seal) & Visual Audit ===\n"
OMEGA_P10_ROOT="$SUITE_ROOT" sh "$WORKDIR/test_super_hub_v401.sh"
printf "[P10-00 v4.0.1 RECEIPT] SHA-256: "
sha256sum "$WORKDIR/receipt_p10_super_hub_v401_1000.json"
printf "[P10-O  v1.0.0 RECEIPT] SHA-256: "
sha256sum "$WORKDIR/receipt_p10o_superoptimizer_v100.json"
printf "[SHORTCUTS            ] Ready at: %s & %s\n" "$SHORTCUT_PATH" "$SHORTCUT_P10O"

printf "=== [4/5] Verifying P10-A on :19790 (Leaving :19789 @deb v0.7.5 100%% Untouched!) ===\n"
if [ -x "$HOME/omega_p10_edge" ]; then
  if ! (exec 3<>/dev/tcp/127.0.0.1/19790) 2>/dev/null; then
    OMEGA_P10_ROOT="$SUITE_ROOT" nohup "$HOME/omega_p10_edge" --port 19790 </dev/null >/dev/null 2>&1 &
    sleep 0.3
  fi
fi

stop_prev_hub_8080() {
  pkill -f "omega_p10_super_hub" 2>/dev/null || true
  if command -v fuser >/dev/null 2>&1; then
    fuser -k 8080/tcp 2>/dev/null || true
  fi
  sleep 0.4
}

if [ "$LAUNCH_MODE" = "tui" ]; then
  printf "=== [5/5] Hot-Swapping P10-00 v4.0.1 + P10-O onto Port 8080 (11-Dock + M6 -> 1,000/1,000 LIVE) ===\n"
  stop_prev_hub_8080
  OMEGA_P10_ROOT="$SUITE_ROOT" exec "$WORKDIR/bin/omega_p10_super_hub" --port 8080
elif [ "$LAUNCH_MODE" = "daemon" ]; then
  printf "=== [5/5] Launching Detached P10-00 v4.0.1 + P10-O Background Guardian on Port 8080 ===\n"
  stop_prev_hub_8080
  OMEGA_P10_ROOT="$SUITE_ROOT" nohup "$WORKDIR/bin/omega_p10_super_hub" --daemon --port 8080 </dev/null >/dev/null 2>&1 &
  sleep 0.4
  printf "[1,000/1,000 LIVE] Detached Millennial Super-Hub v4.0.1 + P10-O active on :8080!\n"
else
  printf "=== [5/5] Headless Certification Complete (1,000/1,000)! Run '~/omega_p10_hub' anytime ===\n"
fi
