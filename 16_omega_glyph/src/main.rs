// =============================================================================
// main.rs - Station 16 OmegaGlyph v1.0.0 CLI, Real-Time Terminal Player,
// Image/Video Renderer, Procedural 3D Scene Baker, and :19796 Studio Launcher
// =============================================================================

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use omega_glyph::arena_render::{GlyphMode, RenderArena, RenderParams};
use omega_glyph::codecs::{
    load_any_image, save_bmp24, save_png_file, save_ppm_p6, FfmpegMp4Pipe, Y4mVideoReader,
    Y4mVideoWriter,
};
use omega_glyph::font_atlas::GlyphAtlas;
use omega_glyph::scenes::{synthesize_scene_rgb, SceneKind};
use omega_glyph::server_and_audit::{
    print_aba_benchmark, run_all_12_stress_vectors, serve_http_studio,
};

fn print_help() {
    println!("OmegaGlyph v1.0.0 (Station 16 :: Unified Suite v4.0.0) - Zero-Crate Rust Glyph Engine");
    println!("Usage:");
    println!("  omega_glyph --stress-test");
    println!("  omega_glyph bench [--cols 160] [--rows 45] [--rounds 7]");
    println!("  omega_glyph render-image --in <img_path> --out <out.png|.html|.svg|.ans|.ppm|.bmp> [--mode hybrid-edge] [--cols 140] [--rows 42] [--scale 2]");
    println!("  omega_glyph render-scene --scene <dark-astral|penrose-monolith|hopf-torus|e8-voronoi|poincare-portal|otri-live> --out <out.png|.mp4|.y4m|.html|.svg|.ans> [--mode hybrid-edge] [--cols 140] [--rows 42] [--frames 60] [--fps 30] [--scale 1]");
    println!("  omega_glyph render-video --in <input.mp4|.y4m> --out <out.mp4|.y4m> [--mode braille-2x4] [--cols 120] [--rows 36] [--fps 30] [--max-frames 120] [--scale 1]");
    println!("  omega_glyph play [--scene dark-astral] [--mode hybrid-edge] [--cols 110] [--rows 32] [--fps 30] [--frames 180]");
    println!("  omega_glyph serve [--port 19796]");
}

fn parse_flag_value(args: &[String], flag: &str) -> Option<String> {
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == flag && i + 1 < args.len() {
            return Some(args[i + 1].clone());
        }
        if let Some(eq_pos) = args[i].find('=') {
            if &args[i][..eq_pos] == flag {
                return Some(args[i][eq_pos + 1..].to_string());
            }
        }
        i += 1;
    }
    None
}

fn parse_render_params(args: &[String], default_mode: GlyphMode) -> RenderParams {
    let mut p = RenderParams::default();
    p.mode = parse_flag_value(args, "--mode")
        .map(|s| GlyphMode::parse(&s))
        .unwrap_or(default_mode);
    if let Some(c) = parse_flag_value(args, "--contrast").and_then(|s| s.parse::<f32>().ok()) {
        p.dir_contrast_exp = c.clamp(0.5, 8.0);
    }
    if let Some(w) = parse_flag_value(args, "--orient-weight").and_then(|s| s.parse::<f32>().ok()) {
        p.edge_orient_weight = w.clamp(0.0, 4.0);
    }
    if let Some(bg) = parse_flag_value(args, "--bg-dim").and_then(|s| s.parse::<u16>().ok()) {
        p.bg_dim_scale_q8 = bg.clamp(0, 256);
    }
    if let Some(tol) = parse_flag_value(args, "--rle-tol").and_then(|s| s.parse::<u16>().ok()) {
        p.ansi_rle_tol = tol.clamp(0, 64);
    }
    if let Some(th) = parse_flag_value(args, "--threads").and_then(|s| s.parse::<usize>().ok()) {
        p.worker_threads = th;
    }
    if args.iter().any(|a| a == "--no-dither") {
        p.dither_enable = false;
    }
    p
}

fn write_single_frame_output(
    out_path: &Path,
    arena: &mut RenderArena,
    scale: usize,
    title: &str,
) -> Result<(), String> {
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    match ext.as_str() {
        "png" => {
            let (rgb, w, h) = arena.rasterize_cells_to_rgb(scale);
            save_png_file(out_path, rgb, w, h)
        }
        "ppm" => {
            let (rgb, w, h) = arena.rasterize_cells_to_rgb(scale);
            save_ppm_p6(out_path, rgb, w, h)
        }
        "bmp" => {
            let (rgb, w, h) = arena.rasterize_cells_to_rgb(scale);
            save_bmp24(out_path, rgb, w, h)
        }
        "html" | "htm" => {
            let html = arena.export_html(title);
            std::fs::write(out_path, html.as_bytes()).map_err(|e| e.to_string())
        }
        "svg" => {
            let svg = arena.export_svg();
            std::fs::write(out_path, svg.as_bytes()).map_err(|e| e.to_string())
        }
        "ans" | "txt" => std::fs::write(out_path, &arena.ansi_buf).map_err(|e| e.to_string()),
        other => Err(format!("Unsupported single-frame output extension: .{}", other)),
    }
}

fn cmd_render_image(args: &[String]) -> Result<(), String> {
    let in_str = parse_flag_value(args, "--in")
        .ok_or_else(|| "Missing --in <image_path>".to_string())?;
    let out_str = parse_flag_value(args, "--out")
        .ok_or_else(|| "Missing --out <output_path>".to_string())?;
    let img = load_any_image(Path::new(&in_str))?;

    let cols = parse_flag_value(args, "--cols")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(140)
        .clamp(8, 512);
    let default_rows = ((cols as f32) * (img.height as f32) / ((img.width.max(1) as f32) * 2.0))
        .round()
        .clamp(6.0, 512.0) as usize;
    let rows = parse_flag_value(args, "--rows")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(default_rows)
        .clamp(6, 512);
    let scale = parse_flag_value(args, "--scale")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(2)
        .clamp(1, 4);

    let mut params = parse_render_params(args, GlyphMode::HybridBrailleEdge);
    params.sync_output_dec2026 = false;
    params.cursor_home = false;

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, scale);
    let t0 = Instant::now();
    let tel = arena.quantize_and_emit(&atlas, &img.data, img.width, img.height, &params);
    let quant_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let out_path = PathBuf::from(&out_str);
    write_single_frame_output(&out_path, &mut arena, scale, &in_str)?;
    println!(
        "[OK] Rendered {} ({}x{}) -> {} [mode={}, grid={}x{}, scale={}x, quant={:.2} ms, ANSI={} B ({:.2}x RLE)]",
        in_str,
        img.width,
        img.height,
        out_str,
        params.mode.as_str(),
        cols,
        rows,
        scale,
        quant_ms,
        tel.ansi_bytes,
        tel.compression_ratio
    );
    Ok(())
}

fn cmd_render_scene(args: &[String]) -> Result<(), String> {
    let scene_str = parse_flag_value(args, "--scene").unwrap_or_else(|| "dark-astral".to_string());
    let out_str = parse_flag_value(args, "--out")
        .ok_or_else(|| "Missing --out <output_path>".to_string())?;
    let cols = parse_flag_value(args, "--cols")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(140)
        .clamp(8, 512);
    let rows = parse_flag_value(args, "--rows")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(42)
        .clamp(6, 512);
    let scale = parse_flag_value(args, "--scale")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 4);
    let fps = parse_flag_value(args, "--fps")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(30)
        .max(1);
    let frames = parse_flag_value(args, "--frames")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(60)
        .max(1);
    let time_start = parse_flag_value(args, "--time")
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(1.65);

    let out_path = PathBuf::from(&out_str);
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, scale);
    let sw = cols * 8;
    let sh = rows * 16;
    let mut scene_rgb = vec![0u8; sw * sh * 3];
    let mut params = parse_render_params(args, GlyphMode::HybridBrailleEdge);
    params.sync_output_dec2026 = false;
    params.cursor_home = false;

    // Support "--scene tour" to cycle smoothly across scenes in a video demo!
    let is_tour = scene_str.eq_ignore_ascii_case("tour");
    let tour_scenes = [
        SceneKind::DarkAstralOrrery,
        SceneKind::PenroseMonolith,
        SceneKind::HopfTorus,
        SceneKind::E8VoronoiPortal,
    ];
    let tour_modes = [
        GlyphMode::EdgeAscii,
        GlyphMode::HybridBrailleEdge,
        GlyphMode::Braille2x4,
        GlyphMode::Quadrant2x2,
    ];

    if ext == "mp4" || ext == "y4m" {
        let out_w = cols * 8 * scale;
        let out_h = rows * 16 * scale;
        let t0 = Instant::now();
        if ext == "mp4" {
            let mut pipe = FfmpegMp4Pipe::spawn(&out_path, out_w, out_h, fps)?;
            for f in 0..frames {
                let (sc, md) = if is_tour {
                    let seg = (f * tour_scenes.len()) / frames.max(1);
                    (tour_scenes[seg.min(3)], tour_modes[seg.min(3)])
                } else {
                    (SceneKind::parse(&scene_str), params.mode)
                };
                params.mode = md;
                let t = time_start + (f as f32) / (fps as f32);
                synthesize_scene_rgb(sc, t, sw, sh, &mut scene_rgb, params.worker_threads);
                arena.quantize_and_emit(&atlas, &scene_rgb, sw, sh, &params);
                let (rgb, _, _) = arena.rasterize_cells_to_rgb(scale);
                pipe.write_rgb_frame(rgb)?;
            }
            pipe.finish()?;
        } else {
            let file = File::create(&out_path).map_err(|e| e.to_string())?;
            let mut writer = Y4mVideoWriter::new(BufWriter::new(file), out_w, out_h, fps, 1)?;
            for f in 0..frames {
                let sc = SceneKind::parse(&scene_str);
                let t = time_start + (f as f32) / (fps as f32);
                synthesize_scene_rgb(sc, t, sw, sh, &mut scene_rgb, params.worker_threads);
                arena.quantize_and_emit(&atlas, &scene_rgb, sw, sh, &params);
                let (rgb, _, _) = arena.rasterize_cells_to_rgb(scale);
                writer.write_rgb_frame(rgb)?;
            }
            writer.finish()?;
        }
        let dt = t0.elapsed().as_secs_f64().max(1e-6);
        println!(
            "[OK] Rendered {} video frames ({}x{} px, {}x{} cells) -> {} in {:.2} s ({:.1} eff FPS)",
            frames,
            out_w,
            out_h,
            cols,
            rows,
            out_str,
            dt,
            (frames as f64) / dt
        );
        return Ok(());
    }

    let sc = SceneKind::parse(&scene_str);
    synthesize_scene_rgb(sc, time_start, sw, sh, &mut scene_rgb, params.worker_threads);
    let tel = arena.quantize_and_emit(&atlas, &scene_rgb, sw, sh, &params);
    write_single_frame_output(&out_path, &mut arena, scale, sc.as_str())?;
    println!(
        "[OK] Rendered scene '{}' -> {} [mode={}, grid={}x{}, scale={}x, ANSI={} B ({:.2}x RLE)]",
        sc.as_str(),
        out_str,
        params.mode.as_str(),
        cols,
        rows,
        scale,
        tel.ansi_bytes,
        tel.compression_ratio
    );
    Ok(())
}

fn cmd_render_video(args: &[String]) -> Result<(), String> {
    let in_str = parse_flag_value(args, "--in")
        .ok_or_else(|| "Missing --in <video_path>".to_string())?;
    let out_str = parse_flag_value(args, "--out")
        .ok_or_else(|| "Missing --out <output_path>".to_string())?;
    let cols = parse_flag_value(args, "--cols")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(120)
        .clamp(16, 400);
    let rows = parse_flag_value(args, "--rows")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(36)
        .clamp(8, 240);
    let scale = parse_flag_value(args, "--scale")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 4);
    let fps = parse_flag_value(args, "--fps")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(30)
        .max(1);
    let max_frames = parse_flag_value(args, "--max-frames")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(300)
        .max(1);

    let in_path = PathBuf::from(&in_str);
    let out_path = PathBuf::from(&out_str);
    let out_ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("mp4")
        .to_ascii_lowercase();

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, scale);
    let params = parse_render_params(args, GlyphMode::HybridBrailleEdge);
    let out_w = cols * 8 * scale;
    let out_h = rows * 16 * scale;

    let in_ext = in_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // Open either native .y4m or ffmpeg -> yuv4mpegpipe C444 stream
    let mut ff_in_child = None;
    let mut y4m_reader: Box<dyn FnMut(&mut Vec<u8>) -> Result<Option<(usize, usize)>, String>> =
        if in_ext == "y4m" {
            let f = File::open(&in_path).map_err(|e| e.to_string())?;
            let mut rdr = Y4mVideoReader::open(f)?;
            let w = rdr.width;
            let h = rdr.height;
            Box::new(move |buf: &mut Vec<u8>| {
                if buf.len() < w * h * 3 {
                    buf.resize(w * h * 3, 0);
                }
                if rdr.read_next_rgb_frame(&mut buf[..w * h * 3])? {
                    Ok(Some((w, h)))
                } else {
                    Ok(None)
                }
            })
        } else {
            let mut child = Command::new("ffmpeg")
                .args([
                    "-v",
                    "error",
                    "-i",
                    &in_str,
                    "-pix_fmt",
                    "yuv444p",
                    "-f",
                    "yuv4mpegpipe",
                    "-",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to spawn ffmpeg decoder: {}", e))?;
            let stdout = child
                .stdout
                .take()
                .ok_or_else(|| "Missing ffmpeg stdout".to_string())?;
            ff_in_child = Some(child);
            let mut rdr = Y4mVideoReader::open(stdout)?;
            let w = rdr.width;
            let h = rdr.height;
            Box::new(move |buf: &mut Vec<u8>| {
                if buf.len() < w * h * 3 {
                    buf.resize(w * h * 3, 0);
                }
                if rdr.read_next_rgb_frame(&mut buf[..w * h * 3])? {
                    Ok(Some((w, h)))
                } else {
                    Ok(None)
                }
            })
        };

    let mut src_buf = Vec::new();
    let mut count = 0usize;
    let t0 = Instant::now();

    if out_ext == "mp4" {
        let mut mp4 = FfmpegMp4Pipe::spawn(&out_path, out_w, out_h, fps)?;
        while count < max_frames {
            match y4m_reader(&mut src_buf)? {
                Some((w, h)) => {
                    arena.quantize_and_emit(&atlas, &src_buf[..w * h * 3], w, h, &params);
                    let (rgb, _, _) = arena.rasterize_cells_to_rgb(scale);
                    mp4.write_rgb_frame(rgb)?;
                    count += 1;
                }
                None => break,
            }
        }
        mp4.finish()?;
    } else {
        let f = File::create(&out_path).map_err(|e| e.to_string())?;
        let mut y4m = Y4mVideoWriter::new(BufWriter::new(f), out_w, out_h, fps, 1)?;
        while count < max_frames {
            match y4m_reader(&mut src_buf)? {
                Some((w, h)) => {
                    arena.quantize_and_emit(&atlas, &src_buf[..w * h * 3], w, h, &params);
                    let (rgb, _, _) = arena.rasterize_cells_to_rgb(scale);
                    y4m.write_rgb_frame(rgb)?;
                    count += 1;
                }
                None => break,
            }
        }
        y4m.finish()?;
    }

    if let Some(mut c) = ff_in_child {
        let _ = c.kill();
        let _ = c.wait();
    }

    let dt = t0.elapsed().as_secs_f64().max(1e-6);
    println!(
        "[OK] Transcoded {} frames from {} -> {} ({}x{}, mode={}, {:.1} FPS)",
        count,
        in_str,
        out_str,
        out_w,
        out_h,
        params.mode.as_str(),
        (count as f64) / dt
    );
    Ok(())
}

fn cmd_play_terminal(args: &[String]) -> Result<(), String> {
    let scene = parse_flag_value(args, "--scene")
        .map(|s| SceneKind::parse(&s))
        .unwrap_or(SceneKind::DarkAstralOrrery);
    let cols = parse_flag_value(args, "--cols")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(100)
        .clamp(20, 300);
    let rows = parse_flag_value(args, "--rows")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(28)
        .clamp(10, 120);
    let fps = parse_flag_value(args, "--fps")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(30)
        .clamp(1, 240);
    let frames = parse_flag_value(args, "--frames")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(180);

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, 1);
    let sw = cols * 8;
    let sh = rows * 16;
    let mut scene_rgb = vec![0u8; sw * sh * 3];
    let params = parse_render_params(args, GlyphMode::HybridBrailleEdge);

    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    let _ = lock.write_all(b"\x1b[?25l\x1b[2J");
    let frame_budget = Duration::from_secs_f64(1.0 / (fps as f64));
    let start = Instant::now();

    for f in 0..frames {
        let t_f = Instant::now();
        let t_sec = start.elapsed().as_secs_f32();
        synthesize_scene_rgb(scene, t_sec, sw, sh, &mut scene_rgb, params.worker_threads);
        let tel = arena.quantize_and_emit(&atlas, &scene_rgb, sw, sh, &params);
        let _ = lock.write_all(&arena.ansi_buf);
        let hud = format!(
            "\x1b[0m [OmegaGlyph v1.0.0] frame={}/{} scene={} mode={} ansi={}B ({:.2}x RLE)   ",
            f + 1,
            frames,
            scene.as_str(),
            params.mode.as_str(),
            tel.ansi_bytes,
            tel.compression_ratio
        );
        let _ = lock.write_all(hud.as_bytes());
        let _ = lock.flush();

        let took = t_f.elapsed();
        if took < frame_budget {
            std::thread::sleep(frame_budget - took);
        }
    }
    let _ = lock.write_all(b"\x1b[0m\x1b[?25h\r\n");
    let _ = lock.flush();
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Default Station 16 behavior when launched with no arguments or `--gui` from OmegaLabLauncher:
    // start the :19796 interactive Web Studio server!
    let result = if args.len() <= 1 || args.iter().any(|a| a == "--gui") {
        let port = parse_flag_value(&args, "--port").unwrap_or_else(|| "19796".to_string());
        let bind = format!("127.0.0.1:{}", port);
        println!(
            "[OmegaGlyph v1.0.0] Station 16 Web Studio & REST API listening on http://{}",
            bind
        );
        serve_http_studio(&bind, None)
    } else if args.iter().any(|a| a == "--help" || a == "-h" || a == "help") {
        print_help();
        Ok(())
    } else if args
        .iter()
        .any(|a| a == "--stress-test" || a == "--self-test" || a == "stress-test")
    {
        run_all_12_stress_vectors()
    } else {
        match args[1].as_str() {
            "bench" | "benchmark" => {
                let cols = parse_flag_value(&args, "--cols")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(160);
                let rows = parse_flag_value(&args, "--rows")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(45);
                let rounds = parse_flag_value(&args, "--rounds")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(7);
                print_aba_benchmark(cols, rows, rounds)
            }
            "render-image" => cmd_render_image(&args[2..]),
            "render-scene" => cmd_render_scene(&args[2..]),
            "render-video" => cmd_render_video(&args[2..]),
            "play" => cmd_play_terminal(&args[2..]),
            "serve" => {
                let port =
                    parse_flag_value(&args[2..], "--port").unwrap_or_else(|| "19796".to_string());
                let bind = format!("127.0.0.1:{}", port);
                println!(
                    "[OmegaGlyph v1.0.0] Station 16 Web Studio & REST API listening on http://{}",
                    bind
                );
                serve_http_studio(&bind, None)
            }
            other => Err(format!("Unknown subcommand '{}'. Run with --help.", other)),
        }
    };

    if let Err(err) = result {
        eprintln!("[OMEGAGLYPH ERROR] {}", err);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use omega_glyph::arena_render::{GlyphMode, RenderArena, RenderParams};
    use omega_glyph::codecs::{encode_png_rgb24, load_ppm_p6_bytes, save_ppm_p6};
    use omega_glyph::font_atlas::GlyphAtlas;
    use omega_glyph::scenes::{synthesize_scene_rgb, SceneKind};
    use omega_glyph::server_and_audit::run_all_12_stress_vectors;
    use omega_glyph::subpixel::{braille_char_from_mask, quantize_quadrant_2x2_optimal};

    #[test]
    fn test_font_atlas_and_directional_edges() {
        let atlas = GlyphAtlas::build();
        assert_eq!(atlas.lit_pixels[0], 0);
        let vert = [0.6, 0.05, 0.6, 0.05, 0.6, 0.05];
        let z = [0.0; 6];
        let ch = GlyphAtlas::glyph_char(atlas.quantize_edge_aware(&vert, &z, 0.9, 0.0, 2.4, 1.2));
        assert!(['|', '[', 'I', 'l', '!', '1', '('].contains(&ch));
    }

    #[test]
    fn test_braille_and_quadrant_bijection() {
        assert_eq!(braille_char_from_mask(0x01), '\u{2801}');
        assert_eq!(braille_char_from_mask(0xFF), '\u{28FF}');
        let rgb4 = [[250, 50, 50], [250, 50, 50], [10, 20, 30], [10, 20, 30]];
        let (ch, fg, bg) = quantize_quadrant_2x2_optimal(&rgb4);
        assert_eq!(ch, '\u{2580}');
        assert_eq!(fg, [250, 50, 50]);
        assert_eq!(bg, [10, 20, 30]);
    }

    #[test]
    fn test_zero_alloc_arena_and_png_codec() {
        let atlas = GlyphAtlas::build();
        let mut arena = RenderArena::new(32, 12, 1);
        let mut src = vec![0u8; 256 * 192 * 3];
        synthesize_scene_rgb(SceneKind::PenroseMonolith, 1.0, 256, 192, &mut src, 2);
        let cap0 = arena.ansi_buf.capacity();
        for mode in [
            GlyphMode::EdgeAscii,
            GlyphMode::Braille2x4,
            GlyphMode::Quadrant2x2,
            GlyphMode::HalfBlock1x2,
            GlyphMode::HybridBrailleEdge,
        ] {
            let mut p = RenderParams::default();
            p.mode = mode;
            let tel = arena.quantize_and_emit(&atlas, &src, 256, 192, &p);
            assert!(tel.ansi_bytes > 32);
            assert_eq!(arena.ansi_buf.capacity(), cap0);
        }
        let (rgb, w, h) = arena.rasterize_cells_to_rgb(1);
        let png = encode_png_rgb24(rgb, w, h).unwrap();
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);

        let p_tmp = std::env::temp_dir().join("omega_glyph_unit.ppm");
        save_ppm_p6(&p_tmp, rgb, w, h).unwrap();
        let dec = load_ppm_p6_bytes(&std::fs::read(&p_tmp).unwrap()).unwrap();
        let _ = std::fs::remove_file(&p_tmp);
        assert_eq!(dec.data, rgb);
    }

    #[test]
    fn test_full_12_vector_stress_suite() {
        run_all_12_stress_vectors().expect("12-vector audit must pass cleanly");
    }
}
