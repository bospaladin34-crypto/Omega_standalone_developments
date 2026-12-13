// =============================================================================
// arena_render.rs - TigerStyle Zero-Alloc RenderArena, Lock-Free Scoped Tile
// Parallelism, Zero-Division DEC_U8_LUT + Delta-RLE ANSI SGR Emitter, HTML/SVG
// Exporters, and High-Resolution RGB Glyph Re-Rasterizer
// =============================================================================

use std::thread;

use crate::font_atlas::{GlyphAtlas, FONT_8X16, SUBCELL_BOUNDS_8X16};
use crate::subpixel::{
    braille_char_from_mask, quantize_braille_2x4_temporal, quantize_quadrant_2x2_temporal,
    rgb_to_luma_u8, BRAILLE_DOT_BITS, QUADRANT_CHARS,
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

    #[inline]
    pub fn mode_id(self) -> u32 {
        match self {
            GlyphMode::EdgeAscii => 0,
            GlyphMode::Braille2x4 => 1,
            GlyphMode::Quadrant2x2 => 2,
            GlyphMode::HalfBlock1x2 => 3,
            GlyphMode::HybridBrailleEdge => 4,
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
    pub temporal_hysteresis: bool,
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
            temporal_hysteresis: true,
            ansi_rle_tol: 4,     // lossless-looking perceptual RGB delta RLE
            sync_output_dec2026: true,
            cursor_home: true,
            worker_threads: 0,   // 0 = auto-detect logical cores (clamped 1..16)
        }
    }
}

/// Post-quantizer Cell-Native HUD Typography Descriptor (`0` heap allocations).
/// Renders razor-sharp UTF-8 characters directly into the `GlyphCell` grid *after*
/// subpixel quantization, eliminating `edge-ascii` / `braille-2x4` text garbling.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HudBannerSpec {
    pub bytes: [u8; 32],
    pub len: u8,
    pub fg_rgb: [u8; 3],
    pub border_rgb: [u8; 3],
    pub pill_tint_rgb: [u8; 3],
    pub giant_mosaic: bool,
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
    pub prev_cells: Vec<GlyphCell>,
    pub prev_sub4_luma: Vec<[u8; 4]>,
    pub cur_sub4_luma: Vec<[u8; 4]>,
    pub prev_mode: Option<GlyphMode>,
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
            prev_cells: vec![GlyphCell::default(); cell_count],
            prev_sub4_luma: vec![[0u8; 4]; cell_count],
            cur_sub4_luma: vec![[0u8; 4]; cell_count],
            prev_mode: None,
            ansi_buf: Vec::with_capacity(worst_ansi),
            raster_rgb: vec![0u8; raster_bytes],
        }
    }

    #[inline]
    pub fn reset_temporal_history(&mut self) {
        self.prev_mode = None;
    }

    /// Finalizes pre-populated `self.cells` (e.g., unpacked directly from RTX 3050 Pass-2
    /// `cell_stg_buf` DMA with 0 intermediate allocations) by overlaying crisp Cell-Native
    /// HUD typography (`[  O M E G A  ]` / `poster: OMEGA`) and emitting zero-alloc Delta-RLE ANSI.
    pub fn finalize_cells_in_place_with_hud(
        &mut self,
        params: &RenderParams,
        hud: Option<&HudBannerSpec>,
    ) -> FrameTelemetry {
        let cols = self.max_cols;
        let rows = self.max_rows;
        let ansi_cap_before = self.ansi_buf.capacity();
        if let Some(h) = hud {
            overlay_hud_banner_on_cells(&mut self.cells, cols, rows, params.mode, h);
        }
        let tel = emit_ansi_delta_rle(
            &self.cells,
            cols,
            rows,
            params.ansi_rle_tol,
            params.sync_output_dec2026,
            params.cursor_home,
            &mut self.ansi_buf,
        );
        assert_eq!(self.ansi_buf.capacity(), ansi_cap_before);
        tel
    }

    pub fn adopt_gpu_cells_and_emit(
        &mut self,
        gpu_cells: &[GlyphCell],
        params: &RenderParams,
        hud: Option<&HudBannerSpec>,
    ) -> FrameTelemetry {
        let n = self.max_cols * self.max_rows;
        assert!(gpu_cells.len() >= n);
        self.cells[..n].copy_from_slice(&gpu_cells[..n]);
        self.finalize_cells_in_place_with_hud(params, hud)
    }

    pub fn quantize_and_emit(
        &mut self,
        atlas: &GlyphAtlas,
        src_rgb: &[u8],
        src_w: usize,
        src_h: usize,
        params: &RenderParams,
    ) -> FrameTelemetry {
        self.quantize_and_emit_with_hud(atlas, src_rgb, src_w, src_h, params, None)
    }

    pub fn quantize_and_emit_with_hud(
        &mut self,
        atlas: &GlyphAtlas,
        src_rgb: &[u8],
        src_w: usize,
        src_h: usize,
        params: &RenderParams,
        hud: Option<&HudBannerSpec>,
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

        let use_temporal = params.temporal_hysteresis && self.prev_mode == Some(params.mode);
        let temporal_ref = if use_temporal {
            Some((self.prev_cells.as_slice(), self.prev_sub4_luma.as_slice()))
        } else {
            None
        };

        // Stage 3: Per-row cell quantization + Temporal Glyph Hysteresis (0 heap allocs)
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
            temporal_ref,
            &mut self.cur_sub4_luma,
            &mut self.cells,
            cell_workers,
        );

        // Snapshot pre-HUD scene cells into zero-alloc temporal history so moving/changing
        // 2D caption text never contaminates 3D background hysteresis!
        if params.temporal_hysteresis {
            self.prev_cells.copy_from_slice(&self.cells);
            std::mem::swap(&mut self.prev_sub4_luma, &mut self.cur_sub4_luma);
            self.prev_mode = Some(params.mode);
        } else {
            self.prev_mode = None;
        }

        // Stage 3.5: Post-quantizer Cell-Native HUD Typography Overlay (zero quantizer garbling!)
        if let Some(h) = hud {
            overlay_hud_banner_on_cells(&mut self.cells, cols, rows, params.mode, h);
        }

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
        self.rasterize_cells_to_rgb_with_workers(scale, 0)
    }

    pub fn rasterize_cells_to_rgb_with_workers(
        &mut self,
        scale: usize,
        worker_threads: usize,
    ) -> (&[u8], usize, usize) {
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

        let workers = resolve_worker_count(worker_threads, rows);
        if workers == 1 {
            for cell_y in 0..rows {
                for cell_x in 0..cols {
                    let cell = cells_ref[cell_y * cols + cell_x];
                    draw_glyph_cell_into_band(
                        &cell,
                        out_slice,
                        cell_y * ch,
                        cell_x * cw,
                        sc,
                        row_stride,
                    );
                }
            }
            return (&self.raster_rgb[..needed], out_w, out_h);
        }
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

#[inline(always)]
fn sample_cell_sub4_luma(rgb: &[u8], luma: &[u8], have_luma: bool, sw: usize, px0: usize, py0: usize) -> [u8; 4] {
    if have_luma {
        let mut q = [0u32; 4];
        let mut dy = 0usize;
        while dy < 8 {
            let r_top = &luma[(py0 + dy) * sw + px0..(py0 + dy) * sw + px0 + 8];
            let r_bot = &luma[(py0 + 8 + dy) * sw + px0..(py0 + 8 + dy) * sw + px0 + 8];
            q[0] += (r_top[0] as u32) + (r_top[1] as u32) + (r_top[2] as u32) + (r_top[3] as u32);
            q[1] += (r_top[4] as u32) + (r_top[5] as u32) + (r_top[6] as u32) + (r_top[7] as u32);
            q[2] += (r_bot[0] as u32) + (r_bot[1] as u32) + (r_bot[2] as u32) + (r_bot[3] as u32);
            q[3] += (r_bot[4] as u32) + (r_bot[5] as u32) + (r_bot[6] as u32) + (r_bot[7] as u32);
            dy += 1;
        }
        [
            ((q[0] + 16) >> 5) as u8,
            ((q[1] + 16) >> 5) as u8,
            ((q[2] + 16) >> 5) as u8,
            ((q[3] + 16) >> 5) as u8,
        ]
    } else {
        let tl = box_avg_rgb(rgb, sw, px0, py0, 4, 8);
        let tr = box_avg_rgb(rgb, sw, px0 + 4, py0, 4, 8);
        let bl = box_avg_rgb(rgb, sw, px0, py0 + 8, 4, 8);
        let br = box_avg_rgb(rgb, sw, px0 + 4, py0 + 8, 4, 8);
        [
            rgb_to_luma_u8(tl[0], tl[1], tl[2]),
            rgb_to_luma_u8(tr[0], tr[1], tr[2]),
            rgb_to_luma_u8(bl[0], bl[1], bl[2]),
            rgb_to_luma_u8(br[0], br[1], br[2]),
        ]
    }
}

#[inline(always)]
fn snap_rgb_deadzone(cur: [u8; 3], prev: [u8; 3], tol: u8) -> [u8; 3] {
    if cur[0].abs_diff(prev[0]) <= tol
        && cur[1].abs_diff(prev[1]) <= tol
        && cur[2].abs_diff(prev[2]) <= tol
    {
        prev
    } else {
        cur
    }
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
    temporal_ref: Option<(&[GlyphCell], &[[u8; 4]])>,
    cur_sub4_out: &mut [[u8; 4]],
    cells: &mut [GlyphCell],
    workers: usize,
) {
    let have_luma = matches!(
        params.mode,
        GlyphMode::EdgeAscii | GlyphMode::Braille2x4 | GlyphMode::HybridBrailleEdge
    );
    if workers <= 1 {
        if params.mode == GlyphMode::HalfBlock1x2 {
            let row_bytes = sw * 3;
            for cy in 0..rows {
                let py0 = cy * 16;
                let row_off = cy * cols;
                let cell_row = &mut cells[row_off..row_off + cols];
                let sub4_row = &mut cur_sub4_out[row_off..row_off + cols];
                for cx in 0..cols {
                    let px_b = cx * 24;
                    let mut tr = 0u32;
                    let mut tg = 0u32;
                    let mut tb = 0u32;
                    let mut br = 0u32;
                    let mut bg = 0u32;
                    let mut bb = 0u32;
                    for dy in 0..8usize {
                        let rt = &rgb[(py0 + dy) * row_bytes + px_b..(py0 + dy) * row_bytes + px_b + 24];
                        let rb = &rgb[(py0 + 8 + dy) * row_bytes + px_b..(py0 + 8 + dy) * row_bytes + px_b + 24];
                        let mut k = 0usize;
                        while k < 24 {
                            tr += rt[k] as u32;
                            tg += rt[k + 1] as u32;
                            tb += rt[k + 2] as u32;
                            br += rb[k] as u32;
                            bg += rb[k + 1] as u32;
                            bb += rb[k + 2] as u32;
                            k += 3;
                        }
                    }
                    let mut fg_c = [((tr + 32) >> 6) as u8, ((tg + 32) >> 6) as u8, ((tb + 32) >> 6) as u8];
                    let mut bg_c = [((br + 32) >> 6) as u8, ((bg + 32) >> 6) as u8, ((bb + 32) >> 6) as u8];
                    let lt = rgb_to_luma_u8(fg_c[0], fg_c[1], fg_c[2]);
                    let lb = rgb_to_luma_u8(bg_c[0], bg_c[1], bg_c[2]);
                    sub4_row[cx] = [lt, lt, lb, lb];
                    if let Some((p_cells, _)) = temporal_ref {
                        let pc = p_cells[row_off + cx];
                        if pc.ch == '\u{2580}' {
                            fg_c = snap_rgb_deadzone(fg_c, pc.fg, 2);
                            bg_c = snap_rgb_deadzone(bg_c, pc.bg, 2);
                        }
                    }
                    cell_row[cx] = GlyphCell {
                        ch: '\u{2580}',
                        fg: fg_c,
                        bg: bg_c,
                        flags: 1,
                        edge_mag: 0,
                    };
                }
            }
            return;
        }
        let mut cy = 0usize;
        while cy < rows {
            let mut cx = 0usize;
            while cx < cols {
                let idx = cy * cols + cx;
                let prev_pair = temporal_ref.map(|(pc, pq)| (pc[idx], pq[idx]));
                let (cell, sq) = quantize_single_cell(
                    atlas,
                    rgb,
                    luma,
                    have_luma,
                    gx,
                    gy,
                    gmag,
                    sw,
                    sh,
                    cx,
                    cy,
                    params,
                    prev_pair,
                );
                cells[idx] = cell;
                cur_sub4_out[idx] = sq;
                cx += 1;
            }
            cy += 1;
        }
        return;
    }
    let rows_per = (rows + workers - 1) / workers;
    thread::scope(|scope| {
        let mut rem_cells = cells;
        let mut rem_sub4 = cur_sub4_out;
        let mut r0 = 0usize;
        while r0 < rows && !rem_cells.is_empty() {
            let cnt = (rows - r0).min(rows_per);
            let (band_cells, rest_cells) = rem_cells.split_at_mut(cnt * cols);
            let (band_sub4, rest_sub4) = rem_sub4.split_at_mut(cnt * cols);
            rem_cells = rest_cells;
            rem_sub4 = rest_sub4;
            let start_row = r0;
            let p_copy = *params;
            scope.spawn(move || {
                let mut lr = 0usize;
                while lr < cnt {
                    let cy = start_row + lr;
                    let mut cx = 0usize;
                    while cx < cols {
                        let g_idx = cy * cols + cx;
                        let prev_pair = temporal_ref.map(|(pc, pq)| (pc[g_idx], pq[g_idx]));
                        let (cell, sq) = quantize_single_cell(
                            atlas,
                            rgb,
                            luma,
                            have_luma,
                            gx,
                            gy,
                            gmag,
                            sw,
                            sh,
                            cx,
                            cy,
                            &p_copy,
                            prev_pair,
                        );
                        band_cells[lr * cols + cx] = cell;
                        band_sub4[lr * cols + cx] = sq;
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
    have_luma: bool,
    gx: &[i16],
    gy: &[i16],
    gmag: &[u8],
    sw: usize,
    sh: usize,
    cx: usize,
    cy: usize,
    params: &RenderParams,
    prev_pair: Option<(GlyphCell, [u8; 4])>,
) -> (GlyphCell, [u8; 4]) {
    let px0 = cx * 8;
    let py0 = cy * 16;
    let sub4 = sample_cell_sub4_luma(rgb, luma, have_luma, sw, px0, py0);

    let (sticky_prev_cell, max_q_diff) = match prev_pair {
        Some((pc, pq)) => {
            let d0 = sub4[0].abs_diff(pq[0]);
            let d1 = sub4[1].abs_diff(pq[1]);
            let d2 = sub4[2].abs_diff(pq[2]);
            let d3 = sub4[3].abs_diff(pq[3]);
            let md = d0.max(d1).max(d2).max(d3);
            if md <= 12 {
                (Some(pc), md)
            } else {
                (None, md)
            }
        }
        None => (None, 255u8),
    };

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
            // Apply subtle +/-4 edge hysteresis band around 54/22 so hybrid cells don't chatter
            // between Braille2x4 and Quadrant2x2 on borderline silhouettes!
            let was_braille = sticky_prev_cell.map(|c| c.flags == 3).unwrap_or(false);
            let was_quad = sticky_prev_cell.map(|c| c.flags == 2).unwrap_or(false);
            let hi_mx = if was_braille { 50 } else if was_quad { 58 } else { 54 };
            let hi_mn = if was_braille { 20 } else if was_quad { 24 } else { 22 };
            if max_edge >= hi_mx || mean_edge >= hi_mn {
                GlyphMode::Braille2x4
            } else {
                GlyphMode::Quadrant2x2
            }
        }
        other => other,
    };

    let mut out_cell = match effective_mode {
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
            let prev_ch = sticky_prev_cell.and_then(|c| if c.flags == 2 { Some(c.ch) } else { None });
            let (ch, fg, bg) = quantize_quadrant_2x2_temporal(&q_rgb, prev_ch);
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
            let prev_ch = sticky_prev_cell.and_then(|c| if c.flags == 3 && max_q_diff <= 7 { Some(c.ch) } else { None });
            let (ch, fg, bg, em) = quantize_braille_2x4_temporal(
                &sub_rgb,
                &sub_grd,
                params.dither_enable,
                cx,
                cy,
                bg_q8,
                prev_ch,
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
            let prev_g = sticky_prev_cell.and_then(|c| {
                let u = c.ch as u32;
                if c.flags == 0 && u >= 0x20 && u <= 0x7E {
                    Some((u - 0x20) as usize)
                } else {
                    None
                }
            });
            quantize_edge_ascii_cell(
                atlas, rgb, luma, gx, gy, sw, sh, px0, py0, max_edge, params, prev_g,
            )
        }
    };

    // Perceptual 3-LSB RGB lock on unchanged low-motion cells: eliminates 1-LSB background
    // byte drift so APNG dirty-rect delta encoding skips static space/sky regions completely!
    if let Some(pc) = sticky_prev_cell {
        if out_cell.ch == pc.ch && max_q_diff <= 6 {
            out_cell.fg = snap_rgb_deadzone(out_cell.fg, pc.fg, 3);
            out_cell.bg = snap_rgb_deadzone(out_cell.bg, pc.bg, 3);
        }
    }

    (out_cell, sub4)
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
    prev_glyph_idx: Option<usize>,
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

    let g_idx = atlas.quantize_edge_aware_temporal(
        &int6,
        &ext6,
        norm_gx,
        norm_gy,
        params.dir_contrast_exp,
        params.edge_orient_weight,
        prev_glyph_idx,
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
    match w * h {
        64 => [((sr + 32) >> 6) as u8, ((sg + 32) >> 6) as u8, ((sb + 32) >> 6) as u8],
        32 => [((sr + 16) >> 5) as u8, ((sg + 16) >> 5) as u8, ((sb + 16) >> 5) as u8],
        16 => [((sr + 8) >> 4) as u8, ((sg + 8) >> 4) as u8, ((sb + 8) >> 4) as u8],
        a => {
            let area = a as u32;
            let half = area >> 1;
            [
                ((sr + half) / area) as u8,
                ((sg + half) / area) as u8,
                ((sb + half) / area) as u8,
            ]
        }
    }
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

#[inline(always)]
fn write_u8_dec_buf(dst: &mut [u8; 48], pos: &mut usize, val: u8) {
    let e = DEC_U8_LUT[val as usize];
    let p = *pos;
    dst[p] = e[1];
    dst[p + 1] = e[2];
    dst[p + 2] = e[3];
    *pos = p + (e[0] as usize);
}

#[inline(always)]
fn rgb_manhattan(a: [u8; 3], b: [u8; 3]) -> u16 {
    let dr = if a[0] >= b[0] { a[0] - b[0] } else { b[0] - a[0] };
    let dg = if a[1] >= b[1] { a[1] - b[1] } else { b[1] - a[1] };
    let db = if a[2] >= b[2] { a[2] - b[2] } else { b[2] - a[2] };
    (dr as u16) + (dg as u16) + (db as u16)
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
    let mut scratch = [0u8; 48];

    for r in 0..rows {
        let mut have_fg = false;
        let mut have_bg = false;
        let mut cur_fg = [0u8; 3];
        let mut cur_bg = [0u8; 3];
        let row_cells = &cells[r * cols..(r + 1) * cols];

        for cell in row_cells {
            let mut n = 0usize;
            let need_fg = cell.ch != ' ' && (!have_fg || rgb_manhattan(cell.fg, cur_fg) > rle_tol);
            let need_bg = !have_bg || rgb_manhattan(cell.bg, cur_bg) > rle_tol;

            if need_fg && need_bg {
                scratch[0..7].copy_from_slice(b"\x1b[38;2;");
                n = 7;
                write_u8_dec_buf(&mut scratch, &mut n, cell.fg[0]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.fg[1]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.fg[2]);
                scratch[n..n + 6].copy_from_slice(b";48;2;");
                n += 6;
                write_u8_dec_buf(&mut scratch, &mut n, cell.bg[0]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.bg[1]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.bg[2]);
                scratch[n] = b'm';
                n += 1;
                cur_fg = cell.fg;
                cur_bg = cell.bg;
                have_fg = true;
                have_bg = true;
                fg_emits += 1;
                bg_emits += 1;
            } else if need_fg {
                scratch[0..7].copy_from_slice(b"\x1b[38;2;");
                n = 7;
                write_u8_dec_buf(&mut scratch, &mut n, cell.fg[0]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.fg[1]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.fg[2]);
                scratch[n] = b'm';
                n += 1;
                cur_fg = cell.fg;
                have_fg = true;
                fg_emits += 1;
            } else if need_bg {
                scratch[0..7].copy_from_slice(b"\x1b[48;2;");
                n = 7;
                write_u8_dec_buf(&mut scratch, &mut n, cell.bg[0]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.bg[1]);
                scratch[n] = b';';
                n += 1;
                write_u8_dec_buf(&mut scratch, &mut n, cell.bg[2]);
                scratch[n] = b'm';
                n += 1;
                cur_bg = cell.bg;
                have_bg = true;
                bg_emits += 1;
            }

            let u = cell.ch as u32;
            let ch_len = if u < 0x80 {
                scratch[n] = u as u8;
                1
            } else if u == 0x2580 {
                scratch[n] = 0xE2;
                scratch[n + 1] = 0x96;
                scratch[n + 2] = 0x80;
                3
            } else {
                cell.ch.encode_utf8(&mut scratch[n..n + 4]).len()
            };
            n += ch_len;
            naive_bytes += 38 + ch_len;
            out.extend_from_slice(&scratch[..n]);
        }
        out.extend_from_slice(b"\x1b[0m\r\n");
        naive_bytes += 6;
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

pub const APNG_TRNS_KEY_RGB: [u8; 3] = [1, 2, 3];

#[inline(always)]
fn sanitize_not_trns_key(c: [u8; 3]) -> [u8; 3] {
    if c == APNG_TRNS_KEY_RGB {
        [1, 2, 4]
    } else {
        c
    }
}

#[inline]
fn draw_glyph_cell_into_band(
    cell_in: &GlyphCell,
    band: &mut [u8],
    y_off: usize,
    x_off: usize,
    scale: usize,
    row_stride: usize,
) {
    let mut sanitized = *cell_in;
    sanitized.fg = sanitize_not_trns_key(sanitized.fg);
    sanitized.bg = sanitize_not_trns_key(sanitized.bg);
    let cell = &sanitized;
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

/// Computes exact cell-grid dirty bounding rectangle `(min_cx, min_cy, sub_cols, sub_rows)`
/// between consecutive frames in `< 4 microseconds` (`None` if 100% of cells match).
pub fn diff_cell_dirty_rect(
    prev_cells: &[GlyphCell],
    cur_cells: &[GlyphCell],
    cols: usize,
    rows: usize,
) -> Option<(usize, usize, usize, usize)> {
    assert!(prev_cells.len() >= cols * rows && cur_cells.len() >= cols * rows);
    let mut min_x = cols;
    let mut min_y = rows;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let mut any = false;

    let mut cy = 0usize;
    while cy < rows {
        let base = cy * cols;
        let pr = &prev_cells[base..base + cols];
        let cr = &cur_cells[base..base + cols];
        if pr != cr {
            if cy < min_y {
                min_y = cy;
            }
            max_y = cy;
            let mut cx = 0usize;
            while cx < cols {
                if pr[cx] != cr[cx] {
                    if cx < min_x {
                        min_x = cx;
                    }
                    if cx > max_x {
                        max_x = cx;
                    }
                    any = true;
                }
                cx += 1;
            }
        }
        cy += 1;
    }

    if any {
        Some((min_x, min_y, max_x - min_x + 1, max_y - min_y + 1))
    } else {
        None
    }
}

/// Rasterizes an arbitrary cell sub-rectangle `(x_cell, y_cell, sub_cols, sub_rows)`
/// directly into a tightly packed RGB24 pixel slice (`(sub_cols*8*scale) x (sub_rows*16*scale) x 3`).
/// Rasterizes a dirty cell sub-rectangle for W3C APNG `APNG_BLEND_OP_OVER` + `tRNS([1, 2, 3])`:
/// every interior cell matching `prev_cells` is filled with flat `APNG_TRNS_KEY_RGB` (`0` stroke
/// entropy -> `172:1` LZ77 collapse!) while changed cells render crisp glyphs.
pub fn rasterize_cell_subrect_delta_over_to_rgb(
    prev_cells: &[GlyphCell],
    cur_cells: &[GlyphCell],
    cols: usize,
    x_cell: usize,
    y_cell: usize,
    sub_cols: usize,
    sub_rows: usize,
    scale: usize,
    dst_rgb: &mut [u8],
) -> (usize, usize) {
    let sc = scale.clamp(1, 4);
    let cw = 8 * sc;
    let ch = 16 * sc;
    let out_w = sub_cols * cw;
    let out_h = sub_rows * ch;
    let row_stride = out_w * 3;
    assert!(dst_rgb.len() >= out_w * out_h * 3);

    let mut ly = 0usize;
    while ly < sub_rows {
        let gy = y_cell + ly;
        let mut lx = 0usize;
        while lx < sub_cols {
            let gx = x_cell + lx;
            let idx = gy * cols + gx;
            if cur_cells[idx] == prev_cells[idx] {
                let y0 = ly * ch;
                let x0_b = lx * cw * 3;
                let mut py = 0usize;
                while py < ch {
                    let row = &mut dst_rgb[(y0 + py) * row_stride + x0_b..(y0 + py) * row_stride + x0_b + cw * 3];
                    let mut p = 0usize;
                    while p < cw * 3 {
                        row[p] = APNG_TRNS_KEY_RGB[0];
                        row[p + 1] = APNG_TRNS_KEY_RGB[1];
                        row[p + 2] = APNG_TRNS_KEY_RGB[2];
                        p += 3;
                    }
                    py += 1;
                }
            } else {
                draw_glyph_cell_into_band(&cur_cells[idx], dst_rgb, ly * ch, lx * cw, sc, row_stride);
            }
            lx += 1;
        }
        ly += 1;
    }
    (out_w, out_h)
}

pub fn rasterize_cell_subrect_to_rgb(
    cells: &[GlyphCell],
    cols: usize,
    x_cell: usize,
    y_cell: usize,
    sub_cols: usize,
    sub_rows: usize,
    scale: usize,
    dst_rgb: &mut [u8],
) -> (usize, usize) {
    let sc = scale.clamp(1, 4);
    let cw = 8 * sc;
    let ch = 16 * sc;
    let out_w = sub_cols * cw;
    let out_h = sub_rows * ch;
    let row_stride = out_w * 3;
    assert!(dst_rgb.len() >= out_w * out_h * 3);

    let mut ly = 0usize;
    while ly < sub_rows {
        let gy = y_cell + ly;
        let mut lx = 0usize;
        while lx < sub_cols {
            let gx = x_cell + lx;
            let cell = cells[gy * cols + gx];
            draw_glyph_cell_into_band(&cell, dst_rgb, ly * ch, lx * cw, sc, row_stride);
            lx += 1;
        }
        ly += 1;
    }
    (out_w, out_h)
}

/// Post-quantizer Cell-Native HUD Typography Compositor (`0` heap allocations):
///   - Default (`giant_mosaic == false`): Smoked-glass cinema HUD pill with exact literal
///     7-bit ASCII characters (`[  O M E G A  ]` or `[ YOUR CAPTION ]`), readable in every
///     mode (`edge-ascii`, `braille-2x4`, `quadrant-2x2`, `halfblock-1x2`, `hybrid-edge`).
///   - Poster (`giant_mosaic == true`): Direct 4x4-cell `FONT_8X16` super-banner (`8x16`
///     exact Braille dots, `8x8` Quadrant mosaic, or crisp `#`/`@` ASCII blocks) when grid fits.
pub fn overlay_hud_banner_on_cells(
    cells: &mut [GlyphCell],
    cols: usize,
    rows: usize,
    mode: GlyphMode,
    hud: &HudBannerSpec,
) {
    let raw_n = (hud.len as usize).min(32);
    if raw_n == 0 || cols < 6 || rows < 4 || cells.len() < cols * rows {
        return;
    }
    let mut s0 = 0usize;
    let mut s1 = raw_n;
    while s0 < s1 && hud.bytes[s0] == b' ' {
        s0 += 1;
    }
    while s1 > s0 && hud.bytes[s1 - 1] == b' ' {
        s1 -= 1;
    }
    let text = &hud.bytes[s0..s1];
    let n = text.len();
    if n == 0 {
        return;
    }

    // Optional 4x4-cell Poster Super-Banner when user requested `poster:` / `giant:` / `big:`
    if hud.giant_mosaic && cols >= n * 5 + 4 && rows >= 12 {
        let banner_cols = n * 5 - 1;
        let banner_rows = 4usize;
        let x0 = (cols - banner_cols) / 2;
        let y0 = ((rows * 76) / 100).clamp(1, rows.saturating_sub(banner_rows + 1));

        // Smoked-glass backdrop pad (+1 cell margin around the 4x4 letters)
        let pad_x0 = x0.saturating_sub(2);
        let pad_x1 = (x0 + banner_cols + 2).min(cols);
        let pad_y0 = y0.saturating_sub(1);
        let pad_y1 = (y0 + banner_rows + 1).min(rows);
        for py in pad_y0..pad_y1 {
            for px in pad_x0..pad_x1 {
                let c = &mut cells[py * cols + px];
                c.bg = [
                    (((c.bg[0] as u32) * 58 + (hud.pill_tint_rgb[0] as u32) * 198) >> 8) as u8,
                    (((c.bg[1] as u32) * 58 + (hud.pill_tint_rgb[1] as u32) * 198) >> 8) as u8,
                    (((c.bg[2] as u32) * 58 + (hud.pill_tint_rgb[2] as u32) * 198) >> 8) as u8,
                ];
                c.fg = c.bg;
                c.ch = ' ';
            }
        }

        const ASCII_DENS: [char; 5] = [' ', ':', '+', '#', '@'];
        for (ci, &ascii_raw) in text.iter().enumerate() {
            let ascii = ascii_raw.clamp(0x20, 0x7E);
            let glyph = &FONT_8X16[(ascii - 0x20) as usize];
            let base_x = x0 + ci * 5;
            for ly in 0..4usize {
                for lx in 0..4usize {
                    let fx0 = lx * 2;
                    let fy0 = ly * 4;
                    let dst = &mut cells[(y0 + ly) * cols + (base_x + lx)];
                    match mode {
                        GlyphMode::Braille2x4 | GlyphMode::HybridBrailleEdge => {
                            let mut bmask = 0u8;
                            for dy in 0..4usize {
                                let grow = glyph[fy0 + dy];
                                for dx in 0..2usize {
                                    if (grow & (0x80u8 >> (fx0 + dx))) != 0 {
                                        bmask |= BRAILLE_DOT_BITS[dy * 2 + dx];
                                    }
                                }
                            }
                            if bmask != 0 {
                                dst.ch = braille_char_from_mask(bmask);
                                dst.fg = hud.fg_rgb;
                                dst.flags = 0x83;
                            }
                        }
                        GlyphMode::Quadrant2x2 | GlyphMode::HalfBlock1x2 => {
                            let tl = ((glyph[fy0] | glyph[fy0 + 1]) & (0x80u8 >> fx0)) != 0;
                            let tr = ((glyph[fy0] | glyph[fy0 + 1]) & (0x80u8 >> (fx0 + 1))) != 0;
                            let bl = ((glyph[fy0 + 2] | glyph[fy0 + 3]) & (0x80u8 >> fx0)) != 0;
                            let br = ((glyph[fy0 + 2] | glyph[fy0 + 3]) & (0x80u8 >> (fx0 + 1))) != 0;
                            if mode == GlyphMode::HalfBlock1x2 {
                                let top_on = tl || tr;
                                let bot_on = bl || br;
                                if top_on && bot_on {
                                    dst.ch = '\u{2580}';
                                    dst.fg = hud.fg_rgb;
                                    dst.bg = hud.fg_rgb;
                                } else if top_on {
                                    dst.ch = '\u{2580}';
                                    dst.fg = hud.fg_rgb;
                                } else if bot_on {
                                    dst.ch = '\u{2580}';
                                    let glass = dst.bg;
                                    dst.fg = glass;
                                    dst.bg = hud.fg_rgb;
                                }
                                dst.flags = 0x81;
                            } else {
                                let qm = (tl as usize)
                                    | ((tr as usize) << 1)
                                    | ((bl as usize) << 2)
                                    | ((br as usize) << 3);
                                if qm != 0 {
                                    dst.ch = QUADRANT_CHARS[qm];
                                    dst.fg = hud.fg_rgb;
                                    dst.flags = 0x82;
                                }
                            }
                        }
                        GlyphMode::EdgeAscii => {
                            let mut lit = 0usize;
                            for dy in 0..4usize {
                                let grow = glyph[fy0 + dy];
                                for dx in 0..2usize {
                                    if (grow & (0x80u8 >> (fx0 + dx))) != 0 {
                                        lit += 1;
                                    }
                                }
                            }
                            if lit > 0 {
                                dst.ch = ASCII_DENS[((lit + 1) / 2).min(4)];
                                dst.fg = hud.fg_rgb;
                                dst.flags = 0x80;
                            }
                        }
                    }
                }
            }
        }
        return;
    }

    // Default 1x Cinema Smoked-Glass Pill (100% crisp native UTF-8 / 7-bit ASCII characters!)
    let mut pill = [b' '; 76];
    let wide_track = n >= 2 && n <= 10 && cols >= n * 2 + 10 && !text.contains(&b' ');
    let pill_len = if wide_track {
        // "[  O M E G A  ]" -> len = 2*n + 5
        let mut p = 0usize;
        pill[p] = b'[';
        p += 1;
        pill[p] = b' ';
        p += 1;
        pill[p] = b' ';
        p += 1;
        for (i, &b) in text.iter().enumerate() {
            pill[p] = b.clamp(0x20, 0x7E);
            p += 1;
            if i + 1 < n {
                pill[p] = b' ';
                p += 1;
            }
        }
        pill[p] = b' ';
        p += 1;
        pill[p] = b' ';
        p += 1;
        pill[p] = b']';
        p + 1
    } else if cols >= n + 6 {
        // "[  YOUR CAPTION  ]" -> len = n + 6
        let mut p = 0usize;
        pill[p] = b'[';
        p += 1;
        pill[p] = b' ';
        p += 1;
        pill[p] = b' ';
        p += 1;
        for &b in text {
            pill[p] = b.clamp(0x20, 0x7E);
            p += 1;
        }
        pill[p] = b' ';
        p += 1;
        pill[p] = b' ';
        p += 1;
        pill[p] = b']';
        p + 1
    } else {
        let cap = n.min(cols);
        for i in 0..cap {
            pill[i] = text[i].clamp(0x20, 0x7E);
        }
        cap
    };

    let pill_row = if rows >= 8 {
        ((rows * 84) / 100).clamp(1, rows - 2)
    } else {
        rows - 1
    };
    let x0 = (cols - pill_len) / 2;
    let framed = pill_len >= 6 && pill[0] == b'[' && pill[pill_len - 1] == b']';
    for i in 0..pill_len {
        let cx = x0 + i;
        let old_bg = cells[pill_row * cols + cx].bg;
        let glass_bg = [
            (((old_bg[0] as u32) * 44 + (hud.pill_tint_rgb[0] as u32) * 212) >> 8) as u8,
            (((old_bg[1] as u32) * 44 + (hud.pill_tint_rgb[1] as u32) * 212) >> 8) as u8,
            (((old_bg[2] as u32) * 44 + (hud.pill_tint_rgb[2] as u32) * 212) >> 8) as u8,
        ];
        let is_bracket = framed && (i == 0 || i + 1 == pill_len);
        let fg = if is_bracket { hud.border_rgb } else { hud.fg_rgb };
        cells[pill_row * cols + cx] = GlyphCell {
            ch: pill[i] as char,
            fg,
            bg: glass_bg,
            flags: 0x80,
            edge_mag: 255,
        };
    }
}
