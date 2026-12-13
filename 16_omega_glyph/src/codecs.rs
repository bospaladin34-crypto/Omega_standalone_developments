// =============================================================================
// codecs.rs - Zero-Crate Native Image & Frame-Parallel Video Codecs (v2.1.0):
//   - RFC-2083 24-bit PNG Still Encoder (reusable LZ77 hash scratch)
//   - W3C/Mozilla 24-bit TrueColor Animated PNG (.apng) Parallel Frame Assembler
//   - Microsoft RIFF AVI: Both Raw 24-bit DIB (.avi) & Compact Motion-PNG (MPNG)
//   - Binary PPM (P6) & 24/32-bit BMP Readers & Writers
//   - YUV4MPEG2 (.y4m C444 / C420) Streaming Video Writer & Reader
//   - Optional Runtime FFmpeg Subprocess Pipe for H.264 (.mp4) & Arbitrary Decode
// =============================================================================

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Debug)]
pub struct RgbImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl RgbImage {
    pub fn new(width: usize, height: usize) -> Self {
        assert!(width >= 1 && height >= 1);
        Self {
            width,
            height,
            data: vec![0u8; width * height * 3],
        }
    }

    /// Bilinear sample at normalized coordinates `u_01, v_01` in `[0.0, 1.0]`.
    #[inline]
    pub fn sample_bilinear(&self, u_01: f32, v_01: f32) -> [u8; 3] {
        let fx = (u_01.clamp(0.0, 1.0) * ((self.width.saturating_sub(1)) as f32)).max(0.0);
        let fy = (v_01.clamp(0.0, 1.0) * ((self.height.saturating_sub(1)) as f32)).max(0.0);
        let x0 = (fx.floor() as usize).min(self.width - 1);
        let y0 = (fy.floor() as usize).min(self.height - 1);
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);
        let wx = ((fx - x0 as f32) * 256.0) as u32;
        let wy = ((fy - y0 as f32) * 256.0) as u32;
        let iwx = 256u32.saturating_sub(wx);
        let iwy = 256u32.saturating_sub(wy);

        let i00 = (y0 * self.width + x0) * 3;
        let i10 = (y0 * self.width + x1) * 3;
        let i01 = (y1 * self.width + x0) * 3;
        let i11 = (y1 * self.width + x1) * 3;

        let mut out = [0u8; 3];
        for c in 0..3 {
            let top = self.data[i00 + c] as u32 * iwx + self.data[i10 + c] as u32 * wx;
            let bot = self.data[i01 + c] as u32 * iwx + self.data[i11 + c] as u32 * wx;
            out[c] = ((top * iwy + bot * wy + 32768) >> 16) as u8;
        }
        out
    }

    /// Applies optional dynamic wave/zoom animation to an uploaded static image at `t_sec`.
    pub fn sample_animated_into(&self, t_sec: f32, ripple_amp: f32, zoom_pulse: f32, dst: &mut [u8]) {
        let w = self.width;
        let h = self.height;
        assert!(dst.len() >= w * h * 3);
        if ripple_amp.abs() < 1e-4 && zoom_pulse.abs() < 1e-4 {
            dst[..w * h * 3].copy_from_slice(&self.data[..w * h * 3]);
            return;
        }
        let cx = (w as f32) * 0.5;
        let cy = (h as f32) * 0.5;
        let z = 1.0 / (1.0 + zoom_pulse * (0.5 + 0.5 * (t_sec * 1.4).sin()));
        for y in 0..h {
            let dy = (y as f32 - cy) * z;
            for x in 0..w {
                let dx = (x as f32 - cx) * z;
                let r = (dx * dx + dy * dy).sqrt() / (w.max(h) as f32);
                let wave = (r * 24.0 - t_sec * 4.2).sin() * ripple_amp * (w as f32) * 0.010;
                let u = (cx + dx + wave) / ((w.saturating_sub(1)).max(1) as f32);
                let v = (cy + dy + wave * 0.6) / ((h.saturating_sub(1)).max(1) as f32);
                let px = self.sample_bilinear(u, v);
                let di = (y * w + x) * 3;
                dst[di] = px[0];
                dst[di + 1] = px[1];
                dst[di + 2] = px[2];
            }
        }
    }
}

pub fn has_ffmpeg_in_path() -> bool {
    static FFMPEG_STATE: AtomicU8 = AtomicU8::new(0);
    let cur = FFMPEG_STATE.load(Ordering::Acquire);
    if cur != 0 {
        return cur == 2;
    }
    let ok = Command::new("ffmpeg")
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    FFMPEG_STATE.store(if ok { 2 } else { 1 }, Ordering::Release);
    ok
}

// -----------------------------------------------------------------------------
// 1. IEEE 802.3 CRC-32 & RFC-1950/1951 Fixed-Huffman LZ77 for PNG/APNG/MPNG
// -----------------------------------------------------------------------------
const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            if (c & 1) != 0 {
                c = 0xEDB8_8320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
            bit += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC32_TABLE: [u32; 256] = build_crc32_table();

#[inline]
pub fn crc32_slice(chunks: &[&[u8]]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for slice in chunks {
        for &b in *slice {
            crc = CRC32_TABLE[((crc ^ (b as u32)) & 0xFF) as usize] ^ (crc >> 8);
        }
    }
    !crc
}

fn write_png_chunk<W: Write>(w: &mut W, tag: &[u8; 4], payload: &[u8]) -> Result<(), String> {
    let len_be = (payload.len() as u32).to_be_bytes();
    let crc = crc32_slice(&[tag, payload]).to_be_bytes();
    w.write_all(&len_be).map_err(|e| e.to_string())?;
    w.write_all(tag).map_err(|e| e.to_string())?;
    w.write_all(payload).map_err(|e| e.to_string())?;
    w.write_all(&crc).map_err(|e| e.to_string())?;
    Ok(())
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

#[inline]
const fn rev_bits_const(mut v: u32, n: u8) -> u32 {
    let mut r = 0u32;
    let mut i = 0u8;
    while i < n {
        r = (r << 1) | (v & 1);
        v >>= 1;
        i += 1;
    }
    r
}

// Precomputed Fixed-Huffman symbol table (code_lsb, bit_len) -> eliminates per-symbol rev_bits loops!
const fn build_fixed_sym_lut() -> [(u16, u8); 288] {
    let mut lut = [(0u16, 0u8); 288];
    let mut sym = 0usize;
    while sym < 288 {
        if sym <= 143 {
            lut[sym] = (rev_bits_const(0x30 + sym as u32, 8) as u16, 8);
        } else if sym <= 255 {
            lut[sym] = (rev_bits_const(0x190 + (sym - 144) as u32, 9) as u16, 9);
        } else if sym <= 279 {
            lut[sym] = (rev_bits_const((sym - 256) as u32, 7) as u16, 7);
        } else {
            lut[sym] = (rev_bits_const(0xC0 + (sym - 280) as u32, 8) as u16, 8);
        }
        sym += 1;
    }
    lut
}

const fn build_dist_code_lut() -> [u8; 30] {
    let mut lut = [0u8; 30];
    let mut i = 0usize;
    while i < 30 {
        lut[i] = rev_bits_const(i as u32, 5) as u8;
        i += 1;
    }
    lut
}

static FIXED_SYM_LUT: [(u16, u8); 288] = build_fixed_sym_lut();
static DIST_CODE_LUT: [u8; 30] = build_dist_code_lut();

struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    bits: u8,
}

impl BitWriter {
    fn with_capacity(cap: usize) -> Self {
        let mut out = Vec::with_capacity(cap);
        out.extend_from_slice(&[0x78, 0x9C]); // Zlib CMF=0x78, FLG=0x9C
        Self { out, acc: 0, bits: 0 }
    }

    #[inline(always)]
    fn push_bits(&mut self, val: u32, n: u8) {
        self.acc |= (val as u64) << self.bits;
        self.bits += n;
        while self.bits >= 8 {
            self.out.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.bits -= 8;
        }
    }

    #[inline(always)]
    fn push_fixed_sym(&mut self, sym: usize) {
        let (code, nb) = FIXED_SYM_LUT[sym];
        self.push_bits(code as u32, nb);
    }

    #[inline]
    fn push_match(&mut self, mut length: usize, distance: usize) {
        let mut di = 29usize;
        while di > 0 && (DIST_BASE[di] as usize) > distance {
            di -= 1;
        }
        let d_code = DIST_CODE_LUT[di] as u32;
        let deb = DIST_EXTRA[di];
        let d_extra = (distance - DIST_BASE[di] as usize) as u32;

        while length >= 3 {
            let chunk = length.min(258);
            let rem = length - chunk;
            let step = if rem > 0 && rem < 3 { chunk - (3 - rem) } else { chunk };
            let mut li = 28usize;
            while li > 0 && (LEN_BASE[li] as usize) > step {
                li -= 1;
            }
            self.push_fixed_sym(257 + li);
            let eb = LEN_EXTRA[li];
            if eb > 0 {
                self.push_bits((step - LEN_BASE[li] as usize) as u32, eb);
            }
            self.push_bits(d_code, 5);
            if deb > 0 {
                self.push_bits(d_extra, deb);
            }
            length -= step;
        }
    }

    fn finish_zlib(mut self, adler32: u32) -> Vec<u8> {
        self.push_fixed_sym(256); // EOB
        if self.bits > 0 {
            self.out.push((self.acc & 0xFF) as u8);
        }
        self.out.extend_from_slice(&adler32.to_be_bytes());
        self.out
    }
}

/// Reusable LZ77 scratch buffers for zero-alloc per-frame PNG/APNG/MPNG compression!
pub struct ZlibScratch {
    pub raw_scanlines: Vec<u8>,
    pub hash_tab: Vec<u32>,
}

impl ZlibScratch {
    pub fn new() -> Self {
        Self {
            raw_scanlines: Vec::new(),
            hash_tab: vec![u32::MAX; 8192],
        }
    }
}

impl Default for ZlibScratch {
    fn default() -> Self {
        Self::new()
    }
}

/// Zero-crate RFC-1951 Fixed-Huffman (`BTYPE=01`) LZ77 PNG scanline compressor using reusable scratch,
/// with Adaptive PNG Row Filtering (`Filter 0 None` vs `Filter 2 Up`) and arbitrary sub-rect cropping.
pub fn encode_zlib_rgb24_with_scratch(
    rgb: &[u8],
    width: usize,
    height: usize,
    scratch: &mut ZlibScratch,
) -> Result<Vec<u8>, String> {
    encode_zlib_rgb24_rect_with_scratch(rgb, width, 0, 0, width, height, scratch)
}

pub fn encode_zlib_rgb24_rect_with_scratch(
    full_rgb: &[u8],
    full_stride_px: usize,
    x_off: usize,
    y_off: usize,
    sub_w: usize,
    sub_h: usize,
    scratch: &mut ZlibScratch,
) -> Result<Vec<u8>, String> {
    if sub_w == 0 || sub_h == 0 || x_off + sub_w > full_stride_px {
        return Err("Invalid PNG sub-rectangle bounds".to_string());
    }
    let min_len = ((y_off + sub_h - 1) * full_stride_px + (x_off + sub_w)) * 3;
    if full_rgb.len() < min_len {
        return Err("RGB buffer smaller than requested sub-rectangle".to_string());
    }
    let row_bytes = sub_w * 3;
    let row_raw = 1 + row_bytes;
    let total_raw = row_raw * sub_h;
    scratch.raw_scanlines.clear();
    if scratch.raw_scanlines.capacity() < total_raw {
        scratch.raw_scanlines.reserve(total_raw - scratch.raw_scanlines.capacity());
    }
    scratch.hash_tab.fill(u32::MAX);

    let mut adler_a: u32 = 1;
    let mut adler_b: u32 = 0;

    for ly in 0..sub_h {
        let gy = y_off + ly;
        let r0 = (gy * full_stride_px + x_off) * 3;
        let row = &full_rgb[r0..r0 + row_bytes];

        let use_up_filter = if ly > 0 {
            let pr0 = ((gy - 1) * full_stride_px + x_off) * 3;
            let prev = &full_rgb[pr0..pr0 + row_bytes];
            let mut eq_up = 0usize;
            let mut eq_left = 0usize;
            // Sample stride-3 across scanline for O(sub_w) ultra-fast filter decision
            let mut i = 0usize;
            while i < row_bytes {
                if row[i] == prev[i] {
                    eq_up += 1;
                }
                if i >= 3 && row[i] == row[i - 3] {
                    eq_left += 1;
                }
                i += 2;
            }
            eq_up > eq_left + (sub_w >> 4)
        } else {
            false
        };

        if use_up_filter {
            let pr0 = ((gy - 1) * full_stride_px + x_off) * 3;
            let prev = &full_rgb[pr0..pr0 + row_bytes];
            scratch.raw_scanlines.push(2u8); // Filter 2 (Up)
            adler_a = (adler_a + 2) % 65521;
            adler_b = (adler_b + adler_a) % 65521;
            let base_idx = scratch.raw_scanlines.len();
            scratch.raw_scanlines.resize(base_idx + row_bytes, 0);
            let dst = &mut scratch.raw_scanlines[base_idx..base_idx + row_bytes];
            let mut k = 0usize;
            while k < row_bytes {
                dst[k] = row[k].wrapping_sub(prev[k]);
                k += 1;
            }
            for chunk in dst.chunks(4096) {
                for &byte in chunk {
                    adler_a += byte as u32;
                    adler_b += adler_a;
                }
                adler_a %= 65521;
                adler_b %= 65521;
            }
        } else {
            scratch.raw_scanlines.push(0u8); // Filter 0 (None)
            adler_b = (adler_b + adler_a) % 65521;
            scratch.raw_scanlines.extend_from_slice(row);
            for chunk in row.chunks(4096) {
                for &byte in chunk {
                    adler_a += byte as u32;
                    adler_b += adler_a;
                }
                adler_a %= 65521;
                adler_b %= 65521;
            }
        }
    }
    let adler32 = (adler_b << 16) | adler_a;

    let mut bw = BitWriter::with_capacity(total_raw / 5 + 128);
    bw.push_bits(0b011, 3); // BFINAL=1, BTYPE=01 (Fixed Huffman)

    let raw = &scratch.raw_scanlines;
    let hash_tab = &mut scratch.hash_tab;
    let n = raw.len();
    let mut pos = 0usize;
    while pos < n {
        let mut best_len = 0usize;
        let mut best_dist = 0usize;

        if pos + 4 <= n {
            let w4 = u32::from_le_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]]);
            let h = ((w4.wrapping_mul(0x1E35_A7BD)) >> 19) as usize;
            let prev = hash_tab[h];
            hash_tab[h] = pos as u32;

            let cands = [
                if prev != u32::MAX { pos.wrapping_sub(prev as usize) } else { 0 },
                if pos >= 3 { 3 } else { 0 },
                if pos >= row_raw && row_raw <= 32768 { row_raw } else { 0 },
            ];
            let max_m = (n - pos).min(258);
            for &d in &cands {
                if d >= 1 && d <= 32768 && d <= pos {
                    let src = pos - d;
                    if raw[src] == raw[pos]
                        && raw[src + best_len.min(max_m - 1)] == raw[pos + best_len.min(max_m - 1)]
                    {
                        let mut l = 0usize;
                        while l + 4 <= max_m
                            && raw[src + l..src + l + 4] == raw[pos + l..pos + l + 4]
                        {
                            l += 4;
                        }
                        while l < max_m && raw[src + l] == raw[pos + l] {
                            l += 1;
                        }
                        if l >= 4 && l > best_len {
                            best_len = l;
                            best_dist = d;
                            if l == max_m {
                                break;
                            }
                        }
                    }
                }
            }
        }

        if best_len >= 4 {
            bw.push_match(best_len, best_dist);
            let end = pos + best_len;
            // Stride-2 hash update on long runs cuts LZ77 CPU time in half on flat glyph cells!
            let step = if best_len >= 24 { 2 } else { 1 };
            pos += step;
            while pos < end {
                if pos + 4 <= n {
                    let w4 = u32::from_le_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]]);
                    let h = ((w4.wrapping_mul(0x1E35_A7BD)) >> 19) as usize;
                    hash_tab[h] = pos as u32;
                }
                pos += step;
            }
            pos = end;
        } else {
            bw.push_fixed_sym(raw[pos] as usize);
            pos += 1;
        }
    }

    Ok(bw.finish_zlib(adler32))
}

pub fn encode_zlib_rgb24_scanlines(rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let mut scratch = ZlibScratch::new();
    encode_zlib_rgb24_with_scratch(rgb, width, height, &mut scratch)
}

/// Wraps an already-compressed zlib scanline stream into a full RFC-2083 24-bit PNG image.
pub fn wrap_zlib_as_png_rgb24(zlib: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(width as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(height as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 2; // Truecolor RGB
    write_png_chunk(&mut out, b"IHDR", &ihdr)?;
    write_png_chunk(&mut out, b"IDAT", zlib)?;
    write_png_chunk(&mut out, b"IEND", &[])?;
    Ok(out)
}

/// Zero-crate standards-compliant 24-bit RGB PNG encoder (RFC-2083 + RFC-1950/1951).
pub fn encode_png_rgb24(rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    assert!(width >= 1 && height >= 1);
    let zlib = encode_zlib_rgb24_scanlines(rgb, width, height)?;
    wrap_zlib_as_png_rgb24(&zlib, width, height)
}

pub fn save_png_file(path: &Path, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
    let bytes = encode_png_rgb24(rgb, width, height)?;
    let mut f = File::create(path).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())
}


/// Pre-compressed W3C APNG `fcTL` dirty-rectangle delta frame (`APNG_DISPOSE_OP_NONE` + `SOURCE`).
#[derive(Clone, Debug)]
pub struct ApngDeltaFrame {
    pub x_offset: u32,
    pub y_offset: u32,
    pub sub_width: u32,
    pub sub_height: u32,
    pub blend_op: u8,
    pub zlib_scanlines: Vec<u8>,
}

/// Finds exact pixel dirty bounding box `(x_off, y_off, sub_w, sub_h)` between two RGB24 frames,
/// or `None` if 100% of pixels are bit-identical.
pub fn compute_rgb_dirty_rect(
    prev_rgb: &[u8],
    cur_rgb: &[u8],
    width: usize,
    height: usize,
) -> Option<(usize, usize, usize, usize)> {
    assert!(prev_rgb.len() >= width * height * 3 && cur_rgb.len() >= width * height * 3);
    let row_b = width * 3;
    let mut min_y = height;
    let mut max_y = 0usize;
    for y in 0..height {
        let o = y * row_b;
        if prev_rgb[o..o + row_b] != cur_rgb[o..o + row_b] {
            if y < min_y {
                min_y = y;
            }
            max_y = y;
        }
    }
    if min_y >= height {
        return None;
    }
    let mut min_x = width;
    let mut max_x = 0usize;
    for y in min_y..=max_y {
        let o = y * row_b;
        let pr = &prev_rgb[o..o + row_b];
        let cr = &cur_rgb[o..o + row_b];
        for x in 0..width {
            let p = x * 3;
            if pr[p] != cr[p] || pr[p + 1] != cr[p + 1] || pr[p + 2] != cr[p + 2] {
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
            }
        }
    }
    Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
}

/// Encodes one APNG frame as a minimal `fcTL` dirty-rectangle delta (`1x1` when unchanged on `f >= 1`).
pub fn encode_apng_delta_frame_with_scratch(
    prev_rgb: Option<&[u8]>,
    cur_rgb: &[u8],
    width: usize,
    height: usize,
    scratch: &mut ZlibScratch,
) -> Result<ApngDeltaFrame, String> {
    const TKEY: [u8; 3] = [1, 2, 3];
    match prev_rgb {
        None => {
            let zlib = encode_zlib_rgb24_rect_with_scratch(cur_rgb, width, 0, 0, width, height, scratch)?;
            Ok(ApngDeltaFrame {
                x_offset: 0,
                y_offset: 0,
                sub_width: width as u32,
                sub_height: height as u32,
                blend_op: 0,
                zlib_scanlines: zlib,
            })
        }
        Some(prev) => {
            let (x0, y0, sw, sh) = match compute_rgb_dirty_rect(prev, cur_rgb, width, height) {
                Some(r) => r,
                None => {
                    let p0 = [cur_rgb[0], cur_rgb[1], cur_rgb[2]];
                    let z = encode_zlib_rgb24_with_scratch(&p0, 1, 1, scratch)?;
                    return Ok(ApngDeltaFrame {
                        x_offset: 0,
                        y_offset: 0,
                        sub_width: 1,
                        sub_height: 1,
                        blend_op: 0,
                        zlib_scanlines: z,
                    });
                }
            };
            // Check if cur_rgb inside dirty rect avoids TKEY [1, 2, 3]; if so, mask unchanged interior pixels!
            let mut key_safe = true;
            'chk: for ly in 0..sh {
                let r_off = ((y0 + ly) * width + x0) * 3;
                let cr = &cur_rgb[r_off..r_off + sw * 3];
                for x in 0..sw {
                    if cr[x * 3] == TKEY[0] && cr[x * 3 + 1] == TKEY[1] && cr[x * 3 + 2] == TKEY[2] {
                        key_safe = false;
                        break 'chk;
                    }
                }
            }
            if key_safe && sw * sh >= 16 {
                let mut masked = vec![0u8; sw * sh * 3];
                for ly in 0..sh {
                    let r_off = ((y0 + ly) * width + x0) * 3;
                    let pr = &prev[r_off..r_off + sw * 3];
                    let cr = &cur_rgb[r_off..r_off + sw * 3];
                    let dr = &mut masked[ly * sw * 3..(ly + 1) * sw * 3];
                    for x in 0..sw {
                        let p = x * 3;
                        if cr[p] == pr[p] && cr[p + 1] == pr[p + 1] && cr[p + 2] == pr[p + 2] {
                            dr[p] = TKEY[0];
                            dr[p + 1] = TKEY[1];
                            dr[p + 2] = TKEY[2];
                        } else {
                            dr[p] = cr[p];
                            dr[p + 1] = cr[p + 1];
                            dr[p + 2] = cr[p + 2];
                        }
                    }
                }
                let zlib = encode_zlib_rgb24_with_scratch(&masked, sw, sh, scratch)?;
                Ok(ApngDeltaFrame {
                    x_offset: x0 as u32,
                    y_offset: y0 as u32,
                    sub_width: sw as u32,
                    sub_height: sh as u32,
                    blend_op: 1, // APNG_BLEND_OP_OVER with tRNS([1, 2, 3])
                    zlib_scanlines: zlib,
                })
            } else {
                let zlib = encode_zlib_rgb24_rect_with_scratch(cur_rgb, width, x0, y0, sw, sh, scratch)?;
                Ok(ApngDeltaFrame {
                    x_offset: x0 as u32,
                    y_offset: y0 as u32,
                    sub_width: sw as u32,
                    sub_height: sh as u32,
                    blend_op: 0,
                    zlib_scanlines: zlib,
                })
            }
        }
    }
}

/// Zero-crate W3C/Mozilla 24-bit TrueColor Animated PNG (.apng) encoder.
pub struct ApngVideoBuilder {
    width: usize,
    height: usize,
    fps: u16,
    total_frames: u32,
    written_frames: u32,
    next_seq: u32,
    buf: Vec<u8>,
}

impl ApngVideoBuilder {
    pub fn new(width: usize, height: usize, total_frames: u32, fps: u32) -> Result<Self, String> {
        Self::new_with_trns(width, height, total_frames, fps, None)
    }

    pub fn new_with_trns(
        width: usize,
        height: usize,
        total_frames: u32,
        fps: u32,
        trns_key: Option<[u8; 3]>,
    ) -> Result<Self, String> {
        if width == 0 || height == 0 || total_frames == 0 {
            return Err("Invalid APNG dimensions or zero frame count".to_string());
        }
        let fps16 = fps.clamp(1, 240) as u16;
        let mut buf = Vec::with_capacity(width * height + 256);
        buf.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&(width as u32).to_be_bytes());
        ihdr[4..8].copy_from_slice(&(height as u32).to_be_bytes());
        ihdr[8] = 8;
        ihdr[9] = 2;
        write_png_chunk(&mut buf, b"IHDR", &ihdr)?;

        // RFC-2083 6-byte TrueColor tRNS chroma-key chunk (placed before acTL/IDAT!)
        if let Some(tk) = trns_key {
            let trns_payload = [0u8, tk[0], 0u8, tk[1], 0u8, tk[2]];
            write_png_chunk(&mut buf, b"tRNS", &trns_payload)?;
        }

        let mut actl = [0u8; 8];
        actl[0..4].copy_from_slice(&total_frames.to_be_bytes());
        actl[4..8].copy_from_slice(&0u32.to_be_bytes());
        write_png_chunk(&mut buf, b"acTL", &actl)?;

        Ok(Self {
            width,
            height,
            fps: fps16,
            total_frames,
            written_frames: 0,
            next_seq: 0,
            buf,
        })
    }

    pub fn push_subrect_zlib_frame(
        &mut self,
        x_offset: u32,
        y_offset: u32,
        sub_width: u32,
        sub_height: u32,
        blend_op: u8,
        zlib: &[u8],
    ) -> Result<(), String> {
        if self.written_frames >= self.total_frames {
            return Err("Exceeded declared APNG total_frames".to_string());
        }
        if sub_width == 0
            || sub_height == 0
            || (x_offset as usize) + (sub_width as usize) > self.width
            || (y_offset as usize) + (sub_height as usize) > self.height
        {
            return Err("APNG fcTL sub-rectangle out of canvas bounds".to_string());
        }
        if self.written_frames == 0
            && (x_offset != 0
                || y_offset != 0
                || sub_width as usize != self.width
                || sub_height as usize != self.height)
        {
            return Err("APNG frame 0 (IDAT) must cover full IHDR canvas".to_string());
        }

        let mut fctl = [0u8; 26];
        fctl[0..4].copy_from_slice(&self.next_seq.to_be_bytes());
        self.next_seq += 1;
        fctl[4..8].copy_from_slice(&sub_width.to_be_bytes());
        fctl[8..12].copy_from_slice(&sub_height.to_be_bytes());
        fctl[12..16].copy_from_slice(&x_offset.to_be_bytes());
        fctl[16..20].copy_from_slice(&y_offset.to_be_bytes());
        fctl[20..22].copy_from_slice(&1u16.to_be_bytes());
        fctl[22..24].copy_from_slice(&self.fps.to_be_bytes());
        fctl[24] = 0; // APNG_DISPOSE_OP_NONE
        fctl[25] = if self.written_frames == 0 { 0 } else { blend_op.min(1) };
        write_png_chunk(&mut self.buf, b"fcTL", &fctl)?;

        if self.written_frames == 0 {
            write_png_chunk(&mut self.buf, b"IDAT", zlib)?;
        } else {
            let mut fdat = Vec::with_capacity(4 + zlib.len());
            fdat.extend_from_slice(&self.next_seq.to_be_bytes());
            self.next_seq += 1;
            fdat.extend_from_slice(zlib);
            write_png_chunk(&mut self.buf, b"fdAT", &fdat)?;
        }
        self.written_frames += 1;
        Ok(())
    }

    pub fn push_zlib_frame(&mut self, zlib: &[u8]) -> Result<(), String> {
        self.push_subrect_zlib_frame(0, 0, self.width as u32, self.height as u32, 0, zlib)
    }

    pub fn push_rgb_frame(&mut self, rgb: &[u8]) -> Result<(), String> {
        let zlib = encode_zlib_rgb24_scanlines(rgb, self.width, self.height)?;
        self.push_zlib_frame(&zlib)
    }

    /// Assembles parallel-compressed full zlib frames in < 2 ms!
    pub fn from_zlib_frames(
        width: usize,
        height: usize,
        fps: u32,
        zlib_frames: &[Vec<u8>],
    ) -> Result<Vec<u8>, String> {
        let mut b = Self::new(width, height, zlib_frames.len() as u32, fps)?;
        let total_sz: usize = zlib_frames.iter().map(|z| z.len() + 56).sum();
        b.buf.reserve(total_sz);
        for z in zlib_frames {
            b.push_zlib_frame(z)?;
        }
        b.finish()
    }

    /// Assembles parallel-compressed `fcTL` dirty-rectangle (+ sparse `tRNS` `OVER`) delta frames in < 2 ms!
    pub fn from_delta_frames(
        width: usize,
        height: usize,
        fps: u32,
        delta_frames: &[ApngDeltaFrame],
    ) -> Result<Vec<u8>, String> {
        let uses_over = delta_frames.iter().skip(1).any(|d| d.blend_op == 1);
        let trns = if uses_over { Some([1u8, 2u8, 3u8]) } else { None };
        Self::from_delta_frames_with_trns(width, height, fps, delta_frames, trns)
    }

    pub fn from_delta_frames_with_trns(
        width: usize,
        height: usize,
        fps: u32,
        delta_frames: &[ApngDeltaFrame],
        trns_key: Option<[u8; 3]>,
    ) -> Result<Vec<u8>, String> {
        let mut b = Self::new_with_trns(width, height, delta_frames.len() as u32, fps, trns_key)?;
        let total_sz: usize = delta_frames.iter().map(|d| d.zlib_scanlines.len() + 56).sum();
        b.buf.reserve(total_sz);
        for df in delta_frames {
            b.push_subrect_zlib_frame(
                df.x_offset,
                df.y_offset,
                df.sub_width,
                df.sub_height,
                df.blend_op,
                &df.zlib_scanlines,
            )?;
        }
        b.finish()
    }

    pub fn finish(mut self) -> Result<Vec<u8>, String> {
        if self.written_frames != self.total_frames {
            return Err(format!(
                "APNG expected {} frames, got {}",
                self.total_frames, self.written_frames
            ));
        }
        write_png_chunk(&mut self.buf, b"IEND", &[])?;
        Ok(self.buf)
    }
}

/// Encodes interleaved stereo (`2ch`) 16-bit signed PCM samples into a standards-compliant
/// 44-byte header Microsoft RIFF `WAVE` (`WAVE_FORMAT_PCM = 0x0001`) byte buffer.
pub fn encode_wav_stereo_i16(sample_rate: u32, stereo_i16: &[i16]) -> Result<Vec<u8>, String> {
    if sample_rate == 0 || stereo_i16.is_empty() || (stereo_i16.len() & 1) != 0 {
        return Err("Invalid stereo PCM buffer for WAV encoding".to_string());
    }
    let data_bytes = stereo_i16.len() * 2;
    let riff_size = 36u32
        .checked_add(data_bytes as u32)
        .ok_or_else(|| "WAV data exceeded 4 GiB RIFF ceiling".to_string())?;
    let block_align: u16 = 4; // 2 channels * 2 bytes
    let byte_rate: u32 = sample_rate.saturating_mul(block_align as u32);

    let mut out = Vec::with_capacity(44 + data_bytes);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // WAVE_FORMAT_PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // 2 channels (Stereo)
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes()); // 16 bits/sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_bytes as u32).to_le_bytes());
    for &s in stereo_i16 {
        out.extend_from_slice(&s.to_le_bytes());
    }
    Ok(out)
}

/// Parses a RIFF `WAVE` stereo 16-bit PCM header, returning `(sample_rate, channels, bits_per_sample, stereo_frame_count)`.
pub fn inspect_wav_header(bytes: &[u8]) -> Result<(u32, u16, u16, usize), String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" || &bytes[12..16] != b"fmt " {
        return Err("Invalid RIFF WAVE header".to_string());
    }
    let fmt_tag = u16::from_le_bytes([bytes[20], bytes[21]]);
    let ch = u16::from_le_bytes([bytes[22], bytes[23]]);
    let sr = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]);
    let bps = u16::from_le_bytes([bytes[34], bytes[35]]);
    if fmt_tag != 1 || &bytes[36..40] != b"data" {
        return Err("Unsupported WAV format chunk".to_string());
    }
    let data_len = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]) as usize;
    if bytes.len() < 44 + data_len {
        return Err("Truncated WAV PCM data".to_string());
    }
    let block = ((ch as usize) * ((bps as usize) / 8)).max(1);
    Ok((sr, ch, bps, data_len / block))
}

/// Builds the 102-byte RIFF `LIST 'strl'` payload for AVI Stream #1 (`auds`, `WAVE_FORMAT_PCM` stereo 16-bit).
fn build_avi_pcm_audio_strl(sample_rate: u32, total_stereo_frames: u32, max_audio_chunk_bytes: usize) -> Vec<u8> {
    let block_align: u16 = 4; // 2 channels * 16-bit
    let byte_rate: u32 = sample_rate.saturating_mul(block_align as u32);
    let mut strl = Vec::with_capacity(108);
    strl.extend_from_slice(b"strl");
    // strh (56 bytes)
    strl.extend_from_slice(b"strh");
    strl.extend_from_slice(&56u32.to_le_bytes());
    strl.extend_from_slice(b"auds");
    strl.extend_from_slice(&0u32.to_le_bytes()); // fccHandler = 0 (uncompressed PCM)
    strl.extend_from_slice(&0u32.to_le_bytes()); // dwFlags
    strl.extend_from_slice(&0u16.to_le_bytes()); // wPriority
    strl.extend_from_slice(&0u16.to_le_bytes()); // wLanguage
    strl.extend_from_slice(&0u32.to_le_bytes()); // dwInitialFrames
    strl.extend_from_slice(&(block_align as u32).to_le_bytes()); // dwScale = nBlockAlign (4)
    strl.extend_from_slice(&byte_rate.to_le_bytes()); // dwRate = nAvgBytesPerSec (192000 -> 48000 frames/s)
    strl.extend_from_slice(&0u32.to_le_bytes()); // dwStart
    strl.extend_from_slice(&total_stereo_frames.to_le_bytes()); // dwLength = exact stereo sample frames
    strl.extend_from_slice(&(max_audio_chunk_bytes as u32).to_le_bytes());
    strl.extend_from_slice(&10000u32.to_le_bytes()); // dwQuality
    strl.extend_from_slice(&(block_align as u32).to_le_bytes()); // dwSampleSize = nBlockAlign (4)
    strl.extend_from_slice(&[0u8; 8]); // rcFrame

    // strf (18-byte WAVEFORMATEX with cbSize = 0; 18 is even so WORD-aligned)
    strl.extend_from_slice(b"strf");
    strl.extend_from_slice(&18u32.to_le_bytes());
    strl.extend_from_slice(&1u16.to_le_bytes()); // wFormatTag = WAVE_FORMAT_PCM (0x0001)
    strl.extend_from_slice(&2u16.to_le_bytes()); // nChannels = 2
    strl.extend_from_slice(&sample_rate.to_le_bytes());
    strl.extend_from_slice(&byte_rate.to_le_bytes());
    strl.extend_from_slice(&block_align.to_le_bytes());
    strl.extend_from_slice(&16u16.to_le_bytes()); // wBitsPerSample = 16
    strl.extend_from_slice(&0u16.to_le_bytes()); // cbSize = 0
    strl
}

/// Zero-crate Compact Motion-PNG RIFF AVI (`MPNG` `00dc` video) builder (silent convenience wrapper).
pub fn build_avi_mpng_from_zlib_frames(
    width: usize,
    height: usize,
    fps: u32,
    zlib_frames: &[Vec<u8>],
) -> Result<Vec<u8>, String> {
    build_avi_mpng_with_optional_pcm(width, height, fps, zlib_frames, None)
}

/// Zero-crate Interleaved Motion-PNG + 16-bit Stereo PCM RIFF AVI (`00dc` MPNG + `01wb` PCM) muxer!
/// Decoded natively with synchronized audio+video by FFmpeg, VLC, MPV, PotPlayer, and Windows pipelines.
pub fn build_avi_mpng_with_optional_pcm(
    width: usize,
    height: usize,
    fps: u32,
    zlib_frames: &[Vec<u8>],
    audio_opt: Option<(u32, &[i16])>,
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || zlib_frames.is_empty() {
        return Err("Invalid AVI MPNG dimensions or empty frame list".to_string());
    }
    let fps_clean = fps.max(1);
    let n_frames = zlib_frames.len();
    let clean_audio = audio_opt.and_then(|(sr, pcm)| {
        if sr > 0 && pcm.len() >= 2 && (pcm.len() & 1) == 0 {
            Some((sr, pcm))
        } else {
            None
        }
    });
    let total_stereo_samples = clean_audio.map(|(_, pcm)| pcm.len() / 2).unwrap_or(0);

    let mut movi_payload = Vec::new();
    let idx_cap = if clean_audio.is_some() { n_frames * 32 } else { n_frames * 16 };
    let mut idx1 = Vec::with_capacity(idx_cap);
    let mut max_frame_bytes = 0usize;
    let mut max_audio_chunk_bytes = 0usize;

    for (f, z) in zlib_frames.iter().enumerate() {
        let png = wrap_zlib_as_png_rgb24(z, width, height)?;
        let chunk_offset = (4 + movi_payload.len()) as u32; // offset from 'movi' tag
        let clen = png.len();
        if clen > max_frame_bytes {
            max_frame_bytes = clen;
        }
        movi_payload.extend_from_slice(b"00dc");
        movi_payload.extend_from_slice(&(clen as u32).to_le_bytes());
        movi_payload.extend_from_slice(&png);
        if (clen & 1) != 0 {
            movi_payload.push(0u8); // RIFF WORD alignment pad byte
        }

        idx1.extend_from_slice(b"00dc");
        idx1.extend_from_slice(&0x0000_0010u32.to_le_bytes()); // AVIIF_KEYFRAME
        idx1.extend_from_slice(&chunk_offset.to_le_bytes());
        idx1.extend_from_slice(&(clen as u32).to_le_bytes());

        // Frame-interleaved `01wb` stereo PCM audio slice with zero cumulative rounding drift!
        if let Some((_, pcm)) = clean_audio {
            let s0 = (f * total_stereo_samples) / n_frames;
            let s1 = ((f + 1) * total_stereo_samples) / n_frames;
            if s1 > s0 {
                let aud_offset = (4 + movi_payload.len()) as u32;
                let aud_bytes = (s1 - s0) * 4;
                if aud_bytes > max_audio_chunk_bytes {
                    max_audio_chunk_bytes = aud_bytes;
                }
                movi_payload.extend_from_slice(b"01wb");
                movi_payload.extend_from_slice(&(aud_bytes as u32).to_le_bytes());
                for &sample in &pcm[s0 * 2..s1 * 2] {
                    movi_payload.extend_from_slice(&sample.to_le_bytes());
                }
                idx1.extend_from_slice(b"01wb");
                idx1.extend_from_slice(&0x0000_0010u32.to_le_bytes());
                idx1.extend_from_slice(&aud_offset.to_le_bytes());
                idx1.extend_from_slice(&(aud_bytes as u32).to_le_bytes());
            }
        }
    }

    let frames_written = n_frames as u32;
    let usec_per_frame = (1_000_000u32 / fps_clean).max(1);
    let audio_bps = clean_audio.map(|(sr, _)| sr.saturating_mul(4)).unwrap_or(0);
    let max_bytes_sec = (max_frame_bytes as u32)
        .saturating_mul(fps_clean)
        .saturating_add(audio_bps);

    let mut strl = Vec::with_capacity(116);
    strl.extend_from_slice(b"strl");
    strl.extend_from_slice(b"strh");
    strl.extend_from_slice(&56u32.to_le_bytes());
    strl.extend_from_slice(b"vids");
    strl.extend_from_slice(b"MPNG");
    strl.extend_from_slice(&0u32.to_le_bytes());
    strl.extend_from_slice(&0u16.to_le_bytes());
    strl.extend_from_slice(&0u16.to_le_bytes());
    strl.extend_from_slice(&0u32.to_le_bytes());
    strl.extend_from_slice(&1u32.to_le_bytes());
    strl.extend_from_slice(&fps_clean.to_le_bytes());
    strl.extend_from_slice(&0u32.to_le_bytes());
    strl.extend_from_slice(&frames_written.to_le_bytes());
    strl.extend_from_slice(&(max_frame_bytes as u32).to_le_bytes());
    strl.extend_from_slice(&10000u32.to_le_bytes());
    strl.extend_from_slice(&0u32.to_le_bytes());
    strl.extend_from_slice(&0u16.to_le_bytes());
    strl.extend_from_slice(&0u16.to_le_bytes());
    strl.extend_from_slice(&(width as u16).to_le_bytes());
    strl.extend_from_slice(&(height as u16).to_le_bytes());

    strl.extend_from_slice(b"strf");
    strl.extend_from_slice(&40u32.to_le_bytes());
    strl.extend_from_slice(&40u32.to_le_bytes());
    strl.extend_from_slice(&(width as i32).to_le_bytes());
    strl.extend_from_slice(&(height as i32).to_le_bytes());
    strl.extend_from_slice(&1u16.to_le_bytes());
    strl.extend_from_slice(&24u16.to_le_bytes());
    strl.extend_from_slice(b"MPNG"); // biCompression = 'MPNG'
    strl.extend_from_slice(&(max_frame_bytes as u32).to_le_bytes());
    strl.extend_from_slice(&[0u8; 16]);

    let avih_flags: u32 = if clean_audio.is_some() {
        0x0000_0110 // AVIF_HASINDEX | AVIF_ISINTERLEAVED
    } else {
        0x0000_0010 // AVIF_HASINDEX
    };
    let n_streams: u32 = if clean_audio.is_some() { 2 } else { 1 };
    let suggested_buf = (max_frame_bytes + max_audio_chunk_bytes) as u32;

    let mut hdrl = Vec::with_capacity(320);
    hdrl.extend_from_slice(b"hdrl");
    hdrl.extend_from_slice(b"avih");
    hdrl.extend_from_slice(&56u32.to_le_bytes());
    hdrl.extend_from_slice(&usec_per_frame.to_le_bytes());
    hdrl.extend_from_slice(&max_bytes_sec.to_le_bytes());
    hdrl.extend_from_slice(&0u32.to_le_bytes());
    hdrl.extend_from_slice(&avih_flags.to_le_bytes());
    hdrl.extend_from_slice(&frames_written.to_le_bytes());
    hdrl.extend_from_slice(&0u32.to_le_bytes());
    hdrl.extend_from_slice(&n_streams.to_le_bytes());
    hdrl.extend_from_slice(&suggested_buf.to_le_bytes());
    hdrl.extend_from_slice(&(width as u32).to_le_bytes());
    hdrl.extend_from_slice(&(height as u32).to_le_bytes());
    hdrl.extend_from_slice(&[0u8; 16]);
    hdrl.extend_from_slice(b"LIST");
    hdrl.extend_from_slice(&(strl.len() as u32).to_le_bytes());
    hdrl.extend_from_slice(&strl);
    if let Some((sr, _)) = clean_audio {
        let aud_strl = build_avi_pcm_audio_strl(sr, total_stereo_samples as u32, max_audio_chunk_bytes);
        hdrl.extend_from_slice(b"LIST");
        hdrl.extend_from_slice(&(aud_strl.len() as u32).to_le_bytes());
        hdrl.extend_from_slice(&aud_strl);
    }

    let movi_list_size = 4 + movi_payload.len();
    let riff_payload_size = 4 + (8 + hdrl.len()) + (8 + movi_list_size) + (8 + idx1.len());

    let mut avi = Vec::with_capacity(8 + riff_payload_size);
    avi.extend_from_slice(b"RIFF");
    avi.extend_from_slice(&(riff_payload_size as u32).to_le_bytes());
    avi.extend_from_slice(b"AVI ");
    avi.extend_from_slice(b"LIST");
    avi.extend_from_slice(&(hdrl.len() as u32).to_le_bytes());
    avi.extend_from_slice(&hdrl);
    avi.extend_from_slice(b"LIST");
    avi.extend_from_slice(&(movi_list_size as u32).to_le_bytes());
    avi.extend_from_slice(b"movi");
    avi.extend_from_slice(&movi_payload);
    avi.extend_from_slice(b"idx1");
    avi.extend_from_slice(&(idx1.len() as u32).to_le_bytes());
    avi.extend_from_slice(&idx1);
    Ok(avi)
}

/// Zero-crate Microsoft RIFF AVI (`DIB ` 24-bit bottom-up BGR) uncompressed video container builder.
pub struct AviVideoBuilder {
    width: usize,
    height: usize,
    fps: u32,
    row_stride: usize,
    frame_bytes: usize,
    frames_written: u32,
    movi_payload: Vec<u8>,
}

impl AviVideoBuilder {
    pub fn new(width: usize, height: usize, fps: u32, reserve_frames: usize) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("Invalid AVI dimensions".to_string());
        }
        let row_stride = (width * 3 + 3) & !3;
        let frame_bytes = row_stride * height;
        Ok(Self {
            width,
            height,
            fps: fps.max(1),
            row_stride,
            frame_bytes,
            frames_written: 0,
            movi_payload: Vec::with_capacity((8 + frame_bytes) * reserve_frames.min(16)),
        })
    }

    pub fn push_rgb_frame(&mut self, rgb: &[u8]) -> Result<(), String> {
        if rgb.len() < self.width * self.height * 3 {
            return Err("RGB frame buffer too small for AVI".to_string());
        }
        self.movi_payload.extend_from_slice(b"00dc");
        self.movi_payload
            .extend_from_slice(&(self.frame_bytes as u32).to_le_bytes());

        let pad = self.row_stride - self.width * 3;
        let mut y = self.height;
        while y > 0 {
            y -= 1;
            let row = &rgb[y * self.width * 3..(y + 1) * self.width * 3];
            for x in 0..self.width {
                self.movi_payload.push(row[x * 3 + 2]);
                self.movi_payload.push(row[x * 3 + 1]);
                self.movi_payload.push(row[x * 3]);
            }
            for _ in 0..pad {
                self.movi_payload.push(0);
            }
        }
        self.frames_written += 1;
        Ok(())
    }

    pub fn finish(self) -> Result<Vec<u8>, String> {
        self.finish_with_optional_pcm(None)
    }

    pub fn finish_with_optional_pcm(self, audio_opt: Option<(u32, &[i16])>) -> Result<Vec<u8>, String> {
        if self.frames_written == 0 {
            return Err("Cannot finalize AVI with 0 frames".to_string());
        }
        let clean_audio = audio_opt.and_then(|(sr, pcm)| {
            if sr > 0 && pcm.len() >= 2 && (pcm.len() & 1) == 0 {
                Some((sr, pcm))
            } else {
                None
            }
        });
        let usec_per_frame = (1_000_000u32 / self.fps.max(1)).max(1);
        let audio_bps = clean_audio.map(|(sr, _)| sr.saturating_mul(4)).unwrap_or(0);
        let max_bytes_sec = (self.frame_bytes as u32)
            .saturating_mul(self.fps)
            .saturating_add(audio_bps);

        let mut strl = Vec::with_capacity(116);
        strl.extend_from_slice(b"strl");
        strl.extend_from_slice(b"strh");
        strl.extend_from_slice(&56u32.to_le_bytes());
        strl.extend_from_slice(b"vids");
        strl.extend_from_slice(b"DIB ");
        strl.extend_from_slice(&0u32.to_le_bytes());
        strl.extend_from_slice(&0u16.to_le_bytes());
        strl.extend_from_slice(&0u16.to_le_bytes());
        strl.extend_from_slice(&0u32.to_le_bytes());
        strl.extend_from_slice(&1u32.to_le_bytes());
        strl.extend_from_slice(&self.fps.to_le_bytes());
        strl.extend_from_slice(&0u32.to_le_bytes());
        strl.extend_from_slice(&self.frames_written.to_le_bytes());
        strl.extend_from_slice(&(self.frame_bytes as u32).to_le_bytes());
        strl.extend_from_slice(&10000u32.to_le_bytes());
        strl.extend_from_slice(&0u32.to_le_bytes());
        strl.extend_from_slice(&0u16.to_le_bytes());
        strl.extend_from_slice(&0u16.to_le_bytes());
        strl.extend_from_slice(&(self.width as u16).to_le_bytes());
        strl.extend_from_slice(&(self.height as u16).to_le_bytes());

        strl.extend_from_slice(b"strf");
        strl.extend_from_slice(&40u32.to_le_bytes());
        strl.extend_from_slice(&40u32.to_le_bytes());
        strl.extend_from_slice(&(self.width as i32).to_le_bytes());
        strl.extend_from_slice(&(self.height as i32).to_le_bytes());
        strl.extend_from_slice(&1u16.to_le_bytes());
        strl.extend_from_slice(&24u16.to_le_bytes());
        strl.extend_from_slice(&0u32.to_le_bytes());
        strl.extend_from_slice(&(self.frame_bytes as u32).to_le_bytes());
        strl.extend_from_slice(&[0u8; 16]);

        let n_frames = self.frames_written as usize;
        let total_stereo_samples = clean_audio.map(|(_, pcm)| pcm.len() / 2).unwrap_or(0);
        let chunk_step = 8 + self.frame_bytes;
        let mut final_movi = Vec::new();
        let mut idx1 = Vec::with_capacity(n_frames * if clean_audio.is_some() { 32 } else { 16 });
        let mut max_audio_chunk_bytes = 0usize;

        if let Some((_, pcm)) = clean_audio {
            final_movi.reserve(self.movi_payload.len() + pcm.len() * 2 + n_frames * 8);
            for f in 0..n_frames {
                let v_off = (4 + final_movi.len()) as u32;
                let src_off = f * chunk_step;
                final_movi.extend_from_slice(&self.movi_payload[src_off..src_off + chunk_step]);
                idx1.extend_from_slice(b"00dc");
                idx1.extend_from_slice(&0x0000_0010u32.to_le_bytes());
                idx1.extend_from_slice(&v_off.to_le_bytes());
                idx1.extend_from_slice(&(self.frame_bytes as u32).to_le_bytes());

                let s0 = (f * total_stereo_samples) / n_frames;
                let s1 = ((f + 1) * total_stereo_samples) / n_frames;
                if s1 > s0 {
                    let a_off = (4 + final_movi.len()) as u32;
                    let a_bytes = (s1 - s0) * 4;
                    if a_bytes > max_audio_chunk_bytes {
                        max_audio_chunk_bytes = a_bytes;
                    }
                    final_movi.extend_from_slice(b"01wb");
                    final_movi.extend_from_slice(&(a_bytes as u32).to_le_bytes());
                    for &sample in &pcm[s0 * 2..s1 * 2] {
                        final_movi.extend_from_slice(&sample.to_le_bytes());
                    }
                    idx1.extend_from_slice(b"01wb");
                    idx1.extend_from_slice(&0x0000_0010u32.to_le_bytes());
                    idx1.extend_from_slice(&a_off.to_le_bytes());
                    idx1.extend_from_slice(&(a_bytes as u32).to_le_bytes());
                }
            }
        } else {
            for f in 0..n_frames {
                let offset_from_movi = (4 + f * chunk_step) as u32;
                idx1.extend_from_slice(b"00dc");
                idx1.extend_from_slice(&0x0000_0010u32.to_le_bytes());
                idx1.extend_from_slice(&offset_from_movi.to_le_bytes());
                idx1.extend_from_slice(&(self.frame_bytes as u32).to_le_bytes());
            }
        }
        let movi_ref = if clean_audio.is_some() {
            &final_movi
        } else {
            &self.movi_payload
        };

        let avih_flags: u32 = if clean_audio.is_some() { 0x0000_0110 } else { 0x0000_0010 };
        let n_streams: u32 = if clean_audio.is_some() { 2 } else { 1 };
        let suggested_buf = (self.frame_bytes + max_audio_chunk_bytes) as u32;

        let mut hdrl = Vec::with_capacity(320);
        hdrl.extend_from_slice(b"hdrl");
        hdrl.extend_from_slice(b"avih");
        hdrl.extend_from_slice(&56u32.to_le_bytes());
        hdrl.extend_from_slice(&usec_per_frame.to_le_bytes());
        hdrl.extend_from_slice(&max_bytes_sec.to_le_bytes());
        hdrl.extend_from_slice(&0u32.to_le_bytes());
        hdrl.extend_from_slice(&avih_flags.to_le_bytes());
        hdrl.extend_from_slice(&self.frames_written.to_le_bytes());
        hdrl.extend_from_slice(&0u32.to_le_bytes());
        hdrl.extend_from_slice(&n_streams.to_le_bytes());
        hdrl.extend_from_slice(&suggested_buf.to_le_bytes());
        hdrl.extend_from_slice(&(self.width as u32).to_le_bytes());
        hdrl.extend_from_slice(&(self.height as u32).to_le_bytes());
        hdrl.extend_from_slice(&[0u8; 16]);
        hdrl.extend_from_slice(b"LIST");
        hdrl.extend_from_slice(&(strl.len() as u32).to_le_bytes());
        hdrl.extend_from_slice(&strl);
        if let Some((sr, _)) = clean_audio {
            let aud_strl = build_avi_pcm_audio_strl(sr, total_stereo_samples as u32, max_audio_chunk_bytes);
            hdrl.extend_from_slice(b"LIST");
            hdrl.extend_from_slice(&(aud_strl.len() as u32).to_le_bytes());
            hdrl.extend_from_slice(&aud_strl);
        }

        let movi_list_size = 4 + movi_ref.len();
        let riff_payload_size = 4 + (8 + hdrl.len()) + (8 + movi_list_size) + (8 + idx1.len());

        let mut avi = Vec::with_capacity(8 + riff_payload_size);
        avi.extend_from_slice(b"RIFF");
        avi.extend_from_slice(&(riff_payload_size as u32).to_le_bytes());
        avi.extend_from_slice(b"AVI ");
        avi.extend_from_slice(b"LIST");
        avi.extend_from_slice(&(hdrl.len() as u32).to_le_bytes());
        avi.extend_from_slice(&hdrl);
        avi.extend_from_slice(b"LIST");
        avi.extend_from_slice(&(movi_list_size as u32).to_le_bytes());
        avi.extend_from_slice(b"movi");
        avi.extend_from_slice(movi_ref);
        avi.extend_from_slice(b"idx1");
        avi.extend_from_slice(&(idx1.len() as u32).to_le_bytes());
        avi.extend_from_slice(&idx1);
        Ok(avi)
    }
}

// -----------------------------------------------------------------------------
// 2. Native PPM (P6) & 24/32-bit Uncompressed BMP Readers & Writers
// -----------------------------------------------------------------------------
pub fn save_ppm_p6(path: &Path, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
    let f = File::create(path).map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(f);
    let hdr = format!("P6\n{} {}\n255\n", width, height);
    w.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&rgb[..width * height * 3])
        .map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

pub fn load_ppm_p6_bytes(bytes: &[u8]) -> Result<RgbImage, String> {
    if bytes.len() < 11 || &bytes[0..2] != b"P6" {
        return Err("Not a P6 PPM image".to_string());
    }
    let mut pos = 2usize;
    let mut nums = [0usize; 3];
    let mut count = 0usize;
    while count < 3 && pos < bytes.len() {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < bytes.len() && bytes[pos] == b'#' {
            while pos < bytes.len() && bytes[pos] != b'\n' {
                pos += 1;
            }
            continue;
        }
        let start = pos;
        while pos < bytes.len() && bytes[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == start {
            return Err("Malformed P6 PPM header".to_string());
        }
        let val = std::str::from_utf8(&bytes[start..pos])
            .map_err(|e| e.to_string())?
            .parse::<usize>()
            .map_err(|e| e.to_string())?;
        nums[count] = val;
        count += 1;
    }
    if count != 3 || pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
        return Err("Incomplete P6 PPM header".to_string());
    }
    pos += 1;
    let (w, h, maxv) = (nums[0], nums[1], nums[2]);
    if w == 0 || h == 0 || maxv == 0 || maxv > 255 {
        return Err("Unsupported P6 PPM dimensions or maxval".to_string());
    }
    let need = w * h * 3;
    if bytes.len() < pos + need {
        return Err("Truncated P6 PPM pixel data".to_string());
    }
    Ok(RgbImage {
        width: w,
        height: h,
        data: bytes[pos..pos + need].to_vec(),
    })
}

pub fn save_bmp24(path: &Path, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
    let row_stride = (width * 3 + 3) & !3;
    let img_bytes = row_stride * height;
    let file_size = 54 + img_bytes;

    let mut hdr = [0u8; 54];
    hdr[0] = b'B';
    hdr[1] = b'M';
    hdr[2..6].copy_from_slice(&(file_size as u32).to_le_bytes());
    hdr[10..14].copy_from_slice(&54u32.to_le_bytes());
    hdr[14..18].copy_from_slice(&40u32.to_le_bytes());
    hdr[18..22].copy_from_slice(&(width as i32).to_le_bytes());
    hdr[22..26].copy_from_slice(&(height as i32).to_le_bytes());
    hdr[26..28].copy_from_slice(&1u16.to_le_bytes());
    hdr[28..30].copy_from_slice(&24u16.to_le_bytes());
    hdr[34..38].copy_from_slice(&(img_bytes as u32).to_le_bytes());

    let f = File::create(path).map_err(|e| e.to_string())?;
    let mut w = BufWriter::new(f);
    w.write_all(&hdr).map_err(|e| e.to_string())?;

    let mut row_buf = vec![0u8; row_stride];
    let mut y = height;
    while y > 0 {
        y -= 1;
        let src_r = &rgb[y * width * 3..(y + 1) * width * 3];
        let mut x = 0usize;
        while x < width {
            row_buf[x * 3] = src_r[x * 3 + 2];
            row_buf[x * 3 + 1] = src_r[x * 3 + 1];
            row_buf[x * 3 + 2] = src_r[x * 3];
            x += 1;
        }
        w.write_all(&row_buf).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())
}

pub fn load_bmp_bytes(bytes: &[u8]) -> Result<RgbImage, String> {
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return Err("Not a valid BMP file".to_string());
    }
    let data_off = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as usize;
    let w_i32 = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let h_i32 = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
    let bpp = u16::from_le_bytes([bytes[28], bytes[29]]) as usize;
    let comp = u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]);
    if w_i32 <= 0 || h_i32 == 0 || (bpp != 24 && bpp != 32) || (comp != 0 && comp != 3) {
        return Err("Unsupported BMP bit-depth or compression".to_string());
    }
    let w = w_i32 as usize;
    let top_down = h_i32 < 0;
    let h = h_i32.unsigned_abs() as usize;
    let bytes_pp = bpp / 8;
    let stride = (w * bytes_pp + 3) & !3;
    if bytes.len() < data_off + stride * h {
        return Err("Truncated BMP raster".to_string());
    }

    let mut out = RgbImage::new(w, h);
    let mut y = 0usize;
    while y < h {
        let src_y = if top_down { y } else { h - 1 - y };
        let src_row = &bytes[data_off + src_y * stride..];
        let dst_row = &mut out.data[y * w * 3..(y + 1) * w * 3];
        let mut x = 0usize;
        while x < w {
            dst_row[x * 3] = src_row[x * bytes_pp + 2];
            dst_row[x * 3 + 1] = src_row[x * bytes_pp + 1];
            dst_row[x * 3 + 2] = src_row[x * bytes_pp];
            x += 1;
        }
        y += 1;
    }
    Ok(out)
}

/// Decodes our stored/Fixed-Huffman DEFLATE PNGs natively (zero crates!).
pub fn load_stored_png_bytes(bytes: &[u8]) -> Option<RgbImage> {
    if bytes.len() < 33 || &bytes[0..8] != &[137, 80, 78, 71, 13, 10, 26, 10] {
        return None;
    }
    let mut pos = 8usize;
    let mut w = 0usize;
    let mut h = 0usize;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut idat = Vec::new();
    while pos + 8 <= bytes.len() {
        let clen = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let tag = &bytes[pos + 4..pos + 8];
        pos += 8;
        if pos + clen + 4 > bytes.len() {
            return None;
        }
        let payload = &bytes[pos..pos + clen];
        if tag == b"IHDR" && clen >= 13 {
            w = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
            h = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
            bit_depth = payload[8];
            color_type = payload[9];
        } else if tag == b"IDAT" {
            idat.extend_from_slice(payload);
        } else if tag == b"IEND" {
            break;
        }
        pos += clen + 4;
    }
    if w == 0 || h == 0 || bit_depth != 8 || color_type != 2 || idat.len() < 7 {
        return None;
    }
    inflate_and_unfilter_png_rgb24(&idat, w, h)
}

#[inline]
fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let p = (a as i32) + (b as i32) - (c as i32);
    let pa = (p - (a as i32)).abs();
    let pb = (p - (b as i32)).abs();
    let pc = (p - (c as i32)).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn inflate_and_unfilter_png_rgb24(zlib: &[u8], w: usize, h: usize) -> Option<RgbImage> {
    if w == 0 || h == 0 || zlib.len() < 7 {
        return None;
    }
    let mut bit_pos = 16usize;
    let max_bits = zlib.len().saturating_sub(4) * 8;
    let read_bits = |bp: &mut usize, nb: u8| -> Option<u32> {
        if *bp + (nb as usize) > max_bits {
            return None;
        }
        let mut val = 0u32;
        for k in 0..(nb as usize) {
            let idx = *bp + k;
            val |= (((zlib[idx >> 3] >> (idx & 7)) & 1) as u32) << k;
        }
        *bp += nb as usize;
        Some(val)
    };
    let read_msb = |bp: &mut usize, nb: u8| -> Option<u32> {
        if *bp + (nb as usize) > max_bits {
            return None;
        }
        let mut val = 0u32;
        for k in 0..(nb as usize) {
            let idx = *bp + k;
            val = (val << 1) | (((zlib[idx >> 3] >> (idx & 7)) & 1) as u32);
        }
        *bp += nb as usize;
        Some(val)
    };

    let row_bytes = w * 3;
    let row_len = 1 + row_bytes;
    let mut raw = Vec::with_capacity(row_len * h);
    loop {
        let bfinal = read_bits(&mut bit_pos, 1)?;
        let btype = read_bits(&mut bit_pos, 2)?;
        if btype == 0 {
            bit_pos = (bit_pos + 7) & !7;
            let zpos = bit_pos >> 3;
            if zpos + 4 > zlib.len() {
                return None;
            }
            let blen = u16::from_le_bytes([zlib[zpos], zlib[zpos + 1]]) as usize;
            if zpos + 4 + blen > zlib.len() {
                return None;
            }
            raw.extend_from_slice(&zlib[zpos + 4..zpos + 4 + blen]);
            bit_pos = (zpos + 4 + blen) * 8;
        } else if btype == 1 {
            loop {
                let c7 = read_msb(&mut bit_pos, 7)?;
                let sym = if c7 <= 0b0010111 {
                    256 + c7 as usize
                } else {
                    let b8 = read_msb(&mut bit_pos, 1)?;
                    let c8 = (c7 << 1) | b8;
                    if c8 <= 0b10111111 {
                        (c8 - 0x30) as usize
                    } else if c8 <= 0b11000111 {
                        280 + (c8 - 0xC0) as usize
                    } else {
                        let b9 = read_msb(&mut bit_pos, 1)?;
                        let c9 = (c8 << 1) | b9;
                        144 + (c9 - 0x190) as usize
                    }
                };
                if sym < 256 {
                    raw.push(sym as u8);
                } else if sym == 256 {
                    break;
                } else {
                    let li = sym - 257;
                    if li >= 29 {
                        return None;
                    }
                    let extra_l = if LEN_EXTRA[li] > 0 {
                        read_bits(&mut bit_pos, LEN_EXTRA[li])? as usize
                    } else {
                        0
                    };
                    let length = (LEN_BASE[li] as usize) + extra_l;
                    let di = read_msb(&mut bit_pos, 5)? as usize;
                    if di >= 30 {
                        return None;
                    }
                    let extra_d = if DIST_EXTRA[di] > 0 {
                        read_bits(&mut bit_pos, DIST_EXTRA[di])? as usize
                    } else {
                        0
                    };
                    let dist = (DIST_BASE[di] as usize) + extra_d;
                    if dist == 0 || dist > raw.len() {
                        return None;
                    }
                    for _ in 0..length {
                        let b = raw[raw.len() - dist];
                        raw.push(b);
                    }
                }
            }
        } else {
            return None;
        }
        if bfinal != 0 {
            break;
        }
    }
    if raw.len() < row_len * h {
        return None;
    }
    let mut out = RgbImage::new(w, h);
    for y in 0..h {
        let filt = raw[y * row_len];
        let src = &raw[y * row_len + 1..(y + 1) * row_len];
        let (prev_rows, cur_tail) = out.data.split_at_mut(y * row_bytes);
        let dst = &mut cur_tail[..row_bytes];
        match filt {
            0 => dst.copy_from_slice(src),
            1 => {
                for i in 0..row_bytes {
                    let a = if i >= 3 { dst[i - 3] } else { 0 };
                    dst[i] = src[i].wrapping_add(a);
                }
            }
            2 => {
                if y == 0 {
                    dst.copy_from_slice(src);
                } else {
                    let prev = &prev_rows[(y - 1) * row_bytes..y * row_bytes];
                    for i in 0..row_bytes {
                        dst[i] = src[i].wrapping_add(prev[i]);
                    }
                }
            }
            3 => {
                for i in 0..row_bytes {
                    let a = if i >= 3 { dst[i - 3] } else { 0 };
                    let b = if y > 0 { prev_rows[(y - 1) * row_bytes + i] } else { 0 };
                    dst[i] = src[i].wrapping_add((((a as u16) + (b as u16)) >> 1) as u8);
                }
            }
            4 => {
                for i in 0..row_bytes {
                    let a = if i >= 3 { dst[i - 3] } else { 0 };
                    let b = if y > 0 { prev_rows[(y - 1) * row_bytes + i] } else { 0 };
                    let c = if y > 0 && i >= 3 {
                        prev_rows[(y - 1) * row_bytes + i - 3]
                    } else {
                        0
                    };
                    dst[i] = src[i].wrapping_add(paeth_predictor(a, b, c));
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Zero-crate W3C APNG multi-frame decoder (`IHDR` + `acTL` + `fcTL` + `IDAT`/`fdAT`)
/// reconstructing every composite RGB24 canvas frame for bit-exact delta roundtrip verification.
pub fn decode_apng_frames_rgb24(bytes: &[u8]) -> Result<Vec<RgbImage>, String> {
    if bytes.len() < 41 || &bytes[0..8] != &[137, 80, 78, 71, 13, 10, 26, 10] {
        return Err("Not a valid PNG/APNG header".to_string());
    }
    let mut pos = 8usize;
    let mut w = 0usize;
    let mut h = 0usize;
    let mut expected_frames = 0usize;

    #[derive(Copy, Clone)]
    struct FctlMeta {
        sw: usize,
        sh: usize,
        x0: usize,
        y0: usize,
        dispose_op: u8,
        blend_op: u8,
    }

    let mut cur_fctl: Option<FctlMeta> = None;
    let mut trns_key: Option<[u8; 3]> = None;
    let mut cur_z = Vec::new();
    let mut canvas: Vec<u8> = Vec::new();
    let mut out_frames: Vec<RgbImage> = Vec::new();

    let flush_pending = |fctl_opt: &mut Option<FctlMeta>,
                         z_buf: &mut Vec<u8>,
                         canv: &mut Vec<u8>,
                         cw: usize,
                         ch: usize,
                         tkey: Option<[u8; 3]>,
                         frames_out: &mut Vec<RgbImage>|
     -> Result<(), String> {
        if let Some(meta) = fctl_opt.take() {
            if z_buf.is_empty() {
                return Err("APNG fcTL had no matching IDAT/fdAT payload".to_string());
            }
            let sub = inflate_and_unfilter_png_rgb24(z_buf, meta.sw, meta.sh)
                .ok_or_else(|| "Failed to inflate APNG frame zlib payload".to_string())?;
            z_buf.clear();
            let prev_backup = if meta.dispose_op == 2 {
                Some(canv.clone())
            } else {
                None
            };
            if meta.blend_op == 1 {
                if let Some(tk) = tkey {
                    for ly in 0..meta.sh {
                        let dst_o = ((meta.y0 + ly) * cw + meta.x0) * 3;
                        let src_o = ly * meta.sw * 3;
                        for lx in 0..meta.sw {
                            let sp = src_o + lx * 3;
                            let px = [sub.data[sp], sub.data[sp + 1], sub.data[sp + 2]];
                            if px != tk {
                                let dp = dst_o + lx * 3;
                                canv[dp] = px[0];
                                canv[dp + 1] = px[1];
                                canv[dp + 2] = px[2];
                            }
                        }
                    }
                } else {
                    for ly in 0..meta.sh {
                        let dst_o = ((meta.y0 + ly) * cw + meta.x0) * 3;
                        let src_o = ly * meta.sw * 3;
                        canv[dst_o..dst_o + meta.sw * 3]
                            .copy_from_slice(&sub.data[src_o..src_o + meta.sw * 3]);
                    }
                }
            } else {
                for ly in 0..meta.sh {
                    let dst_o = ((meta.y0 + ly) * cw + meta.x0) * 3;
                    let src_o = ly * meta.sw * 3;
                    canv[dst_o..dst_o + meta.sw * 3]
                        .copy_from_slice(&sub.data[src_o..src_o + meta.sw * 3]);
                }
            }
            frames_out.push(RgbImage {
                width: cw,
                height: ch,
                data: canv.clone(),
            });
            if meta.dispose_op == 1 {
                for ly in 0..meta.sh {
                    let dst_o = ((meta.y0 + ly) * cw + meta.x0) * 3;
                    canv[dst_o..dst_o + meta.sw * 3].fill(0);
                }
            } else if let Some(prev) = prev_backup {
                canv.copy_from_slice(&prev);
            }
        }
        Ok(())
    };

    while pos + 8 <= bytes.len() {
        let clen = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let tag = &bytes[pos + 4..pos + 8];
        pos += 8;
        if pos + clen + 4 > bytes.len() {
            return Err("Truncated APNG chunk".to_string());
        }
        let payload = &bytes[pos..pos + clen];
        if tag == b"IHDR" && clen >= 13 {
            w = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
            h = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
            if payload[8] != 8 || payload[9] != 2 || w == 0 || h == 0 {
                return Err("Unsupported APNG IHDR color format".to_string());
            }
            canvas = vec![0u8; w * h * 3];
        } else if tag == b"tRNS" && clen >= 6 {
            trns_key = Some([payload[1], payload[3], payload[5]]);
        } else if tag == b"acTL" && clen >= 8 {
            expected_frames =
                u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
        } else if tag == b"fcTL" && clen >= 26 {
            flush_pending(&mut cur_fctl, &mut cur_z, &mut canvas, w, h, trns_key, &mut out_frames)?;
            let sw = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
            let sh = u32::from_be_bytes([payload[8], payload[9], payload[10], payload[11]]) as usize;
            let x0 = u32::from_be_bytes([payload[12], payload[13], payload[14], payload[15]]) as usize;
            let y0 = u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]) as usize;
            if sw == 0 || sh == 0 || x0 + sw > w || y0 + sh > h {
                return Err("APNG fcTL sub-rect exceeds IHDR canvas".to_string());
            }
            cur_fctl = Some(FctlMeta {
                sw,
                sh,
                x0,
                y0,
                dispose_op: payload[24],
                blend_op: payload[25],
            });
        } else if tag == b"IDAT" {
            if cur_fctl.is_some() {
                cur_z.extend_from_slice(payload);
            }
        } else if tag == b"fdAT" && clen >= 5 {
            if cur_fctl.is_some() {
                cur_z.extend_from_slice(&payload[4..]);
            }
        } else if tag == b"IEND" {
            flush_pending(&mut cur_fctl, &mut cur_z, &mut canvas, w, h, trns_key, &mut out_frames)?;
            break;
        }
        pos += clen + 4;
    }

    if expected_frames > 0 && out_frames.len() != expected_frames {
        return Err(format!(
            "APNG acTL declared {} frames, decoded {}",
            expected_frames,
            out_frames.len()
        ));
    }
    Ok(out_frames)
}

pub fn load_any_image(path: &Path) -> Result<RgbImage, String> {
    let raw = std::fs::read(path).map_err(|e| format!("Cannot read {:?}: {}", path, e))?;
    if raw.len() >= 2 && &raw[0..2] == b"P6" {
        return load_ppm_p6_bytes(&raw);
    }
    if raw.len() >= 2 && &raw[0..2] == b"BM" {
        return load_bmp_bytes(&raw);
    }
    if let Some(img) = load_stored_png_bytes(&raw) {
        return Ok(img);
    }

    let child = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-i",
            &path.to_string_lossy(),
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "ppm",
            "-",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Native PPM/BMP/PNG not matched and ffmpeg unavailable: {}", e))?;

    if !child.status.success() {
        return Err(format!(
            "ffmpeg image decode failed: {}",
            String::from_utf8_lossy(&child.stderr)
        ));
    }
    load_ppm_p6_bytes(&child.stdout)
}

// -----------------------------------------------------------------------------
// 3. Zero-Crate YUV4MPEG2 (.y4m C444 / C420) Streaming Video Writer & Reader
// -----------------------------------------------------------------------------
pub struct Y4mVideoWriter<W: Write> {
    inner: W,
    width: usize,
    height: usize,
    y_plane: Vec<u8>,
    u_plane: Vec<u8>,
    v_plane: Vec<u8>,
}

impl<W: Write> Y4mVideoWriter<W> {
    pub fn new(mut inner: W, width: usize, height: usize, fps_num: u32, fps_den: u32) -> Result<Self, String> {
        assert!(width >= 2 && height >= 2);
        let hdr = format!(
            "YUV4MPEG2 W{} H{} F{}:{} Ip A1:1 C444\n",
            width,
            height,
            fps_num.max(1),
            fps_den.max(1)
        );
        inner.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
        let n = width * height;
        Ok(Self {
            inner,
            width,
            height,
            y_plane: vec![0u8; n],
            u_plane: vec![0u8; n],
            v_plane: vec![0u8; n],
        })
    }

    pub fn write_rgb_frame(&mut self, rgb: &[u8]) -> Result<(), String> {
        let n = self.width * self.height;
        assert!(rgb.len() >= n * 3);
        let mut i = 0usize;
        while i < n {
            let r = rgb[i * 3] as i32;
            let g = rgb[i * 3 + 1] as i32;
            let b = rgb[i * 3 + 2] as i32;
            let y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
            let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
            let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
            self.y_plane[i] = y.clamp(16, 235) as u8;
            self.u_plane[i] = u.clamp(16, 240) as u8;
            self.v_plane[i] = v.clamp(16, 240) as u8;
            i += 1;
        }
        self.inner.write_all(b"FRAME\n").map_err(|e| e.to_string())?;
        self.inner.write_all(&self.y_plane).map_err(|e| e.to_string())?;
        self.inner.write_all(&self.u_plane).map_err(|e| e.to_string())?;
        self.inner.write_all(&self.v_plane).map_err(|e| e.to_string())
    }

    pub fn finish(&mut self) -> Result<(), String> {
        self.inner.flush().map_err(|e| e.to_string())
    }
}

pub struct Y4mVideoReader<R: Read> {
    inner: BufReader<R>,
    pub width: usize,
    pub height: usize,
    pub is_444: bool,
    y_plane: Vec<u8>,
    u_plane: Vec<u8>,
    v_plane: Vec<u8>,
}

impl<R: Read> Y4mVideoReader<R> {
    pub fn open(inner: R) -> Result<Self, String> {
        let mut br = BufReader::new(inner);
        let mut hdr_line = Vec::with_capacity(128);
        read_until_lf(&mut br, &mut hdr_line)?;
        let hdr_str = std::str::from_utf8(&hdr_line).map_err(|e| e.to_string())?;
        if !hdr_str.starts_with("YUV4MPEG2 ") {
            return Err("Invalid YUV4MPEG2 stream header".to_string());
        }
        let mut w = 0usize;
        let mut h = 0usize;
        let mut is_444 = false;
        for tok in hdr_str.split_whitespace() {
            if let Some(rest) = tok.strip_prefix('W') {
                w = rest.parse::<usize>().unwrap_or(0);
            } else if let Some(rest) = tok.strip_prefix('H') {
                h = rest.parse::<usize>().unwrap_or(0);
            } else if let Some(rest) = tok.strip_prefix('C') {
                if rest.starts_with("444") {
                    is_444 = true;
                }
            }
        }
        if w == 0 || h == 0 {
            return Err("Missing W/H in Y4M header".to_string());
        }
        let y_len = w * h;
        let uv_len = if is_444 { w * h } else { ((w + 1) / 2) * ((h + 1) / 2) };
        Ok(Self {
            inner: br,
            width: w,
            height: h,
            is_444,
            y_plane: vec![0u8; y_len],
            u_plane: vec![0u8; uv_len],
            v_plane: vec![0u8; uv_len],
        })
    }

    pub fn read_next_rgb_frame(&mut self, out_rgb: &mut [u8]) -> Result<bool, String> {
        let mut frm_hdr = Vec::with_capacity(32);
        let got = read_until_lf(&mut self.inner, &mut frm_hdr)?;
        if got == 0 {
            return Ok(false);
        }
        if !frm_hdr.starts_with(b"FRAME") {
            return Err("Expected FRAME marker in Y4M".to_string());
        }
        self.inner.read_exact(&mut self.y_plane).map_err(|e| e.to_string())?;
        self.inner.read_exact(&mut self.u_plane).map_err(|e| e.to_string())?;
        self.inner.read_exact(&mut self.v_plane).map_err(|e| e.to_string())?;

        let w = self.width;
        let h = self.height;
        let uv_w = if self.is_444 { w } else { (w + 1) / 2 };
        let mut py = 0usize;
        while py < h {
            let uvy = if self.is_444 { py } else { py >> 1 };
            let mut px = 0usize;
            while px < w {
                let uvx = if self.is_444 { px } else { px >> 1 };
                let yv = (self.y_plane[py * w + px] as i32) - 16;
                let uv = (self.u_plane[uvy * uv_w + uvx] as i32) - 128;
                let vv = (self.v_plane[uvy * uv_w + uvx] as i32) - 128;
                let c = 298 * yv.max(0);
                let r = (c + 409 * vv + 128) >> 8;
                let g = (c - 100 * uv - 208 * vv + 128) >> 8;
                let b = (c + 516 * uv + 128) >> 8;
                let idx = (py * w + px) * 3;
                out_rgb[idx] = r.clamp(0, 255) as u8;
                out_rgb[idx + 1] = g.clamp(0, 255) as u8;
                out_rgb[idx + 2] = b.clamp(0, 255) as u8;
                px += 1;
            }
            py += 1;
        }
        Ok(true)
    }
}

fn read_until_lf<R: Read>(r: &mut R, dst: &mut Vec<u8>) -> Result<usize, String> {
    dst.clear();
    let mut b = [0u8; 1];
    let mut count = 0usize;
    loop {
        match r.read(&mut b) {
            Ok(0) => return Ok(count),
            Ok(_) => {
                count += 1;
                dst.push(b[0]);
                if b[0] == b'\n' {
                    return Ok(count);
                }
                if count > 4096 {
                    return Err("Header line exceeded 4096 bytes".to_string());
                }
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

pub struct FfmpegMp4Pipe {
    child: std::process::Child,
    width: usize,
    height: usize,
}

impl FfmpegMp4Pipe {
    pub fn spawn(out_path: &Path, width: usize, height: usize, fps: u32) -> Result<Self, String> {
        Self::spawn_with_optional_wav(out_path, width, height, fps, None)
    }

    pub fn spawn_with_optional_wav(
        out_path: &Path,
        width: usize,
        height: usize,
        fps: u32,
        wav_path_opt: Option<&Path>,
    ) -> Result<Self, String> {
        let size_arg = format!("{}x{}", width, height);
        let fps_arg = fps.max(1).to_string();
        let out_str = out_path.to_string_lossy().to_string();
        let mut cmd = Command::new("ffmpeg");
        cmd.args([
            "-y",
            "-v",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "-s",
            &size_arg,
            "-r",
            &fps_arg,
            "-i",
            "-",
        ]);
        if let Some(wp) = wav_path_opt {
            cmd.arg("-i").arg(wp.to_string_lossy().to_string());
        }
        cmd.args([
            "-vf",
            "pad=ceil(iw/2)*2:ceil(ih/2)*2",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "17",
            "-pix_fmt",
            "yuv420p",
        ]);
        if wav_path_opt.is_some() {
            cmd.args(["-c:a", "aac", "-b:a", "192k", "-shortest"]);
        }
        let child = cmd
            .arg(&out_str)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to launch ffmpeg for MP4 encode: {}", e))?;
        Ok(Self {
            child,
            width,
            height,
        })
    }

    pub fn write_rgb_frame(&mut self, rgb: &[u8]) -> Result<(), String> {
        let n = self.width * self.height * 3;
        if let Some(stdin) = self.child.stdin.as_mut() {
            stdin.write_all(&rgb[..n]).map_err(|e| e.to_string())
        } else {
            Err("ffmpeg stdin closed".to_string())
        }
    }

    pub fn finish(mut self) -> Result<(), String> {
        drop(self.child.stdin.take());
        let out = self.child.wait_with_output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(format!(
                "ffmpeg MP4 encode failed: {}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        Ok(())
    }
}
