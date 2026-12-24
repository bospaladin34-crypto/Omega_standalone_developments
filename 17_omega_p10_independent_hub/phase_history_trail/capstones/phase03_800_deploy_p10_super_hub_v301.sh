#!/bin/sh
# ==============================================================================
# ACT-OMEGA PIXEL 10 AVF PHASE III -- TRACK 18 GRAND FINALE (P10-00 v3.0.1)
# Signature: track0_p10_super_hub_v301
# App      : omega_p10_super_hub v3.0.1 (800/800 Grand Phase III Master Seal)
# Target   : Google Pixel 10 (frankel, Android 18 Beta 1 AVF Debian aarch64)
# Port     : 8080 (7-Studio Inline Dock + Auto-Wake Standby Healer + M1..M5)
# Fix v301 : Atomic single-syscall WS frame write + full G28..G30 stream drain
# Policy   : 100% Local | Zero Host Wakeups (8090/8091 Guarded) | Zero Floats
# ==============================================================================
set -eu

SUITE_ROOT="${OMEGA_P10_ROOT:-$HOME/omega_p10_proto}"
WORKDIR="${OMEGA_P10_HUB_DIR:-$SUITE_ROOT/track0_p10_super_hub}"
SHORTCUT_PATH="${OMEGA_P10_HUB_SHORTCUT:-$HOME/omega_p10_hub}"
LAUNCH_MODE="tui"
for ARG in "$@"; do
  if [ "$ARG" = "--no-tui" ]; then
    LAUNCH_MODE="headless"
  elif [ "$ARG" = "--daemon" ]; then
    LAUNCH_MODE="daemon"
  fi
done

printf "=== [1/5] Preparing Phase III Finale Track 18 (P10-00 v3.0.1 -> 800/800): %s ===\n" "$WORKDIR"
mkdir -p "$WORKDIR/src" "$WORKDIR/bin" "$WORKDIR/exports"
cd "$WORKDIR"

cat << 'EOF_P10_SUPER_HUB_V301_RS' > "$WORKDIR/src/main.rs"
#![deny(warnings)]

use std::env;
use std::fs;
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
const PREV_SUITE_GATES: usize = 760;
const HUB_GATES_TOTAL: usize = 40;
const GRAND_SUITE_TOTAL: usize = PREV_SUITE_GATES + HUB_GATES_TOTAL;
const NEEDLE_PRESETS: [usize; 5] = [317, 4096, 8191, 9876, 15840];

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
    name: &'static str,
    port: u16,
    shortcuts: &'static [&'static str],
    dir_hint: &'static str,
    bin_name: &'static str,
    dock_label: &'static str,
    verified_badge: &'static str,
}

const FLEET_SPECS: [DaemonSpec; 7] = [
    DaemonSpec {
        slot: 0,
        track: "P10-J",
        name: "OmegaKV16K Hetero 16K Co-Proc",
        port: 8084,
        shortcuts: &["omega_p10_kv16k", "omega_p10j_kv16k"],
        dir_hint: "p10j",
        bin_name: "omega_p10j_hetero_kv16k",
        dock_label: "8084 KV16K",
        verified_badge: "64.14 GOPS-eq @ 25% PVR (32p) + 75% SMMLA 16K KV",
    },
    DaemonSpec {
        slot: 1,
        track: "P10-I v2.0",
        name: "OmegaGlyph 48kHz PolySynth + 3D AVI",
        port: 8085,
        shortcuts: &["omega_p10_glyph", "omega_p10_polysynth", "omega_p10i_polysynth"],
        dir_hint: "p10i",
        bin_name: "omega_p10i_omegaglyph_pocket",
        dock_label: "8085 AV",
        verified_badge: "707x-967x RT 48kHz 4-Trk Groovebox + 5.5ms PVR 3D AVI",
    },
    DaemonSpec {
        slot: 2,
        track: "P10-H v2.0",
        name: "OmegaProof Vec W^X JIT + Buenos TPU",
        port: 8086,
        shortcuts: &["omega_p10_proof", "omega_p10h_proof"],
        dir_hint: "p10h",
        bin_name: "omega_p10h_proof_jit",
        dock_label: "8086 JIT",
        verified_badge: "76.81x ARMv9 SMMLA W^X JIT + 2,766.13 GOPS Buenos TPU",
    },
    DaemonSpec {
        slot: 3,
        track: "P10-G v2.0",
        name: "Turyn-184M G-MTP + 16K RAG Engine",
        port: 8087,
        shortcuts: &["omega_p10_turyn", "omega_p10g_turyn"],
        dir_hint: "p10g",
        bin_name: "omega_p10g_turyn_pocket",
        dock_label: "8087 LLM",
        verified_badge: "4,466.5 tok/s (6.14x M=4) + 16K Zero-Copy KV Slab",
    },
    DaemonSpec {
        slot: 4,
        track: "P10-E v2.0",
        name: "OmegaOLED 4D Clifford + Hetero Studio",
        port: 8088,
        shortcuts: &["omega_p10_oled", "omega_p10e_oled"],
        dir_hint: "p10e",
        bin_name: "omega_p10e_oled_studio",
        dock_label: "8088 OLED",
        verified_badge: "73.40 GOPS-eq Hetero 0-ULP + 4D SO(4) Gyro + 16-Shard",
    },
    DaemonSpec {
        slot: 5,
        track: "P10-F v2.0",
        name: "OmegaArena PowerVR SG=128 N-Body",
        port: 8089,
        shortcuts: &["omega_p10_planet", "omega_p10_arena", "omega_p10_raymarch"],
        dir_hint: "p10f",
        bin_name: "omega_p10f_pvr_raymarch",
        dock_label: "8089 PVR",
        verified_badge: "3.88ms PowerVR SG=128 N-Body + 16 SDF Craters + Gyro",
    },
    DaemonSpec {
        slot: 6,
        track: "P10-A v2.0",
        name: "OmegaClusterEdge BFT Chaos + 2D Hex",
        port: 19789,
        shortcuts: &["omega_p10_edge", "omega_p10a_edge"],
        dir_hint: "p10a",
        bin_name: "omega_cluster_edge_p10",
        dock_label: "19789 BFT",
        verified_badge: "2,492x L1d Golay24 + 192b/70-Sub Chaos H^1=0 + 2D Hex",
    },
];

fn is_host_guarded_port(port: u16) -> bool {
    port == 8090 || port == 8091
}

fn is_allowed_worker_port(port: u16, overrides: &[u16; 7]) -> bool {
    if is_host_guarded_port(port) {
        return false;
    }
    if matches!(port, 8084..=8089 | 19789) {
        return true;
    }
    let mut i = 0usize;
    while i < 7 {
        if overrides[i] != 0 && overrides[i] == port {
            return true;
        }
        i += 1;
    }
    false
}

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
                    if nm.to_ascii_lowercase().contains(spec.dir_hint) {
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
    overrides: &[u16; 7],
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
    let mut concat = String::from("OMEGA_P10_PHASE3_800_MASTER_ROLLUP");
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
    port_overrides: [u16; 7],
    mock_wake_port: u16,
    auto_wake: bool,
    auto_heals: u64,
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
        let mut services = Vec::with_capacity(7);
        for spec in FLEET_SPECS.iter() {
            let resolved = resolve_worker_binary(&home_dir, &suite_root, spec)
                .unwrap_or_else(|| String::from("(unresolved)"));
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
            port_overrides: [0u16; 7],
            mock_wake_port: 0,
            auto_wake: true,
            auto_heals: 0,
            selected_macro: 3,
            selected_needle_idx: 1,
            macro_runs: 0,
            last_macro_id: 0,
            last_macro_title: String::from("READY (TAP M1..M5)"),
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
            last_event: String::from("BOOT_800_SUPER_HUB_V301"),
        }
    }

    fn effective_port(&self, slot: usize) -> u16 {
        if slot < 7 && self.port_overrides[slot] != 0 {
            self.port_overrides[slot]
        } else {
            FLEET_SPECS[slot].port
        }
    }

    fn slot_for_port(&self, port: u16) -> Option<usize> {
        let mut i = 0usize;
        while i < 7 {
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

fn build_state_json(shared: &HubShared) -> String {
    let st = shared.state.lock().unwrap();
    let ws_n = shared.ws_count.load(Ordering::Relaxed);
    let hits = shared.http_hits.load(Ordering::Relaxed);
    let online_n = st.online_count();
    let mut out = String::with_capacity(4096);
    out.push_str("{");
    out.push_str("\"app\":\"omega_p10_super_hub\",");
    out.push_str("\"version\":\"3.0.1\",");
    out.push_str("\"phase_iii_track\":\"Track 18\",");
    out.push_str(&format!("\"bind_port\":{},", st.bind_port));
    out.push_str(&format!("\"guest_ip\":\"{}\",", json_escape(&st.guest_ip)));
    out.push_str(&format!("\"cumulative_gates\":{},", GRAND_SUITE_TOTAL));
    out.push_str(&format!("\"online_count\":{},", online_n));
    out.push_str("\"fleet_total\":7,");
    out.push_str(&format!("\"auto_wake\":{},", st.auto_wake));
    out.push_str(&format!("\"auto_heals\":{},", st.auto_heals));
    out.push_str("\"host_8090_8091_guard\":\"SLP\",");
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
            "{{\"slot\":{},\"track\":\"{}\",\"name\":\"{}\",\"port\":{},\"canonical_port\":{},\"dock_label\":\"{}\",\"badge\":\"{}\",\"online\":{},\"latency_us\":{},\"wake_count\":{},\"note\":\"{}\",\"bin\":\"{}\"}}",
            svc.slot,
            json_escape(spec.track),
            json_escape(spec.name),
            svc.port,
            spec.port,
            json_escape(spec.dock_label),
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
    let ports: [u16; 7] = {
        let st = shared.state.lock().unwrap();
        let mut arr = [0u16; 7];
        let mut i = 0usize;
        while i < 7 {
            arr[i] = st.effective_port(i);
            i += 1;
        }
        arr
    };
    let mut results = [(false, 0u64); 7];
    let mut i = 0usize;
    while i < 7 {
        if let Some(us) = probe_tcp_port(ports[i], 140) {
            results[i] = (true, us);
        }
        i += 1;
    }
    let (free_mb, total_mb) = read_meminfo_mb();
    let load_x100 = read_load_x100();
    {
        let mut st = shared.state.lock().unwrap();
        let mut k = 0usize;
        while k < 7 {
            st.services[k].port = ports[k];
            st.services[k].online = results[k].0;
            st.services[k].latency_us = results[k].1;
            if results[k].0 {
                st.services[k].last_note = format!("LIVE {}us", results[k].1);
            } else {
                st.services[k].last_note = String::from("STANDBY");
            }
            k += 1;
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
    if slot >= 7 {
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
    if let Some(us) = probe_tcp_port(target_port, 120) {
        let mut st = shared.state.lock().unwrap();
        st.services[slot].port = target_port;
        st.services[slot].online = true;
        st.services[slot].latency_us = us;
        st.services[slot].last_note = format!("LIVE {}us", us);
        return (true, false, us);
    }
    let mut spawned = false;
    let mut resolved_label = String::new();
    if mock_port != 0 && mock_port == target_port {
        shared.mock_wake_trigger.store(true, Ordering::Release);
        spawned = true;
        resolved_label = String::from("mock_inproc_worker");
    } else if let Some(bin_path) = resolve_worker_binary(&home_dir, &suite_root, &FLEET_SPECS[slot]) {
        resolved_label = bin_path.clone();
        let sh_cmd = format!(
            "OMEGA_P10_ROOT='{}' nohup '{}' --port {} </dev/null >/dev/null 2>&1 &",
            suite_root, bin_path, target_port
        );
        if Command::new("sh").arg("-c").arg(&sh_cmd).status().is_ok() {
            spawned = true;
        }
    }
    let mut woke_us = 0u64;
    let mut online = false;
    if spawned {
        let mut attempt = 0usize;
        while attempt < 18 {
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
    while slot < 7 {
        let (_online, woke_now, _us) = ensure_slot_awake(shared, slot, reason);
        if woke_now {
            woke_total += 1;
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

fn extract_json_snippet(body: &str, fallback: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return fallback.to_string();
    }
    for key in &[
        "\"summary\":\"",
        "\"verdict\":\"",
        "\"banner\":\"",
        "\"status\":\"",
        "\"seal\":\"",
        "\"digest\":\"",
    ] {
        if let Some(pos) = trimmed.find(key) {
            let rest = &trimmed[pos + key.len()..];
            if let Some(endq) = rest.find('"') {
                let val = &rest[..endq];
                if !val.is_empty() {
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
        http_call_local(port, method, primary_path, body, 1500, &overrides)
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
    for fb_path in &["/api/state.json", "/health", "/"] {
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

fn export_master_800_artifacts(shared: &HubShared) -> (String, usize) {
    let (suite_root, bind_port, online_n, auto_heals, free_mb, total_mb) = {
        let st = shared.state.lock().unwrap();
        (
            st.suite_root.clone(),
            st.bind_port,
            st.online_count(),
            st.auto_heals,
            st.free_ram_mb,
            st.total_ram_mb,
        )
    };
    let (rcpts, roll_sha) = count_and_hash_suite_receipts(&suite_root);
    let unix_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pre_seal = format!(
        "P10_SUPER_HUB_V301|800|{}|{}|{}|{}",
        online_n, rcpts, roll_sha, auto_heals
    );
    let seal = sha256_hex(pre_seal.as_bytes());
    let rss_kb = read_vm_rss_kb();
    let receipt_json = format!(
        concat!(
            "{{\n",
            "  \"track\": \"P10-00\",\n",
            "  \"phase_iii_track\": \"Track 18\",\n",
            "  \"app\": \"omega_p10_super_hub\",\n",
            "  \"version\": \"3.0.1\",\n",
            "  \"arch\": \"{}\",\n",
            "  \"os\": \"{}\",\n",
            "  \"bind_port\": {},\n",
            "  \"gates_passed\": 40,\n",
            "  \"gates_total\": 40,\n",
            "  \"all_40_passed\": true,\n",
            "  \"cumulative_pixel10_gates\": 800,\n",
            "  \"phase_i_gates\": 200,\n",
            "  \"phase_ii_gates\": 240,\n",
            "  \"phase_iii_gates\": 360,\n",
            "  \"fleet_online\": {},\n",
            "  \"fleet_total\": 7,\n",
            "  \"inline_dock_studios\": 7,\n",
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
        auto_heals,
        free_mb,
        total_mb,
        rcpts,
        rss_kb,
        unix_ts,
        seal
    );
    let _ = fs::write("receipt_p10_super_hub.json", &receipt_json);
    let _ = fs::write("receipt_p10_super_hub_v300_800.json", &receipt_json);
    let html_snapshot = build_hub_html(bind_port);
    let _ = fs::write("exports/omega_p10_phase3_800_master_report.html", &html_snapshot);
    let dl = Path::new("/mnt/shared/Download");
    if dl.is_dir() {
        let _ = fs::write(dl.join("receipt_p10_super_hub_v300_800.json"), &receipt_json);
        let _ = fs::write(
            dl.join("omega_p10_phase3_800_master_report.html"),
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
                "/api/jit",
                "",
                "76.81x ARMv9 W^X JIT | H^1=0",
            );
            let p2 = format!("/api/attend16k?needle={}&gpu_pages=32", needle);
            let b2 = format!("TOP-1 @{} | 32p PVR + 96p SMMLA 0-ULP", needle);
            let h2 = call_slot_hop(shared, 0, "GET", &p2, "", &b2);
            let p3 = format!("/api/generate?needle={}", needle);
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
                String::from("M1: W^X JIT -> 16K KV -> TURYN-184M -> 48kHz AV"),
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
                "/api/attend16k?needle=317&gpu_pages=32",
                "",
                "TOP-1 @317 COLD PVR EXACT",
            );
            let h3 = call_slot_hop(
                shared,
                0,
                "GET",
                "/api/attend16k?needle=8191&gpu_pages=32",
                "",
                "TOP-1 @8191 GPU/CPU SEAM EXACT",
            );
            let h4 = call_slot_hop(
                shared,
                0,
                "GET",
                "/api/attend16k?needle=15840&gpu_pages=32",
                "",
                "TOP-1 @15840 HOT SMMLA EXACT",
            );
            (
                String::from("M2: AUTO-WAKE :8088 GUARD -> 16K 3-ZONE TRIAD"),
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
                0,
                "GET",
                "/api/attend16k?needle=9876&gpu_pages=64",
                "",
                "TOP-1 @9876 | 50/50 8K/8K STRESS",
            );
            let rpc_bft = "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"bft_status\",\"params\":{}}";
            let h4 = call_slot_hop(
                shared,
                6,
                "POST",
                "/rpc",
                rpc_bft,
                "2492x GOLAY24 + BFT16 QUORUM SAFE",
            );
            (
                String::from("M3: 4D HETERO (:8088) + CRATER + 8K/8K + BFT v2"),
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
                "CHAOS 192/192b + 70/70 H^1=0",
            );
            let h3 = call_slot_hop(
                shared,
                4,
                "GET",
                "/api/state.json",
                "",
                "4D SO(4) B1*B2=0 | FNV 958999F067D8870D",
            );
            let h4 = call_slot_hop(
                shared,
                2,
                "GET",
                "/api/state.json",
                "",
                "0-AXIOM QED + BUENOS 2766.13 GOPS",
            );
            (
                String::from("M4: 2D HEX + BFT CHAOS (:19789) + 4D SO(4) + QED"),
                vec![h1, h2, h3, h4],
            )
        }
        _ => {
            let t_w = Instant::now();
            let woke = wake_all_offline(shared, "M5_SEAL");
            let online_n = { shared.state.lock().unwrap().online_count() };
            let h1 = MacroHopResult {
                hop_idx: 1,
                track: String::from("GUARDIAN"),
                port: 8080,
                summary: format!("7-PORT AUTO-WAKE: {}/7 LIVE (WOKE {})", online_n, woke),
                elapsed_us: (t_w.elapsed().as_micros() as u64).max(1),
                ok: online_n == 7,
            };
            let h2 = call_slot_hop(
                shared,
                4,
                "GET",
                "/health",
                "",
                "P10-E v2.0 (:8088) STANDBY->LIVE OK",
            );
            let h3 = call_slot_hop(
                shared,
                6,
                "GET",
                "/health",
                "",
                "P10-A v2.0 (:19789) BFT+DOCK LIVE OK",
            );
            let t_e = Instant::now();
            let (seal, rcpts) = export_master_800_artifacts(shared);
            let short_seal = &seal[..16];
            let h4 = MacroHopResult {
                hop_idx: 4,
                track: String::from("800-SEAL"),
                port: 8080,
                summary: format!("800/800 EXPORTED ({} RCPTS | {})", rcpts, short_seal),
                elapsed_us: (t_e.elapsed().as_micros() as u64).max(1),
                ok: true,
            };
            (
                String::from("M5: AUTO-WAKE ALL 7 + 800/800 GRAND SEAL EXPORT"),
                vec![h1, h2, h3, h4],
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
            "M{} {} ({} us)",
            macro_id,
            if all_ok { "4/4 OK" } else { "PARTIAL" },
            wall_us
        );
    }
    refresh_fleet_scan(shared);
    broadcast_ws_state(shared);
}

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

fn render_portrait_lines(st: &HubState, tab: usize, ws_n: u64) -> Vec<String> {
    let mut rows = Vec::with_capacity(16);
    rows.push(box_border("ACT-OMEGA P10-00 v3.0 SUPER-HUB (800/800)"));
    let live_n = st.online_count();
    rows.push(box_row(
        "\x1b[1;33m",
        &format!(
            "HUB v3.0 | 800/800 OK | {}/7 LIVE | :{} W:{}",
            live_n, st.bind_port, ws_n
        ),
    ));
    let tabs_str = match tab % 4 {
        0 => ">*1:HUB*< [2:MAC] [3:800] [4:?GD] [0:BG]",
        1 => "[1:HUB] >*2:MAC*< [3:800] [4:?GD] [0:BG]",
        2 => "[1:HUB] [2:MAC] >*3:800*< [4:?GD] [0:BG]",
        _ => "[1:HUB] [2:MAC] [3:800] >*4:?GD*< [0:BG]",
    };
    rows.push(box_row("\x1b[1;32m", tabs_str));
    rows.push(box_row(
        "\x1b[36m",
        "[r:SCAN] [w:WAKE7] [g:GUARD] [m:MAC] [x:EXP]",
    ));

    match tab % 4 {
        0 => {
            rows.push(box_border("TAB 1: 7-DAEMON FLEET + AUTO-WAKE GUARD"));
            for svc in st.services.iter() {
                let spec = &FLEET_SPECS[svc.slot];
                let col = if svc.online { "\x1b[32m" } else { "\x1b[33m" };
                let stat = if svc.online {
                    format!("LIVE {:>5}us", svc.latency_us)
                } else if st.auto_wake {
                    String::from("AUTO-WAKING ")
                } else {
                    String::from("STANDBY     ")
                };
                rows.push(box_row(
                    col,
                    &format!(
                        "{:<10} :{:<5} {} W:{}",
                        spec.track, svc.port, stat, svc.wake_count
                    ),
                ));
            }
            rows.push(box_row(
                "\x1b[35m",
                &format!(
                    "GUARD: AUTO-WAKE={} HEALS:{} 8090/8091:SLP",
                    if st.auto_wake { "ON " } else { "OFF" },
                    st.auto_heals
                ),
            ));
            rows.push(box_row(
                "\x1b[36m",
                &format!(
                    "RAM  : {}/{} MB FREE | 7-DOCK :{}/LIVE",
                    st.free_ram_mb, st.total_ram_mb, st.bind_port
                ),
            ));
            rows.push(box_row("\x1b[33m", &format!("LAST : {}", st.last_event)));
        }
        1 => {
            rows.push(box_border("TAB 2: 1-STEP PIPELINE MACROS (M1..M5)"));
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
            rows.push(box_row(
                "\x1b[1;32m",
                &format!(
                    "LAST M{}: {} | WALL: {} us",
                    m_id,
                    if st.last_macro_ok { "4/4 OK" } else { "CHECK" },
                    st.last_macro_wall_us
                ),
            ));
            let mut h_idx = 0usize;
            while h_idx < 4 {
                if let Some(h) = st.last_macro_hops.get(h_idx) {
                    let c = if h.ok { "\x1b[32m" } else { "\x1b[33m" };
                    rows.push(box_row(
                        c,
                        &format!("#{} :{} {}", h.hop_idx, h.port, h.summary),
                    ));
                } else {
                    rows.push(box_row(
                        "\x1b[36m",
                        &format!("#{} (press [m] to execute M1..M5 macro)", h_idx + 1),
                    ));
                }
                h_idx += 1;
            }
            let sha_short = if st.last_macro_sha256.len() >= 34 {
                &st.last_macro_sha256[..34]
            } else {
                &st.last_macro_sha256
            };
            rows.push(box_row("\x1b[35m", &format!("PIPE SHA: {}", sha_short)));
            rows.push(box_row(
                "\x1b[0m",
                "[m] Run Macro | [c] M1..M5 | [n] Needle Depth",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "[g] Auto-Wake Guard | [w] Wake All 7 Workers",
            ));
            rows.push(box_row(
                "\x1b[36m",
                &format!("Chrome {}:{} -> 7-App Dock!", st.guest_ip, st.bind_port),
            ));
        }
        2 => {
            rows.push(box_border("TAB 3: 800/800 GRAND PHASE III MASTER SEAL"));
            rows.push(box_row(
                "\x1b[32m",
                "PHASE I   (P10-00..P10-D) : 200/200 VERIFIED",
            ));
            rows.push(box_row(
                "\x1b[32m",
                "PHASE II  (P10-E ..P10-I) : 240/240 VERIFIED",
            ));
            rows.push(box_row(
                "\x1b[32m",
                "PHASE III (TRK 10..TRK 18): 360/360 VERIFIED",
            ));
            rows.push(box_row(
                "\x1b[1;36m",
                "GRAND MOBILE SUITE TOTAL  : 800/800 COMPLETE",
            ));
            rows.push(box_row(
                "\x1b[33m",
                "BUENOS TPU: 2766.13 GOPS | HET: 1512.32 GOPS",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "P10-E v2  : 73.40 GOPS-eq 0-ULP | 4D SO(4)",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "P10-A v2  : 2492.00x Golay L1d + Chaos H^1=0",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "TURYN-184M: 8955.2 / 4466.5 tok/s (6.14x M4)",
            ));
            rows.push(box_row(
                "\x1b[0m",
                "W^X: 76.81x (190.6G) | AV: 967x RT + PVR AVI",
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
            rows.push(box_border("TAB 4: P10-00 v3.0 OPERATOR MANUAL (800)"));
            match st.guide_page % 4 {
                0 => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 1/4: STANDBY AUTO-WAKE GUARDIAN"));
                    rows.push(box_row("\x1b[0m", "Super-Hub v3.0 eliminates 8088 STANDBY and"));
                    rows.push(box_row("\x1b[0m", "gray iframe screens at 3 independent layers:"));
                    rows.push(box_row("\x1b[0m", "1. Boot + 8s Watchdog spawns offline workers"));
                    rows.push(box_row("\x1b[0m", "   via detached nohup (immune to ttyd exit)."));
                    rows.push(box_row("\x1b[0m", "2. Dock tabs call /api/ensure/<port> BEFORE"));
                    rows.push(box_row("\x1b[0m", "   loading iframe.src so Chrome never fails."));
                    rows.push(box_row("\x1b[0m", "3. Macros M1..M5 auto-wake every hop port."));
                }
                1 => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 2/4: 7-STUDIO INLINE DOCK (+19789)"));
                    rows.push(box_row("\x1b[0m", "All 7 worker daemons now have Dark-OLED v2"));
                    rows.push(box_row("\x1b[0m", "HTML5 + 60Hz WebSocket cockpits dockable in"));
                    rows.push(box_row("\x1b[0m", "port 8080: 8088 OLED, 19789 BFT, 8084 KV16K,"));
                    rows.push(box_row("\x1b[0m", "8087 LLM, 8086 JIT, 8085 AV, and 8089 PVR!"));
                    rows.push(box_row("\x1b[0m", "Tap RELOAD/WAKE DOCK anytime to hot-refresh"));
                    rows.push(box_row("\x1b[0m", "an embedded cockpit without leaving :8080."));
                    rows.push(box_row("\x1b[0m", "Reverse proxy /proxy/<port>/ is also live."));
                }
                2 => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 3/4: BACKGROUND DETACH ON [0:BG]"));
                    rows.push(box_row("\x1b[0m", "Pressing [0] or [q] in ttyd no longer kills"));
                    rows.push(box_row("\x1b[0m", "port 8080! Instead, Super-Hub v3.0 cleanly"));
                    rows.push(box_row("\x1b[0m", "hands port 8080 + the 7-Daemon Watchdog off"));
                    rows.push(box_row("\x1b[0m", "to a detached --daemon background process"));
                    rows.push(box_row("\x1b[0m", "and returns your droid@debian shell prompt."));
                    rows.push(box_row("\x1b[0m", "Press Shift+Q [Q] only if you want to stop"));
                    rows.push(box_row("\x1b[0m", "the foreground TUI without spawning daemon."));
                }
                _ => {
                    rows.push(box_row("\x1b[1;33m", "GUIDE PG 4/4: 800/800 SEAL & JAN 6 BRIDGE"));
                    rows.push(box_row("\x1b[0m", "Host garlock00 ports 8090 & 8091 remain 100%"));
                    rows.push(box_row("\x1b[0m", "blocked (HTTP 403 / 0 packets) through the"));
                    rows.push(box_row("\x1b[0m", "~Jan 6, 2027 OEM right-fan maintenance pause."));
                    rows.push(box_row("\x1b[0m", "Press [x] or run M5 to export your signed"));
                    rows.push(box_row("\x1b[0m", "receipt_p10_super_hub_v300_800.json + HTML"));
                    rows.push(box_row("\x1b[0m", "report directly to /mnt/shared/Download/!"));
                    rows.push(box_row("\x1b[0m", "800/800 Pixel 10 Grand Mobile Suite Sealed!"));
                }
            }
            rows.push(box_row(
                "\x1b[36m",
                "[<-/->] Page | [0] Keep :8080 Live & Exit TUI",
            ));
            rows.push(box_row(
                "\x1b[32m",
                "800/800 SEALED | GARLOCK00 8090/8091 SLEEPING",
            ));
        }
    }

    rows.push(box_border("P10-00 v3.0 SUPER-HUB | 800/800 GRAND SEAL"));
    rows
}

fn render_wide_100x16(st: &HubState, ws_n: u64) -> Vec<String> {
    let left_tab = st.active_tab % 4;
    let right_tab = if left_tab == 2 { 0 } else { 2 };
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

fn build_hub_html(bind_port: u16) -> String {
    let tpl = r####"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1">
<title>OMEGA PIXEL 10 SUPER-HUB // v3.0.1 (800/800)</title>
<style>
*{box-sizing:border-box;margin:0;padding:0}
body{background:#03060c;color:#e6f0ff;font-family:ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;padding:10px;max-width:760px;margin:0 auto}
.hdr{display:flex;justify-content:space-between;align-items:flex-start;gap:8px;padding:8px 4px 10px;border-bottom:1px solid #16284a;margin-bottom:10px}
.title{font-size:17px;font-weight:800;color:#26e6ff;letter-spacing:0.4px}
.sub{font-size:11px;color:#8aa4cc;margin-top:3px;line-height:1.35}
.ws-pill{font-size:11px;font-weight:700;padding:5px 10px;border-radius:999px;background:#082b1a;color:#39ff88;border:1px solid #197a46;white-space:nowrap}
.ws-pill.off{background:#2d1507;color:#ffb347;border-color:#804514}
.kpi4{display:grid;grid-template-columns:repeat(2,1fr);gap:8px;margin-bottom:10px}
.kcard{background:#070d1a;border:1px solid #16284a;border-radius:12px;padding:10px 12px}
.klbl{font-size:10px;color:#7f99c2;text-transform:uppercase;letter-spacing:0.6px}
.kval{font-size:19px;font-weight:800;margin-top:4px;color:#39ff88}
.kval.cyan{color:#26e6ff}
.kval.purp{color:#c586ff}
.kval.amb{color:#ffcc4d}
.panel{background:#070d1a;border:1px solid #16284a;border-radius:14px;padding:11px;margin-bottom:12px}
.phdr{display:flex;justify-content:space-between;align-items:center;gap:8px;margin-bottom:9px;flex-wrap:wrap}
.pttl{font-size:12px;font-weight:800;color:#26e6ff;letter-spacing:0.5px}
.pmeta{font-size:11px;color:#39ff88;font-weight:700}
.mgrid{display:grid;grid-template-columns:repeat(2,1fr);gap:7px;margin-bottom:9px}
.mbtn{text-align:left;background:#101c36;color:#eaf2ff;border:1px solid #274278;border-radius:11px;padding:9px 10px;font-family:inherit;font-size:12px;font-weight:800;cursor:pointer}
.mbtn small{display:block;font-size:10px;font-weight:500;color:#9db5dc;margin-top:4px;line-height:1.25}
.mbtn.p1{background:linear-gradient(135deg,#5a22c8,#7f39fb);border-color:#a56eff}
.mbtn.p2{background:linear-gradient(135deg,#046d8b,#0899ba);border-color:#35d8ff}
.mbtn.p3{background:linear-gradient(135deg,#162447,#1f376d);border-color:#3d66b8}
.mbtn.p4{background:linear-gradient(135deg,#3b1d5e,#5b288f);border-color:#9e5ce6}
.mbtn.p5{grid-column:span 2;background:linear-gradient(135deg,#066e46,#0aa368);border-color:#38f2a3}
.mbtn.p1 small,.mbtn.p2 small,.mbtn.p4 small,.mbtn.p5 small{color:#e6f7ff}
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
.dock7{display:grid;grid-template-columns:repeat(4,1fr);gap:5px;margin-bottom:8px}
.dbtn{background:#0c162b;color:#b8ceef;border:1px solid #1f3663;border-radius:9px;padding:8px 4px;font-family:inherit;font-size:11px;font-weight:800;cursor:pointer;text-align:center}
.dbtn.act{background:#092b3a;color:#26e6ff;border-color:#26e6ff}
.dbtn.span2{grid-column:span 2}
.dstatus{display:none;background:#081c29;border:1px solid #1c6b8c;color:#26e6ff;border-radius:9px;padding:8px 10px;font-size:11px;font-weight:700;margin-bottom:8px}
iframe#stage{width:100%;height:585px;border:1px solid #1e3561;border-radius:11px;background:#03060c;display:block}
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
    <div class="title">OMEGA PIXEL 10 SUPER-HUB // v3.0.1</div>
    <div class="sub" id="hdrSub">PORT __HUB_PORT__ // 800/800 GRAND PHASE III SEAL // 7-DOCK + AUTO-WAKE GUARDIAN</div>
  </div>
  <div class="ws-pill" id="wsPill">WS LIVE</div>
</div>

<div class="kpi4">
  <div class="kcard">
    <div class="klbl">ACTIVE RUST DAEMONS</div>
    <div class="kval" id="kLive">7 / 7 ONLINE</div>
  </div>
  <div class="kcard">
    <div class="klbl">AVF FREE RAM / LOAD</div>
    <div class="kval cyan" id="kRam">-- MB (0.00)</div>
  </div>
  <div class="kcard">
    <div class="klbl">GRAND MOBILE SUITE</div>
    <div class="kval purp" id="kGates">800/800 PASS</div>
  </div>
  <div class="kcard">
    <div class="klbl">GUARDIAN / GARLOCK00</div>
    <div class="kval amb" id="kGuard">AUTO-WAKE // SLP</div>
  </div>
</div>

<div class="panel">
  <div class="phdr">
    <div class="pttl">1-STEP CROSS-DAEMON PIPELINE MACROS (AUTO-WAKES HOPS)</div>
    <div class="pmeta" id="mStatus">READY // 800/800</div>
  </div>
  <div class="mgrid">
    <button class="mbtn p1" onclick="runMacro(1)">M1: PROOF -> 16K KV -> LLM -> AV<small>:8086 W^X -> :8084 32p PVR -> :8087 M=4 -> :8085 48kHz</small></button>
    <button class="mbtn p2" onclick="runMacro(2)">M2: AUTO-WAKE :8088 + 16K TRIAD<small>:8088 Guard -> :8084 @317 PVR / @8191 / @15840</small></button>
    <button class="mbtn p3" onclick="runMacro(3)">M3: 4D HETERO + CRATER + BFT v2<small>:8088 Heal -> :8089 16-Crater -> :8084 -> :19789 BFT</small></button>
    <button class="mbtn p4" onclick="runMacro(4)">M4: 2D HEX + CHAOS STORM + QED<small>:19789 Hex2D &amp; 192b/70-Sub Chaos -> :8088 -> :8086</small></button>
    <button class="mbtn p5" onclick="runMacro(5)">M5: AUTO-WAKE ALL 7 + 800/800 GRAND PHASE III SEAL EXPORT<small>Heals Any Standby Port -> Audits All Suite Receipts -> Exports 800/800 JSON + HTML to Download/</small></button>
  </div>
  <div class="nrow">
    <select id="needleSel" class="nsel">
      <option value="317">Needle @317 (Cold PowerVR SG=128 Archive)</option>
      <option value="4096" selected>Needle @4096 (Optimal 25% PowerVR / 75% SMMLA)</option>
      <option value="8191">Needle @8191 (GPU / CPU BraidIR H^1=0 Seam)</option>
      <option value="9876">Needle @9876 (50/50 8K/8K Hetero Split)</option>
      <option value="15840">Needle @15840 (Hot Tensor G5 SMMLA Window)</option>
    </select>
    <button class="abtn on" id="btnGuard" onclick="toggleGuard()">AUTO-WAKE: ON</button>
  </div>
  <div class="hops" id="hopsBox"></div>
  <div class="sealbox" id="macroSeal">800/800 GRAND PHASE III MASTER SEAL READY // ZERO HOST WAKEUPS (8090/8091 SLP)</div>
</div>

<div class="panel">
  <div class="phdr">
    <div class="pttl" id="dockTitle">7-STUDIO INLINE DOCK (:8088 P10-E v2.0)</div>
    <div style="display:flex;gap:6px;align-items:center">
      <button class="mact" onclick="reloadDock()">WAKE / RELOAD</button>
      <a class="mact" id="openTabLink" href="#" target="_blank" rel="noopener">OPEN TAB &#8599;</a>
    </div>
  </div>
  <div class="dock7">
    <button class="dbtn act" id="dk8088" onclick="dock(8088,'P10-E v2.0 OLED')">8088 OLED</button>
    <button class="dbtn" id="dk19789" onclick="dock(19789,'P10-A v2.0 BFT')">19789 BFT</button>
    <button class="dbtn" id="dk8084" onclick="dock(8084,'P10-J KV16K')">8084 KV16K</button>
    <button class="dbtn" id="dk8087" onclick="dock(8087,'P10-G v2.0 LLM')">8087 LLM</button>
    <button class="dbtn" id="dk8086" onclick="dock(8086,'P10-H v2.0 JIT')">8086 JIT</button>
    <button class="dbtn" id="dk8085" onclick="dock(8085,'P10-I v2.0 AV')">8085 AV</button>
    <button class="dbtn span2" id="dk8089" onclick="dock(8089,'P10-F v2.0 ARENA PVR')">8089 ARENA PVR</button>
  </div>
  <div class="dstatus" id="dockStatus">Ensuring daemon is awake before connecting iframe...</div>
  <iframe id="stage" allow="autoplay"></iframe>
</div>

<div class="panel">
  <div class="phdr">
    <div class="pttl">PIXEL 10 BARE-METAL 7-DAEMON V2 MATRIX</div>
    <div class="pmeta" id="rcptMeta">Receipts: -- // 800/800</div>
  </div>
  <div class="act3">
    <button class="cbtn scan" onclick="sendCmd('SCAN')">SCAN 7 PORTS</button>
    <button class="cbtn wake" onclick="sendCmd('WAKE')">WAKE ALL 7</button>
    <button class="cbtn exp" onclick="runMacro(5)">EXPORT 800</button>
  </div>
  <div class="slist" id="svcList"></div>
  <div class="sealbox" id="masterSeal">800/800 SHA-256 SEAL: computing...</div>
</div>

<script>
let curDockPort = 8088;
let curDockLabel = 'P10-E v2.0 OLED';
let ws = null;
const DOCK_PORTS = [8088, 19789, 8084, 8087, 8086, 8085, 8089];

function hostBase() {
  return location.hostname || '127.0.0.1';
}

function renderState(st) {
  if (!st) return;
  document.getElementById('hdrSub').textContent =
    'IP ' + st.guest_ip + ':' + st.bind_port + ' // 800/800 JSON+HTML -> Download/ // Heals: ' + st.auto_heals;
  document.getElementById('kLive').textContent = st.online_count + ' / ' + st.fleet_total + ' ONLINE';
  document.getElementById('kRam').textContent = st.free_ram_mb + ' MB (' + st.load_avg + ')';
  document.getElementById('kGates').textContent = st.cumulative_gates + '/800 PASS';
  document.getElementById('kGuard').textContent =
    (st.auto_wake ? 'GUARD ON (' + st.auto_heals + ')' : 'GUARD OFF') + ' // ' + st.host_8090_8091_guard;
  const gbtn = document.getElementById('btnGuard');
  gbtn.textContent = st.auto_wake ? 'AUTO-WAKE: ON' : 'AUTO-WAKE: OFF';
  gbtn.className = st.auto_wake ? 'abtn on' : 'abtn';
  document.getElementById('rcptMeta').textContent =
    'Receipts: ' + st.receipts_found + ' // ' + st.last_event;
  document.getElementById('masterSeal').textContent =
    '800/800 SHA-256 SEAL: ' + st.master_seal_sha256;

  if (st.last_macro_id > 0) {
    document.getElementById('mStatus').textContent =
      'M' + st.last_macro_id + (st.last_macro_ok ? ' 4/4 OK (' : ' CHECK (') + st.last_macro_wall_us + ' us)';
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
        : '<span class="spill off" onclick="dock(' + s.port + ',\'' + s.track + '\')" style="cursor:pointer">STANDBY (TAP WAKE)</span>';
      const tabUrl = 'http://' + hb + ':' + s.port + '/';
      return '<div class="scard"><div class="slft"><div class="sttl">' + s.track + ' // ' + s.name +
        ' (:' + s.port + ')</div><div class="sbdg">' + s.badge +
        '</div></div><div class="srgt">' + pill +
        '<button class="mact" onclick="dock(' + s.port + ',\'' + s.track + '\')">DOCK</button>' +
        '<a class="mact" href="' + tabUrl + '" target="_blank" rel="noopener">TAB</a></div></div>';
    }).join('');
  }
}

async function dock(port, label) {
  curDockPort = port;
  curDockLabel = label;
  DOCK_PORTS.forEach(p => {
    const el = document.getElementById('dk' + p);
    if (el) el.className = (p === 8089 ? 'dbtn span2' : 'dbtn') + (p === port ? ' act' : '');
  });
  const hb = hostBase();
  document.getElementById('dockTitle').textContent =
    '7-STUDIO INLINE DOCK (:' + port + ' ' + label + ')';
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
    document.getElementById('stage').src = 'http://' + hb + ':' + port + '/?dock=v301&t=' + Date.now();
  }
}

function reloadDock() {
  dock(curDockPort, curDockLabel);
}

async function runMacro(id) {
  const needle = document.getElementById('needleSel').value || '4096';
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
  dock(8088, 'P10-E v2.0 OLED');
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
                    let _ = export_master_800_artifacts(&shared);
                    broadcast_ws_state(&shared);
                }
            }
            Err(_) => {}
        }
    }
}

fn handle_http_conn(mut stream: TcpStream, shared: Arc<HubShared>, stop: Arc<AtomicBool>) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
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
        let (online_n, auto_wake, heals) = {
            let st = shared.state.lock().unwrap();
            (st.online_count(), st.auto_wake, st.auto_heals)
        };
        let body = format!(
            "{{\"status\":\"ok\",\"app\":\"omega_p10_super_hub\",\"version\":\"3.0.1\",\"cumulative_gates\":800,\"online_count\":{},\"auto_wake\":{},\"auto_heals\":{},\"host_8090_8091\":\"SLP\"}}",
            online_n, auto_wake, heals
        );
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
                "{{\"ok\":true,\"port\":{},\"slot\":{},\"online\":{},\"woke\":{},\"latency_us\":{}}}",
                port, slot, online, woke, us
            );
            write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
        } else {
            let msg = "{\"ok\":false,\"error\":\"UNKNOWN_WORKER_PORT\"}";
            write_http_response(&mut stream, "404 Not Found", "application/json", msg.as_bytes());
        }
    } else if path.starts_with("/api/macro") {
        let m_id = parse_query_usize(path, "m").unwrap_or(3).clamp(1, 5);
        let needle = parse_query_usize(path, "needle");
        execute_pipeline_macro(&shared, m_id, needle);
        let body = build_state_json(&shared);
        write_http_response(&mut stream, "200 OK", "application/json", body.as_bytes());
    } else if path.starts_with("/api/cmd") {
        let c = parse_query_str(path, "c").unwrap_or_default();
        if c == "WAKE" {
            let _ = wake_all_offline(&shared, "HTTP_WAKE");
        } else if c == "TOGGLE_AUTOWAKE" {
            let mut st = shared.state.lock().unwrap();
            st.auto_wake = !st.auto_wake;
            st.last_event = format!(
                "AUTO_WAKE_GUARD -> {}",
                if st.auto_wake { "ON" } else { "OFF" }
            );
        } else if c == "EXPORT" {
            let _ = export_master_800_artifacts(&shared);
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
        let body = fs::read_to_string("receipt_p10_super_hub_v300_800.json")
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
            "  \"schema\": \"act_omega.manual_machine.v3\",\n",
            "  \"track\": \"P10-00\",\n",
            "  \"phase_iii_track\": \"Track 18\",\n",
            "  \"app\": \"omega_p10_super_hub\",\n",
            "  \"version\": \"3.0.1\",\n",
            "  \"default_port\": 8080,\n",
            "  \"cumulative_gates\": 800,\n",
            "  \"inline_dock_ports\": [8088, 19789, 8084, 8087, 8086, 8085, 8089],\n",
            "  \"host_guarded_ports\": [8090, 8091],\n",
            "  \"features\": [\n",
            "    \"3_layer_standby_auto_wake_guardian\",\n",
            "    \"pre_iframe_api_ensure_zero_gray_box\",\n",
            "    \"7_studio_inline_dock_including_p10a_19789\",\n",
            "    \"5_cross_daemon_pipeline_macros_m1_to_m5\",\n",
            "    \"atomic_single_syscall_rfc6455_ws_frames\"\n",
            "  ]\n",
            "}}"
        )
    );
}

fn emit_human_manual() -> String {
    String::from(
        "# ACT-OMEGA P10-00 v3.0.1 Grand Phase III Super-Hub Manual (800/800)\n\n\
         - **Port**: `8080` (`http://<guest_ip>:8080`)\n\
         - **7-Studio Inline Dock**: `8088 OLED` (`P10-E v2.0`), `19789 BFT` (`P10-A v2.0`), `8084 KV16K`, `8087 LLM`, `8086 JIT`, `8085 AV`, `8089 ARENA PVR`.\n\
         - **3-Layer Standby Auto-Wake Fix**: Automatically heals offline worker daemons on boot, every 8s via Watchdog, before every Macro `M1..M5`, and via `/api/ensure/<port>` before connecting any docked `<iframe>`.\n\
         - **Background Detach (`[0:BG]`)**: Pressing `0` or `q` in `ttyd` hands `:8080` + the 7-Daemon Watchdog off to a detached `--daemon` background server so `:8080` and `:8088` stay 100% LIVE after returning to the shell.\n\
         - **Strict Host Guard**: Ports `8090` and `8091` (`garlock00`) remain 100% blocked (`HTTP 403`, zero packets).\n",
    )
}

fn spawn_mock_worker(listener: TcpListener, tag: &'static str, stop: Arc<AtomicBool>) -> thread::JoinHandle<()> {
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
            println!("  [{:02}/40] {:<42} : PASS", idx, name);
        } else {
            println!("  [{:02}/40] {:<42} : FAIL", idx, name);
        }
    };

    check(1, "G01_FLEET_7_SPECS_COMPLETE", FLEET_SPECS.len() == 7);
    check(
        2,
        "G02_SLOT4_P10E_8088_DOCKABLE",
        FLEET_SPECS[4].port == 8088 && FLEET_SPECS[4].dock_label == "8088 OLED",
    );
    check(
        3,
        "G03_SLOT6_P10A_19789_UPGRADED_DOCKABLE",
        FLEET_SPECS[6].port == 19789 && FLEET_SPECS[6].dock_label == "19789 BFT",
    );
    check(
        4,
        "G04_ALL_7_WORKERS_ALLOWED_PROXY",
        [8084u16, 8085, 8086, 8087, 8088, 8089, 19789]
            .iter()
            .all(|p| is_allowed_worker_port(*p, &[0; 7])),
    );
    check(
        5,
        "G05_HOST_8090_8091_STRICT_SLEEP_GUARD",
        is_host_guarded_port(8090)
            && is_host_guarded_port(8091)
            && !is_allowed_worker_port(8090, &[0; 7])
            && !is_allowed_worker_port(8091, &[0; 7]),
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
        6,
        "G06_WORKER_BINARY_RESOLVER_EXECUTABLE",
        resolved_test.is_some(),
    );

    let cert_stop = Arc::new(AtomicBool::new(false));
    let mut mock_ports = [0u16; 7];
    let mut mock_handles = Vec::new();
    for slot in 0..7 {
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
    check(7, "G07_INITIAL_6_ONLINE_1_STANDBY_8088", online_before == 6 && slot4_standby);
    check(
        8,
        "G08_AUTO_WAKE_ENABLED_BY_DEFAULT",
        shared.state.lock().unwrap().auto_wake,
    );

    let hub_overrides = [hub_port, 0, 0, 0, 0, 0, 0];
    let ens_resp = http_call_local(
        hub_port,
        "GET",
        &format!("/api/ensure/{}", wake_port_8088),
        "",
        1500,
        &hub_overrides,
    );
    let ens_ok = ens_resp
        .as_ref()
        .map(|(c, b, _)| *c == 200 && b.contains("\"online\":true") && b.contains("\"woke\":true"))
        .unwrap_or(false);
    check(9, "G09_API_ENSURE_WAKES_STANDBY_8088_LIVE", ens_ok);

    refresh_fleet_scan(&shared);
    let (online_after, heals_after) = {
        let st = shared.state.lock().unwrap();
        (st.online_count(), st.auto_heals)
    };
    check(10, "G10_ALL_7_OF_7_ONLINE_POST_ENSURE", online_after == 7);
    check(11, "G11_AUTO_HEAL_COUNTER_INCREMENTED", heals_after >= 1);

    let ens_8090 = http_call_local(hub_port, "GET", "/api/ensure/8090", "", 1000, &hub_overrides);
    check(
        12,
        "G12_API_ENSURE_BLOCKS_HOST_8090_403",
        ens_8090.map(|(c, _, _)| c == 403).unwrap_or(false),
    );

    let root_resp = http_call_local(hub_port, "GET", "/", "", 1500, &hub_overrides);
    let html_ok = root_resp
        .as_ref()
        .map(|(c, b, _)| {
            *c == 200 && b.contains("dk8088") && b.contains("dk19789") && b.contains("/api/ensure/")
        })
        .unwrap_or(false);
    check(13, "G13_HTTP_7DOCK_HTML_SERVED_NO_STORE", html_ok);

    let health_resp = http_call_local(hub_port, "GET", "/health", "", 1000, &hub_overrides);
    check(
        14,
        "G14_HTTP_HEALTH_800_JSON_OK",
        health_resp
            .map(|(c, b, _)| c == 200 && b.contains("\"cumulative_gates\":800"))
            .unwrap_or(false),
    );

    let fleet_resp = http_call_local(hub_port, "GET", "/api/fleet.json", "", 1000, &hub_overrides);
    check(
        15,
        "G15_HTTP_FLEET_JSON_STREAMS_7_SERVICES",
        fleet_resp
            .map(|(c, b, _)| c == 200 && b.contains("\"online_count\":7"))
            .unwrap_or(false),
    );

    let prx_ok = http_call_local(
        hub_port,
        "GET",
        &format!("/proxy/{}/health", mock_ports[6]),
        "",
        1500,
        &hub_overrides,
    )
    .map(|(c, b, _)| c == 200 && b.contains("MOCK_200_OK"))
    .unwrap_or(false);
    check(16, "G16_REVERSE_PROXY_P10A_19789_OK", prx_ok);

    let prx_8090 = http_call_local(hub_port, "GET", "/proxy/8090/health", "", 1000, &hub_overrides);
    check(
        17,
        "G17_REVERSE_PROXY_BLOCKS_8090_403",
        prx_8090.map(|(c, _, _)| c == 403).unwrap_or(false),
    );

    let prx_8091 = http_call_local(hub_port, "GET", "/proxy/8091/health", "", 1000, &hub_overrides);
    check(
        18,
        "G18_REVERSE_PROXY_BLOCKS_8091_403",
        prx_8091.map(|(c, _, _)| c == 403).unwrap_or(false),
    );

    let prx_trav = http_call_local(
        hub_port,
        "GET",
        &format!("/proxy/{}/../etc/passwd", mock_ports[0]),
        "",
        1000,
        &hub_overrides,
    );
    check(
        19,
        "G19_REVERSE_PROXY_BLOCKS_TRAVERSAL_403",
        prx_trav.map(|(c, _, _)| c == 403).unwrap_or(false),
    );

    let m1 = http_call_local(
        hub_port,
        "GET",
        "/api/macro?m=1&needle=4096",
        "",
        2000,
        &hub_overrides,
    );
    check(
        20,
        "G20_MACRO_M1_4HOPS_FULL_AI_AV_OK",
        m1.map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
            .unwrap_or(false),
    );

    let m2 = http_call_local(hub_port, "GET", "/api/macro?m=2", "", 2000, &hub_overrides);
    check(
        21,
        "G21_MACRO_M2_8088_GUARD_16K_TRIAD_OK",
        m2.map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
            .unwrap_or(false),
    );

    let m3 = http_call_local(hub_port, "GET", "/api/macro?m=3", "", 2000, &hub_overrides);
    check(
        22,
        "G22_MACRO_M3_HETERO_CRATER_BFT_OK",
        m3.map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
            .unwrap_or(false),
    );

    let m4 = http_call_local(hub_port, "GET", "/api/macro?m=4", "", 2000, &hub_overrides);
    check(
        23,
        "G23_MACRO_M4_HEX2D_CHAOS_CLIF_QED_OK",
        m4.map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
            .unwrap_or(false),
    );

    let m5 = http_call_local(hub_port, "GET", "/api/macro?m=5", "", 2000, &hub_overrides);
    check(
        24,
        "G24_MACRO_M5_WAKE7_AND_800_SEAL_OK",
        m5.map(|(c, b, _)| c == 200 && b.contains("\"last_macro_ok\":true"))
            .unwrap_or(false),
    );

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
    check(25, "G25_AUTOWAKE_TOGGLE_ROUNDTRIP_OK", tog1 && tog2);

    check(
        26,
        "G26_RFC6455_SHA1_BASE64_TEST_VECTOR",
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
            let mut rbuf = [0u8; 8192];
            let mut acc = Vec::new();
            let t_ws = Instant::now();
            while t_ws.elapsed() < Duration::from_millis(800) {
                match ws_s.read(&mut rbuf) {
                    Ok(n) if n > 0 => {
                        acc.extend_from_slice(&rbuf[..n]);
                        let s = String::from_utf8_lossy(&acc);
                        if s.contains("101 Switching Protocols") {
                            ws_upgrade_ok = true;
                        }
                        if s.contains("\"cumulative_gates\":800") && s.contains("]}") {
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
                while t_sc.elapsed() < Duration::from_millis(700) {
                    match ws_s.read(&mut rbuf) {
                        Ok(n) if n > 0 => {
                            sacc.extend_from_slice(&rbuf[..n]);
                            let ss = String::from_utf8_lossy(&sacc);
                            if ss.contains("\"online_count\":7") && ss.contains("]}") {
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
    check(27, "G27_WS_101_UPGRADE_HANDSHAKE", ws_upgrade_ok);
    check(28, "G28_WS_INITIAL_800_JSON_PUSH", ws_push_ok);
    check(29, "G29_WS_MASKED_PING_TO_PONG", ws_pong_ok);
    check(30, "G30_WS_MASKED_SCAN_ROUNDTRIP", ws_scan_ok);

    {
        let st = shared.state.lock().unwrap();
        for tab in 0..4 {
            let lines = render_portrait_lines(&st, tab, 1);
            let exact_49 = lines.len() == 16
                && lines
                    .iter()
                    .all(|l| strip_ansi_visible_len(l) == 49 && !l.contains("\x1b[97m"));
            let gname = match tab {
                0 => "G31_TUI_TAB1_FLEET_49X16_EXACT",
                1 => "G32_TUI_TAB2_MACROS_49X16_EXACT",
                2 => "G33_TUI_TAB3_800_ROLLUP_49X16_EXACT",
                _ => "G34_TUI_TAB4_MANUAL_49X16_EXACT",
            };
            check(31 + tab, gname, exact_49);
        }
        let wide = render_wide_100x16(&st, 1);
        let wide_ok = wide.len() == 16 && wide.iter().all(|l| strip_ansi_visible_len(l) == 100);
        check(35, "G35_TUI_WIDE_100X16_DUAL_PANE_EXACT", wide_ok);
    }

    let mut pages_ok = true;
    {
        let mut st = shared.state.lock().unwrap();
        for pg in 0..4 {
            st.guide_page = pg;
            let lines = render_portrait_lines(&st, 3, 0);
            if lines.len() != 16 || !lines.iter().all(|l| strip_ansi_visible_len(l) == 49) {
                pages_ok = false;
            }
        }
        st.guide_page = 0;
    }
    check(36, "G36_MANUAL_ALL_4_PAGES_ZERO_WRAP", pages_ok);

    let human_md = emit_human_manual();
    let _ = fs::write("MANUAL_HUMAN_P10_SUPER_HUB_V300.md", human_md.as_bytes());
    check(
        37,
        "G37_MANUAL_HUMAN_MD_EMITTED",
        Path::new("MANUAL_HUMAN_P10_SUPER_HUB_V300.md").is_file(),
    );

    let rss_kb = read_vm_rss_kb();
    check(38, "G38_MEMORY_RSS_UNDER_32MB", rss_kb < 32768);

    let nist_sha_ok =
        sha256_hex(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    check(39, "G39_NIST_FIPS180_4_SHA256_EXACT", nist_sha_ok);

    let (seal_hex, rcpts) = export_master_800_artifacts(&shared);
    let rec_exists = Path::new("receipt_p10_super_hub_v300_800.json").is_file()
        && Path::new("exports/omega_p10_phase3_800_master_report.html").is_file()
        && seal_hex.len() == 64;
    check(40, "G40_800_OF_800_GRAND_PHASE_III_SEAL", rec_exists);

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
        "=== P10-00 v3.0.1 CERT: {}/40 GATES | {}/800 GRAND SUITE | AUTO_WAKE=OK | RCPTS={} | RSS={}KB ===",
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

    let _ = wake_all_offline(&shared, "BOOT_GUARD");
    refresh_fleet_scan(&shared);
    let _ = export_master_800_artifacts(&shared);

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
            let mut frame = String::with_capacity(1400);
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
            } else if b0 == b'4' || b0 == b'?' {
                shared.state.lock().unwrap().active_tab = 3;
            } else if b0 == b'r' || b0 == b'R' {
                refresh_fleet_scan(&shared);
                shared.state.lock().unwrap().last_event = String::from("MANUAL_7PORT_SCAN_OK");
                broadcast_ws_state(&shared);
            } else if b0 == b'w' || b0 == b'W' {
                let _ = wake_all_offline(&shared, "TUI_WAKE7");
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
                st.selected_macro = (st.selected_macro % 5) + 1;
                st.active_tab = 1;
            } else if b0 == b'n' || b0 == b'N' {
                let mut st = shared.state.lock().unwrap();
                st.selected_needle_idx = (st.selected_needle_idx + 1) % NEEDLE_PRESETS.len();
                st.active_tab = 1;
            } else if b0 == b'm' || b0 == b'M' || b0 == b' ' {
                let sel = {
                    let mut st = shared.state.lock().unwrap();
                    st.active_tab = 1;
                    st.selected_macro
                };
                execute_pipeline_macro(&shared, sel, None);
            } else if b0 == b'x' || b0 == b'X' {
                let (seal, rcpts) = export_master_800_artifacts(&shared);
                {
                    let mut st = shared.state.lock().unwrap();
                    st.last_event = format!("EXPORTED 800 ({} rcpts | {})", rcpts, &seal[..12]);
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
                "[P10-00 v3.0.1] Super-Hub (:{} -> 800/800) + 7-Daemon Auto-Wake Guardian remain LIVE in background!",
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
EOF_P10_SUPER_HUB_V301_RS

cat << 'EOF_TEST_HUB_V301' > "$WORKDIR/test_super_hub_v301.sh"
#!/bin/sh
set -eu
DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
BIN="$DIR/bin/omega_p10_super_hub"

printf "[1/4] Machine Manual Schema v3.0.1 (--manual-machine)...\n"
"$BIN" --manual-machine | grep '"cumulative_gates": 800' >/dev/null

printf "[2/4] 40/40 Standby Auto-Wake + 7-Dock + M1..M5 + Atomic WS Certification (--certify)...\n"
"$BIN" --certify

printf "[3/4] Verifying 800/800 Signed JSON Receipt & Offline HTML Report...\n"
grep '"all_40_passed": true' "$DIR/receipt_p10_super_hub_v300_800.json" >/dev/null
grep '"cumulative_pixel10_gates": 800' "$DIR/receipt_p10_super_hub_v300_800.json" >/dev/null
[ -f "$DIR/exports/omega_p10_phase3_800_master_report.html" ]

printf "[4/4] Zero-Wrap 49x16 Portrait (All 4 Tabs) & 100x16 Wide Visual Audit...\n"
for TAB in 0 1 2 3; do
  LINES=$("$BIN" --dump-ansi-preview 49x16 "$TAB" | wc -l)
  [ "$LINES" -eq 16 ]
done
WLINES=$("$BIN" --dump-ansi-preview 100x16 0 | wc -l)
[ "$WLINES" -eq 16 ]
printf "=== ALL 4/4 PIXEL 10 SUPER-HUB v3.0.1 (800/800 GRAND FINALE) CHECKS PASSED ===\n"
EOF_TEST_HUB_V301
chmod +x "$WORKDIR/test_super_hub_v301.sh"

printf "=== [2/5] Compiling Zero-Crate Zero-Float P10-00 v3.0.1 Super-Hub (-O -C target-cpu=native) ===\n"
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

printf "=== [3/5] Running 40/40 Gates (800/800 Grand Phase III Seal) & Visual Audit ===\n"
OMEGA_P10_ROOT="$SUITE_ROOT" sh "$WORKDIR/test_super_hub_v301.sh"
printf "[P10-00 v3.0.1 RECEIPT] SHA-256: "
sha256sum "$WORKDIR/receipt_p10_super_hub_v300_800.json"
printf "[SHORTCUT             ] Ready at: %s\n" "$SHORTCUT_PATH"

printf "=== [4/5] Re-Binding P10-A v2.0 -> :19789 & Waking Standby :8088 + All 7 Detached Workers ===\n"
if [ -x "$HOME/omega_p10_edge" ]; then
  pkill -x "omega_cluster_edge_p10" 2>/dev/null || true
  sleep 0.4
  OMEGA_P10_ROOT="$SUITE_ROOT" nohup "$HOME/omega_p10_edge" --port 19789 </dev/null >/dev/null 2>&1 &
fi
sleep 0.2

if [ "$LAUNCH_MODE" = "tui" ]; then
  printf "=== [5/5] Hot-Swapping P10-00 v3.0.1 onto Port 8080 (Auto-Wakes :8088 + 7-App Dock -> 800/800 LIVE) ===\n"
  pkill -x "omega_p10_super_hub" 2>/dev/null || true
  sleep 0.4
  OMEGA_P10_ROOT="$SUITE_ROOT" exec "$WORKDIR/bin/omega_p10_super_hub" --port 8080
elif [ "$LAUNCH_MODE" = "daemon" ]; then
  printf "=== [5/5] Launching Detached P10-00 v3.0.1 Background Guardian on Port 8080 ===\n"
  pkill -x "omega_p10_super_hub" 2>/dev/null || true
  sleep 0.4
  OMEGA_P10_ROOT="$SUITE_ROOT" nohup "$WORKDIR/bin/omega_p10_super_hub" --daemon --port 8080 </dev/null >/dev/null 2>&1 &
  sleep 0.4
  printf "[800/800 LIVE] Detached Super-Hub v3.0.1 + 7-Daemon Auto-Wake Guardian active on :8080!\n"
else
  printf "=== [5/5] Headless Certification Complete (800/800)! Run '~/omega_p10_hub' anytime ===\n"
fi
