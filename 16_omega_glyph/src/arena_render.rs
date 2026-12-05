// =============================================================================
// arena_render.rs - TigerStyle Zero-Alloc RenderArena, Lock-Free Scoped Tile
// Parallelism, Zero-Division DEC_U8_LUT + Delta-RLE ANSI SGR Emitter, HTML/SVG
// Exporters, and High-Resolution RGB Glyph Re-Rasterizer
// =============================================================================

use std::thread;

use crate::font_atlas::{GlyphAtlas, FONT_8X16, SUBCELL_BOUNDS_8X16};
use crate::subpixel::{
    quantize_braille_2x4, quantize_quadrant_2x2_optimal, rgb_to_luma_u8, BRAILLE_DOT_BITS,
    QUADRANT_CHARS,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GlyphMode {
    EdgeAscii,
    Braille2x4,
    Quadrant2x2,
    HalfBlock1x2,
    HybridBrailleEdge,
}

impl GlyphMode {
    pub fn parse(s: &str) -> Self {
        let low = s.trim().to_ascii_lowercase();
        match low.as_str() {
            "ascii" | "edge" | "edge-ascii" | "edge_ascii" => GlyphMode::EdgeAscii,
            "braille" | "braille2x4" | "braille-2x4" => GlyphMode::Braille2x4,
            "quad" | "quadrant" | "quadrant2x2" => GlyphMode::Quadrant2x2,
            "half" | "halfblock" | "half-block" => GlyphMode::HalfBlock1x2,
            "hybrid" | "hybrid-edge" | "auto" => GlyphMode::HybridBrailleEdge,
            _ => GlyphMode::HybridBrailleEdge,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            GlyphMode::EdgeAscii => "edge-ascii",
            GlyphMode::Braille2x4 => "braille-2x4",
            GlyphMode::Quadrant2x2 => "quadrant-2x2",
            GlyphMode::HalfBlock1x2 => "halfblock-1x2",
            GlyphMode::HybridBrailleEdge => "hybrid-edge",
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct RenderParams {
    pub mode: GlyphMode,
    pub dir_contrast_exp: f32,
    pub edge_orient_weight: f32,
    pub bg_dim_scale_q8: u16,
    pub dither_enable: bool,
    pub ansi_rle_tol: u16,
    pub sync_output_dec2026: bool,
    pub cursor_home: bool,
    pub worker_threads: usize,
}

impl Default for RenderParams {
    fn default() -> Self {
        Self {
            mode: GlyphMode::HybridBrailleEdge,
            dir_contrast_exp: 2.35,
            edge_orient_weight: 1.15,
            bg_dim_scale_q8: 72, // crisp 28% darkened ambient backdrop behind strokes/dots
            dither_enable: true,
            ansi_rle_tol: 4,     // lossless-looking perceptual RGB delta RLE
            sync_output_dec2026: true,
            cursor_home: true,
            worker_threads: 0,   // 0 = auto-detect logical cores (clamped 1..16)
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct GlyphCell {
    pub ch: char,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
    pub flags: u8,
    pub edge_mag: u8,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct FrameTelemetry {
    pub cols: u32,
    pub rows: u32,
    pub ansi_bytes: usize,
    pub naive_ansi_bytes: usize,
    pub sgr_fg_emits: u32,
    pub sgr_bg_emits: u32,
    pub compression_ratio: f32,
}

const fn build_dec_u8_lut() -> [[u8; 4]; 256] {
    let mut lut = [[0u8; 4]; 256];
    let mut v = 0usize;
    while v < 256 {
        if v < 10 {
            lut[v] = [1, b'0' + (v as u8), 0, 0];
        } else if v < 100 {
            lut[v] = [2, b'0' + ((v / 10) as u8), b'0' + ((v % 10) as u8), 0];
        } else {
            lut[v] = [
                3,
                b'0' + ((v / 100) as u8),
                b'0' + (((v / 10) % 10) as u8),
                b'0' + ((v % 10) as u8),
            ];
        }
        v += 1;
    }
    lut
}

pub static DEC_U8_LUT: [[u8; 4]; 256] = build_dec_u8_lut();

/// TigerStyle pre-allocated frame rendering arena.
/// Zero heap allocations occur inside `quantize_and_emit` or `rasterize_to_rgb` once created.
pub struct RenderArena {
    pub max_cols: usize,
    pub max_rows: usize,
    pub sample_w: usize,
    pub sample_h: usize,
    pub resampled_rgb: Vec<u8>,
    pub luma_buf: Vec<u8>,
    pub grad_x: Vec<i16>,
    pub grad_y: Vec<i16>,
    pub grad_mag: Vec<u8>,
    pub cells: Vec<GlyphCell>,
    pub ansi_buf: Vec<u8>,
    pub raster_rgb: Vec<u8>,
}

impl RenderArena {
    pub fn new(cols: usize, rows: usize, max_raster_scale: usize) -> Self {
        assert!(cols >= 1 && cols <= 1024);
        assert!(rows >= 1 && rows <= 1024);
        let scale = max_raster_scale.clamp(1, 4);

        // Internal canonical subpixel resolution is 8x16 per cell so EdgeAscii,
        // Braille2x4 (4x subsample -> 2x4), Quadrant2x2 (4x8 -> 2x2), and HalfBlock1x2
        // all sample from one cache-hot pre-filtered buffer with zero per-frame realloc!
        let sample_w = cols * 8;
        let sample_h = rows * 16;
        let pix_count = sample_w * sample_h;
        let cell_count = cols * rows;
        // Worst-case ANSI bytes per cell: "\x1b[38;2;255;255;255;48;2;255;255;255m" (38B) + 4B UTF-8 = 42B + row endings + sync tags
        let worst_ansi = cell_count * 48 + rows * 16 + 128;
        let raster_bytes = (cols * 8 * scale) * (rows * 16 * scale) * 3;

        Self {
            max_cols: cols,
            max_rows: rows,
            sample_w,
            sample_h,
            resampled_rgb: vec![0u8; pix_count * 3],
            luma_buf: vec![0u8; pix_count],
            grad_x: vec![0i16; pix_count],
            grad_y: vec![0i16; pix_count],
            grad_mag: vec![0u8; pix_count],
            cells: vec![GlyphCell::default(); cell_count],
            ansi_buf: Vec::with_capacity(worst_ansi),
            raster_rgb: vec![0u8; raster_bytes],
        }
    }

    pub fn quantize_and_emit(
        &mut self,
        atlas: &GlyphAtlas,
        src_rgb: &[u8],
        src_w: usize,
        src_h: usize,
        params: &RenderParams,
    ) -> FrameTelemetry {
        assert!(src_w >= 1 && src_h >= 1);
        assert!(src_rgb.len() >= src_w * src_h * 3);

        let cols = self.max_cols;
        let rows = self.max_rows;
        let sw = self.sample_w;
        let sh = self.sample_h;
        let ansi_cap_before = self.ansi_buf.capacity();

        let need_sobel = matches!(
            params.mode,
            GlyphMode::EdgeAscii | GlyphMode::Braille2x4 | GlyphMode::HybridBrailleEdge
        );
        let pix_workers = resolve_stage_workers(params.worker_threads, sh, sw * sh, 650_000);
        let cell_cost = match params.mode {
            GlyphMode::EdgeAscii => cols * rows * 160,
            GlyphMode::HybridBrailleEdge | GlyphMode::Braille2x4 => cols * rows * 32,
            GlyphMode::Quadrant2x2 | GlyphMode::HalfBlock1x2 => cols * rows * 8,
        };
        let cell_workers = resolve_stage_workers(params.worker_threads, rows, cell_cost, 320_000);

        // Stage 1: Fast 1:1 bypass or parallel Q8 bilinear resample -> (sw x sh) RGB (+ Luma if needed)
        let active_rgb: &[u8] = if src_w == sw && src_h == sh {
            let byte_len = sw * sh * 3;
            if need_sobel {
                compute_luma_1to1(&src_rgb[..byte_len], &mut self.luma_buf[..sw * sh], pix_workers);
            }
            &src_rgb[..byte_len]
        } else {
            resample_rgb_and_luma_parallel(
                src_rgb,
                src_w,
                src_h,
                &mut self.resampled_rgb,
                &mut self.luma_buf,
                sw,
                sh,
                need_sobel,
                pix_workers,
            );
            &self.resampled_rgb
        };

        // Stage 2: Parallel 3x3 Sobel gradient field (skipped completely on HalfBlock & Quadrant!)
        if need_sobel {
            compute_sobel_parallel(
                &self.luma_buf,
                &mut self.grad_x,
                &mut self.grad_y,
                &mut self.grad_mag,
                sw,
                sh,
                pix_workers,
            );
        }

        // Stage 3: Per-row cell quantization (inline 0-syscall when 1 worker, scoped pool when N workers)
        quantize_rows_parallel(
            atlas,
            active_rgb,
            &self.luma_buf,
            &self.grad_x,
            &self.grad_y,
            &self.grad_mag,
            sw,
            sh,
            cols,
            rows,
            params,
            &mut self.cells,
            cell_workers,
        );

        // Stage 4: Zero-division Delta-RLE ANSI SGR stream emission
        let tel = emit_ansi_delta_rle(
            &self.cells,
            cols,
            rows,
            params.ansi_rle_tol,
            params.sync_output_dec2026,
            params.cursor_home,
            &mut self.ansi_buf,
        );

        // TigerStyle invariant: ZERO heap reallocations permitted on the frame data plane!
        assert_eq!(self.ansi_buf.capacity(), ansi_cap_before);
        tel
    }

    /// Re-rasterizes the quantized GlyphCell grid back into a crisp RGB pixel framebuffer
    /// (`out_w = cols * 8 * scale`, `out_h = rows * 16 * scale`) for PNG / Y4M / MP4 generation!
    pub fn rasterize_cells_to_rgb(&mut self, scale: usize) -> (&[u8], usize, usize) {
        let sc = scale.clamp(1, 4);
        let cols = self.max_cols;
        let rows = self.max_rows;
        let cw = 8 * sc;
        let ch = 16 * sc;
        let out_w = cols * cw;
        let out_h = rows * ch;
        let needed = out_w * out_h * 3;
        assert!(needed <= self.raster_rgb.len());

        let cells_ref = &self.cells;
        let out_slice = &mut self.raster_rgb[..needed];
        let row_stride = out_w * 3;

        let workers = resolve_worker_count(0, rows);
        let rows_per_worker = (rows + workers - 1) / workers;

        thread::scope(|scope| {
            let mut rem = out_slice;
            let mut r0 = 0usize;
            while r0 < rows && !rem.is_empty() {
                let r_cnt = (rows - r0).min(rows_per_worker);
                let byte_cnt = r_cnt * ch * row_stride;
                let (band, rest) = rem.split_at_mut(byte_cnt);
                rem = rest;
                let start_row = r0;
                scope.spawn(move || {
                    let mut lr = 0usize;
                    while lr < r_cnt {
                        let cell_y = start_row + lr;
                        let mut cell_x = 0usize;
                        while cell_x < cols {
                            let cell = cells_ref[cell_y * cols + cell_x];
                            draw_glyph_cell_into_band(
                                &cell,
                                band,
                                lr * ch,
                                cell_x * cw,
                                sc,
                                row_stride,
                            );
                            cell_x += 1;
                        }
                        lr += 1;
                    }
                });
                r0 += r_cnt;
            }
        });

        (&self.raster_rgb[..needed], out_w, out_h)
    }

    pub fn export_html(&self, title: &str) -> String {
        let cols = self.max_cols;
        let rows = self.max_rows;
        let mut html = String::with_capacity(cols * rows * 18 + 1024);
        html.push_str("<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>");
        push_xml_escaped(&mut html, title);
        html.push_str("</title><style>");
        html.push_str("body{margin:0;background:#07090e;color:#e2e8f0;display:flex;flex-direction:column;align-items:center;justify-content:center;min-height:100vh;font-family:ui-monospace,'Cascadia Mono','Consolas','Courier New',monospace;}");
        html.push_str("pre{margin:16px;padding:14px 18px;border-radius:10px;border:1px solid #1e293b;background:#05070b;font-size:11px;line-height:11px;letter-spacing:0;box-shadow:0 18px 48px rgba(0,0,0,0.65);overflow:auto;}");
        html.push_str("</style></head><body><pre>");

        let mut r = 0usize;
        while r < rows {
            let mut span_open = false;
            let mut prev_fg = [0u8; 3];
            let mut prev_bg = [0u8; 3];
            let mut c = 0usize;
            while c < cols {
                let cell = self.cells[r * cols + c];
                let need_new = !span_open || cell.fg != prev_fg || cell.bg != prev_bg;
                if need_new {
                    if span_open {
                        html.push_str("</span>");
                    }
                    html.push_str("<span style=\"color:#");
                    push_hex2(&mut html, cell.fg[0]);
                    push_hex2(&mut html, cell.fg[1]);
                    push_hex2(&mut html, cell.fg[2]);
                    html.push_str(";background:#");
                    push_hex2(&mut html, cell.bg[0]);
                    push_hex2(&mut html, cell.bg[1]);
                    push_hex2(&mut html, cell.bg[2]);
                    html.push_str("\">");
                    prev_fg = cell.fg;
                    prev_bg = cell.bg;
                    span_open = true;
                }
                push_html_char(&mut html, cell.ch);
                c += 1;
            }
            if span_open {
                html.push_str("</span>");
            }
            html.push('\n');
            r += 1;
        }
        html.push_str("</pre></body></html>\n");
        html
    }

    pub fn export_svg(&self) -> String {
        let cols = self.max_cols;
        let rows = self.max_rows;
        let w_px = cols * 8;
        let h_px = rows * 16;
        let mut svg = String::with_capacity(cols * rows * 32 + 512);
        svg.push_str(&format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" shape-rendering=\"crispEdges\">",
            w_px, h_px, w_px, h_px
        ));
        svg.push_str("<rect width=\"100%\" height=\"100%\" fill=\"#05070b\"/>");
        svg.push_str("<g font-family=\"Consolas,'Cascadia Mono',monospace\" font-size=\"14\">");

        let mut r = 0usize;
        while r < rows {
            let y_bg = r * 16;
            let y_txt = y_bg + 13;
            let mut c = 0usize;
            while c < cols {
                let cell = self.cells[r * cols + c];
                let x = c * 8;
                if cell.bg != [0, 0, 0] {
                    svg.push_str("<rect x=\"");
                    svg.push_str(&x.to_string());
                    svg.push_str("\" y=\"");
                    svg.push_str(&y_bg.to_string());
                    svg.push_str("\" width=\"8\" height=\"16\" fill=\"#");
                    push_hex2(&mut svg, cell.bg[0]);
                    push_hex2(&mut svg, cell.bg[1]);
                    push_hex2(&mut svg, cell.bg[2]);
                    svg.push_str("\"/>");
                }
                if cell.ch != ' ' {
                    svg.push_str("<text x=\"");
                    svg.push_str(&x.to_string());
                    svg.push_str("\" y=\"");
                    svg.push_str(&y_txt.to_string());
                    svg.push_str("\" fill=\"#");
                    push_hex2(&mut svg, cell.fg[0]);
                    push_hex2(&mut svg, cell.fg[1]);
                    push_hex2(&mut svg, cell.fg[2]);
                    svg.push_str("\">");
                    push_html_char(&mut svg, cell.ch);
                    svg.push_str("</text>");
                }
                c += 1;
            }
            r += 1;
        }
        svg.push_str("</g></svg>\n");
        svg
    }
}

#[inline]
fn resolve_worker_count(requested: usize, work_rows: usize) -> usize {
    resolve_stage_workers(requested, work_rows, work_rows * 2048, 650_000)
}

#[inline]
fn resolve_stage_workers(requested: usize, work_rows: usize, work_units: usize, min_units_for_mt: usize) -> usize {
    if requested > 0 {
        return requested.clamp(1, 16).min(work_rows.max(1));
    }
    if work_units < min_units_for_mt {
        return 1;
    }
    let hw = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    hw.clamp(1, 16).min(work_rows.max(1))
}

fn compute_luma_1to1(src_rgb: &[u8], dst_luma: &mut [u8], workers: usize) {
    let n = dst_luma.len();
    if workers <= 1 {
        let mut i = 0usize;
        while i < n {
            let o = i * 3;
            dst_luma[i] = rgb_to_luma_u8(src_rgb[o], src_rgb[o + 1], src_rgb[o + 2]);
            i += 1;
        }
        return;
    }
    let chunk = (n + workers - 1) / workers;
    thread::scope(|scope| {
        let mut rem = dst_luma;
        let mut idx0 = 0usize;
        while idx0 < n && !rem.is_empty() {
            let cnt = (n - idx0).min(chunk);
            let (band, rest) = rem.split_at_mut(cnt);
            rem = rest;
            let s_slice = &src_rgb[idx0 * 3..(idx0 + cnt) * 3];
            scope.spawn(move || {
                let mut i = 0usize;
                while i < cnt {
                    let o = i * 3;
                    band[i] = rgb_to_luma_u8(s_slice[o], s_slice[o + 1], s_slice[o + 2]);
                    i += 1;
                }
            });
            idx0 += cnt;
        }
    });
}

fn resample_rgb_and_luma_parallel(
    src_rgb: &[u8],
    src_w: usize,
    src_h: usize,
    dst_rgb: &mut [u8],
    dst_luma: &mut [u8],
    dst_w: usize,
    dst_h: usize,
    _need_luma: bool,
    workers: usize,
) {
    let rows_per = (dst_h + workers - 1) / workers;
    thread::scope(|scope| {
        let mut rem_rgb = dst_rgb;
        let mut rem_lum = dst_luma;
        let mut y0 = 0usize;
        while y0 < dst_h && !rem_lum.is_empty() {
            let cnt = (dst_h - y0).min(rows_per);
            let (band_rgb, rest_rgb) = rem_rgb.split_at_mut(cnt * dst_w * 3);
            let (band_lum, rest_lum) = rem_lum.split_at_mut(cnt * dst_w);
            rem_rgb = rest_rgb;
            rem_lum = rest_lum;
            let start_y = y0;
            scope.spawn(move || {
                let mut ly = 0usize;
                while ly < cnt {
                    let dy = start_y + ly;
                    // Fixed-point Q16 bilinear coordinates
                    let fy_q8 = (((dy * 2 + 1) * src_h) << 7) / dst_h;
                    let sy_center = (fy_q8 as isize) - 128;
                    let sy0 = (sy_center >> 8).clamp(0, (src_h as isize) - 1) as usize;
                    let sy1 = ((sy_center >> 8) + 1).clamp(0, (src_h as isize) - 1) as usize;
                    let wy = (sy_center & 255).clamp(0, 255) as u32;
                    let iwy = 256u32 - wy;

                    let row_s0 = &src_rgb[sy0 * src_w * 3..(sy0 + 1) * src_w * 3];
                    let row_s1 = &src_rgb[sy1 * src_w * 3..(sy1 + 1) * src_w * 3];
                    let out_r = &mut band_rgb[ly * dst_w * 3..(ly + 1) * dst_w * 3];
                    let out_l = &mut band_lum[ly * dst_w..(ly + 1) * dst_w];

                    let mut dx = 0usize;
                    while dx < dst_w {
                        let fx_q8 = (((dx * 2 + 1) * src_w) << 7) / dst_w;
                        let sx_center = (fx_q8 as isize) - 128;
                        let sx0 = (sx_center >> 8).clamp(0, (src_w as isize) - 1) as usize;
                        let sx1 = ((sx_center >> 8) + 1).clamp(0, (src_w as isize) - 1) as usize;
                        let wx = (sx_center & 255).clamp(0, 255) as u32;
                        let iwx = 256u32 - wx;

                        let w00 = iwx * iwy;
                        let w10 = wx * iwy;
                        let w01 = iwx * wy;
                        let w11 = wx * wy;

                        let i00 = sx0 * 3;
                        let i10 = sx1 * 3;
                        let r = ((row_s0[i00] as u32) * w00
                            + (row_s0[i10] as u32) * w10
                            + (row_s1[i00] as u32) * w01
                            + (row_s1[i10] as u32) * w11
                            + 32768)
                            >> 16;
                        let g = ((row_s0[i00 + 1] as u32) * w00
                            + (row_s0[i10 + 1] as u32) * w10
                            + (row_s1[i00 + 1] as u32) * w01
                            + (row_s1[i10 + 1] as u32) * w11
                            + 32768)
                            >> 16;
                        let b = ((row_s0[i00 + 2] as u32) * w00
                            + (row_s0[i10 + 2] as u32) * w10
                            + (row_s1[i00 + 2] as u32) * w01
                            + (row_s1[i10 + 2] as u32) * w11
                            + 32768)
                            >> 16;

                        let ru = r as u8;
                        let gu = g as u8;
                        let bu = b as u8;
                        let oi = dx * 3;
                        out_r[oi] = ru;
                        out_r[oi + 1] = gu;
                        out_r[oi + 2] = bu;
                        out_l[dx] = rgb_to_luma_u8(ru, gu, bu);
                        dx += 1;
                    }
                    ly += 1;
                }
            });
            y0 += cnt;
        }
    });
}

fn compute_sobel_parallel(
    luma: &[u8],
    gx_out: &mut [i16],
    gy_out: &mut [i16],
    mag_out: &mut [u8],
    w: usize,
    h: usize,
    workers: usize,
) {
    if workers <= 1 {
        let mut y = 0usize;
        while y < h {
            let ym = if y > 0 { y - 1 } else { 0 };
            let yp = if y + 1 < h { y + 1 } else { h - 1 };
            let r_top = &luma[ym * w..(ym + 1) * w];
            let r_mid = &luma[y * w..(y + 1) * w];
            let r_bot = &luma[yp * w..(yp + 1) * w];
            let ogx = &mut gx_out[y * w..(y + 1) * w];
            let ogy = &mut gy_out[y * w..(y + 1) * w];
            let omg = &mut mag_out[y * w..(y + 1) * w];
            let mut x = 0usize;
            while x < w {
                let xm = if x > 0 { x - 1 } else { 0 };
                let xp = if x + 1 < w { x + 1 } else { w - 1 };
                let gx = (r_top[xp] as i16 + 2 * (r_mid[xp] as i16) + r_bot[xp] as i16)
                    - (r_top[xm] as i16 + 2 * (r_mid[xm] as i16) + r_bot[xm] as i16);
                let gy = (r_bot[xm] as i16 + 2 * (r_bot[x] as i16) + r_bot[xp] as i16)
                    - (r_top[xm] as i16 + 2 * (r_top[x] as i16) + r_top[xp] as i16);
                ogx[x] = gx;
                ogy[x] = gy;
                omg[x] = ((gx.unsigned_abs() + gy.unsigned_abs()) >> 2).min(255) as u8;
                x += 1;
            }
            y += 1;
        }
        return;
    }
    let rows_per = (h + workers - 1) / workers;
    thread::scope(|scope| {
        let mut rem_gx = gx_out;
        let mut rem_gy = gy_out;
        let mut rem_mg = mag_out;
        let mut y0 = 0usize;
        while y0 < h && !rem_mg.is_empty() {
            let cnt = (h - y0).min(rows_per);
            let (bgx, rgx) = rem_gx.split_at_mut(cnt * w);
            let (bgy, rgy) = rem_gy.split_at_mut(cnt * w);
            let (bmg, rmg) = rem_mg.split_at_mut(cnt * w);
            rem_gx = rgx;
            rem_gy = rgy;
            rem_mg = rmg;
            let start_y = y0;
            scope.spawn(move || {
                let mut ly = 0usize;
                while ly < cnt {
                    let y = start_y + ly;
                    let ym = if y > 0 { y - 1 } else { 0 };
                    let yp = if y + 1 < h { y + 1 } else { h - 1 };
                    let r_top = &luma[ym * w..(ym + 1) * w];
                    let r_mid = &luma[y * w..(y + 1) * w];
                    let r_bot = &luma[yp * w..(yp + 1) * w];

                    let ogx = &mut bgx[ly * w..(ly + 1) * w];
                    let ogy = &mut bgy[ly * w..(ly + 1) * w];
                    let omg = &mut bmg[ly * w..(ly + 1) * w];

                    let mut x = 0usize;
                    while x < w {
                        let xm = if x > 0 { x - 1 } else { 0 };
                        let xp = if x + 1 < w { x + 1 } else { w - 1 };

                        let tl = r_top[xm] as i16;
                        let tc = r_top[x] as i16;
                        let tr = r_top[xp] as i16;
                        let ml = r_mid[xm] as i16;
                        let mr = r_mid[xp] as i16;
                        let bl = r_bot[xm] as i16;
                        let bc = r_bot[x] as i16;
                        let br = r_bot[xp] as i16;

                        let gx = (tr + 2 * mr + br) - (tl + 2 * ml + bl);
                        let gy = (bl + 2 * bc + br) - (tl + 2 * tc + tr);
                        ogx[x] = gx;
                        ogy[x] = gy;
                        let mag = ((gx.unsigned_abs() + gy.unsigned_abs()) >> 2).min(255) as u8;
                        omg[x] = mag;
                        x += 1;
                    }
                    ly += 1;
                }
            });
            y0 += cnt;
        }
    });
}

fn quantize_rows_parallel(
    atlas: &GlyphAtlas,
    rgb: &[u8],
    luma: &[u8],
    gx: &[i16],
    gy: &[i16],
    gmag: &[u8],
    sw: usize,
    sh: usize,
    cols: usize,
    rows: usize,
    params: &RenderParams,
    cells: &mut [GlyphCell],
    workers: usize,
) {
    if workers <= 1 {
        let mut cy = 0usize;
        while cy < rows {
            let mut cx = 0usize;
            while cx < cols {
                cells[cy * cols + cx] =
                    quantize_single_cell(atlas, rgb, luma, gx, gy, gmag, sw, sh, cx, cy, params);
                cx += 1;
            }
            cy += 1;
        }
        return;
    }
    let rows_per = (rows + workers - 1) / workers;
    thread::scope(|scope| {
        let mut rem_cells = cells;
        let mut r0 = 0usize;
        while r0 < rows && !rem_cells.is_empty() {
            let cnt = (rows - r0).min(rows_per);
            let (band_cells, rest_cells) = rem_cells.split_at_mut(cnt * cols);
            rem_cells = rest_cells;
            let start_row = r0;
            let p_copy = *params;
            scope.spawn(move || {
                let mut lr = 0usize;
                while lr < cnt {
                    let cy = start_row + lr;
                    let mut cx = 0usize;
                    while cx < cols {
                        let cell = quantize_single_cell(
                            atlas, rgb, luma, gx, gy, gmag, sw, sh, cx, cy, &p_copy,
                        );
                        band_cells[lr * cols + cx] = cell;
                        cx += 1;
                    }
                    lr += 1;
                }
            });
            r0 += cnt;
        }
    });
}

#[inline]
fn quantize_single_cell(
    atlas: &GlyphAtlas,
    rgb: &[u8],
    luma: &[u8],
    gx: &[i16],
    gy: &[i16],
    gmag: &[u8],
    sw: usize,
    sh: usize,
    cx: usize,
    cy: usize,
    params: &RenderParams,
) -> GlyphCell {
    let px0 = cx * 8;
    let py0 = cy * 16;

    // Measure peak/mean edge magnitude only when EdgeAscii or HybridBrailleEdge needs it!
    let (max_edge, mean_edge) = if matches!(params.mode, GlyphMode::EdgeAscii | GlyphMode::HybridBrailleEdge) {
        let mut mx = 0u8;
        let mut sm = 0u32;
        let mut dy = 0usize;
        while dy < 16 {
            let row_m = &gmag[(py0 + dy) * sw + px0..(py0 + dy) * sw + px0 + 8];
            let mut dx = 0usize;
            while dx < 8 {
                let m = row_m[dx];
                if m > mx {
                    mx = m;
                }
                sm += m as u32;
                dx += 1;
            }
            dy += 1;
        }
        (mx, (sm >> 7) as u8)
    } else {
        (0u8, 0u8)
    };

    let effective_mode = match params.mode {
        GlyphMode::HybridBrailleEdge => {
            if max_edge >= 54 || mean_edge >= 22 {
                GlyphMode::Braille2x4
            } else {
                GlyphMode::Quadrant2x2
            }
        }
        other => other,
    };

    match effective_mode {
        GlyphMode::HalfBlock1x2 => {
            let top = box_avg_rgb(rgb, sw, px0, py0, 8, 8);
            let bot = box_avg_rgb(rgb, sw, px0, py0 + 8, 8, 8);
            GlyphCell {
                ch: '\u{2580}',
                fg: top,
                bg: bot,
                flags: 1,
                edge_mag: max_edge,
            }
        }
        GlyphMode::Quadrant2x2 => {
            let q_rgb = [
                box_avg_rgb(rgb, sw, px0, py0, 4, 8),
                box_avg_rgb(rgb, sw, px0 + 4, py0, 4, 8),
                box_avg_rgb(rgb, sw, px0, py0 + 8, 4, 8),
                box_avg_rgb(rgb, sw, px0 + 4, py0 + 8, 4, 8),
            ];
            let (ch, fg, bg) = quantize_quadrant_2x2_optimal(&q_rgb);
            GlyphCell {
                ch,
                fg,
                bg,
                flags: 2,
                edge_mag: max_edge,
            }
        }
        GlyphMode::Braille2x4 => {
            let mut sub_rgb = [[0u8; 3]; 8];
            let mut sub_grd = [0u8; 8];
            let mut sy = 0usize;
            while sy < 4 {
                let mut sx = 0usize;
                while sx < 2 {
                    let idx = sy * 2 + sx;
                    sub_rgb[idx] = box_avg_rgb(rgb, sw, px0 + sx * 4, py0 + sy * 4, 4, 4);
                    sub_grd[idx] = box_max_u8(gmag, sw, px0 + sx * 4, py0 + sy * 4, 4, 4);
                    sx += 1;
                }
                sy += 1;
            }
            let bg_q8 = if params.mode == GlyphMode::HybridBrailleEdge {
                232u16 // Seamless color continuity with adjacent Quadrant2x2 gradient cells!
            } else {
                params.bg_dim_scale_q8
            };
            let (ch, fg, bg, em) = quantize_braille_2x4(
                &sub_rgb,
                &sub_grd,
                params.dither_enable,
                cx,
                cy,
                bg_q8,
            );
            GlyphCell {
                ch,
                fg,
                bg,
                flags: 3,
                edge_mag: em.max(max_edge),
            }
        }
        GlyphMode::EdgeAscii | GlyphMode::HybridBrailleEdge => {
            quantize_edge_ascii_cell(atlas, rgb, luma, gx, gy, sw, sh, px0, py0, max_edge, params)
        }
    }
}

#[inline]
fn quantize_edge_ascii_cell(
    atlas: &GlyphAtlas,
    rgb: &[u8],
    luma: &[u8],
    gx: &[i16],
    gy: &[i16],
    sw: usize,
    sh: usize,
    px0: usize,
    py0: usize,
    max_edge: u8,
    params: &RenderParams,
) -> GlyphCell {
    let mut int6 = [0.0f32; 6];
    let mut ext6 = [0.0f32; 6];

    let mut k = 0usize;
    while k < 6 {
        let (rx0, rx1, ry0, ry1) = SUBCELL_BOUNDS_8X16[k];
        let mut sum_l = 0u32;
        let mut y = ry0;
        while y < ry1 {
            let row_l = &luma[(py0 + y) * sw + px0..];
            let mut x = rx0;
            while x < rx1 {
                sum_l += row_l[x] as u32;
                x += 1;
            }
            y += 1;
        }
        int6[k] = (sum_l as f32) / (20.0 * 255.0);

        // External reach strip immediately flanking sub-region k
        let ex_x: isize = if rx0 == 0 {
            (px0 as isize) - 2
        } else {
            (px0 + 8 + 1) as isize
        };
        let ex_clamped = ex_x.clamp(0, (sw as isize) - 1) as usize;
        let mut ext_sum = 0u32;
        let mut ey = ry0;
        while ey < ry1 {
            let py_c = (py0 + ey).min(sh - 1);
            ext_sum += luma[py_c * sw + ex_clamped] as u32;
            ey += 1;
        }
        ext6[k] = (ext_sum as f32) / (5.0 * 255.0);
        k += 1;
    }

    // 2x2 Sobel Structure Tensor (Jxx, Jyy, Jxy) across the 8x16 cell in square visual metric
    // (d/d_y_vis = 2 * d/d_y_px by chain rule since y_vis = 0.5 * y_px).
    // Squaring reinforces opposite flanks of thin 1-2px strokes instead of cancelling!
    let mut jxx = 0.0f32;
    let mut jyy = 0.0f32;
    let mut jxy = 0.0f32;
    let mut dy = 0usize;
    while dy < 16 {
        let off = (py0 + dy) * sw + px0;
        let mut dx = 0usize;
        while dx < 8 {
            let fx = (gx[off + dx] as f32) * (1.0 / 1020.0);
            let fy = (gy[off + dx] as f32) * (2.0 / 1020.0);
            jxx += fx * fx;
            jyy += fy * fy;
            jxy += fx * fy;
            dx += 1;
        }
        dy += 1;
    }
    let trace = jxx + jyy;
    let (norm_gx, norm_gy) = if trace > 1e-5 {
        let diff = jxx - jyy;
        let disc = (diff * diff + 4.0 * jxy * jxy).sqrt();
        let lambda1 = 0.5 * (trace + disc);
        let coherence = (disc / (trace + 1e-6)).clamp(0.0, 1.0);
        let (nx, ny) = if jxy.abs() > 1e-6 {
            if jxx >= jyy {
                (lambda1 - jyy, jxy)
            } else {
                (jxy, lambda1 - jxx)
            }
        } else if jxx >= jyy {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
        let n_len = (nx * nx + ny * ny).sqrt().max(1e-6);
        let mag = ((lambda1 / 24.0).sqrt() * coherence).clamp(0.0, 1.0);
        ((nx / n_len) * mag, (ny / n_len) * mag)
    } else {
        (0.0, 0.0)
    };

    let g_idx = atlas.quantize_edge_aware(
        &int6,
        &ext6,
        norm_gx,
        norm_gy,
        params.dir_contrast_exp,
        params.edge_orient_weight,
    );
    let ch = GlyphAtlas::glyph_char(g_idx);
    let bmp = &FONT_8X16[g_idx];

    // Partition cell RGB by actual 8x16 glyph bitmap mask for crisp foreground/background contrast!
    let mut fg_r = 0u32;
    let mut fg_g = 0u32;
    let mut fg_b = 0u32;
    let mut fg_n = 0u32;
    let mut bg_r = 0u32;
    let mut bg_g = 0u32;
    let mut bg_b = 0u32;
    let mut bg_n = 0u32;

    let mut y = 0usize;
    while y < 16 {
        let bits = bmp[y];
        let row_rgb = &rgb[(py0 + y) * sw * 3 + px0 * 3..];
        let mut x = 0usize;
        while x < 8 {
            let r = row_rgb[x * 3] as u32;
            let g = row_rgb[x * 3 + 1] as u32;
            let b = row_rgb[x * 3 + 2] as u32;
            if (bits & (0x80u8 >> x)) != 0 {
                fg_r += r;
                fg_g += g;
                fg_b += b;
                fg_n += 1;
            } else {
                bg_r += r;
                bg_g += g;
                bg_b += b;
                bg_n += 1;
            }
            x += 1;
        }
        y += 1;
    }

    let raw_bg = if bg_n > 0 {
        [
            ((bg_r + (bg_n >> 1)) / bg_n) as u8,
            ((bg_g + (bg_n >> 1)) / bg_n) as u8,
            ((bg_b + (bg_n >> 1)) / bg_n) as u8,
        ]
    } else {
        [0, 0, 0]
    };

    let fg = if fg_n > 0 {
        // Slightly boost foreground chroma/brightness so thin strokes stay luminous against dimmed bg
        let fr = (((fg_r + (fg_n >> 1)) / fg_n) * 292) >> 8;
        let fg_c = (((fg_g + (fg_n >> 1)) / fg_n) * 292) >> 8;
        let fb = (((fg_b + (fg_n >> 1)) / fg_n) * 292) >> 8;
        [fr.min(255) as u8, fg_c.min(255) as u8, fb.min(255) as u8]
    } else {
        raw_bg
    };

    let dim = params.bg_dim_scale_q8 as u32;
    let bg = [
        (((raw_bg[0] as u32) * dim) >> 8) as u8,
        (((raw_bg[1] as u32) * dim) >> 8) as u8,
        (((raw_bg[2] as u32) * dim) >> 8) as u8,
    ];

    GlyphCell {
        ch,
        fg,
        bg,
        flags: 0,
        edge_mag: max_edge,
    }
}

#[inline]
fn box_avg_rgb(rgb: &[u8], stride_px: usize, x0: usize, y0: usize, w: usize, h: usize) -> [u8; 3] {
    let mut sr = 0u32;
    let mut sg = 0u32;
    let mut sb = 0u32;
    let mut dy = 0usize;
    while dy < h {
        let base = ((y0 + dy) * stride_px + x0) * 3;
        let mut dx = 0usize;
        while dx < w {
            let i = base + dx * 3;
            sr += rgb[i] as u32;
            sg += rgb[i + 1] as u32;
            sb += rgb[i + 2] as u32;
            dx += 1;
        }
        dy += 1;
    }
    let area = (w * h) as u32;
    let half = area >> 1;
    [
        ((sr + half) / area) as u8,
        ((sg + half) / area) as u8,
        ((sb + half) / area) as u8,
    ]
}

#[inline]
fn box_max_u8(buf: &[u8], stride_px: usize, x0: usize, y0: usize, w: usize, h: usize) -> u8 {
    let mut m = 0u8;
    let mut dy = 0usize;
    while dy < h {
        let base = (y0 + dy) * stride_px + x0;
        let mut dx = 0usize;
        while dx < w {
            let v = buf[base + dx];
            if v > m {
                m = v;
            }
            dx += 1;
        }
        dy += 1;
    }
    m
}

#[inline]
fn push_u8_dec(out: &mut Vec<u8>, val: u8) {
    let entry = DEC_U8_LUT[val as usize];
    let len = entry[0] as usize;
    out.extend_from_slice(&entry[1..1 + len]);
}

#[inline]
fn rgb_manhattan(a: [u8; 3], b: [u8; 3]) -> u16 {
    (a[0].abs_diff(b[0]) as u16) + (a[1].abs_diff(b[1]) as u16) + (a[2].abs_diff(b[2]) as u16)
}

fn emit_ansi_delta_rle(
    cells: &[GlyphCell],
    cols: usize,
    rows: usize,
    rle_tol: u16,
    sync_dec2026: bool,
    cursor_home: bool,
    out: &mut Vec<u8>,
) -> FrameTelemetry {
    out.clear();
    if sync_dec2026 {
        out.extend_from_slice(b"\x1b[?2026h");
    }
    if cursor_home {
        out.extend_from_slice(b"\x1b[H");
    }

    let mut fg_emits = 0u32;
    let mut bg_emits = 0u32;
    let mut naive_bytes = if sync_dec2026 { 16usize } else { 0usize };
    let mut utf8_tmp = [0u8; 4];

    let mut r = 0usize;
    while r < rows {
        let mut have_fg = false;
        let mut have_bg = false;
        let mut cur_fg = [0u8; 3];
        let mut cur_bg = [0u8; 3];

        let mut c = 0usize;
        while c < cols {
            let cell = cells[r * cols + c];
            let ch_bytes = cell.ch.encode_utf8(&mut utf8_tmp).as_bytes();
            naive_bytes += 38 + ch_bytes.len();

            // Space requires only background update!
            let need_fg = cell.ch != ' ' && (!have_fg || rgb_manhattan(cell.fg, cur_fg) > rle_tol);
            let need_bg = !have_bg || rgb_manhattan(cell.bg, cur_bg) > rle_tol;

            if need_fg && need_bg {
                out.extend_from_slice(b"\x1b[38;2;");
                push_u8_dec(out, cell.fg[0]);
                out.push(b';');
                push_u8_dec(out, cell.fg[1]);
                out.push(b';');
                push_u8_dec(out, cell.fg[2]);
                out.extend_from_slice(b";48;2;");
                push_u8_dec(out, cell.bg[0]);
                out.push(b';');
                push_u8_dec(out, cell.bg[1]);
                out.push(b';');
                push_u8_dec(out, cell.bg[2]);
                out.push(b'm');
                cur_fg = cell.fg;
                cur_bg = cell.bg;
                have_fg = true;
                have_bg = true;
                fg_emits += 1;
                bg_emits += 1;
            } else if need_fg {
                out.extend_from_slice(b"\x1b[38;2;");
                push_u8_dec(out, cell.fg[0]);
                out.push(b';');
                push_u8_dec(out, cell.fg[1]);
                out.push(b';');
                push_u8_dec(out, cell.fg[2]);
                out.push(b'm');
                cur_fg = cell.fg;
                have_fg = true;
                fg_emits += 1;
            } else if need_bg {
                out.extend_from_slice(b"\x1b[48;2;");
                push_u8_dec(out, cell.bg[0]);
                out.push(b';');
                push_u8_dec(out, cell.bg[1]);
                out.push(b';');
                push_u8_dec(out, cell.bg[2]);
                out.push(b'm');
                cur_bg = cell.bg;
                have_bg = true;
                bg_emits += 1;
            }

            out.extend_from_slice(ch_bytes);
            c += 1;
        }
        out.extend_from_slice(b"\x1b[0m\r\n");
        naive_bytes += 6;
        r += 1;
    }

    if sync_dec2026 {
        out.extend_from_slice(b"\x1b[?2026l");
    }

    let actual = out.len().max(1);
    FrameTelemetry {
        cols: cols as u32,
        rows: rows as u32,
        ansi_bytes: out.len(),
        naive_ansi_bytes: naive_bytes,
        sgr_fg_emits: fg_emits,
        sgr_bg_emits: bg_emits,
        compression_ratio: (naive_bytes as f32) / (actual as f32),
    }
}

#[inline]
fn draw_glyph_cell_into_band(
    cell: &GlyphCell,
    band: &mut [u8],
    y_off: usize,
    x_off: usize,
    scale: usize,
    row_stride: usize,
) {
    let ch_u32 = cell.ch as u32;
    let cw = 8 * scale;
    let ch_px = 16 * scale;

    // 1) ASCII 0x20..=0x7E
    if ch_u32 >= 0x20 && ch_u32 <= 0x7E {
        let bmp = &FONT_8X16[(ch_u32 - 0x20) as usize];
        let mut py = 0usize;
        while py < ch_px {
            let fy = py / scale;
            let row_bits = bmp[fy];
            let base_row = (y_off + py) * row_stride + x_off * 3;
            let mut px = 0usize;
            while px < cw {
                let fx = px / scale;
                let lit = (row_bits & (0x80u8 >> fx)) != 0;
                let c = if lit { cell.fg } else { cell.bg };
                let o = base_row + px * 3;
                band[o] = c[0];
                band[o + 1] = c[1];
                band[o + 2] = c[2];
                px += 1;
            }
            py += 1;
        }
        return;
    }

    // 2) ISO Braille U+2800..=U+28FF -> Render crisp anti-aliased 2x4 circular subpixel dots!
    if ch_u32 >= 0x2800 && ch_u32 <= 0x28FF {
        let mask = (ch_u32 - 0x2800) as u8;
        let sub_w = 4 * scale;
        let sub_h = 4 * scale;
        let rad_sq_max = ((sub_w * sub_w) as i32) / 4; // circle radius = 0.5 * sub_w
        let mut py = 0usize;
        while py < ch_px {
            let dy_idx = (py / sub_h).min(3);
            let ly = (py % sub_h) as i32;
            let cy_2 = (ly * 2 + 1) - (sub_h as i32);
            let base_row = (y_off + py) * row_stride + x_off * 3;
            let mut px = 0usize;
            while px < cw {
                let dx_idx = (px / sub_w).min(1);
                let lx = (px % sub_w) as i32;
                let cx_2 = (lx * 2 + 1) - (sub_w as i32);
                let dot_on = (mask & BRAILLE_DOT_BITS[dy_idx * 2 + dx_idx]) != 0;
                let c = if dot_on {
                    // Smooth circular pill dot with anti-aliased rim!
                    let d2 = cx_2 * cx_2 + cy_2 * cy_2;
                    let rim = rad_sq_max * 4;
                    if d2 <= (rim * 3) / 4 {
                        cell.fg
                    } else if d2 <= rim + 4 {
                        [
                            (((cell.fg[0] as u16) + (cell.bg[0] as u16)) >> 1) as u8,
                            (((cell.fg[1] as u16) + (cell.bg[1] as u16)) >> 1) as u8,
                            (((cell.fg[2] as u16) + (cell.bg[2] as u16)) >> 1) as u8,
                        ]
                    } else {
                        cell.bg
                    }
                } else {
                    cell.bg
                };
                let o = base_row + px * 3;
                band[o] = c[0];
                band[o + 1] = c[1];
                band[o + 2] = c[2];
                px += 1;
            }
            py += 1;
        }
        return;
    }

    // 3) Quadrant / Half-Block U+2580..=U+259F
    let mut q_mask = 0u8;
    let mut q_i = 0usize;
    while q_i < 16 {
        if QUADRANT_CHARS[q_i] == cell.ch {
            q_mask = q_i as u8;
            break;
        }
        q_i += 1;
    }
    let half_w = 4 * scale;
    let half_h = 8 * scale;
    let mut py = 0usize;
    while py < ch_px {
        let qy = if py < half_h { 0usize } else { 1usize };
        let base_row = (y_off + py) * row_stride + x_off * 3;
        let mut px = 0usize;
        while px < cw {
            let qx = if px < half_w { 0usize } else { 1usize };
            let bit = qy * 2 + qx;
            let c = if ((q_mask >> bit) & 1) != 0 {
                cell.fg
            } else {
                cell.bg
            };
            let o = base_row + px * 3;
            band[o] = c[0];
            band[o + 1] = c[1];
            band[o + 2] = c[2];
            px += 1;
        }
        py += 1;
    }
}

fn push_hex2(out: &mut String, b: u8) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push(HEX[(b >> 4) as usize] as char);
    out.push(HEX[(b & 0x0F) as usize] as char);
}

fn push_html_char(out: &mut String, ch: char) {
    match ch {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        _ => out.push(ch),
    }
}

fn push_xml_escaped(out: &mut String, s: &str) {
    for ch in s.chars() {
        push_html_char(out, ch);
    }
}
