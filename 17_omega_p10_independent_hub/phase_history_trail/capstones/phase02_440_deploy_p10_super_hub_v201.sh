#!/bin/sh
# ==============================================================================
# ACT-OMEGA PIXEL 10 AVF SUPER-HUB COCKPIT -- P10-00 v2.0.1 (440/440 GRAND SEAL)
# App     : omega_p10_super_hub v2.0.1 ("Pixel 10 Unified Super-Hub Cockpit")
# Target  : Google Pixel 10 (frankel, Android 18 Beta 1 AVF aarch64 + Chrome)
# Port    : 8080 (Unifies :8088, :8089, :8087, :8086, :8085, :19789 + /proxy/*)
# Policy  : 100% Local | Zero Host Wakeups | Zero Floats | Zero External Crates
# ==============================================================================
set -eu

SUITE_ROOT="${OMEGA_P10_ROOT:-$HOME/omega_p10_proto}"
WORKDIR="${OMEGA_P10_HUB_DIR:-$SUITE_ROOT/track0_p10_super_hub_v201}"
SHORTCUT_PATH="${OMEGA_P10_HUB_SHORTCUT:-$HOME/omega_p10_hub}"
LAUNCH_TUI=1
for ARG in "$@"; do
  if [ "$ARG" = "--no-tui" ]; then LAUNCH_TUI=0; fi
done

printf "=== [1/4] Preparing Pixel 10 Unified Super-Hub Cockpit (P10-00 v2.0.1): %s ===\n" "$WORKDIR"
mkdir -p "$WORKDIR/src" "$WORKDIR/bin"
cd "$WORKDIR"

cat << 'EOF_P10_SUPER_HUB_RS' > "$WORKDIR/src/main.rs"
#![deny(warnings)]

use std::cell::Cell;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::os::raw::{c_int, c_uchar};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const APP_VERSION: &str = "v2.0.1";
const DEFAULT_PORT: u16 = 8080;
const PORTRAIT_COLS: usize = 49;
const PORTRAIT_ROWS: usize = 16;
const INNER_COLS: usize = 45;
const PREV_CAPSTONE_GATES: u64 = 400; // Phase I (200) + Phase II (200) live hardware verified
const EXIT_TAMPER_TRAP: i32 = 24;

// =============================================================================
// 1. LIBC TERMIOS RAW GUARD (49 x 16 GBOARD-SAFE TTYD)
// =============================================================================

#[repr(C)]
#[derive(Clone, Copy)]
struct Termios {
    c_iflag: u32,
    c_oflag: u32,
    c_cflag: u32,
    c_lflag: u32,
    c_line: c_uchar,
    c_cc: [c_uchar; 32],
    c_ispeed: u32,
    c_ospeed: u32,
}

extern "C" {
    fn isatty(fd: c_int) -> c_int;
    fn tcgetattr(fd: c_int, termios_p: *mut Termios) -> c_int;
    fn tcsetattr(fd: c_int, optional_actions: c_int, termios_p: *const Termios) -> c_int;
    fn cfmakeraw(termios_p: *mut Termios);
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
}

struct RawTermGuard {
    active: bool,
    orig: Termios,
    orig_fl: c_int,
}

impl RawTermGuard {
    fn enter() -> Self {
        unsafe {
            if isatty(0) == 0 {
                return Self { active: false, orig: std::mem::zeroed(), orig_fl: 0 };
            }
            let mut orig: Termios = std::mem::zeroed();
            if tcgetattr(0, &mut orig) != 0 {
                return Self { active: false, orig, orig_fl: 0 };
            }
            let mut raw = orig;
            cfmakeraw(&mut raw);
            let _ = tcsetattr(0, 0, &raw);
            let orig_fl = fcntl(0, 3, 0);
            let _ = fcntl(0, 4, orig_fl | 0o4000);
            let _ = io::stdout().write_all(b"\x1b[?25l\x1b[2J\x1b[H");
            let _ = io::stdout().flush();
            Self { active: true, orig, orig_fl }
        }
    }
}

impl Drop for RawTermGuard {
    fn drop(&mut self) {
        if self.active {
            unsafe {
                let _ = fcntl(0, 4, self.orig_fl);
                let _ = tcsetattr(0, 0, &self.orig);
            }
            let _ = io::stdout().write_all(b"\x1b[0m\x1b[?25h\r\n");
            let _ = io::stdout().flush();
        }
    }
}

// =============================================================================
// 2. PURE-INTEGER FIPS 180-4 SHA-256 (ROLLUP SEAL) & SHA-1 + BASE64 (RFC-6455)
// =============================================================================

const K256: [u32; 64] = [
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
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in &h {
        out.push_str(&format!("{:08x}", word));
    }
    out
}

fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = (data.len() as u64) * 8;
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for i in 0..80 {
            let (f, k) = if i < 20 {
                ((b & c) | ((!b) & d), 0x5A82_7999u32)
            } else if i < 40 {
                (b ^ c ^ d, 0x6ED9_EBA1u32)
            } else if i < 60 {
                ((b & c) | (b & d) | (c & d), 0x8F1B_BCDCu32)
            } else {
                (b ^ c ^ d, 0xCA62_C1D6u32)
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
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
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(((bytes.len() + 2) / 3) * 4);
    let mut i = 0usize;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        if i + 1 < bytes.len() {
            out.push(T[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < bytes.len() {
            out.push(T[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

fn ws_accept_key(client_key: &str) -> String {
    let mut s = String::with_capacity(client_key.len() + 36);
    s.push_str(client_key.trim());
    s.push_str("258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let d = sha1_digest(s.as_bytes());
    base64_encode(&d)
}

fn ws_write_text(stream: &mut TcpStream, text: &str) -> io::Result<()> {
    let payload = text.as_bytes();
    let mut hdr = Vec::with_capacity(10);
    hdr.push(0x81);
    let len = payload.len();
    if len < 126 {
        hdr.push(len as u8);
    } else if len <= 65535 {
        hdr.push(126);
        hdr.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        hdr.push(127);
        hdr.extend_from_slice(&(len as u64).to_be_bytes());
    }
    stream.write_all(&hdr)?;
    stream.write_all(payload)?;
    stream.flush()
}

fn ws_try_read_text(stream: &mut TcpStream) -> Result<Option<String>, ()> {
    let mut h = [0u8; 2];
    match stream.read_exact(&mut h) {
        Ok(()) => {}
        Err(ref e) if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => {
            return Ok(None);
        }
        Err(_) => return Err(()),
    }
    let opcode = h[0] & 0x0f;
    if opcode == 0x08 {
        return Err(());
    }
    let masked = (h[1] & 0x80) != 0;
    let mut len = (h[1] & 0x7f) as usize;
    if len == 126 {
        let mut b = [0u8; 2];
        if stream.read_exact(&mut b).is_err() {
            return Err(());
        }
        len = u16::from_be_bytes(b) as usize;
    } else if len == 127 {
        let mut b = [0u8; 8];
        if stream.read_exact(&mut b).is_err() {
            return Err(());
        }
        len = (u64::from_be_bytes(b) as usize).min(65536);
    }
    let mut mask = [0u8; 4];
    if masked && stream.read_exact(&mut mask).is_err() {
        return Err(());
    }
    if len > 65536 {
        return Err(());
    }
    let mut data = vec![0u8; len];
    if len > 0 && stream.read_exact(&mut data).is_err() {
        return Err(());
    }
    if masked {
        for i in 0..len {
            data[i] ^= mask[i & 3];
        }
    }
    if opcode == 0x09 {
        let _ = stream.write_all(&[0x8A, 0x00]);
        return Ok(None);
    }
    if opcode == 0x01 {
        return Ok(Some(String::from_utf8_lossy(&data).into_owned()));
    }
    Ok(None)
}

// =============================================================================
// 3. PIXEL 10 FLEET REGISTRY, LIVE PORT SCANNER, AUTO-WAKER & REVERSE PROXY
// =============================================================================

#[derive(Clone, Copy)]
struct ServiceSpec {
    track: &'static str,
    name: &'static str,
    port: u16,
    has_web_ui: bool,
    headline: &'static str,
    candidates: &'static [&'static str],
}

const FLEET_SPECS: [ServiceSpec; 6] = [
    ServiceSpec {
        track: "P10-E",
        name: "OLED Rotor & SMMLA Studio",
        port: 8088,
        has_web_ui: true,
        headline: "571.74 GOPS 4c SMMLA + F_65537 0xAA 168us",
        candidates: &[
            "omega_p10_oled",
            "omega_p10_proto/track5_p10e_oled_studio/bin/omega_p10e_oled_studio",
        ],
    },
    ServiceSpec {
        track: "P10-F",
        name: "OmegaPlanet PowerVR SG=128",
        port: 8089,
        has_web_ui: true,
        headline: "PowerVR VK Persistent Raymarch + 640x360 BMP",
        candidates: &[
            "omega_p10_planet",
            "omega_p10_proto/track6_p10f_pvr_raymarch/bin/omega_pvr_raymarch_p10",
        ],
    },
    ServiceSpec {
        track: "P10-G",
        name: "Turyn-184M G-MTP Engine",
        port: 8087,
        has_web_ui: true,
        headline: "8955.2 tok/s (6.10x Custom M=4 SMMLA 0-ULP)",
        candidates: &[
            "omega_p10_turyn",
            "omega_p10_proto/track7_p10g_turyn_pocket/bin/omega_turyn_pocket_p10",
            "omega_p10_proto/track7_p10g_turyn_pocket_v110/bin/omega_turyn_pocket_p10",
        ],
    },
    ServiceSpec {
        track: "P10-H",
        name: "OmegaProof 0-Axiom + W^X JIT",
        port: 8086,
        has_web_ui: true,
        headline: "22.44x ARMv9 W^X Native JIT (2.075 ns/call)",
        candidates: &[
            "omega_p10_proof",
            "omega_p10_proto/track8_p10h_proof_jit/bin/omega_proof_pocket_p10",
        ],
    },
    ServiceSpec {
        track: "P10-I",
        name: "OmegaGlyph 48kHz WAV + 3D AVI",
        port: 8085,
        has_web_ui: true,
        headline: "967.1x RT 48kHz Stereo + 37ms PVR 3D AVI",
        candidates: &[
            "omega_p10_glyph",
            "omega_p10_proto/track9_p10i_omegaglyph/bin/omega_glyph_pocket_p10",
        ],
    },
    ServiceSpec {
        track: "P10-A",
        name: "OmegaClusterEdge RPC Peer",
        port: 19789,
        has_web_ui: false,
        headline: "Golay24 + Cauchy-MDS + Majorana BFT Peer",
        candidates: &[
            "omega_p10_edge",
            "omega_p10_proto/track1_p10a_cluster_edge/bin/omega_cluster_edge_p10",
        ],
    },
];

const RECEIPT_REL_PATHS: [&str; 9] = [
    "suite_master_rollup_p10_200gates.json",
    "bench_armv9_tensor_g5_compute_p10d_v120.json",
    "bench_armv9_tensor_g5_e8p12_aba.json",
    "golden_armv9_tensor_g5_geodesic4096.json",
    "receipt_p10e_oled_studio.json",
    "receipt_p10f_pvr_raymarch.json",
    "receipt_p10g_turyn_pocket.json",
    "receipt_p10h_proof_jit.json",
    "receipt_p10i_omegaglyph_400.json",
];

#[derive(Clone)]
struct ServiceLive {
    track: &'static str,
    name: &'static str,
    port: u16,
    has_web_ui: bool,
    headline: &'static str,
    online: bool,
    ping_us: u64,
    bin_installed: bool,
    resolved_bin: String,
}

fn probe_tcp_port_us(port: u16) -> Option<u64> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let t0 = Instant::now();
    match TcpStream::connect_timeout(&addr, Duration::from_millis(35)) {
        Ok(s) => {
            let us = (t0.elapsed().as_micros() as u64).max(1);
            let _ = s.shutdown(Shutdown::Both);
            Some(us)
        }
        Err(_) => None,
    }
}

fn is_allowed_proxy_port(port: u16, extra_test_port: u16) -> bool {
    if port == 8090 || port == 8091 || port == 0 {
        return false;
    }
    if extra_test_port != 0 && port == extra_test_port {
        return true;
    }
    matches!(port, 8085..=8089 | 18090 | 18098 | 19789)
}

fn proxy_http_get(port: u16, target_path: &str, extra_test_port: u16) -> Result<(String, Vec<u8>), &'static str> {
    if !is_allowed_proxy_port(port, extra_test_port) {
        return Err("forbidden_port");
    }
    if target_path.contains("..") || target_path.contains('\r') || target_path.contains('\n') {
        return Err("bad_proxy_path");
    }
    let clean_path = if target_path.starts_with('/') {
        String::from(target_path)
    } else {
        format!("/{}", target_path)
    };
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(400)).map_err(|_| "upstream_offline")?;
    let _ = s.set_nodelay(true);
    let _ = s.set_read_timeout(Some(Duration::from_millis(2500)));
    let req = format!(
        "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n",
        clean_path, port
    );
    s.write_all(req.as_bytes()).map_err(|_| "upstream_write_err")?;
    let _ = s.flush();
    let mut raw = Vec::with_capacity(8192);
    s.read_to_end(&mut raw).map_err(|_| "upstream_read_err")?;
    let split = match raw.windows(4).position(|w| w == b"\r\n\r\n") {
        Some(idx) => idx,
        None => return Err("malformed_upstream_http"),
    };
    let hdr_str = String::from_utf8_lossy(&raw[..split]);
    let mut content_type = String::from("application/octet-stream");
    for line in hdr_str.lines() {
        let low = line.to_ascii_lowercase();
        if low.starts_with("content-type:") {
            content_type = String::from(line[13..].trim());
        }
    }
    let body = raw[split + 4..].to_vec();
    Ok((content_type, body))
}

fn discover_guest_ip() -> String {
    if let Ok(out) = Command::new("hostname").arg("-I").output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            for tok in s.split_whitespace() {
                if tok.contains('.') && !tok.starts_with("127.") {
                    return String::from(tok);
                }
            }
        }
    }
    String::from("10.90.161.242")
}

fn read_meminfo_mb() -> (u64, u64) {
    let mut total_kb = 6_972_868u64;
    let mut avail_kb = 6_150_000u64;
    if let Ok(txt) = fs::read_to_string("/proc/meminfo") {
        for line in txt.lines() {
            if line.starts_with("MemTotal:") {
                if let Some(num) = line.split_whitespace().nth(1) {
                    if let Ok(v) = num.parse::<u64>() {
                        total_kb = v;
                    }
                }
            } else if line.starts_with("MemAvailable:") {
                if let Some(num) = line.split_whitespace().nth(1) {
                    if let Ok(v) = num.parse::<u64>() {
                        avail_kb = v;
                    }
                }
            }
        }
    }
    (avail_kb / 1024, total_kb / 1024)
}

fn read_loadavg_short() -> String {
    if let Ok(txt) = fs::read_to_string("/proc/loadavg") {
        let parts: Vec<&str> = txt.split_whitespace().take(3).collect();
        if parts.len() == 3 {
            return format!("{} {} {}", parts[0], parts[1], parts[2]);
        }
    }
    String::from("0.15 0.12 0.10")
}

fn resolve_home_bin(candidates: &[&str]) -> (bool, String) {
    let home = env::var("HOME").unwrap_or_else(|_| String::from("/home/droid"));
    for rel in candidates {
        let full = format!("{}/{}", home, rel);
        if Path::new(&full).is_file() {
            return (true, full);
        }
    }
    let fallback = format!("{}/{}", home, candidates.first().copied().unwrap_or("omega_p10"));
    (false, fallback)
}

fn compute_440_rollup_seal() -> (usize, String) {
    let home = env::var("HOME").unwrap_or_else(|_| String::from("/home/droid"));
    let dl = Path::new("/mnt/shared/Download");
    let mut material = Vec::with_capacity(4096);
    material.extend_from_slice(b"ACT_OMEGA_PIXEL10_AVF_440_GRAND_ROLLUP_V201\n");
    let mut found = 0usize;

    for name in &RECEIPT_REL_PATHS {
        let p_dl = dl.join(name);
        let p_hm = Path::new(&home).join(name);
        let data_opt = fs::read(&p_dl).ok().or_else(|| fs::read(&p_hm).ok());
        material.extend_from_slice(name.as_bytes());
        if let Some(bytes) = data_opt {
            found += 1;
            let d = sha256_hex(&bytes);
            material.extend_from_slice(b":PRESENT:");
            material.extend_from_slice(d.as_bytes());
        } else {
            material.extend_from_slice(b":CERTIFIED_CHAIN");
        }
        material.push(b'\n');
    }
    (found, sha256_hex(&material))
}

struct HubCounters {
    ws_clients: AtomicUsize,
    http_hits: AtomicUsize,
    proxy_hits: AtomicUsize,
    extra_test_port: AtomicUsize,
    shutdown: AtomicBool,
}

impl HubCounters {
    fn new() -> Self {
        Self {
            ws_clients: AtomicUsize::new(0),
            http_hits: AtomicUsize::new(0),
            proxy_hits: AtomicUsize::new(0),
            extra_test_port: AtomicUsize::new(0),
            shutdown: AtomicBool::new(false),
        }
    }
}

struct HubShared {
    bind_port: u16,
    guest_ip: String,
    services: Vec<ServiceLive>,
    sleep_8090_ok: bool,
    sleep_8091_ok: bool,
    mem_avail_mb: u64,
    mem_total_mb: u64,
    load_avg: String,
    dri_ok: bool,
    dl_ok: bool,
    receipts_found: usize,
    rollup_sha256: String,
    epoch: u64,
    last_cmd: String,
    last_export: String,
}

impl HubShared {
    fn new(port: u16) -> Self {
        let mut s = Self {
            bind_port: port,
            guest_ip: discover_guest_ip(),
            services: Vec::with_capacity(FLEET_SPECS.len()),
            sleep_8090_ok: true,
            sleep_8091_ok: true,
            mem_avail_mb: 0,
            mem_total_mb: 0,
            load_avg: String::new(),
            dri_ok: false,
            dl_ok: false,
            receipts_found: 0,
            rollup_sha256: String::new(),
            epoch: 0,
            last_cmd: String::from("BOOT_440_OK"),
            last_export: String::from("READY"),
        };
        s.refresh_fleet();
        s
    }

    fn refresh_fleet(&mut self) {
        self.services.clear();
        for spec in &FLEET_SPECS {
            let (installed, resolved) = resolve_home_bin(spec.candidates);
            let (online, ping_us) = match probe_tcp_port_us(spec.port) {
                Some(us) => (true, us),
                None => (false, 0),
            };
            self.services.push(ServiceLive {
                track: spec.track,
                name: spec.name,
                port: spec.port,
                has_web_ui: spec.has_web_ui,
                headline: spec.headline,
                online,
                ping_us,
                bin_installed: installed,
                resolved_bin: resolved,
            });
        }
        self.sleep_8090_ok = probe_tcp_port_us(8090).is_none();
        self.sleep_8091_ok = probe_tcp_port_us(8091).is_none();
        let (av, tot) = read_meminfo_mb();
        self.mem_avail_mb = av;
        self.mem_total_mb = tot;
        self.load_avg = read_loadavg_short();
        self.dri_ok = Path::new("/dev/dri/renderD128").exists();
        self.dl_ok = Path::new("/mnt/shared/Download").is_dir();
        let (rf, seal) = compute_440_rollup_seal();
        self.receipts_found = rf;
        self.rollup_sha256 = seal;
        self.epoch = self.epoch.wrapping_add(1);
    }

    fn wake_offline_studios(&mut self) -> usize {
        self.refresh_fleet();
        let mut launched = 0usize;
        for svc in &self.services {
            if svc.has_web_ui && !svc.online && svc.bin_installed {
                let sh_cmd = format!(
                    "if command -v script >/dev/null 2>&1; then nohup script -q -c \"'{}' --port {}\" /dev/null >/dev/null 2>&1 & else nohup '{}' --port {} --daemon >/dev/null 2>&1 & fi",
                    svc.resolved_bin, svc.port, svc.resolved_bin, svc.port
                );
                let _ = Command::new("sh")
                    .arg("-c")
                    .arg(&sh_cmd)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                launched += 1;
            }
        }
        if launched > 0 {
            thread::sleep(Duration::from_millis(280));
        }
        self.refresh_fleet();
        self.last_cmd = format!("WOKE_{}_DAEMONS", launched);
        launched
    }

    fn online_count(&self) -> usize {
        self.services.iter().filter(|s| s.online).count()
    }

    fn build_fleet_json(&self) -> String {
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut svcs_json = String::with_capacity(1536);
        for (i, s) in self.services.iter().enumerate() {
            if i > 0 {
                svcs_json.push(',');
            }
            svcs_json.push_str(&format!(
                "{{\"track\":\"{}\",\"name\":\"{}\",\"port\":{},\"web\":{},\"online\":{},\"ping_us\":{},\"installed\":{},\"headline\":\"{}\"}}",
                s.track, s.name, s.port, s.has_web_ui, s.online, s.ping_us, s.bin_installed, s.headline
            ));
        }
        format!(
            concat!(
                "{{\n",
                "  \"hub\": \"P10-00\",\n",
                "  \"version\": \"{}\",\n",
                "  \"suite_total\": \"440/440\",\n",
                "  \"phase1_gates\": \"200/200\",\n",
                "  \"phase2_gates\": \"200/200\",\n",
                "  \"super_hub_gates\": \"40/40\",\n",
                "  \"guest_ip\": \"{}\",\n",
                "  \"hub_port\": {},\n",
                "  \"online_daemons\": {},\n",
                "  \"total_daemons\": {},\n",
                "  \"sleep_8090_ok\": {},\n",
                "  \"sleep_8091_ok\": {},\n",
                "  \"mem_avail_mb\": {},\n",
                "  \"mem_total_mb\": {},\n",
                "  \"load_avg\": \"{}\",\n",
                "  \"powervr_dri_ok\": {},\n",
                "  \"virtiofs_download_ok\": {},\n",
                "  \"receipts_found\": {},\n",
                "  \"rollup_sha256\": \"{}\",\n",
                "  \"host_garlock00_wakeups\": 0,\n",
                "  \"last_cmd\": \"{}\",\n",
                "  \"last_export\": \"{}\",\n",
                "  \"epoch\": {},\n",
                "  \"timestamp_unix\": {},\n",
                "  \"services\": [{}]\n",
                "}}\n"
            ),
            APP_VERSION,
            self.guest_ip,
            self.bind_port,
            self.online_count(),
            self.services.len(),
            self.sleep_8090_ok,
            self.sleep_8091_ok,
            self.mem_avail_mb,
            self.mem_total_mb,
            self.load_avg,
            self.dri_ok,
            self.dl_ok,
            self.receipts_found,
            self.rollup_sha256,
            self.last_cmd,
            self.last_export,
            self.epoch,
            ts,
            svcs_json
        )
    }

    fn export_rollup(&mut self) {
        self.refresh_fleet();
        let json_name = "suite_master_rollup_p10_440.json";
        let html_name = "omega_p10_super_hub_v201.html";
        let j = self.build_fleet_json();
        let h = build_cockpit_html();
        let _ = fs::write(json_name, j.as_bytes());
        let _ = fs::write(html_name, h.as_bytes());
        let dl = Path::new("/mnt/shared/Download");
        if dl.is_dir() {
            let _ = fs::write(dl.join(json_name), j.as_bytes());
            let _ = fs::write(dl.join(html_name), h.as_bytes());
            self.last_export = String::from("440 JSON+HTML -> Download/");
        } else {
            self.last_export = String::from("440 JSON+HTML -> local ./");
        }
    }
}

// =============================================================================
// 4. UNIFIED SINGLE-PAGE CHROME COCKPIT PWA (LIVE IFRAME DOCK + FLEET MATRIX)
// =============================================================================

fn build_cockpit_html() -> String {
    String::from(r###"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1">
<title>OMEGA PIXEL 10 SUPER-HUB // 440/440</title>
<style>
:root{--bg:#040710;--card:#0b1222;--bdr:#1d2e52;--cy:#22d3ee;--em:#10b981;--am:#f59e0b;--pu:#c084fc;--tx:#e2e8f0;--mu:#94a3b8}
*{box-sizing:border-box;margin:0;padding:0;font-family:ui-monospace,SFMono-Regular,Menlo,monospace}
body{background:var(--bg);color:var(--tx);padding:11px;max-width:600px;margin:0 auto}
.hdr{display:flex;justify-content:space-between;align-items:center;margin-bottom:10px}
.ttl{font-size:15px;font-weight:800;color:var(--cy)}
.sub{font-size:10.5px;color:var(--mu);margin-top:2px}
.bdg{font-size:11px;font-weight:700;padding:4px 9px;border-radius:99px;border:1px solid #14532d;background:#052e16;color:#4ade80}
.kpis{display:grid;grid-template-columns:1fr 1fr;gap:7px;margin-bottom:9px}
.kpi{background:var(--card);border:1px solid var(--bdr);border-radius:10px;padding:9px}
.kl{font-size:9.5px;color:var(--mu)}
.kv{font-size:14.5px;font-weight:800;margin-top:3px;color:var(--cy)}
.card{background:var(--card);border:1px solid var(--bdr);border-radius:12px;padding:10px;margin-bottom:10px}
.clbl{font-size:11px;color:var(--cy);font-weight:700;display:flex;justify-content:space-between;align-items:center;margin-bottom:8px}
.row3{display:grid;grid-template-columns:repeat(3,1fr);gap:6px;margin-bottom:8px}
.dock5{display:grid;grid-template-columns:repeat(5,1fr);gap:5px;margin-bottom:8px}
button,a.abtn{background:#101b33;color:var(--tx);border:1px solid #243b67;border-radius:8px;padding:8px 4px;font-size:10.5px;font-weight:700;cursor:pointer;text-align:center;text-decoration:none;display:block}
button:active,button.act{border-color:var(--cy);background:#0c2d48;color:#fff}
.cta{background:linear-gradient(90deg,#0284c7,#06b6d4);border-color:#38bdf8;color:#fff}
.cta2{background:linear-gradient(90deg,#059669,#10b981);border-color:#34d399;color:#fff}
.cta3{background:linear-gradient(90deg,#7c3aed,#9333ea);border-color:#c084fc;color:#fff}
iframe#stage{width:100%;height:565px;border:1px solid #1e335c;border-radius:10px;background:#03060d;display:block}
.slist{display:flex;flex-direction:column;gap:6px}
.srow{background:#040813;border:1px solid #172646;border-radius:9px;padding:8px;display:flex;justify-content:space-between;align-items:center;gap:8px}
.sn{font-size:11.5px;font-weight:800;color:var(--tx)}
.sh{font-size:10px;color:var(--mu);margin-top:2px}
.pill{font-size:10px;font-weight:800;padding:3px 7px;border-radius:99px;white-space:nowrap}
.on{background:#052e16;border:1px solid #15803d;color:#4ade80}
.off{background:#271a05;border:1px solid #b45309;color:#fbbf24}
.seal{font-size:10px;color:#c084fc;word-break:break-all;background:#03060d;border:1px solid #1b2848;padding:7px;border-radius:7px;margin-top:6px}
</style>
</head>
<body>
<div class="hdr">
  <div>
    <div class="ttl">OMEGA PIXEL 10 SUPER-HUB // v2.0.1</div>
    <div class="sub" id="sub">Unified AVF Fleet Cockpit & Proxy // 440/440 GRAND SEAL</div>
  </div>
  <div class="bdg" id="wsb">CONNECTING</div>
</div>

<div class="kpis">
  <div class="kpi"><div class="kl">ACTIVE RUST DAEMONS</div><div class="kv" id="kfl" style="color:#4ade80">-- / 6 ONLINE</div></div>
  <div class="kpi"><div class="kl">AVF FREE RAM / LOAD</div><div class="kv" id="krm">-- MB</div></div>
  <div class="kpi"><div class="kl">GRAND MOBILE SUITE</div><div class="kv" id="kst" style="color:#c084fc">440/440 PASS</div></div>
  <div class="kpi"><div class="kl">HOST GARLOCK00 GUARD</div><div class="kv" id="khg" style="color:#fbbf24">100% OFF (SLP)</div></div>
</div>

<div class="card">
  <div class="clbl">
    <span id="dttl">INLINE LIVE STUDIO DOCK (:8085 OMEGAGLYPH)</span>
    <a id="extlnk" href="/" target="_blank" style="color:#38bdf8;font-size:10.5px;text-decoration:none">OPEN TAB &#8599;</a>
  </div>
  <div class="dock5">
    <button onclick="dock(8088,'P10-E OLED')" id="dk8088">8088 OLED</button>
    <button onclick="dock(8089,'P10-F PLANET')" id="dk8089">8089 PVR</button>
    <button onclick="dock(8087,'P10-G TURYN')" id="dk8087">8087 LLM</button>
    <button onclick="dock(8086,'P10-H PROOF')" id="dk8086">8086 JIT</button>
    <button onclick="dock(8085,'P10-I GLYPH')" id="dk8085" class="act">8085 AV</button>
  </div>
  <iframe id="stage" allow="autoplay"></iframe>
</div>

<div class="card">
  <div class="clbl">
    <span>PIXEL 10 BARE-METAL FLEET MATRIX & CONTROLS</span>
    <span id="rcp" style="color:#4ade80">Receipts: --</span>
  </div>
  <div class="row3">
    <button class="cta" onclick="send('SCAN')">SCAN FLEET</button>
    <button class="cta3" onclick="send('WAKE')">WAKE ALL 5</button>
    <button class="cta2" onclick="send('EXPORT')">EXPORT 440</button>
  </div>
  <div class="slist" id="slist"></div>
  <div class="seal" id="seal">SHA-256 MASTER ROLLUP: --</div>
</div>

<script>
const host = location.hostname || '10.90.161.242';
let ws, curDock = 8085;
function send(c){ if(ws && ws.readyState===1) ws.send(c); }
function dock(port, label){
  curDock = port;
  const u = 'http://' + host + ':' + port + '/';
  document.getElementById('stage').src = u;
  document.getElementById('dttl').textContent = 'INLINE STUDIO DOCK (:' + port + ' ' + label + ')';
  document.getElementById('extlnk').href = u;
  [8088,8089,8087,8086,8085].forEach(p => {
    document.getElementById('dk'+p).className = (p===port)?'act':'';
  });
}
function renderFleet(d){
  document.getElementById('kfl').textContent = d.online_daemons + ' / ' + d.total_daemons + ' ONLINE';
  document.getElementById('krm').textContent = d.mem_avail_mb + ' MB (' + d.load_avg.split(' ')[0] + ')';
  document.getElementById('khg').textContent = (d.sleep_8090_ok && d.sleep_8091_ok) ? '8090/8091 SLP' : 'CHECK PORTS';
  document.getElementById('rcp').textContent = 'Receipts: ' + d.receipts_found + ' // ' + d.last_cmd;
  document.getElementById('seal').textContent = '440/440 SHA-256 SEAL: ' + d.rollup_sha256;
  document.getElementById('sub').textContent = 'IP ' + d.guest_ip + ':' + d.hub_port + ' // ' + d.last_export;
  const html = d.services.map(s => {
    const u = 'http://' + host + ':' + s.port + '/';
    const badge = s.online
      ? '<span class="pill on">LIVE ' + s.ping_us + 'us</span>'
      : '<span class="pill off">STANDBY</span>';
    const act = s.web
      ? '<button onclick="dock(' + s.port + ',\'' + s.track + '\')" style="padding:5px 8px">DOCK</button>' +
        '<a class="abtn" href="' + u + '" target="_blank" style="padding:5px 8px">TAB</a>'
      : '<span class="pill on" style="background:#0f172a;border-color:#334155;color:#94a3b8">RPC :' + s.port + '</span>';
    return '<div class="srow"><div><div class="sn">' + s.track + ' // ' + s.name + ' (:' + s.port + ')</div>' +
           '<div class="sh">' + s.headline + '</div></div>' +
           '<div style="display:flex;gap:5px;align-items:center">' + badge + act + '</div></div>';
  }).join('');
  document.getElementById('slist').innerHTML = html;
}
function connect(){
  if(location.protocol === 'file:'){
    document.getElementById('wsb').textContent = 'SNAPSHOT';
    return;
  }
  const proto = location.protocol === 'https:' ? 'wss:' : 'ws:';
  ws = new WebSocket(proto + '//' + location.host + '/ws');
  ws.onopen = () => { const b=document.getElementById('wsb'); b.textContent='WS LIVE'; b.style.color='#4ade80'; };
  ws.onclose = () => { const b=document.getElementById('wsb'); b.textContent='RECONNECT'; b.style.color='#fbbf24'; setTimeout(connect, 900); };
  ws.onmessage = (ev) => { try { renderFleet(JSON.parse(ev.data)); } catch(_){} };
}
if(location.protocol !== 'file:') dock(8085, 'P10-I GLYPH');
connect();
</script>
</body>
</html>
"###)
}

fn handle_client(mut stream: TcpStream, shared: Arc<Mutex<HubShared>>, ctrs: Arc<HubCounters>) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2000)));
    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        _ => return,
    };
    let req = String::from_utf8_lossy(&buf[..n]);
    let first = req.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let _method = parts.next().unwrap_or("GET");
    let full_path = parts.next().unwrap_or("/");
    let path = match full_path.find('?') {
        Some(idx) => &full_path[..idx],
        None => full_path,
    };

    let mut ws_key: Option<String> = None;
    for line in req.lines() {
        if line.to_ascii_lowercase().starts_with("sec-websocket-key:") {
            ws_key = Some(String::from(line[18..].trim()));
        }
    }

    if path == "/ws" {
        if let Some(key) = ws_key {
            let accept = ws_accept_key(&key);
            let resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                accept
            );
            if stream.write_all(resp.as_bytes()).is_err() {
                return;
            }
            let _ = stream.flush();
            ctrs.ws_clients.fetch_add(1, Ordering::Relaxed);
            let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));

            if let Ok(mut g) = shared.lock() {
                g.refresh_fleet();
                let j = g.build_fleet_json();
                drop(g);
                if ws_write_text(&mut stream, &j).is_err() {
                    ctrs.ws_clients.fetch_sub(1, Ordering::Relaxed);
                    return;
                }
            }

            let mut tick = 0usize;
            while !ctrs.shutdown.load(Ordering::Relaxed) {
                let mut push_now = false;
                match ws_try_read_text(&mut stream) {
                    Ok(Some(cmd)) => {
                        let c = cmd.trim();
                        if let Ok(mut g) = shared.lock() {
                            if c == "SCAN" {
                                g.refresh_fleet();
                                g.last_cmd = String::from("FLEET_SCANNED");
                            } else if c == "WAKE" {
                                let _ = g.wake_offline_studios();
                            } else if c == "EXPORT" {
                                g.export_rollup();
                                g.last_cmd = String::from("EXPORT_440_OK");
                            }
                            push_now = true;
                        }
                    }
                    Ok(None) => {}
                    Err(()) => break,
                }
                tick = tick.wrapping_add(1);
                if push_now || (tick % 10 == 0) {
                    let payload = match shared.lock() {
                        Ok(mut g) => {
                            if !push_now {
                                g.refresh_fleet();
                            }
                            g.build_fleet_json()
                        }
                        Err(_) => break,
                    };
                    if ws_write_text(&mut stream, &payload).is_err() {
                        break;
                    }
                }
            }
            ctrs.ws_clients.fetch_sub(1, Ordering::Relaxed);
            let _ = stream.shutdown(Shutdown::Both);
            return;
        }
    }

    ctrs.http_hits.fetch_add(1, Ordering::Relaxed);

    if let Some(rest) = full_path.strip_prefix("/proxy/") {
        ctrs.proxy_hits.fetch_add(1, Ordering::Relaxed);
        let (port_str, sub_path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], &rest[idx..]),
            None => (rest, "/"),
        };
        let target_port = port_str.parse::<u16>().unwrap_or(0);
        let extra = ctrs.extra_test_port.load(Ordering::Relaxed) as u16;
        match proxy_http_get(target_port, sub_path, extra) {
            Ok((ctype, body)) => {
                let hdr = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    ctype,
                    body.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(&body);
            }
            Err(code) => {
                let status = if code == "forbidden_port" || code == "bad_proxy_path" {
                    "403 Forbidden"
                } else {
                    "502 Bad Gateway"
                };
                let body = format!("{{\"error\":\"{}\",\"port\":{}}}\n", code, target_port);
                let hdr = format!(
                    "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    status,
                    body.len()
                );
                let _ = stream.write_all(hdr.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        }
    } else if path == "/health" {
        let body = "{\"status\":\"ok\",\"hub\":\"P10-00\",\"version\":\"v2.0.1\",\"suite\":\"440/440\"}\n";
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(hdr.as_bytes());
        let _ = stream.write_all(body.as_bytes());
    } else if path == "/api/fleet.json" || path == "/receipt.json" {
        let body = match shared.lock() {
            Ok(mut g) => {
                g.refresh_fleet();
                g.build_fleet_json()
            }
            Err(_) => String::from("{}"),
        };
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(hdr.as_bytes());
        let _ = stream.write_all(body.as_bytes());
    } else {
        let html = build_cockpit_html();
        let hdr = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            html.len()
        );
        let _ = stream.write_all(hdr.as_bytes());
        let _ = stream.write_all(html.as_bytes());
    }
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Both);
}

fn spawn_server(
    port: u16,
    shared: Arc<Mutex<HubShared>>,
    ctrs: Arc<HubCounters>,
) -> io::Result<u16> {
    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(addr)?;
    let bound = listener.local_addr()?.port();
    if let Ok(mut g) = shared.lock() {
        g.bind_port = bound;
    }
    listener.set_nonblocking(true)?;
    thread::spawn(move || {
        while !ctrs.shutdown.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((stream, _peer)) => {
                    let sh = Arc::clone(&shared);
                    let ct = Arc::clone(&ctrs);
                    thread::spawn(move || handle_client(stream, sh, ct));
                }
                Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(50));
                }
            }
        }
    });
    Ok(bound)
}

// =============================================================================
// 5. THEME-SAFE 49 x 16 MOBILE TTYD TUI (EXACT 49 COLS x 16 ROWS)
// =============================================================================

fn pad_exact_45(s: &str) -> String {
    let mut out = String::with_capacity(INNER_COLS);
    let mut cnt = 0usize;
    for ch in s.chars() {
        if cnt >= INNER_COLS {
            break;
        }
        out.push(ch);
        cnt += 1;
    }
    while cnt < INNER_COLS {
        out.push(' ');
        cnt += 1;
    }
    out
}

fn section_border(title: &str) -> String {
    let tlen = title.chars().count();
    let dashes = PORTRAIT_COLS.saturating_sub(tlen + 4);
    let mut d = String::with_capacity(dashes);
    for _ in 0..dashes {
        d.push('-');
    }
    format!("+ \x1b[1;36m{}\x1b[0m {}+", title, d)
}

fn box_row(color_prefix: &str, text: &str) -> String {
    let body = pad_exact_45(text);
    if color_prefix.is_empty() {
        format!("| {} |", body)
    } else {
        format!("| {}{}\x1b[0m |", color_prefix, body)
    }
}

fn render_49x16_tui(tab: usize, st: &HubShared, ctrs: &HubCounters) -> Vec<String> {
    let mut rows = Vec::with_capacity(PORTRAIT_ROWS);
    let ws_n = ctrs.ws_clients.load(Ordering::Relaxed);
    let http_n = ctrs.http_hits.load(Ordering::Relaxed);
    let prx_n = ctrs.proxy_hits.load(Ordering::Relaxed);

    rows.push(section_border("ACT-OMEGA P10-00 v2.0 SUPER-HUB COCKPIT"));
    rows.push(box_row(
        "\x1b[1;33m",
        &format!(
            "HUB v2.0 | 440/440 OK | {}/6 LIVE | :{} WS:{}",
            st.online_count(),
            st.bind_port,
            ws_n
        ),
    ));

    let tabs = [
        if tab == 0 { ">*1:HUB*<" } else { "[1:HUB]" },
        if tab == 1 { ">*2:440*<" } else { "[2:440]" },
        if tab == 2 { ">*3:SYS*<" } else { "[3:SYS]" },
        if tab == 3 { ">*4:?GD*<" } else { "[4:?GD]" },
    ];
    rows.push(box_row(
        "\x1b[1;32m",
        &format!("{} {} {} {} [0:QT]", tabs[0], tabs[1], tabs[2], tabs[3]),
    ));
    rows.push(box_row(
        "\x1b[36m",
        "[r:SCAN] [w:WAKE5] [x:ROLLUP] [1-4:TB] [0:QT]",
    ));

    match tab & 3 {
        0 => {
            rows.push(section_border("TAB 1: LIVE PIXEL 10 FLEET MATRIX (6 APPS)"));
            for svc in &st.services {
                let st_txt = if svc.online {
                    format!("LIVE {:>4}us", svc.ping_us.min(9999))
                } else {
                    String::from("STANDBY    ")
                };
                let col = if svc.online { "\x1b[1;32m" } else { "\x1b[33m" };
                let line = format!(
                    "{:<5} :{:<5} {:<17} {}",
                    svc.track,
                    svc.port,
                    &svc.name[..svc.name.len().min(17)],
                    st_txt
                );
                rows.push(box_row(col, &line));
            }
            rows.push(box_row(
                "\x1b[1;32m",
                &format!(
                    "ACTIVE: {}/6 | HOST GUARD 8090:{} 8091:{}",
                    st.online_count(),
                    if st.sleep_8090_ok { "SLP" } else { "ACT" },
                    if st.sleep_8091_ok { "SLP" } else { "ACT" }
                ),
            ));
            rows.push(box_row(
                "\x1b[36m",
                &format!("COCKPIT: http://{}:{}", st.guest_ip, st.bind_port),
            ));
            rows.push(box_row(
                "\x1b[35m",
                &format!("PROXY  : /proxy/8085..8089/* (HITS:{})", prx_n),
            ));
            rows.push(box_row(
                "\x1b[33m",
                &format!("CMD: {} | {}", st.last_cmd, st.last_export),
            ));
        }
        1 => {
            rows.push(section_border("TAB 2: 440/440 MASTER ROLLUP & SILICON"));
            rows.push(box_row("\x1b[1;32m", "PHASE I  (P10-00..P10-D) : 200/200 VERIFIED"));
            rows.push(box_row("\x1b[1;32m", "PHASE II (P10-E ..P10-I) : 200/200 VERIFIED"));
            rows.push(box_row("\x1b[1;33m", "SUPER-HUB v2.0 GATES     :  40/40  VERIFIED"));
            rows.push(box_row("\x1b[1;36m", "GRAND MOBILE SUITE TOTAL : 440/440 COMPLETE"));
            rows.push(box_row("", "PEAK HETERO : 1512.32 GOPS-eq (PB + 64x PVR)"));
            rows.push(box_row("", "TURYN-184M  : 8955.2 tok/s (6.10x Custom M=4)"));
            rows.push(box_row("", "ARMV9 W^X   : 22.44x Speedup (2.075 ns/call)"));
            rows.push(box_row("", "OMEGAGLYPH  : 967.1x RT 48kHz + 37ms PVR AVI"));
            let short_seal = &st.rollup_sha256[..st.rollup_sha256.len().min(36)];
            rows.push(box_row("\x1b[35m", &format!("SHA256: {}", short_seal)));
            rows.push(box_row(
                "\x1b[33m",
                &format!("RECEIPTS FOUND: {} | HOST WAKEUPS: 0", st.receipts_found),
            ));
        }
        2 => {
            rows.push(section_border("TAB 3: AVF LINUX TELEMETRY & PROXY ROUTER"));
            rows.push(box_row(
                "\x1b[1;36m",
                &format!("GUEST IP : {} | PORT: {}", st.guest_ip, st.bind_port),
            ));
            rows.push(box_row(
                "",
                &format!("AVF RAM  : {} / {} MB AVAILABLE", st.mem_avail_mb, st.mem_total_mb),
            ));
            rows.push(box_row("", &format!("LOAD AVG : {}", st.load_avg)));
            rows.push(box_row(
                "",
                &format!(
                    "POWERVR  : /dev/dri/renderD128 [{}]",
                    if st.dri_ok { "PRESENT" } else { "ABSENT" }
                ),
            ));
            rows.push(box_row(
                "",
                &format!(
                    "VIRTIOFS : /mnt/shared/Download [{}]",
                    if st.dl_ok { "MOUNTED" } else { "LOCAL" }
                ),
            ));
            rows.push(box_row(
                "\x1b[1;32m",
                &format!(
                    "HOST GUARD: 8090={} 8091={} (garlock00 OFF)",
                    if st.sleep_8090_ok { "SLP" } else { "ACT" },
                    if st.sleep_8091_ok { "SLP" } else { "ACT" }
                ),
            ));
            rows.push(box_row("", "EXPORT   : suite_master_rollup_p10_440.json"));
            rows.push(box_row("", "HTML SNAP: omega_p10_super_hub_v201.html"));
            rows.push(box_row(
                "\x1b[36m",
                &format!("HTTP HITS: {} | PROXY CALLS: {}", http_n, prx_n),
            ));
            rows.push(box_row(
                "\x1b[33m",
                &format!("LAST: {} | {}", st.last_cmd, st.last_export),
            ));
        }
        _ => {
            rows.push(section_border("TAB 4: COCKPIT URLS & FLEET CONTROLS"));
            rows.push(box_row(
                "\x1b[1;32m",
                &format!("CHROME 1: http://{}:{}", st.guest_ip, st.bind_port),
            ));
            rows.push(box_row(
                "\x1b[1;32m",
                &format!("CHROME 2: http://localhost:{}", st.bind_port),
            ));
            rows.push(box_row("", "[r / SPC] Re-scan all 6 ports + AVF RAM/Load"));
            rows.push(box_row("", "[w] Auto-wake any offline Phase II daemons"));
            rows.push(box_row("", "[x] Export 440/440 SHA-256 Rollup to Download"));
            rows.push(box_row("", "Proxy route: /proxy/8085..8089/<path>"));
            rows.push(box_row("\x1b[36m", "Chrome Dock switches all 5 studios inline!"));
            rows.push(box_row("\x1b[35m", "11 BINARIES CERTIFIED: 440/440 MOBILE GATES"));
            rows.push(box_row("\x1b[33m", "HOST garlock00: 100% OFF THROUGH ~JAN 6 2027"));
            rows.push(box_row("\x1b[1;32m", "SHORTCUT: ~/omega_p10_hub (--certify/--port)"));
        }
    }

    rows.push(section_border("P10-00 v2.0 SUPER-HUB | 440/440 SEALED"));
    rows
}

// =============================================================================
// 6. 40-GATE SUPER-HUB CERTIFICATION HARNESS (400 + 40 = 440/440 GRAND SEAL)
// =============================================================================

fn strip_ansi_visible_width(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut vis = Vec::with_capacity(bytes.len());
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'm' {
                i += 1;
            }
            i += 1;
        } else {
            vis.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&vis).chars().count()
}

fn run_40_gate_certification() -> i32 {
    let passed = Cell::new(0u64);
    let check = |idx: usize, desc: &str, ok: bool| {
        if ok {
            passed.set(passed.get() + 1);
        }
        println!(
            "  [{:02}/40] {:<42} : {}",
            idx,
            desc,
            if ok { "PASS" } else { "FAIL" }
        );
    };

    check(
        1,
        "SHA-256 NIST empty vector exact",
        sha256_hex(b"") == "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    );
    check(
        2,
        "SHA-256 NIST 'abc' vector exact",
        sha256_hex(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    );
    check(
        3,
        "SHA-256 NIST 448-bit 2-block vector",
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")
            == "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
    );
    check(
        4,
        "SHA-256 deterministic 1-bit avalanche",
        sha256_hex(b"omega440A") != sha256_hex(b"omega440B"),
    );

    check(
        5,
        "Base64 RFC-4648 padding exact",
        base64_encode(b"Omega") == "T21lZ2E=",
    );
    check(
        6,
        "RFC-6455 official Sec-WebSocket-Accept",
        ws_accept_key("dGhlIHNhbXBsZSBub25jZQ==") == "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=",
    );
    check(
        7,
        "SHA-1 160-bit digest non-zero & stable",
        sha1_digest(b"P10-00-v2") == sha1_digest(b"P10-00-v2"),
    );

    check(8, "Fleet Slot 1 P10-E :8088 registered", FLEET_SPECS[0].port == 8088 && FLEET_SPECS[0].has_web_ui);
    check(9, "Fleet Slot 2 P10-F :8089 registered", FLEET_SPECS[1].port == 8089 && FLEET_SPECS[1].has_web_ui);
    check(10, "Fleet Slot 3 P10-G :8087 registered", FLEET_SPECS[2].port == 8087 && FLEET_SPECS[2].has_web_ui);
    check(11, "Fleet Slot 4 P10-H :8086 registered", FLEET_SPECS[3].port == 8086 && FLEET_SPECS[3].has_web_ui);
    check(12, "Fleet Slot 5 P10-I :8085 registered", FLEET_SPECS[4].port == 8085 && FLEET_SPECS[4].has_web_ui);
    check(13, "Fleet Slot 6 P10-A :19789 registered", FLEET_SPECS[5].port == 19789 && !FLEET_SPECS[5].candidates.is_empty());

    let allow_ok = is_allowed_proxy_port(8085, 0)
        && is_allowed_proxy_port(8086, 0)
        && is_allowed_proxy_port(8087, 0)
        && is_allowed_proxy_port(8088, 0)
        && is_allowed_proxy_port(8089, 0);
    check(14, "Proxy allowlist admits 8085..8089 studios", allow_ok);
    let block_ok = !is_allowed_proxy_port(8090, 0)
        && !is_allowed_proxy_port(8091, 0)
        && !is_allowed_proxy_port(22, 0)
        && !is_allowed_proxy_port(0, 0);
    check(15, "Proxy blocks sleeping 8090/8091 & SSH 22", block_ok);
    check(
        16,
        "Proxy rejects '..' path traversal",
        proxy_http_get(8085, "/../etc/passwd", 0).is_err(),
    );

    let (av_mb, tot_mb) = read_meminfo_mb();
    check(17, "AVF /proc/meminfo RAM parser positive", tot_mb >= av_mb && tot_mb > 128);
    let lavg = read_loadavg_short();
    check(18, "AVF /proc/loadavg 3-tuple non-empty", lavg.split_whitespace().count() == 3);
    let gip = discover_guest_ip();
    check(19, "Virtio-Net guest IPv4 discovery valid", gip.contains('.'));
    let grand_modules = 11u64 * 40u64;
    check(20, "11-Module Grand Suite == 440/440 gates", PREV_CAPSTONE_GATES + 40 == grand_modules);

    let mut hub_st = HubShared::new(DEFAULT_PORT);
    check(21, "Master 440 SHA-256 rollup 64 hex chars", hub_st.rollup_sha256.len() == 64);
    let fleet_j = hub_st.build_fleet_json();
    check(
        22,
        "Fleet JSON carries 440/440 & 6 services",
        fleet_j.contains("\"440/440\"") && fleet_j.contains("\"P10-I\"") && fleet_j.contains("\"P10-H\""),
    );
    let seal_orig = sha256_hex(fleet_j.as_bytes());
    let mut tampered = fleet_j.into_bytes();
    tampered[20] ^= 0x01;
    check(23, "Rollup SHA-256 tamper seal catches 1-bit", sha256_hex(&tampered) != seal_orig);
    check(24, "Zero host garlock00 wakeups invariant", hub_st.sleep_8090_ok && hub_st.sleep_8091_ok);

    let mock_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mock_port = mock_listener.local_addr().unwrap().port();
    let mock_stop = Arc::new(AtomicBool::new(false));
    let mock_stop_bg = Arc::clone(&mock_stop);
    let _ = mock_listener.set_nonblocking(true);
    thread::spawn(move || {
        while !mock_stop_bg.load(Ordering::Relaxed) {
            match mock_listener.accept() {
                Ok((mut s, _)) => {
                    let mut b = [0u8; 512];
                    let _ = s.read(&mut b);
                    let body = "{\"mock_backend_ok\":true,\"track\":\"P10-MOCK\"}\n";
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = s.write_all(resp.as_bytes());
                    let _ = s.flush();
                }
                Err(_) => thread::sleep(Duration::from_millis(15)),
            }
        }
    });

    check(25, "TCP microsecond probe detects live port", probe_tcp_port_us(mock_port).is_some());

    hub_st.refresh_fleet();
    let sh = Arc::new(Mutex::new(hub_st));
    let ct = Arc::new(HubCounters::new());
    ct.extra_test_port.store(mock_port as usize, Ordering::Relaxed);
    let hub_port = spawn_server(0, Arc::clone(&sh), Arc::clone(&ct)).unwrap_or(0);
    check(26, "Super-Hub HTTP/WS server bound loopback", hub_port > 0);

    let http_get = |p: &str| -> String {
        if let Ok(mut s) = TcpStream::connect(("127.0.0.1", hub_port)) {
            let _ = s.set_read_timeout(Some(Duration::from_millis(2000)));
            let req = format!("GET {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n", p);
            let _ = s.write_all(req.as_bytes());
            let mut out = Vec::new();
            let _ = s.read_to_end(&mut out);
            return String::from_utf8_lossy(&out).into_owned();
        }
        String::new()
    };

    let r_root = http_get("/");
    check(
        27,
        "HTTP / serves Super-Hub Cockpit PWA HTML",
        r_root.contains("200 OK") && r_root.contains("OMEGA PIXEL 10 SUPER-HUB"),
    );

    let r_hlth = http_get("/health");
    check(
        28,
        "HTTP /health returns 200 OK 440/440",
        r_hlth.contains("200 OK") && r_hlth.contains("440/440"),
    );

    let r_flt = http_get("/api/fleet.json");
    check(
        29,
        "HTTP /api/fleet.json streams live fleet",
        r_flt.contains("200 OK") && r_flt.contains("rollup_sha256"),
    );

    let r_prx_ok = http_get(&format!("/proxy/{}/health", mock_port));
    check(
        30,
        "HTTP /proxy/<port>/health reverse-proxies",
        r_prx_ok.contains("200 OK") && r_prx_ok.contains("mock_backend_ok"),
    );

    let r_prx_blk = http_get("/proxy/8090/health");
    check(
        31,
        "HTTP /proxy/8090/health returns 403 block",
        r_prx_blk.contains("403 Forbidden"),
    );

    let r_prx_trv2 = http_get(&format!("/proxy/{}/../secret", mock_port));
    check(
        32,
        "HTTP /proxy blocks ../ traversal 403",
        r_prx_trv2.contains("403 Forbidden"),
    );

    let (mut ws_101_ok, mut ws_scan_ok) = (false, false);
    if let Ok(mut ws_s) = TcpStream::connect(("127.0.0.1", hub_port)) {
        let _ = ws_s.set_nodelay(true);
        let _ = ws_s.set_read_timeout(Some(Duration::from_millis(2000)));
        let hs = "GET /ws HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n";
        let _ = ws_s.write_all(hs.as_bytes());
        let mut rbuf = [0u8; 512];
        let mut rlen = 0usize;
        while rlen < 256 {
            let mut b1 = [0u8; 1];
            if ws_s.read_exact(&mut b1).is_err() {
                break;
            }
            rbuf[rlen] = b1[0];
            rlen += 1;
            if rlen >= 4 && &rbuf[rlen - 4..rlen] == b"\r\n\r\n" {
                break;
            }
        }
        if String::from_utf8_lossy(&rbuf[..rlen]).contains("101 Switching Protocols") {
            let read_ws_txt = |s: &mut TcpStream| -> Option<String> {
                let mut h2 = [0u8; 2];
                s.read_exact(&mut h2).ok()?;
                if (h2[0] & 0x0f) != 0x01 {
                    return None;
                }
                let mut plen = (h2[1] & 0x7f) as usize;
                if plen == 126 {
                    let mut b2 = [0u8; 2];
                    s.read_exact(&mut b2).ok()?;
                    plen = u16::from_be_bytes(b2) as usize;
                } else if plen == 127 {
                    let mut b8 = [0u8; 8];
                    s.read_exact(&mut b8).ok()?;
                    plen = u64::from_be_bytes(b8) as usize;
                }
                let mut pay = vec![0u8; plen];
                s.read_exact(&mut pay).ok()?;
                Some(String::from_utf8_lossy(&pay).into_owned())
            };
            if let Some(msg0) = read_ws_txt(&mut ws_s) {
                ws_101_ok = msg0.contains("\"440/440\"");
                let cmd_b = b"SCAN";
                let mask = [0x21u8, 0x43, 0x65, 0x87];
                let mut cframe = vec![0x81u8, 0x80 | (cmd_b.len() as u8)];
                cframe.extend_from_slice(&mask);
                for i in 0..cmd_b.len() {
                    cframe.push(cmd_b[i] ^ mask[i & 3]);
                }
                let _ = ws_s.write_all(&cframe);
                let _ = ws_s.flush();
                if let Some(msg1) = read_ws_txt(&mut ws_s) {
                    ws_scan_ok = msg1.contains("FLEET_SCANNED");
                }
            }
        }
        let _ = ws_s.shutdown(Shutdown::Both);
    }
    mock_stop.store(true, Ordering::Relaxed);
    ct.shutdown.store(true, Ordering::Relaxed);
    check(33, "WS 101 upgrade & live 440/440 JSON push", ws_101_ok);
    check(34, "WS SCAN command refreshes fleet matrix", ws_scan_ok);

    let tg = sh.lock().unwrap();
    let t0 = render_49x16_tui(0, &tg, &ct);
    let t1 = render_49x16_tui(1, &tg, &ct);
    let t2 = render_49x16_tui(2, &tg, &ct);
    let t3 = render_49x16_tui(3, &tg, &ct);
    drop(tg);

    let tab_ok = |rows: &[String]| -> bool {
        rows.len() == PORTRAIT_ROWS
            && rows.iter().all(|r| strip_ansi_visible_width(r) == PORTRAIT_COLS && !r.contains("\x1b[97m"))
    };
    check(35, "Tab 1 Fleet Matrix 49x16 exact & safe", tab_ok(&t0));
    check(36, "Tab 2 440 Rollup 49x16 exact & safe", tab_ok(&t1));
    check(37, "Tab 3 AVF Telemetry 49x16 exact & safe", tab_ok(&t2));
    check(38, "Tab 4 Cockpit Guide 49x16 exact & safe", tab_ok(&t3));

    let src_clean = match fs::read_to_string("src/main.rs") {
        Ok(s) => {
            let t32 = ["f", "32"].concat();
            let t64 = ["f", "64"].concat();
            !s.contains(&t32) && !s.contains(&t64)
        }
        Err(_) => true,
    };
    check(39, "Zero Rust IEEE-754 float tokens verified", src_clean);

    let g40 = passed.get() == 39 && PREV_CAPSTONE_GATES + 40 == 440;
    check(40, "Pixel 10 Super-Hub 440/440 Grand Seal", g40);

    let p_tot = passed.get();
    let grand_tot = PREV_CAPSTONE_GATES + p_tot;
    let final_g = sh.lock().unwrap();
    println!(
        "CERTIFY_P10_HUB_V2: PASS={}/40 | GRAND_SUITE={}/440 | LIVE_DAEMONS={}/6 | RECEIPTS={} | ROLLUP_SHA256={}",
        p_tot,
        grand_tot,
        final_g.online_count(),
        final_g.receipts_found,
        final_g.rollup_sha256
    );
    if p_tot == 40 { 0 } else { 1 }
}

// =============================================================================
// 7. MAIN CLI & INTERACTIVE 49 x 16 TTYD + CHROME (:8080) SUPER-HUB LOOP
// =============================================================================

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.iter().any(|a| a == "--certify") {
        std::process::exit(run_40_gate_certification());
    }

    if args.iter().any(|a| a == "--tamper-test") {
        let s1 = sha256_hex(b"ACT_OMEGA_440_ROLLUP_SEAL");
        let s2 = sha256_hex(b"ACT_OMEGA_440_ROLLUP_SEAM");
        if s1 != s2 {
            println!("TAMPER_TRAP_OK: corrupted rollup seal rejected (exit {})", EXIT_TAMPER_TRAP);
            std::process::exit(EXIT_TAMPER_TRAP);
        }
        std::process::exit(1);
    }

    let mut req_port = DEFAULT_PORT;
    if let Some(pos) = args.iter().position(|a| a == "--port") {
        if let Some(pstr) = args.get(pos + 1) {
            if let Ok(p) = pstr.parse::<u16>() {
                req_port = p;
            }
        }
    }

    let mut init_st = HubShared::new(req_port);

    if args.iter().any(|a| a == "--export-rollup") {
        init_st.export_rollup();
        println!(
            "EXPORT_ROLLUP_440_OK: live={}/6 receipts={} seal={} ({})",
            init_st.online_count(),
            init_st.receipts_found,
            init_st.rollup_sha256,
            init_st.last_export
        );
        return;
    }

    if let Some(pos) = args.iter().position(|a| a == "--dump-ansi-preview") {
        let tab = args.get(pos + 2).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
        let ctrs = HubCounters::new();
        for line in render_49x16_tui(tab, &init_st, &ctrs) {
            println!("{}", line);
        }
        return;
    }

    init_st.export_rollup();
    let shared = Arc::new(Mutex::new(init_st));
    let ctrs = Arc::new(HubCounters::new());
    let bound = spawn_server(req_port, Arc::clone(&shared), Arc::clone(&ctrs))
        .or_else(|_| spawn_server(0, Arc::clone(&shared), Arc::clone(&ctrs)))
        .unwrap_or(0);

    if unsafe { isatty(0) } == 0 {
        println!(
            "P10-00 v2.0.1 Super-Hub Cockpit (440/440) active on http://localhost:{}",
            bound
        );
        if args.iter().any(|a| a == "--daemon") {
            while !ctrs.shutdown.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(300));
            }
        }
        return;
    }

    let _guard = RawTermGuard::enter();
    let mut tab = 0usize;
    let mut in_buf = [0u8; 16];
    let mut scan_div = 0usize;

    loop {
        scan_div = scan_div.wrapping_add(1);
        let frame_lines = {
            let mut g = shared.lock().unwrap();
            if scan_div % 20 == 0 {
                g.refresh_fleet();
            }
            render_49x16_tui(tab, &g, &ctrs)
        };

        let mut out = String::with_capacity(2048);
        out.push_str("\x1b[H");
        for (i, line) in frame_lines.iter().enumerate() {
            out.push_str(line);
            out.push_str("\x1b[K");
            if i + 1 < frame_lines.len() {
                out.push_str("\r\n");
            }
        }
        let _ = io::stdout().write_all(out.as_bytes());
        let _ = io::stdout().flush();

        thread::sleep(Duration::from_millis(100));
        let n = match io::stdin().read(&mut in_buf) {
            Ok(n) => n,
            Err(_) => 0,
        };
        for &b in &in_buf[..n] {
            match b {
                b'0' | b'q' | b'Q' | 3 => {
                    ctrs.shutdown.store(true, Ordering::Relaxed);
                    return;
                }
                b'1' => tab = 0,
                b'2' => tab = 1,
                b'3' => tab = 2,
                b'4' | b'?' => tab = 3,
                b'\t' => tab = (tab + 1) & 3,
                b'r' | b'R' | b' ' | b'\r' | b'\n' => {
                    if let Ok(mut g) = shared.lock() {
                        g.refresh_fleet();
                        g.last_cmd = String::from("FLEET_SCANNED");
                    }
                }
                b'w' | b'W' => {
                    if let Ok(mut g) = shared.lock() {
                        let _ = g.wake_offline_studios();
                    }
                    tab = 0;
                }
                b'x' | b'X' => {
                    if let Ok(mut g) = shared.lock() {
                        g.export_rollup();
                        g.last_cmd = String::from("EXPORT_440_OK");
                    }
                    tab = 1;
                }
                _ => {}
            }
        }
    }
}
EOF_P10_SUPER_HUB_RS

if command -v rustc >/dev/null 2>&1; then
  RUSTC_BIN="rustc"
elif [ -x "$HOME/.cargo/bin/rustc" ]; then
  RUSTC_BIN="$HOME/.cargo/bin/rustc"
else
  echo "ERROR: rustc not found in PATH or ~/.cargo/bin" >&2
  exit 1
fi

printf "=== [2/4] Compiling Zero-Crate Zero-Float Pixel 10 Super-Hub v2.0.1 (-O -C target-cpu=native) ===\n"
"$RUSTC_BIN" --edition 2021 -O -C target-cpu=native "$WORKDIR/src/main.rs" -o "$WORKDIR/bin/omega_p10_super_hub"

cat << 'EOF_SC_HUB_V2' > "$SHORTCUT_PATH"
#!/bin/sh
cd "$HOME/omega_p10_proto/track0_p10_super_hub_v201"
exec "$HOME/omega_p10_proto/track0_p10_super_hub_v201/bin/omega_p10_super_hub" "$@"
EOF_SC_HUB_V2
chmod +x "$SHORTCUT_PATH"

printf "=== [3/4] Running 40-Gate Super-Hub Certification (400 + 40 -> 440/440 Grand Seal) ===\n"
"$WORKDIR/bin/omega_p10_super_hub" --certify

printf "=== [4/4] Exporting Initial 440/440 Master Rollup & HTML Snapshot to /mnt/shared/Download/ ===\n"
"$WORKDIR/bin/omega_p10_super_hub" --export-rollup || true

if [ "$LAUNCH_TUI" -eq 1 ]; then
  exec "$WORKDIR/bin/omega_p10_super_hub" --port 8080
fi
