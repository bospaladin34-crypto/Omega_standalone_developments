// =============================================================================
// main.rs - Station 16 OmegaGlyph v2.9.0 CLI, 128-Archetype Multi-Subject CSG
// Hybrid GPU+CPU Text-to-Image & Ping-Pong Text-to-Video Renderer (`render-prompt`),
// Image-to-Video (`render-image --frames`), GPU Benchmark (`bench-gpu`), & Studio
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
use omega_glyph::gpu_d3d11::{
    build_blend_subpixels_hlsl, build_bloom_horiz_hlsl, build_bloom_vert_hlsl,
    build_quantize_cells_hlsl, build_specialized_archetype_hlsl, query_gpu_status,
    synthesize_storyboard_hybrid, try_render_storyboard_cells_gpu, ComputeBackendMode,
};
use omega_glyph::audio_synth::AudioSoundscapeMode;
use omega_glyph::prompt_engine::{compile_prompt_storyboard, synthesize_copilot_storyboard, CopilotDirectorStyle, InteractiveCamOrbit, ShotTransitionMode, SubjectArchetype};
use omega_glyph::scenes::{synthesize_scene_rgb, SceneKind};
use omega_glyph::server_and_audit::{
    encode_video_with_backend, encode_video_with_optional_upload, encode_video_with_studio_full,
    print_aba_benchmark, print_gpu_hybrid_benchmark, run_all_38_stress_vectors, serve_http_studio,
};

fn print_help() {
    println!("OmegaGlyph v2.9.0 (Station 16 :: Unified Suite v4.10.0) - Zero-Crate Rust 128-Archetype DirectCompute GPU+CPU 3D & Video Engine");
    println!("Usage:");
    println!("  omega_glyph --stress-test");
    println!("  omega_glyph --list-archetypes");
    println!("  omega_glyph bench [--cols 160] [--rows 45] [--rounds 7]");
    println!("  omega_glyph bench-gpu [--cols 128] [--rows 36] [--frames 36]");
    println!("  omega_glyph render-prompt --prompt \"<description or shot1 -> shot2>\" --out <out.png|.apng|.avi|.mp4|.y4m|.html|.svg|.ans> [--backend auto|gpu|hybrid|cpu] [--mode hybrid-edge] [--cols 150] [--rows 44] [--frames 60] [--fps 24] [--scale 2]");
    println!("  omega_glyph render-image --in <img_path> --out <out.png|.apng|.avi|.mp4|.html|.svg|.ans|.ppm|.bmp> [--prompt \"<optional weather/camera/banner FX>\"] [--frames 60] [--mode hybrid-edge] [--cols 140] [--rows 42] [--scale 2]");
    println!("  omega_glyph render-scene --scene <dark-astral|penrose-monolith|hopf-torus|e8-voronoi|poincare-portal|otri-live|tour> --out <out.png|.apng|.avi|.mp4|.y4m|.html|.svg|.ans> [--mode hybrid-edge] [--cols 140] [--rows 42] [--frames 60] [--fps 30] [--scale 1]");
    println!("  omega_glyph render-video --in <input.mp4|.y4m> --out <out.mp4|.y4m|.avi|.apng> [--mode braille-2x4] [--cols 120] [--rows 36] [--fps 30] [--max-frames 120] [--scale 1]");
    println!("  omega_glyph play [--prompt \"<custom request>\"] [--backend auto|gpu|hybrid|cpu] [--scene dark-astral] [--mode hybrid-edge] [--cols 110] [--rows 32] [--fps 30] [--frames 180]");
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

fn parse_backend_flag(args: &[String]) -> ComputeBackendMode {
    parse_flag_value(args, "--backend")
        .map(|s| ComputeBackendMode::parse(&s))
        .unwrap_or(ComputeBackendMode::AutoHybrid)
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

fn cmd_render_prompt(args: &[String]) -> Result<(), String> {
    let prompt = parse_flag_value(args, "--prompt")
        .ok_or_else(|| "Missing --prompt \"<description>\"".to_string())?;
    let out_str = parse_flag_value(args, "--out")
        .ok_or_else(|| "Missing --out <output_path>".to_string())?;
    let cols = parse_flag_value(args, "--cols")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(140)
        .clamp(12, 512);
    let rows = parse_flag_value(args, "--rows")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(42)
        .clamp(8, 512);
    let scale = parse_flag_value(args, "--scale")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(2)
        .clamp(1, 4);
    let frames = parse_flag_value(args, "--frames")
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(48)
        .max(1);
    let fps = parse_flag_value(args, "--fps")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(24)
        .max(1);
    let time_sec = parse_flag_value(args, "--time")
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(1.65);
    let use_ai = args.iter().any(|a| a == "--ai-copilot" || a == "--ai");
    let raw_avi = args.iter().any(|a| a == "--raw-avi");
    let backend = parse_backend_flag(args);

    if backend != ComputeBackendMode::CpuOnly {
        // Pre-warm GPU device & DXBC shader outside frame timer so reported latency reflects steady state
        let _ = query_gpu_status();
    }

    let no_bloom = args.iter().any(|a| a == "--no-bloom");
    let force_rep = args.iter().any(|a| a == "--repeat" || a == "--infinite");
    let trans_ovr = parse_flag_value(args, "--transition").map(|s| ShotTransitionMode::parse(&s));
    let audio_mode = parse_flag_value(args, "--audio")
        .map(|s| AudioSoundscapeMode::parse(&s))
        .unwrap_or(AudioSoundscapeMode::AutoScene);
    let prog_flag = parse_flag_value(args, "--progress")
        .and_then(|s| s.parse::<f32>().ok())
        .unwrap_or(0.0)
        .clamp(0.0, 0.99999);
    let mut board = compile_prompt_storyboard(&prompt, use_ai);
    if no_bloom {
        for sh_sp in &mut board.shots {
            sh_sp.hdr_bloom_enable = false;
        }
    }
    if let Some(tm) = trans_ovr {
        board.transition_override = Some(tm);
    }
    if force_rep {
        for sh_sp in &mut board.shots {
            if !sh_sp.archetype.is_pure_2d_or_analytic() && sh_sp.domain_repeat_period < 0.5 {
                sh_sp.domain_repeat_period = 5.4;
            }
        }
    }
    let cli_cam = InteractiveCamOrbit {
        yaw_delta: parse_flag_value(args, "--yaw").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0),
        pitch_delta: parse_flag_value(args, "--pitch").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0),
        dist_scale: parse_flag_value(args, "--dist").and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0),
        pan_x: parse_flag_value(args, "--pan-x").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0),
        pan_y: parse_flag_value(args, "--pan-y").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0),
        roll_delta: parse_flag_value(args, "--roll").and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0),
    }
    .sanitized();
    if cli_cam.is_active() {
        board.apply_user_cam(cli_cam);
    }
    let default_mode = board
        .preferred_mode
        .map(GlyphMode::parse)
        .unwrap_or(GlyphMode::HybridBrailleEdge);
    let mut params = parse_render_params(args, default_mode);
    params.sync_output_dec2026 = false;
    params.cursor_home = false;

    let out_path = PathBuf::from(&out_str);
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    if ["apng", "avi", "mp4", "y4m", "wav"].contains(&ext.as_str())
        || (ext == "png" && args.iter().any(|a| a == "--frames"))
    {
        let fmt = if ext == "png" {
            "apng"
        } else if ext == "avi" && raw_avi {
            "avi-raw"
        } else {
            ext.as_str()
        };
        let vid_scale = parse_flag_value(args, "--scale")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 3);
        let t0 = Instant::now();
        let (bytes, _, ow, oh, b_used) = encode_video_with_studio_full(
            Some(&prompt),
            "custom-prompt",
            None,
            false,
            use_ai,
            params.mode,
            cols,
            rows,
            vid_scale,
            frames,
            fps,
            fmt,
            params.worker_threads,
            backend,
            true,
            if no_bloom { Some(false) } else { None },
            trans_ovr,
            audio_mode,
            if force_rep { Some(true) } else { None },
            if cli_cam.is_active() { Some(cli_cam) } else { None },
        )?;
        std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
        let dt = t0.elapsed().as_secs_f64().max(1e-6);
        println!(
            "[OK] Rendered prompt video ({} frames, {}x{} px, {} shots, archetype={}, backend={}) -> {} ({} KB in {:.2} s, {:.1} eff FPS)",
            frames,
            ow,
            oh,
            board.shots.len(),
            board.shots[0].archetype.as_str(),
            b_used,
            out_str,
            bytes.len() / 1024,
            dt,
            (frames as f64) / dt
        );
        return Ok(());
    }

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, scale);
    let sw = cols * 8;
    let sh = rows * 16;
    let t0 = Instant::now();
    let hud = board.hud_banner_at_progress(prog_flag);
    let (tel, b_lbl) = if try_render_storyboard_cells_gpu(
        &board,
        time_sec,
        prog_flag,
        cols,
        rows,
        &params,
        true,
        backend,
        &mut arena.cells,
    ) {
        (
            arena.finalize_cells_in_place_with_hud(&params, hud.as_ref()),
            "gpu-pass1+2",
        )
    } else {
        let mut scene_rgb = vec![0u8; sw * sh * 3];
        let ran_gpu = synthesize_storyboard_hybrid(
            &board,
            time_sec,
            prog_flag,
            sw,
            sh,
            &mut scene_rgb,
            params.worker_threads,
            backend,
        );
        (
            arena.quantize_and_emit_with_hud(&atlas, &scene_rgb, sw, sh, &params, hud.as_ref()),
            if ran_gpu { "gpu+cpu" } else { "cpu" },
        )
    };
    write_single_frame_output(&out_path, &mut arena, scale, &prompt)?;
    let arch_lbl = match board.shots[0].secondary_archetype {
        Some(sec) => format!("{}+{}", board.shots[0].archetype.as_str(), sec.as_str()),
        None => board.shots[0].archetype.as_str().to_string(),
    };
    println!(
        "[OK] Rendered prompt '{}' [archetype={}, backend={}, mode={}, grid={}x{}, scale={}x, {:.1} ms, ANSI={} B ({:.2}x RLE)] -> {}",
        prompt,
        arch_lbl,
        b_lbl,
        params.mode.as_str(),
        cols,
        rows,
        scale,
        t0.elapsed().as_secs_f64() * 1000.0,
        tel.ansi_bytes,
        tel.compression_ratio,
        out_str
    );
    Ok(())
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
    let prompt_fx = parse_flag_value(args, "--prompt");

    let mut params = parse_render_params(args, GlyphMode::HybridBrailleEdge);
    if parse_flag_value(args, "--rle-tol").is_none() {
        params.ansi_rle_tol = 7;
    }
    params.sync_output_dec2026 = false;
    params.cursor_home = false;

    let out_path = PathBuf::from(&out_str);
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    if ["apng", "avi", "mp4", "y4m", "wav"].contains(&ext.as_str()) {
        let frames = parse_flag_value(args, "--frames")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(48)
            .max(2);
        let fps = parse_flag_value(args, "--fps")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(24)
            .max(1);
        let vid_scale = parse_flag_value(args, "--scale")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 3);
        let (bytes, _, ow, oh) = encode_video_with_optional_upload(
            prompt_fx.as_deref(),
            "uploaded-image",
            Some(&img),
            prompt_fx.is_some(),
            false,
            params.mode,
            cols,
            rows,
            vid_scale,
            frames,
            fps,
            &ext,
            params.worker_threads,
        )?;
        std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
        println!(
            "[OK] Rendered animated image video ({} frames, {}x{} px) -> {} ({} KB)",
            frames,
            ow,
            oh,
            out_str,
            bytes.len() / 1024
        );
        return Ok(());
    }

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, scale);
    let t0 = Instant::now();
    let tel = if let Some(ref pfx) = prompt_fx {
        let sw = cols * 8;
        let sh = rows * 16;
        let mut fused = vec![0u8; sw * sh * 3];
        let b = compile_prompt_storyboard(pfx, false);
        omega_glyph::prompt_engine::synthesize_uploaded_image_with_fx(
            &img,
            Some(&b.shots[0]),
            1.2,
            sw,
            sh,
            &mut fused,
            params.worker_threads,
        );
        let hud = b.shots[0].hud_banner_spec();
        arena.quantize_and_emit_with_hud(&atlas, &fused, sw, sh, &params, hud.as_ref())
    } else {
        arena.quantize_and_emit(&atlas, &img.data, img.width, img.height, &params)
    };
    let quant_ms = t0.elapsed().as_secs_f64() * 1000.0;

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
    if parse_flag_value(args, "--prompt").is_some() {
        return cmd_render_prompt(args);
    }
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

    let mut params = parse_render_params(args, GlyphMode::HybridBrailleEdge);
    params.sync_output_dec2026 = false;
    params.cursor_home = false;

    if ["apng", "avi"].contains(&ext.as_str()) {
        let (bytes, _, ow, oh, _) = encode_video_with_backend(
            None,
            &scene_str,
            None,
            false,
            false,
            params.mode,
            cols,
            rows,
            scale,
            frames,
            fps,
            &ext,
            params.worker_threads,
            ComputeBackendMode::AutoHybrid,
        )?;
        std::fs::write(&out_path, &bytes).map_err(|e| e.to_string())?;
        println!(
            "[OK] Rendered {} video frames ({}x{} px) -> {} ({} KB)",
            frames,
            ow,
            oh,
            out_str,
            bytes.len() / 1024
        );
        return Ok(());
    }

    let atlas = GlyphAtlas::build();
    let mut arena = RenderArena::new(cols, rows, scale);
    let sw = cols * 8;
    let sh = rows * 16;
    let mut scene_rgb = vec![0u8; sw * sh * 3];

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

    if out_ext == "avi" || out_ext == "apng" {
        let mut z_scratch = omega_glyph::codecs::ZlibScratch::new();
        let mut z_frames = Vec::new();
        while count < max_frames {
            match y4m_reader(&mut src_buf)? {
                Some((w, h)) => {
                    arena.quantize_and_emit(&atlas, &src_buf[..w * h * 3], w, h, &params);
                    let (rgb, _, _) = arena.rasterize_cells_to_rgb(scale);
                    z_frames.push(omega_glyph::codecs::encode_zlib_rgb24_with_scratch(
                        rgb,
                        out_w,
                        out_h,
                        &mut z_scratch,
                    )?);
                    count += 1;
                }
                None => break,
            }
        }
        let bytes = if out_ext == "apng" {
            omega_glyph::codecs::ApngVideoBuilder::from_zlib_frames(out_w, out_h, fps, &z_frames)?
        } else {
            omega_glyph::codecs::build_avi_mpng_from_zlib_frames(out_w, out_h, fps, &z_frames)?
        };
        std::fs::write(&out_path, bytes).map_err(|e| e.to_string())?;
    } else if out_ext == "mp4" {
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

#[cfg(windows)]
fn enable_windows_virtual_terminal() {
    const STD_OUTPUT_HANDLE: u32 = (-11i32) as u32;
    const ENABLE_PROCESSED_OUTPUT: u32 = 0x0001;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    const CP_UTF8: u32 = 65001;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> *mut std::ffi::c_void;
        fn GetConsoleMode(h_console_handle: *mut std::ffi::c_void, lp_mode: *mut u32) -> i32;
        fn SetConsoleMode(h_console_handle: *mut std::ffi::c_void, dw_mode: u32) -> i32;
        fn SetConsoleOutputCP(w_code_page_id: u32) -> i32;
    }

    unsafe {
        let _ = SetConsoleOutputCP(CP_UTF8);
        let h_out = GetStdHandle(STD_OUTPUT_HANDLE);
        if !h_out.is_null() && (h_out as isize) != -1 {
            let mut mode: u32 = 0;
            if GetConsoleMode(h_out, &mut mode) != 0 {
                let _ = SetConsoleMode(
                    h_out,
                    mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
                );
            }
        }
    }
}

fn cmd_play_terminal(args: &[String]) -> Result<(), String> {
    #[cfg(windows)]
    enable_windows_virtual_terminal();

    let prompt_opt = parse_flag_value(args, "--prompt");
    let use_ai = args.iter().any(|a| a == "--ai-copilot" || a == "--ai");
    let backend = parse_backend_flag(args);
    let board_opt = prompt_opt.as_deref().map(|p| compile_prompt_storyboard(p, use_ai));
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

    if board_opt.is_some() && backend != ComputeBackendMode::CpuOnly {
        let _ = query_gpu_status();
    }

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

    let label = if let Some(ref b) = board_opt {
        b.shots[0].archetype.as_str()
    } else {
        scene.as_str()
    };

    for f in 0..frames {
        let t_f = Instant::now();
        let t_sec = start.elapsed().as_secs_f32();
        let prog = (f as f32) / (frames.max(1) as f32);
        let hud_spec = board_opt.as_ref().and_then(|b| b.hud_banner_at_progress(prog));
        let (tel, b_lbl) = if let Some(ref b) = board_opt {
            if try_render_storyboard_cells_gpu(
                b,
                t_sec,
                prog,
                cols,
                rows,
                &params,
                f == 0,
                backend,
                &mut arena.cells,
            ) {
                (
                    arena.finalize_cells_in_place_with_hud(&params, hud_spec.as_ref()),
                    "gpu-pass1+2",
                )
            } else {
                let ran_gpu = synthesize_storyboard_hybrid(
                    b,
                    t_sec,
                    prog,
                    sw,
                    sh,
                    &mut scene_rgb,
                    params.worker_threads,
                    backend,
                );
                (
                    arena.quantize_and_emit_with_hud(
                        &atlas,
                        &scene_rgb,
                        sw,
                        sh,
                        &params,
                        hud_spec.as_ref(),
                    ),
                    if ran_gpu { "gpu+cpu" } else { "cpu" },
                )
            }
        } else {
            synthesize_scene_rgb(scene, t_sec, sw, sh, &mut scene_rgb, params.worker_threads);
            (
                arena.quantize_and_emit_with_hud(&atlas, &scene_rgb, sw, sh, &params, None),
                "cpu",
            )
        };
        let _ = lock.write_all(&arena.ansi_buf);
        let hud = format!(
            "\x1b[0m [OmegaGlyph v2.9.0] frame={}/{} src={} backend={} mode={} ansi={}B ({:.2}x RLE)   ",
            f + 1,
            frames,
            label,
            b_lbl,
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

fn cmd_dump_hlsl_dir(hlsl_dir: &str) -> Result<(), String> {
    std::fs::create_dir_all(hlsl_dir).map_err(|e| e.to_string())?;
    for a in SubjectArchetype::ALL {
        let p = Path::new(hlsl_dir).join(format!("arch_{:03}_{}.hlsl", a.id(), a.as_str()));
        let src = build_specialized_archetype_hlsl(a, None);
        std::fs::write(p, src.as_bytes()).map_err(|e| e.to_string())?;
    }
    let csg_p = Path::new(hlsl_dir).join("csg_43_27_hoverbike_mecha.hlsl");
    let csg_src = build_specialized_archetype_hlsl(
        SubjectArchetype::NeonHoverbikeAlley,
        Some(SubjectArchetype::MechaSentinel),
    );
    std::fs::write(csg_p, csg_src.as_bytes()).map_err(|e| e.to_string())?;
    let p2_p = Path::new(hlsl_dir).join("pass2_quantize_cells.hlsl");
    std::fs::write(p2_p, build_quantize_cells_hlsl().as_bytes()).map_err(|e| e.to_string())?;
    let bl_p = Path::new(hlsl_dir).join("pass1b_blend_subpixels.hlsl");
    std::fs::write(bl_p, build_blend_subpixels_hlsl().as_bytes()).map_err(|e| e.to_string())?;
    let bh_p = Path::new(hlsl_dir).join("pass1c_bloom_horiz.hlsl");
    std::fs::write(bh_p, build_bloom_horiz_hlsl().as_bytes()).map_err(|e| e.to_string())?;
    let bv_p = Path::new(hlsl_dir).join("pass1d_bloom_vert.hlsl");
    std::fs::write(bv_p, build_bloom_vert_hlsl().as_bytes()).map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let result = if args.len() <= 1 || args.iter().any(|a| a == "--gui") {
        let port = parse_flag_value(&args, "--port").unwrap_or_else(|| "19796".to_string());
        let bind = format!("127.0.0.1:{}", port);
        let gpu = query_gpu_status();
        println!(
            "[OmegaGlyph v2.9.0] Station 16 128-Archetype Hybrid GPU+CPU Studio listening on http://{} (GPU={}: {})",
            bind, gpu.available, gpu.adapter_name
        );
        serve_http_studio(&bind, None)
    } else if args.iter().any(|a| a == "--help" || a == "-h" || a == "help") {
        print_help();
        Ok(())
    } else if args.iter().any(|a| a == "--list-archetypes") {
        for (i, a) in SubjectArchetype::ALL.iter().enumerate() {
            println!("{:03}. {:<32} -> {}", i + 1, a.as_str(), a.sample_prompt());
        }
        Ok(())
    } else if let Some(hlsl_dir) = parse_flag_value(&args, "--dump-hlsl-dir") {
        cmd_dump_hlsl_dir(&hlsl_dir)
    } else if args
        .iter()
        .any(|a| a == "--stress-test" || a == "--self-test" || a == "stress-test")
    {
        run_all_38_stress_vectors()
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
            "bench-gpu" | "gpu-bench" => {
                let cols = parse_flag_value(&args, "--cols")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(128);
                let rows = parse_flag_value(&args, "--rows")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(36);
                let frames = parse_flag_value(&args, "--frames")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(36);
                print_gpu_hybrid_benchmark(cols, rows, frames)
            }
            "render-prompt" | "prompt" => cmd_render_prompt(&args[2..]),
            "copilot" | "storyboard" => {
                let seed = parse_flag_value(&args, "--prompt").unwrap_or_else(|| "dyson sphere swarm, \"OMEGA\"".to_string());
                let style = parse_flag_value(&args, "--style")
                    .map(|s| CopilotDirectorStyle::parse(&s))
                    .unwrap_or(CopilotDirectorStyle::AutoDirector);
                let shots = parse_flag_value(&args, "--shots")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(3);
                let use_ai = args.iter().any(|a| a == "--ai" || a == "--ai-copilot");
                let plan = synthesize_copilot_storyboard(&seed, style, shots, 0, use_ai);
                println!("{}", plan.dsl_prompt);
                Ok(())
            }
            "render-image" => cmd_render_image(&args[2..]),
            "render-scene" => cmd_render_scene(&args[2..]),
            "render-video" => cmd_render_video(&args[2..]),
            "play" => cmd_play_terminal(&args[2..]),
            "serve" => {
                let port =
                    parse_flag_value(&args[2..], "--port").unwrap_or_else(|| "19796".to_string());
                let bind = format!("127.0.0.1:{}", port);
                let gpu = query_gpu_status();
                println!(
                    "[OmegaGlyph v2.9.0] Station 16 128-Archetype Hybrid GPU+CPU Studio listening on http://{} (GPU={}: {})",
                    bind, gpu.available, gpu.adapter_name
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
    use omega_glyph::codecs::{
        build_avi_mpng_from_zlib_frames, encode_png_rgb24, encode_zlib_rgb24_scanlines,
        load_ppm_p6_bytes, save_ppm_p6, ApngVideoBuilder, AviVideoBuilder,
    };
    use omega_glyph::font_atlas::GlyphAtlas;
    use omega_glyph::gpu_d3d11::{
        build_omega_glyph_ubershader_hlsl, build_specialized_archetype_hlsl, is_valid_dxbc_blob,
        DxgiAdapterDesc1, GpuSceneUniforms,
    };
    use omega_glyph::prompt_engine::{
        compile_prompt_storyboard, synthesize_prompt_spec_rgb, SubjectArchetype,
    };
    use omega_glyph::scenes::{synthesize_scene_rgb, SceneKind};
    use omega_glyph::server_and_audit::run_all_38_stress_vectors;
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
            arena.quantize_and_emit(&atlas, &src, 256, 192, &p);
            assert_eq!(arena.ansi_buf.capacity(), cap0);
        }
        let (rgb, w, h) = arena.rasterize_cells_to_rgb(1);
        let png = encode_png_rgb24(rgb, w, h).expect("png");
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);

        let tmp = std::env::temp_dir().join("omega_glyph_ut22.ppm");
        save_ppm_p6(&tmp, rgb, w, h).expect("ppm save");
        let dec = load_ppm_p6_bytes(&std::fs::read(&tmp).expect("ppm read")).expect("ppm parse");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(dec.data, rgb);
    }

    #[test]
    fn test_all_128_archetypes_csg_pure_shadow_and_mpng() {
        assert_eq!(SubjectArchetype::ALL.len(), 128);
        for arch in SubjectArchetype::ALL {
            let b = compile_prompt_storyboard(arch.sample_prompt(), false);
            assert_eq!(b.shots[0].archetype, arch);
        }
        let csg = compile_prompt_storyboard(
            "cyan hoverbike racing beside armored mecha sentinel in rain",
            false,
        );
        assert!(csg.shots[0].secondary_archetype.is_some());

        let mut bh =
            compile_prompt_storyboard("crimson black hole gargantua in void, static", false).shots[0];
        bh.eclipse_overlay = false;
        bh.aurora_overlay = false;
        let mut img = vec![0u8; 64 * 48 * 3];
        synthesize_prompt_spec_rgb(&bh, 0.0, 64, 48, &mut img, 1);
        let idx = (21 * 64 + 32) * 3;
        assert!(img[idx] <= 8 && img[idx + 1] <= 8 && img[idx + 2] <= 8);

        let z0 = encode_zlib_rgb24_scanlines(&img, 64, 48).expect("z0");
        let apng =
            ApngVideoBuilder::from_zlib_frames(64, 48, 24, &[z0.clone(), z0.clone()]).expect("apng");
        assert_eq!(&apng[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let avi = build_avi_mpng_from_zlib_frames(64, 48, 24, &[z0.clone(), z0]).expect("mpng");
        assert_eq!(&avi[0..4], b"RIFF");
        let mut raw_avi = AviVideoBuilder::new(64, 48, 24, 1).expect("raw avi");
        raw_avi.push_rgb_frame(&img).expect("push");
        assert_eq!(&raw_avi.finish().expect("fin")[0..4], b"RIFF");
    }

    #[test]
    fn test_gpu_cbuffer_hlsl_and_hybrid_router() {
        assert_eq!(std::mem::size_of::<GpuSceneUniforms>(), 512);
        if std::mem::size_of::<usize>() == 8 {
            assert_eq!(std::mem::size_of::<DxgiAdapterDesc1>(), 312);
        }
        let hlsl = build_omega_glyph_ubershader_hlsl();
        assert!(hlsl.contains("[numthreads(16, 16, 1)]"));
        assert!(hlsl.contains("eval_sec_sdf"));
        for arch in SubjectArchetype::ALL {
            let s = build_specialized_archetype_hlsl(arch, None);
            assert!(s.contains("void CSMain(") && s.len() < 34000);
        }
        let mut dxbc = vec![0u8; 44];
        dxbc[0..4].copy_from_slice(b"DXBC");
        dxbc[24..28].copy_from_slice(&(44u32.to_le_bytes()));
        dxbc[28..32].copy_from_slice(&(4u32.to_le_bytes()));
        assert!(is_valid_dxbc_blob(&dxbc));

        let b = compile_prompt_storyboard("himeji pagoda blossoms, \"OMEGA\"", false);
        let cb = GpuSceneUniforms::from_spec(&b.shots[0], 1.0, 128, 64);
        assert_eq!(cb.u[0][0], 128.0);
    }

    #[test]
    fn test_crisp_hud_hysteresis_and_apng_delta() {
        let html = omega_glyph::server_and_audit::build_studio_html();
        assert!(html.contains("id=\"hystToggle\""), "STUDIO_HTML must contain hystToggle");
        assert!(html.contains("id=\"bloomToggle\""), "STUDIO_HTML must contain bloomToggle");
        assert!(html.contains("id=\"transPick\""), "STUDIO_HTML must contain transPick");
        assert!(html.contains("id=\"audioPick\""), "STUDIO_HTML must contain audioPick");
        assert!(html.contains("id=\"repToggle\""), "STUDIO_HTML must contain repToggle");
        assert!(html.contains("id=\"btnCopilot\""), "STUDIO_HTML must contain btnCopilot");
        assert!(html.contains("id=\"timeScrub\""), "STUDIO_HTML must contain timeScrub");
        let needle = "getElementById('";
        let mut cur = 0usize;
        let mut dom_checked = 0usize;
        while let Some(pos) = html[cur..].find(needle) {
            let start = cur + pos + needle.len();
            let end_rel = html[start..].find('\'').expect("closing quote in getElementById");
            let id = &html[start..start + end_rel];
            let dq = format!("id=\"{}\"", id);
            let sq = format!("id='{}'", id);
            assert!(
                html.contains(&dq) || html.contains(&sq),
                "Missing DOM id attribute in STUDIO_HTML for getElementById('{}')",
                id
            );
            dom_checked += 1;
            cur = start + end_rel + 1;
        }
        assert!(dom_checked >= 18, "Expected >= 18 DOM ID checks, got {}", dom_checked);

        use omega_glyph::codecs::{
            decode_apng_frames_rgb24, encode_apng_delta_frame_with_scratch, ZlibScratch,
        };
        let atlas = GlyphAtlas::build();
        let b = compile_prompt_storyboard("black hole gargantua, \"OMEGA\"", false);
        let hud = b.shots[0].hud_banner_spec().expect("hud spec");
        let mut arena = RenderArena::new(48, 16, 1);
        let mut src = vec![18u8; 48 * 8 * 16 * 16 * 3];
        synthesize_prompt_spec_rgb(&b.shots[0], 0.2, 48 * 8, 16 * 16, &mut src, 1);
        let mut p = RenderParams::default();
        p.mode = GlyphMode::EdgeAscii;
        arena.quantize_and_emit_with_hud(&atlas, &src, 48 * 8, 16 * 16, &p, Some(&hud));
        let all_txt: String = arena.cells.iter().map(|c| c.ch).collect();
        assert!(all_txt.contains("[  O M E G A  ]"));

        let (r0, w, h) = arena.rasterize_cells_to_rgb(1);
        let f0 = r0.to_vec();
        let mut f1 = f0.clone();
        f1[(5 * w + 7) * 3] ^= 0x7F;
        let mut sc = ZlibScratch::new();
        let d0 = encode_apng_delta_frame_with_scratch(None, &f0, w, h, &mut sc).expect("d0");
        let d1 = encode_apng_delta_frame_with_scratch(Some(&f0), &f1, w, h, &mut sc).expect("d1");
        let d2 = encode_apng_delta_frame_with_scratch(Some(&f1), &f1, w, h, &mut sc).expect("d2");
        assert_eq!((d1.sub_width, d1.sub_height), (1, 1));
        assert_eq!((d2.sub_width, d2.sub_height), (1, 1));
        let apng = ApngVideoBuilder::from_delta_frames(w, h, 24, &[d0, d1, d2]).expect("apng");
        let dec = decode_apng_frames_rgb24(&apng).expect("dec");
        assert_eq!(dec.len(), 3);
        assert_eq!(dec[0].data, f0);
        assert_eq!(dec[1].data, f1);
        assert_eq!(dec[2].data, f1);
    }

    #[test]
    fn test_full_38_stress_suite() {
        run_all_38_stress_vectors().expect("38/38 stress suite must pass");
    }
}
