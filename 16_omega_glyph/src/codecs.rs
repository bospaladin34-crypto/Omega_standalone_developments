// =============================================================================
// codecs.rs - Zero-Crate Native Image & Video Codecs (RFC-2083 PNG Writer,
// Binary PPM P6, 24/32-bit BMP, YUV4MPEG2 .y4m Video Stream) + Optional Runtime
// FFmpeg Subprocess Pipe for Arbitrary Image/MP4/GIF Decode & H.264 Encode
// =============================================================================

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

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
}

// -----------------------------------------------------------------------------
// 1. IEEE 802.3 CRC-32 & RFC-1950 Adler-32 for Zero-Crate RFC-2083 PNG Writer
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

/// Zero-crate standards-compliant 24-bit RGB PNG encoder (RFC-2083 + RFC-1950/1951).
pub fn encode_png_rgb24(rgb: &[u8], width: usize, height: usize) -> Result<Vec<u8>, String> {
    assert!(width >= 1 && height >= 1);
    if rgb.len() < width * height * 3 {
        return Err("RGB buffer smaller than width*height*3".to_string());
    }

    let row_raw = 1 + width * 3; // filter byte 0 + RGB24
    let total_raw = row_raw * height;
    let num_blocks = (total_raw + 65534) / 65535;
    let zlib_cap = 2 + total_raw + num_blocks * 5 + 4;

    let mut raw_scanlines = Vec::with_capacity(total_raw);
    let mut adler_a: u32 = 1;
    let mut adler_b: u32 = 0;

    let mut y = 0usize;
    while y < height {
        raw_scanlines.push(0u8); // Filter type 0 (None)
        adler_b = (adler_b + adler_a) % 65521;

        let row = &rgb[y * width * 3..(y + 1) * width * 3];
        raw_scanlines.extend_from_slice(row);
        // Chunked Adler-32 update every 4096 bytes avoids u32 overflow
        for chunk in row.chunks(4096) {
            for &byte in chunk {
                adler_a += byte as u32;
                adler_b += adler_a;
            }
            adler_a %= 65521;
            adler_b %= 65521;
        }
        y += 1;
    }
    let adler32 = (adler_b << 16) | adler_a;

    let mut zlib = Vec::with_capacity(zlib_cap);
    zlib.extend_from_slice(&[0x78, 0x01]); // CMF=0x78 (DEFLATE 32K), FLG=0x01 (check bits valid)

    let mut offset = 0usize;
    while offset < raw_scanlines.len() {
        let rem = raw_scanlines.len() - offset;
        let blk_len = rem.min(65535);
        let is_final = (offset + blk_len) >= raw_scanlines.len();
        zlib.push(if is_final { 0x01 } else { 0x00 }); // BFINAL + BTYPE=00 (stored)
        let len16 = blk_len as u16;
        let nlen16 = !len16;
        zlib.extend_from_slice(&len16.to_le_bytes());
        zlib.extend_from_slice(&nlen16.to_le_bytes());
        zlib.extend_from_slice(&raw_scanlines[offset..offset + blk_len]);
        offset += blk_len;
    }
    zlib.extend_from_slice(&adler32.to_be_bytes());

    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]); // PNG magic

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(width as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(height as u32).to_be_bytes());
    ihdr[8] = 8; // bit depth 8
    ihdr[9] = 2; // color type 2 (Truecolor RGB)
    ihdr[10] = 0;
    ihdr[11] = 0;
    ihdr[12] = 0;
    write_png_chunk(&mut out, b"IHDR", &ihdr)?;
    write_png_chunk(&mut out, b"IDAT", &zlib)?;
    write_png_chunk(&mut out, b"IEND", &[])?;
    Ok(out)
}

pub fn save_png_file(path: &Path, rgb: &[u8], width: usize, height: usize) -> Result<(), String> {
    let bytes = encode_png_rgb24(rgb, width, height)?;
    let mut f = File::create(path).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())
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
    pos += 1; // single whitespace byte before raster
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
    hdr[22..26].copy_from_slice(&(height as i32).to_le_bytes()); // bottom-up standard BMP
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

/// Loads PPM, BMP, or any image format supported by `ffmpeg` (PNG, JPEG, WebP, etc.).
pub fn load_any_image(path: &Path) -> Result<RgbImage, String> {
    let raw = std::fs::read(path).map_err(|e| format!("Cannot read {:?}: {}", path, e))?;
    if raw.len() >= 2 && &raw[0..2] == b"P6" {
        return load_ppm_p6_bytes(&raw);
    }
    if raw.len() >= 2 && &raw[0..2] == b"BM" {
        return load_bmp_bytes(&raw);
    }

    // Use ffmpeg -> P6 PPM stdout pipe so we get exact dimensions + RGB24 in one zero-crate call!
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
        .map_err(|e| format!("Native PPM/BMP not matched and ffmpeg unavailable: {}", e))?;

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
            // ITU-R BT.601 full/studio integer transform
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

/// Encodes a sequence of rendered RGB24 frames directly to an MP4 video via `ffmpeg` stdin pipe.
pub struct FfmpegMp4Pipe {
    child: std::process::Child,
    width: usize,
    height: usize,
}

impl FfmpegMp4Pipe {
    pub fn spawn(out_path: &Path, width: usize, height: usize, fps: u32) -> Result<Self, String> {
        let size_arg = format!("{}x{}", width, height);
        let fps_arg = fps.max(1).to_string();
        let child = Command::new("ffmpeg")
            .args([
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
                &out_path.to_string_lossy(),
            ])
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
