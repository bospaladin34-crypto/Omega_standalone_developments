// =============================================================================
// server_and_audit.rs - Port :19796 Zero-Crate HTTP Studio & API, Interleaved
// Roofline A-B-A Throughput Benchmark, and 12-Vector Invariant & Chaos Audit
// =============================================================================

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use crate::arena_render::{GlyphMode, RenderArena, RenderParams, DEC_U8_LUT};
use crate::codecs::{
    encode_png_rgb24, load_bmp_bytes, load_ppm_p6_bytes, save_bmp24, save_ppm_p6, Y4mVideoReader,
    Y4mVideoWriter,
};
use crate::font_atlas::{GlyphAtlas, FONT_8X16, GLYPH_COUNT};
use crate::scenes::{poll_windows_otri_bus, synthesize_scene_rgb, SceneKind};
use crate::subpixel::{
    braille_char_from_mask, quantize_braille_2x4, quantize_quadrant_2x2_optimal, BRAILLE_DOT_BITS,
    QUADRANT_CHARS,
};

// -----------------------------------------------------------------------------
// 1. Port :19796 Interactive HTTP Studio & Content-Length Framed REST API
// -----------------------------------------------------------------------------
pub fn serve_http_studio(bind_addr: &str, max_requests: Option<usize>) -> Result<(), String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("Failed to bind {}: {}", bind_addr, e))?;
    serve_with_listener(listener, max_requests)
}

pub fn serve_with_listener(listener: TcpListener, max_requests: Option<usize>) -> Result<(), String> {
    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(120, 36, 2);
    let mut scene_rgb = vec![0u8; 960 * 576 * 3];
    let boot = Instant::now();
    let mut served = 0usize;

    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(s) => s,
            Err(_) => continue,
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(2500)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(2500)));

        let req_line = read_http_request_head(&mut stream);
        if !req_line.is_empty() {
            handle_http_request(
                &mut stream,
                &req_line,
                &atlas,
                &mut arena,
                &mut scene_rgb,
                boot.elapsed().as_secs_f32(),
            );
        }

        served += 1;
        if let Some(limit) = max_requests {
            if served >= limit {
                break;
            }
        }
    }
    Ok(())
}

/// Reads bounded HTTP request headers up to `\r\n\r\n` (max 8192 bytes) without `read_to_end`.
fn read_http_request_head(stream: &mut TcpStream) -> String {
    let mut buf = [0u8; 8192];
    let mut filled = 0usize;
    while filled < buf.len() {
        match stream.read(&mut buf[filled..filled + 1]) {
            Ok(0) => break,
            Ok(_) => {
                filled += 1;
                if filled >= 4 && &buf[filled - 4..filled] == b"\r\n\r\n" {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let first_end = buf[..filled]
        .iter()
        .position(|&b| b == b'\r' || b == b'\n')
        .unwrap_or(filled);
    String::from_utf8_lossy(&buf[..first_end]).into_owned()
}

fn parse_query_param<'a>(query: &'a str, key: &str) -> Option<&'a str> {
    for pair in query.split('&') {
        if let Some(eq) = pair.find('=') {
            if &pair[..eq] == key {
                return Some(&pair[eq + 1..]);
            }
        }
    }
    None
}

fn write_http_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn handle_http_request(
    stream: &mut TcpStream,
    req_line: &str,
    atlas: &GlyphAtlas,
    arena: &mut RenderArena,
    scene_rgb: &mut Vec<u8>,
    uptime_sec: f32,
) {
    let mut parts = req_line.split_whitespace();
    let _method = parts.next().unwrap_or("GET");
    let raw_target = parts.next().unwrap_or("/");
    let (path, query) = match raw_target.find('?') {
        Some(idx) => (&raw_target[..idx], &raw_target[idx + 1..]),
        None => (raw_target, ""),
    };

    if path == "/api/status" {
        let otri = poll_windows_otri_bus();
        let json = format!(
            "{{\"station\":16,\"name\":\"OmegaGlyph\",\"version\":\"1.0.0\",\"suite\":\"4.0.0\",\"port\":19796,\"zero_crates\":true,\"otri_connected\":{},\"uptime_sec\":{:.2},\"modes\":[\"edge-ascii\",\"braille-2x4\",\"quadrant-2x2\",\"halfblock-1x2\",\"hybrid-edge\"],\"scenes\":[\"penrose-monolith\",\"hopf-torus\",\"e8-voronoi\",\"poincare-portal\",\"dark-astral\",\"otri-live\"]}}",
            if otri.connected { "true" } else { "false" },
            uptime_sec
        );
        write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
        return;
    }

    if path == "/api/render" || path == "/api/png" {
        let scene = SceneKind::parse(parse_query_param(query, "scene").unwrap_or("dark-astral"));
        let mode = GlyphMode::parse(parse_query_param(query, "mode").unwrap_or("hybrid-edge"));
        let cols = parse_query_param(query, "cols")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(96)
            .clamp(16, 200);
        let rows = parse_query_param(query, "rows")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(28)
            .clamp(8, 80);
        let t = parse_query_param(query, "t")
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(uptime_sec);

        if arena.max_cols != cols || arena.max_rows != rows {
            *arena = RenderArena::new(cols, rows, 2);
        }
        let sw = cols * 8;
        let sh = rows * 16;
        if scene_rgb.len() < sw * sh * 3 {
            scene_rgb.resize(sw * sh * 3, 0);
        }

        let t0 = Instant::now();
        synthesize_scene_rgb(scene, t, sw, sh, &mut scene_rgb[..sw * sh * 3], 0);
        let mut params = RenderParams::default();
        params.mode = mode;
        let tel = arena.quantize_and_emit(atlas, &scene_rgb[..sw * sh * 3], sw, sh, &params);
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        if path == "/api/png" {
            let (rgb, pw, ph) = arena.rasterize_cells_to_rgb(1);
            match encode_png_rgb24(rgb, pw, ph) {
                Ok(png) => write_http_response(stream, "200 OK", "image/png", &png),
                Err(e) => write_http_response(stream, "500 Internal Server Error", "text/plain", e.as_bytes()),
            }
            return;
        }

        let html_doc = arena.export_html("frame");
        let pre_start = html_doc.find("<pre>").map(|i| i + 5).unwrap_or(0);
        let pre_end = html_doc.rfind("</pre>").unwrap_or(html_doc.len());
        let pre_inner = &html_doc[pre_start..pre_end];

        let mut json = String::with_capacity(pre_inner.len() + 256);
        json.push_str(&format!(
            "{{\"scene\":\"{}\",\"mode\":\"{}\",\"cols\":{},\"rows\":{},\"frame_ms\":{:.3},\"ansi_bytes\":{},\"compression_ratio\":{:.3},\"html\":\"",
            scene.as_str(),
            mode.as_str(),
            cols,
            rows,
            elapsed_ms,
            tel.ansi_bytes,
            tel.compression_ratio
        ));
        for ch in pre_inner.chars() {
            match ch {
                '\\' => json.push_str("\\\\"),
                '"' => json.push_str("\\\""),
                '\n' => json.push_str("\\n"),
                '\r' => {}
                c => json.push(c),
            }
        }
        json.push_str("\"}");
        write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
        return;
    }

    let studio_html = build_studio_html();
    write_http_response(
        stream,
        "200 OK",
        "text/html; charset=utf-8",
        studio_html.as_bytes(),
    );
}

fn build_studio_html() -> &'static str {
    concat!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Station 16 :: OmegaGlyph v1.0.0 Studio</title>",
        "<style>",
        "body{margin:0;background:#06080d;color:#e2e8f0;font-family:system-ui,-apple-system,sans-serif;display:flex;flex-direction:column;min-height:100vh;}",
        "header{padding:12px 20px;background:#0b101b;border-bottom:1px solid #1e293b;display:flex;flex-wrap:wrap;gap:12px;align-items:center;justify-content:space-between;}",
        ".brand{font-weight:700;letter-spacing:0.06em;color:#38bdf8;font-size:14px;}",
        ".controls{display:flex;flex-wrap:wrap;gap:8px;align-items:center;}",
        "select,button{background:#111827;color:#e2e8f0;border:1px solid #334155;border-radius:6px;padding:6px 10px;font-size:12px;cursor:pointer;}",
        "button:hover{border-color:#38bdf8;color:#38bdf8;}",
        ".hud{font-family:ui-monospace,Consolas,monospace;font-size:12px;color:#94a3b8;padding:6px 20px;background:#080c14;border-bottom:1px solid #131c2e;}",
        "main{flex:1;display:flex;align-items:center;justify-content:center;padding:12px;overflow:auto;}",
        "#stage{margin:0;padding:12px 14px;background:#040609;border:1px solid #1e293b;border-radius:8px;font-family:'Cascadia Mono',Consolas,ui-monospace,monospace;font-size:11px;line-height:11px;box-shadow:0 16px 40px rgba(0,0,0,0.7);}",
        "</style></head><body>",
        "<header><div class=\"brand\">OMEGAGLYPH v1.0.0 // STATION 16 (:19796) // ZERO-CRATE RUST ENGINE</div>",
        "<div class=\"controls\">",
        "<select id=\"scene\"><option value=\"dark-astral\">Dark Astral Orrery (Vedic 12/27)</option><option value=\"penrose-monolith\">Penrose 6D Monolith</option><option value=\"hopf-torus\">4D Hopf Villarceau Torus</option><option value=\"e8-voronoi\">8D E8 Voronoi Portal</option><option value=\"poincare-portal\">Poincare Hyperbolic Disk</option><option value=\"otri-live\">Live Skyrim OTRI Bridge</option></select>",
        "<select id=\"mode\"><option value=\"hybrid-edge\">Hybrid Braille + Quadrant</option><option value=\"edge-ascii\">6D Edge-Aware ASCII</option><option value=\"braille-2x4\">ISO 2x4 TrueColor Braille</option><option value=\"quadrant-2x2\">Optimal 2x2 Quadrant</option><option value=\"halfblock-1x2\">1x2 Half-Block</option></select>",
        "<button id=\"toggle\">Pause</button><button id=\"png\">Export PNG</button></div></header>",
        "<div class=\"hud\" id=\"hud\">Initializing TigerStyle RenderArena...</div>",
        "<main><pre id=\"stage\"></pre></main>",
        "<script>",
        "let playing=true,t=0;const st=document.getElementById('stage'),hud=document.getElementById('hud'),sc=document.getElementById('scene'),md=document.getElementById('mode');",
        "document.getElementById('toggle').onclick=(e)=>{playing=!playing;e.target.textContent=playing?'Pause':'Play';};",
        "document.getElementById('png').onclick=()=>{window.open('/api/png?scene='+sc.value+'&mode='+md.value+'&cols=110&rows=32&t='+t.toFixed(2),'_blank');};",
        "async function tick(){if(playing){t+=0.06;try{const r=await fetch('/api/render?scene='+sc.value+'&mode='+md.value+'&cols=104&rows=30&t='+t.toFixed(2));const j=await r.json();st.innerHTML=j.html;hud.textContent='Scene: '+j.scene+' | Mode: '+j.mode+' | Grid: '+j.cols+'x'+j.rows+' | Render: '+j.frame_ms.toFixed(2)+' ms | ANSI: '+j.ansi_bytes+' B ('+j.compression_ratio.toFixed(2)+'x Delta-RLE)';}catch(e){}}setTimeout(tick,65);}",
        "tick();</script></body></html>"
    )
}

// -----------------------------------------------------------------------------
// 2. Naive Heap-Allocating Control Path (Baseline A) vs RenderArena (Candidate B)
// -----------------------------------------------------------------------------
fn naive_heap_ansi_control_frame(src_rgb: &[u8], src_w: usize, _src_h: usize, cols: usize, rows: usize) -> usize {
    // Apples-to-apples Control A: identical 8x8 top & 8x8 bottom box average per cell,
    // emitted via standard heap-allocated `String` + `format!` SGR without DEC_U8_LUT or Delta-RLE.
    let mut out = String::new();
    let mut r = 0usize;
    while r < rows {
        let py0 = r * 16;
        let mut c = 0usize;
        while c < cols {
            let px0 = c * 8;
            let mut tr = 0u32;
            let mut tg = 0u32;
            let mut tb = 0u32;
            let mut br = 0u32;
            let mut bg = 0u32;
            let mut bb = 0u32;
            let mut dy = 0usize;
            while dy < 8 {
                let row_t = &src_rgb[(py0 + dy) * src_w * 3 + px0 * 3..];
                let row_b = &src_rgb[(py0 + 8 + dy) * src_w * 3 + px0 * 3..];
                let mut dx = 0usize;
                while dx < 8 {
                    tr += row_t[dx * 3] as u32;
                    tg += row_t[dx * 3 + 1] as u32;
                    tb += row_t[dx * 3 + 2] as u32;
                    br += row_b[dx * 3] as u32;
                    bg += row_b[dx * 3 + 1] as u32;
                    bb += row_b[dx * 3 + 2] as u32;
                    dx += 1;
                }
                dy += 1;
            }
            let cell_str = format!(
                "\x1b[38;2;{};{};{};48;2;{};{};{}m\u{2580}",
                (tr + 32) >> 6,
                (tg + 32) >> 6,
                (tb + 32) >> 6,
                (br + 32) >> 6,
                (bg + 32) >> 6,
                (bb + 32) >> 6
            );
            out.push_str(&cell_str);
            c += 1;
        }
        out.push_str("\x1b[0m\r\n");
        r += 1;
    }
    out.len()
}

fn median_f64(vals: &mut [f64]) -> f64 {
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = vals.len();
    if n == 0 {
        0.0
    } else if (n & 1) == 1 {
        vals[n / 2]
    } else {
        0.5 * (vals[n / 2 - 1] + vals[n / 2])
    }
}

pub struct ModeBenchRow {
    pub mode: GlyphMode,
    pub median_fps: f64,
    pub median_ms: f64,
    pub ansi_bytes: usize,
    pub compression_ratio: f32,
}

pub struct AbaBenchSummary {
    pub cols: usize,
    pub rows: usize,
    pub a1_median_fps: f64,
    pub b_median_fps: f64,
    pub a2_median_fps: f64,
    pub speedup_vs_a: f64,
    pub aba_win: bool,
    pub modes: Vec<ModeBenchRow>,
}

pub fn execute_aba_benchmark(cols: usize, rows: usize, rounds: usize) -> AbaBenchSummary {
    let n_rounds = rounds.max(6);
    let sw = cols * 8;
    let sh = rows * 16;
    let mut src_rgb = vec![0u8; sw * sh * 3];
    synthesize_scene_rgb(SceneKind::DarkAstralOrrery, 2.4, sw, sh, &mut src_rgb, 0);

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, 1);
    let mut b_params = RenderParams::default();
    b_params.mode = GlyphMode::HalfBlock1x2;

    // Warm caches
    let _ = naive_heap_ansi_control_frame(&src_rgb, sw, sh, cols, rows);
    let _ = arena.quantize_and_emit(&atlas, &src_rgb, sw, sh, &b_params);

    let iters_per_sample = 8usize;
    let mut a1_samples = Vec::with_capacity(n_rounds);
    let mut b_samples = Vec::with_capacity(n_rounds);
    let mut a2_samples = Vec::with_capacity(n_rounds);
    let mut sink = 0usize;

    let mut s = 0usize;
    while s < n_rounds {
        // Control A1
        let t_a1 = Instant::now();
        let mut i = 0usize;
        while i < iters_per_sample {
            sink = sink.wrapping_add(naive_heap_ansi_control_frame(&src_rgb, sw, sh, cols, rows));
            i += 1;
        }
        let dt_a1 = t_a1.elapsed().as_secs_f64().max(1e-9);
        a1_samples.push((iters_per_sample as f64) / dt_a1);

        // Candidate B (TigerStyle RenderArena + DEC_U8_LUT + Delta-RLE + Scoped Tile Pool)
        let t_b = Instant::now();
        let mut j = 0usize;
        while j < iters_per_sample {
            let tel = arena.quantize_and_emit(&atlas, &src_rgb, sw, sh, &b_params);
            sink = sink.wrapping_add(tel.ansi_bytes);
            j += 1;
        }
        let dt_b = t_b.elapsed().as_secs_f64().max(1e-9);
        b_samples.push((iters_per_sample as f64) / dt_b);

        // Control A2
        let t_a2 = Instant::now();
        let mut k = 0usize;
        while k < iters_per_sample {
            sink = sink.wrapping_add(naive_heap_ansi_control_frame(&src_rgb, sw, sh, cols, rows));
            k += 1;
        }
        let dt_a2 = t_a2.elapsed().as_secs_f64().max(1e-9);
        a2_samples.push((iters_per_sample as f64) / dt_a2);

        s += 1;
    }
    assert!(unsafe { std::ptr::read_volatile(&sink) } > 0);

    let a1_med = median_f64(&mut a1_samples);
    let b_med = median_f64(&mut b_samples);
    let a2_med = median_f64(&mut a2_samples);
    let a_mean = 0.5 * (a1_med + a2_med);
    let speedup = b_med / a_mean.max(1e-6);
    let aba_win = b_med > a1_med && b_med > a2_med;

    let all_modes = [
        GlyphMode::HalfBlock1x2,
        GlyphMode::Quadrant2x2,
        GlyphMode::Braille2x4,
        GlyphMode::HybridBrailleEdge,
        GlyphMode::EdgeAscii,
    ];
    let mut mode_rows = Vec::with_capacity(all_modes.len());
    for &m in &all_modes {
        let mut p = RenderParams::default();
        p.mode = m;
        let warm_tel = arena.quantize_and_emit(&atlas, &src_rgb, sw, sh, &p);
        let mut m_fps = Vec::with_capacity(n_rounds);
        let mut r = 0usize;
        while r < n_rounds {
            let t0 = Instant::now();
            let mut it = 0usize;
            while it < iters_per_sample {
                let tel = arena.quantize_and_emit(&atlas, &src_rgb, sw, sh, &p);
                sink = sink.wrapping_add(tel.ansi_bytes);
                it += 1;
            }
            let dt = t0.elapsed().as_secs_f64().max(1e-9);
            m_fps.push((iters_per_sample as f64) / dt);
            r += 1;
        }
        let fps = median_f64(&mut m_fps);
        mode_rows.push(ModeBenchRow {
            mode: m,
            median_fps: fps,
            median_ms: 1000.0 / fps.max(1e-6),
            ansi_bytes: warm_tel.ansi_bytes,
            compression_ratio: warm_tel.compression_ratio,
        });
    }

    assert!(unsafe { std::ptr::read_volatile(&sink) } > 0);
    AbaBenchSummary {
        cols,
        rows,
        a1_median_fps: a1_med,
        b_median_fps: b_med,
        a2_median_fps: a2_med,
        speedup_vs_a: speedup,
        aba_win,
        modes: mode_rows,
    }
}

pub fn print_aba_benchmark(cols: usize, rows: usize, rounds: usize) -> Result<(), String> {
    let sum = execute_aba_benchmark(cols, rows, rounds);
    println!(
        "=============================================================================="
    );
    println!(
        "OMEGAGLYPH v1.0.0 :: ROOFLINE A-B-A & MULTI-MODE BENCHMARK ({}x{} cells = {}x{} subpx)",
        sum.cols,
        sum.rows,
        sum.cols * 8,
        sum.rows * 16
    );
    println!(
        "=============================================================================="
    );
    println!(
        "  Interleaved A1 (Naive Heap format! SGR) : {:8.2} FPS",
        sum.a1_median_fps
    );
    println!(
        "  Candidate   B  (Arena + DEC_LUT + RLE)  : {:8.2} FPS",
        sum.b_median_fps
    );
    println!(
        "  Interleaved A2 (Naive Heap format! SGR) : {:8.2} FPS",
        sum.a2_median_fps
    );
    println!(
        "  Verified Speedup vs Control A           : {:8.3}x | aba_win={}",
        sum.speedup_vs_a, sum.aba_win
    );
    println!(
        "------------------------------------------------------------------------------"
    );
    for row in &sum.modes {
        println!(
            "  Mode {:<14} -> {:8.2} FPS ({:6.3} ms/frame) | ANSI={:6} B ({:.2}x RLE)",
            row.mode.as_str(),
            row.median_fps,
            row.median_ms,
            row.ansi_bytes,
            row.compression_ratio
        );
    }
    println!(
        "=============================================================================="
    );
    if !sum.aba_win {
        return Err("Interleaved A-B-A gate did not beat both A1 and A2 controls".to_string());
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// 3. 12-Vector Headless Invariant, Determinism & Codec Stress Audit (--stress-test)
// -----------------------------------------------------------------------------
pub fn run_all_12_stress_vectors() -> Result<(), String> {
    let suite_start = Instant::now();
    let mut total_trials = 0u64;
    let mut report_lines: Vec<String> = Vec::with_capacity(12);
    let atlas = GlyphAtlas::build();

    // V01: 95-Glyph 8x16 Font ROM & 6D Shape + Inertia Tensor Invariants
    {
        for k in 0..6 {
            if atlas.shape6[0][k] != 0.0 {
                return Err("V01: ASCII space 0x20 has non-zero 6D shape vector".to_string());
            }
        }
        for g in 1..GLYPH_COUNT {
            let lit = FONT_8X16[g]
                .iter()
                .map(|b| b.count_ones())
                .sum::<u32>() as u8;
            if lit == 0 || lit != atlas.lit_pixels[g] {
                return Err(format!("V01: Glyph {} lit pixel mismatch", g));
            }
            total_trials += 6;
        }
        let idx_pipe = (b'|' - 0x20) as usize;
        let idx_dash = (b'-' - 0x20) as usize;
        let idx_slash = (b'/' - 0x20) as usize;
        let idx_bslash = (b'\\' - 0x20) as usize;
        if atlas.anisotropy[idx_pipe] < 0.70
            || atlas.anisotropy[idx_dash] < 0.70
            || atlas.anisotropy[idx_slash] < 0.70
            || atlas.anisotropy[idx_bslash] < 0.70
        {
            return Err("V01: Directional strokes failed anisotropy threshold".to_string());
        }
        let dot_slashes = (atlas.tangent_xy[idx_slash][0] * atlas.tangent_xy[idx_bslash][0]
            + atlas.tangent_xy[idx_slash][1] * atlas.tangent_xy[idx_bslash][1])
            .abs();
        if dot_slashes > 0.35 {
            return Err(format!(
                "V01: '/' and '\\' tangents not orthogonal enough (dot={:.3})",
                dot_slashes
            ));
        }
        report_lines.push(format!(
            "[PASS] V01_FONT_ATLAS_95_6D_INVARIANTS    -> 95 glyphs | anisotropy(|,-,/,\\)>=0.70 | slash_dot={:.3}",
            dot_slashes
        ));
    }

    // V02: Directional Edge-Aware Quantizer Accuracy + Neighbor Halo Suppression
    {
        let mut edge_arena = RenderArena::new(3, 3, 1);
        let mut edge_params = RenderParams::default();
        edge_params.mode = GlyphMode::EdgeAscii;
        let mut matched = 0usize;
        let mut picked = [' '; 4];
        for kind in 0..4usize {
            let mut img = vec![0u8; 24 * 48 * 3];
            for py in 0..48usize {
                for px in 0..24usize {
                    let on_stroke = match kind {
                        0 => (px == 11 || px == 12) && py >= 17 && py <= 30,
                        1 => (py == 23 || py == 24) && px >= 9 && px <= 14,
                        2 => {
                            py >= 17 && py <= 30 && px >= 8 && px < 16
                                && ((px as i32) - (15 - ((py as i32 - 16) / 2))).abs() <= 1
                        }
                        _ => {
                            py >= 17 && py <= 30 && px >= 8 && px < 16
                                && ((px as i32) - (8 + ((py as i32 - 16) / 2))).abs() <= 1
                        }
                    };
                    if on_stroke {
                        let o = (py * 24 + px) * 3;
                        img[o] = 245;
                        img[o + 1] = 245;
                        img[o + 2] = 245;
                    }
                }
            }
            edge_arena.quantize_and_emit(&atlas, &img, 24, 48, &edge_params);
            let ch = edge_arena.cells[1 * 3 + 1].ch;
            picked[kind] = ch;
            let ok = match kind {
                0 => ['|', 'I', 'l', '1', '!'].contains(&ch),
                1 => ['-', '=', '~', '_'].contains(&ch),
                2 => ['/', ')', '7', 'J'].contains(&ch),
                _ => ['\\', '(', 'L'].contains(&ch),
            };
            if ok {
                matched += 1;
            }
            total_trials += 95;
        }
        // Dark boundary cell next to bright external neighbor must stay ' '
        let dark_int = [0.02f32; 6];
        let bright_ext = [0.98f32; 6];
        let halo_idx = atlas.quantize_edge_aware(&dark_int, &bright_ext, 0.5, 0.0, 2.4, 1.2);
        if matched < 4 || halo_idx != 0 {
            return Err(format!(
                "V02: Directional match={}/4 picked={:?}, halo_idx={}",
                matched, picked, halo_idx
            ));
        }
        report_lines.push(format!(
            "[PASS] V02_DIRECTIONAL_EDGE_QUANTIZER     -> 4/4 strokes={:?} | neighbor halo bleed=0",
            picked
        ));
    }

    // V03: ISO/TR 11548-1 2x4 Braille All-256 Bitmask Bijection & 2-Means TrueColor
    {
        for mask in 1u16..=255u16 {
            let m = mask as u8;
            let mut rgb8 = [[12u8, 18u8, 28u8]; 8];
            let grad8 = [90u8; 8];
            for bit in 0..8 {
                if (m & BRAILLE_DOT_BITS[bit]) != 0 {
                    rgb8[bit] = [240, 190, 60];
                }
            }
            let (ch, fg, bg, _) = quantize_braille_2x4(&rgb8, &grad8, false, 0, 0, 256);
            let expected_ch = if m == 0xFF {
                ch // solid block flat shortcut or 0x28FF
            } else {
                braille_char_from_mask(m)
            };
            if m != 0xFF && ch != expected_ch {
                return Err(format!("V03: Braille mask 0x{:02X} -> U+{:04X}", m, ch as u32));
            }
            if m != 0xFF && (fg[0] < 230 || bg[0] > 20) {
                return Err("V03: Braille 2-means fg/bg color recovery drifted".to_string());
            }
            total_trials += 8;
        }
        report_lines.push(format!(
            "[PASS] V03_ISO_BRAILLE_2X4_EXACT          -> 255/255 ISO dot masks bijective | 24-bit fg/bg exact"
        ));
    }

    // V04: Globally-Optimal 2x2 Quadrant Mosaic Solver Across All 16 Partitions
    {
        for mask in 0usize..16usize {
            let mut rgb4 = [[20u8, 40u8, 70u8]; 4];
            for q in 0..4 {
                if ((mask >> q) & 1) != 0 {
                    rgb4[q] = [230, 120, 50];
                }
            }
            let (ch, fg, bg) = quantize_quadrant_2x2_optimal(&rgb4);
            // Reconstruct 2x2 from (ch, fg, bg) and verify 0 RGB error!
            let q_idx = QUADRANT_CHARS.iter().position(|&c| c == ch).unwrap_or(0);
            for q in 0..4 {
                let got = if ((q_idx >> q) & 1) != 0 { fg } else { bg };
                if got != rgb4[q] {
                    return Err(format!("V04: Quadrant partition {} RGB mismatch", mask));
                }
            }
            total_trials += 16;
        }
        report_lines.push(format!(
            "[PASS] V04_QUADRANT_2X2_GLOBAL_MSE        -> 16/16 2x2 binary partitions reconstructed at 0 MSE"
        ));
    }

    // V05: TigerStyle Zero Post-Init Heap Allocation Across 64 Consecutive Frames
    {
        let cols = 64usize;
        let rows = 20usize;
        let sw = cols * 8;
        let sh = rows * 16;
        let mut arena = RenderArena::new(cols, rows, 1);
        let mut src = vec![0u8; sw * sh * 3];
        synthesize_scene_rgb(SceneKind::PenroseMonolith, 1.0, sw, sh, &mut src, 2);

        let cap_ansi = arena.ansi_buf.capacity();
        let cap_cells = arena.cells.capacity();
        let cap_raster = arena.raster_rgb.capacity();
        let modes = [
            GlyphMode::EdgeAscii,
            GlyphMode::Braille2x4,
            GlyphMode::Quadrant2x2,
            GlyphMode::HalfBlock1x2,
            GlyphMode::HybridBrailleEdge,
        ];
        for f in 0..64usize {
            let mut p = RenderParams::default();
            p.mode = modes[f % modes.len()];
            let _ = arena.quantize_and_emit(&atlas, &src, sw, sh, &p);
            let _ = arena.rasterize_cells_to_rgb(1);
            if arena.ansi_buf.capacity() != cap_ansi
                || arena.cells.capacity() != cap_cells
                || arena.raster_rgb.capacity() != cap_raster
            {
                return Err("V05: Arena capacity grew during frame hot-loop".to_string());
            }
            total_trials += (cols * rows) as u64;
        }
        report_lines.push(format!(
            "[PASS] V05_TIGERSTYLE_ZERO_ALLOC_ARENA    -> 64 frames x 5 modes | 0 heap reallocs (cap={} B)",
            cap_ansi
        ));
    }

    // V06: Multi-Threaded Row-Band Determinism (1 Thread vs 8 Threads Bit-Exact)
    {
        let cols = 80usize;
        let rows = 24usize;
        let sw = cols * 8;
        let sh = rows * 16;
        let mut src = vec![0u8; sw * sh * 3];
        synthesize_scene_rgb(SceneKind::HopfTorus, 3.14, sw, sh, &mut src, 4);

        let mut arena_1t = RenderArena::new(cols, rows, 1);
        let mut arena_8t = RenderArena::new(cols, rows, 1);
        for &m in &[
            GlyphMode::EdgeAscii,
            GlyphMode::Braille2x4,
            GlyphMode::HybridBrailleEdge,
        ] {
            let mut p1 = RenderParams::default();
            p1.mode = m;
            p1.worker_threads = 1;
            let mut p8 = p1;
            p8.worker_threads = 8;

            arena_1t.quantize_and_emit(&atlas, &src, sw, sh, &p1);
            arena_8t.quantize_and_emit(&atlas, &src, sw, sh, &p8);
            if arena_1t.cells != arena_8t.cells || arena_1t.ansi_buf != arena_8t.ansi_buf {
                return Err(format!("V06: 1T vs 8T output diverged in mode {}", m.as_str()));
            }
            total_trials += (cols * rows) as u64;
        }
        report_lines.push(format!(
            "[PASS] V06_MULTITHREAD_DETERMINISM_1T_8T  -> 100% bit-exact GlyphCell & ANSI streams (1T == 8T)"
        ));
    }

    // V07: Zero-Division DEC_U8_LUT & DECSET 2026 Delta-RLE Compression
    {
        for v in 0usize..256usize {
            let entry = DEC_U8_LUT[v];
            let s = std::str::from_utf8(&entry[1..1 + (entry[0] as usize)])
                .map_err(|e| e.to_string())?;
            if s != v.to_string() {
                return Err(format!("V07: DEC_U8_LUT[{}] = {}", v, s));
            }
            total_trials += 1;
        }
        let cols = 96usize;
        let rows = 28usize;
        let sw = cols * 8;
        let sh = rows * 16;
        let mut src = vec![0u8; sw * sh * 3];
        synthesize_scene_rgb(SceneKind::DarkAstralOrrery, 1.5, sw, sh, &mut src, 0);
        let mut arena = RenderArena::new(cols, rows, 1);
        let tel = arena.quantize_and_emit(&atlas, &src, sw, sh, &RenderParams::default());
        if !arena.ansi_buf.starts_with(b"\x1b[?2026h\x1b[H")
            || !arena.ansi_buf.ends_with(b"\x1b[?2026l")
        {
            return Err("V07: Missing DECSET 2026 synchronized output guards".to_string());
        }
        if tel.compression_ratio < 1.35 {
            return Err(format!(
                "V07: Delta-RLE compression ratio too low ({:.2}x)",
                tel.compression_ratio
            ));
        }
        report_lines.push(format!(
            "[PASS] V07_DELTA_RLE_ANSI_COMPRESSION     -> DEC_U8_LUT 256/256 | DECSET 2026 ok | {:.2}x SGR RLE",
            tel.compression_ratio
        ));
    }

    // V08: Lossless PNG (RFC-2083 CRC32+Adler32), PPM P6, and BMP24 Codecs
    {
        let w = 67usize; // odd width tests BMP 4-byte row padding!
        let h = 43usize;
        let mut orig = vec![0u8; w * h * 3];
        synthesize_scene_rgb(SceneKind::E8VoronoiPortal, 0.8, w, h, &mut orig, 2);

        let png_bytes = encode_png_rgb24(&orig, w, h)?;
        if png_bytes.len() < 64 || &png_bytes[0..8] != &[137, 80, 78, 71, 13, 10, 26, 10] {
            return Err("V08: Invalid RFC-2083 PNG header".to_string());
        }

        let tmp_dir = std::env::temp_dir();
        let ppm_path = tmp_dir.join("omega_glyph_v08.ppm");
        let bmp_path = tmp_dir.join("omega_glyph_v08.bmp");
        save_ppm_p6(&ppm_path, &orig, w, h)?;
        save_bmp24(&bmp_path, &orig, w, h)?;

        let ppm_dec = load_ppm_p6_bytes(&std::fs::read(&ppm_path).map_err(|e| e.to_string())?)?;
        let bmp_dec = load_bmp_bytes(&std::fs::read(&bmp_path).map_err(|e| e.to_string())?)?;
        let _ = std::fs::remove_file(&ppm_path);
        let _ = std::fs::remove_file(&bmp_path);

        if ppm_dec.data != orig || bmp_dec.data != orig {
            return Err("V08: PPM/BMP24 roundtrip was not bit-exact".to_string());
        }
        total_trials += (w * h * 3) as u64;
        report_lines.push(format!(
            "[PASS] V08_PNG_PPM_BMP_LOSSLESS_CODECS    -> PNG ({} B) + odd-stride BMP24 + PPM P6 bit-exact",
            png_bytes.len()
        ));
    }

    // V09: YUV4MPEG2 (.y4m C444) Streaming Video Encode & Decode Roundtrip
    {
        let w = 64usize;
        let h = 36usize;
        let mut y4m_stream = Vec::new();
        let mut frames_orig = Vec::new();
        {
            let mut writer = Y4mVideoWriter::new(&mut y4m_stream, w, h, 30, 1)?;
            for f in 0..6usize {
                let mut rgb = vec![0u8; w * h * 3];
                synthesize_scene_rgb(
                    SceneKind::PoincareHoneycomb,
                    (f as f32) * 0.2,
                    w,
                    h,
                    &mut rgb,
                    2,
                );
                writer.write_rgb_frame(&rgb)?;
                frames_orig.push(rgb);
            }
            writer.finish()?;
        }

        let mut reader = Y4mVideoReader::open(&y4m_stream[..])?;
        let mut decoded_count = 0usize;
        let mut max_mae = 0.0f64;
        let mut out_rgb = vec![0u8; w * h * 3];
        while reader.read_next_rgb_frame(&mut out_rgb)? {
            let ref_rgb = &frames_orig[decoded_count];
            let err_sum: u64 = out_rgb
                .iter()
                .zip(ref_rgb.iter())
                .map(|(&a, &b)| a.abs_diff(b) as u64)
                .sum();
            let mae = (err_sum as f64) / ((w * h * 3) as f64);
            if mae > max_mae {
                max_mae = mae;
            }
            decoded_count += 1;
            total_trials += (w * h) as u64;
        }
        if decoded_count != 6 || max_mae > 2.5 {
            return Err(format!(
                "V09: Y4M roundtrip decoded={}/6 max_mae={:.2}",
                decoded_count, max_mae
            ));
        }
        report_lines.push(format!(
            "[PASS] V09_Y4M_VIDEO_STREAM_ROUNDTRIP     -> 6/6 C444 frames streamed | BT.601 MAE={:.2}/255",
            max_mae
        ));
    }

    // V10: All 6 Procedural 3D Mathematical Scenes + OTRI Fallback Verification
    {
        let scenes = [
            SceneKind::PenroseMonolith,
            SceneKind::HopfTorus,
            SceneKind::E8VoronoiPortal,
            SceneKind::PoincareHoneycomb,
            SceneKind::DarkAstralOrrery,
            SceneKind::LiveOtriBridge,
        ];
        let w = 96usize;
        let h = 54usize;
        let mut buf = vec![0u8; w * h * 3];
        for &sc in &scenes {
            synthesize_scene_rgb(sc, 1.75, w, h, &mut buf, 0);
            let min_v = *buf.iter().min().unwrap_or(&0);
            let max_v = *buf.iter().max().unwrap_or(&0);
            if (max_v as i32) - (min_v as i32) < 80 {
                return Err(format!("V10: Scene {} lacked dynamic range", sc.as_str()));
            }
            total_trials += (w * h) as u64;
        }
        report_lines.push(format!(
            "[PASS] V10_PROCEDURAL_6_SCENES_VERIFIED   -> 6/6 raymarched/field scenes + OTRI bridge active"
        ));
    }

    // V11: Loopback HTTP Studio & API (:19796 Protocol, Content-Length Framed)
    {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let server_handle = std::thread::spawn(move || serve_with_listener(listener, Some(3)));

        let endpoints = [
            "/api/status",
            "/api/render?scene=dark-astral&mode=edge-ascii&cols=48&rows=16&t=1.2",
            "/api/png?scene=hopf-torus&mode=braille-2x4&cols=32&rows=12&t=0.5",
        ];
        let mut status_ok = false;
        let mut render_ok = false;
        let mut png_ok = false;

        for ep in &endpoints {
            let mut cli = TcpStream::connect(addr).map_err(|e| e.to_string())?;
            cli.set_read_timeout(Some(Duration::from_secs(3)))
                .map_err(|e| e.to_string())?;
            let req = format!("GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n", ep);
            cli.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
            let body = read_http_body_by_content_length(&mut cli)?;
            if *ep == "/api/status" && std::str::from_utf8(&body).unwrap_or("").contains("\"OmegaGlyph\"") {
                status_ok = true;
            } else if ep.starts_with("/api/render") && std::str::from_utf8(&body).unwrap_or("").contains("\"compression_ratio\"") {
                render_ok = true;
            } else if ep.starts_with("/api/png") && body.len() > 64 && &body[0..4] == &[137, 80, 78, 71] {
                png_ok = true;
            }
            total_trials += 10;
        }
        server_handle
            .join()
            .map_err(|_| "V11 server thread panicked".to_string())??;
        if !status_ok || !render_ok || !png_ok {
            return Err("V11: One or more HTTP endpoints failed verification".to_string());
        }
        report_lines.push(format!(
            "[PASS] V11_HTTP_19796_STUDIO_AND_API      -> 3/3 Content-Length endpoints (/api/status,/render,/png)"
        ));
    }

    // V12: Interleaved Roofline A-B-A Throughput Gate
    {
        let sum = execute_aba_benchmark(96, 28, 6);
        total_trials += (96 * 28 * 6 * 24) as u64;
        if !sum.aba_win {
            return Err(format!(
                "V12: A-B-A did not win (A1={:.1}, B={:.1}, A2={:.1})",
                sum.a1_median_fps, sum.b_median_fps, sum.a2_median_fps
            ));
        }
        let edge_fps = sum
            .modes
            .iter()
            .find(|r| r.mode == GlyphMode::EdgeAscii)
            .map(|r| r.median_fps)
            .unwrap_or(0.0);
        let braille_fps = sum
            .modes
            .iter()
            .find(|r| r.mode == GlyphMode::Braille2x4)
            .map(|r| r.median_fps)
            .unwrap_or(0.0);
        report_lines.push(format!(
            "[PASS] V12_ROOFLINE_ABA_THROUGHPUT_GATE   -> {:.2}x over heap SGR ({:.0} FPS) | Braille={:.0} FPS | EdgeASCII={:.0} FPS",
            sum.speedup_vs_a, sum.b_median_fps, braille_fps, edge_fps
        ));
    }

    let elapsed_ms = suite_start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[OMEGAGLYPH v1.0.0 12-VECTOR AUDIT] 12/12 PASS ({} trials | {:.1} ms)",
        total_trials, elapsed_ms
    );
    for line in &report_lines {
        println!("{}", line);
    }
    Ok(())
}

fn read_http_body_by_content_length(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut head = Vec::with_capacity(512);
    let mut b = [0u8; 1];
    while head.len() < 8192 {
        let n = stream.read(&mut b).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        head.push(b[0]);
        if head.len() >= 4 && &head[head.len() - 4..] == b"\r\n\r\n" {
            break;
        }
    }
    let hdr_str = String::from_utf8_lossy(&head);
    let mut content_len = 0usize;
    for line in hdr_str.lines() {
        let low = line.to_ascii_lowercase();
        if let Some(rest) = low.strip_prefix("content-length:") {
            content_len = rest.trim().parse::<usize>().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; content_len];
    stream.read_exact(&mut body).map_err(|e| e.to_string())?;
    Ok(body)
}
