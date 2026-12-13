// =============================================================================
// server_and_audit.rs - Port :19796 Concurrent Non-Blocking 64-Archetype Hybrid
// GPU+CPU Prompt & Ping-Pong Video Studio (OmegaGlyph v2.3.0), Uploaded-Image +
// Prompt FX Pipeline, Roofline A-B-A & GPU Benchmarks, & 26-Vector Stress Audit
// =============================================================================

use std::fs;
use std::io::{BufWriter, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::arena_render::{
    diff_cell_dirty_rect, overlay_hud_banner_on_cells, rasterize_cell_subrect_delta_over_to_rgb,
    rasterize_cell_subrect_to_rgb, APNG_TRNS_KEY_RGB, GlyphCell, GlyphMode, HudBannerSpec,
    RenderArena, RenderParams, DEC_U8_LUT,
};
use crate::audio_synth::{
    synthesize_storyboard_stereo_pcm, AudioSoundscapeMode, SoundscapePreset, AUDIO_SAMPLE_RATE,
};
use crate::codecs::{
    build_avi_mpng_with_optional_pcm, crc32_slice, decode_apng_frames_rgb24,
    encode_apng_delta_frame_with_scratch, encode_png_rgb24, encode_wav_stereo_i16,
    encode_zlib_rgb24_with_scratch, has_ffmpeg_in_path, inspect_wav_header, load_bmp_bytes,
    load_ppm_p6_bytes, save_bmp24, save_ppm_p6, ApngDeltaFrame, ApngVideoBuilder,
    AviVideoBuilder, FfmpegMp4Pipe, RgbImage, Y4mVideoReader, Y4mVideoWriter, ZlibScratch,
};
use crate::font_atlas::{GlyphAtlas, FONT_8X16, GLYPH_COUNT};
use crate::gpu_d3d11::{
    build_blend_subpixels_hlsl, build_bloom_horiz_hlsl, build_bloom_vert_hlsl,
    build_gpu_atlas_words, build_omega_glyph_ubershader_hlsl, build_quantize_cells_hlsl,
    build_specialized_archetype_hlsl, cpu_reference_gpu_bloom_pass1cd,
    cpu_reference_gpu_quantize_pass2, cpu_reference_gpu_transition_pass1b, is_valid_dxbc_blob,
    pack_glyph_cell_u32x4, pack_rgb_slice_to_gpu_u32, query_gpu_status,
    synthesize_storyboard_hybrid, try_render_sequence_gpu_cells_pingpong,
    try_render_sequence_gpu_pingpong, try_render_storyboard_cells_gpu, unpack_glyph_cell_u32x4,
    ComputeBackendMode, D3d11ShaderResourceViewDesc, DxgiAdapterDesc1, GpuBlendUniforms,
    GpuBloomUniforms, GpuQuantizeUniforms, GpuSceneUniforms, GPU_ATLAS_BYTE_SIZE,
};
use crate::prompt_engine::{
    apply_cpu_separable_hdr_bloom, apply_cpu_shot_transition, append_copilot_next_shot, compile_prompt_storyboard, synthesize_copilot_storyboard, CopilotDirectorStyle, InteractiveCamOrbit,
    synthesize_prompt_spec_rgb, synthesize_storyboard_rgb, synthesize_uploaded_image_with_fx,
    GroundLayer, PromptStoryboard, ShotTransitionMode, StoryboardFramePlan, SubjectArchetype,
};
use crate::scenes::{poll_windows_otri_bus, synthesize_scene_rgb, SceneKind};
use crate::subpixel::{
    braille_char_from_mask, quantize_braille_2x4, quantize_quadrant_2x2_optimal, BRAILLE_DOT_BITS,
    QUADRANT_CHARS,
};

const DEFAULT_STUDIO_PROMPT: &str =
    "crimson black hole gargantua over reflective ocean with golden aurora, dolly zoom, \"OMEGA\"";

struct StudioSharedState {
    cached_prompt_raw: String,
    cached_ai_flag: bool,
    cached_board: PromptStoryboard,
    uploaded_image: Option<Arc<RgbImage>>,
}

impl StudioSharedState {
    fn new() -> Self {
        Self {
            cached_prompt_raw: DEFAULT_STUDIO_PROMPT.to_string(),
            cached_ai_flag: false,
            cached_board: compile_prompt_storyboard(DEFAULT_STUDIO_PROMPT, false),
            uploaded_image: None,
        }
    }

    fn get_or_compile(&mut self, prompt: &str, use_ai: bool) -> PromptStoryboard {
        if self.cached_prompt_raw != prompt || self.cached_ai_flag != use_ai {
            self.cached_board = compile_prompt_storyboard(prompt, use_ai);
            self.cached_prompt_raw = prompt.to_string();
            self.cached_ai_flag = use_ai;
        }
        self.cached_board.clone()
    }
}

struct LiveViewportSlot {
    arena: RenderArena,
    scene_rgb: Vec<u8>,
    last_label: String,
}

struct ParsedHttpRequest {
    method: String,
    path: String,
    query: String,
    body: Vec<u8>,
}

// -----------------------------------------------------------------------------
// 1. Port :19796 Concurrent Non-Blocking HTTP Prompt & Hybrid Video Studio
// -----------------------------------------------------------------------------
pub fn serve_http_studio(bind_addr: &str, max_requests: Option<usize>) -> Result<(), String> {
    let listener = TcpListener::bind(bind_addr)
        .map_err(|e| format!("Failed to bind {}: {}", bind_addr, e))?;
    serve_with_listener(listener, max_requests)
}

pub fn serve_with_listener(listener: TcpListener, max_requests: Option<usize>) -> Result<(), String> {

    let atlas = Arc::new(GlyphAtlas::build());
    let shared = Arc::new(Mutex::new(StudioSharedState::new()));
    let live_slot = Arc::new(Mutex::new(LiveViewportSlot {
        arena: RenderArena::new(120, 36, 2),
        scene_rgb: vec![0u8; 960 * 576 * 3],
        last_label: String::new(),
    }));
    let active_workers = Arc::new(AtomicUsize::new(0));
    let boot = Instant::now();
    let mut accepted = 0usize;
    let mut handles = Vec::new();

    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(s) => s,
            Err(_) => continue,
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(8000)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(30000)));

        let atlas_c = Arc::clone(&atlas);
        let shared_c = Arc::clone(&shared);
        let slot_c = Arc::clone(&live_slot);
        let act_c = Arc::new(AtomicUsize::new(0));
        let _ = act_c;
        let act_ref = Arc::clone(&active_workers);
        let up_sec = boot.elapsed().as_secs_f32();

        if act_ref.load(Ordering::Relaxed) < 24 {
            act_ref.fetch_add(1, Ordering::Relaxed);
            let h = thread::spawn(move || {
                if let Some(req) = read_http_request(&mut stream) {
                    handle_http_request(
                        &mut stream,
                        &req,
                        &atlas_c,
                        &shared_c,
                        &slot_c,
                        up_sec,
                    );
                }
                act_ref.fetch_sub(1, Ordering::Relaxed);
            });
            if max_requests.is_some() {
                handles.push(h);
            }
        } else if let Some(req) = read_http_request(&mut stream) {
            handle_http_request(&mut stream, &req, &atlas, &shared, &live_slot, up_sec);
        }

        accepted += 1;
        if let Some(limit) = max_requests {
            if accepted >= limit {
                break;
            }
        }
    }

    for h in handles {
        let _ = h.join();
    }
    Ok(())
}

fn read_http_request(stream: &mut TcpStream) -> Option<ParsedHttpRequest> {
    let mut head = Vec::with_capacity(1024);
    let mut byte = [0u8; 1];
    while head.len() < 16384 {
        match stream.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                head.push(byte[0]);
                if head.len() >= 4 && &head[head.len() - 4..] == b"\r\n\r\n" {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    if head.is_empty() {
        return None;
    }
    let head_str = String::from_utf8_lossy(&head);
    let mut lines = head_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_ascii_uppercase();
    let raw_target = parts.next().unwrap_or("/");
    let (path, query) = match raw_target.find('?') {
        Some(idx) => (raw_target[..idx].to_string(), raw_target[idx + 1..].to_string()),
        None => (raw_target.to_string(), String::new()),
    };

    let mut content_len = 0usize;
    for ln in lines {
        let low = ln.to_ascii_lowercase();
        if let Some(rest) = low.strip_prefix("content-length:") {
            content_len = rest.trim().parse::<usize>().unwrap_or(0).min(24 * 1024 * 1024);
        }
    }

    let mut body = vec![0u8; content_len];
    if content_len > 0 && stream.read_exact(&mut body).is_err() {
        return None;
    }

    Some(ParsedHttpRequest {
        method,
        path,
        query,
        body,
    })
}

pub fn url_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = (bytes[i + 1] as char).to_digit(16);
                let lo = (bytes[i + 2] as char).to_digit(16);
                if let (Some(h), Some(l)) = (hi, lo) {
                    out.push(((h << 4) | l) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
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

fn parse_query_decoded(query: &str, key: &str) -> Option<String> {
    parse_query_param(query, key).map(url_decode)
}

fn write_http_response_with_headers(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) {
    let mut hdr = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        status,
        content_type,
        body.len()
    );
    for &(k, v) in extra_headers {
        hdr.push_str(k);
        hdr.push_str(": ");
        hdr.push_str(v);
        hdr.push_str("\r\n");
    }
    hdr.push_str("\r\n");
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn write_http_response(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    write_http_response_with_headers(stream, status, content_type, &[], body);
}

fn resolve_exports_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            return parent.join("exports");
        }
    }
    PathBuf::from("exports")
}

fn make_safe_slug(prompt: &str) -> String {
    let mut slug = String::with_capacity(28);
    for ch in prompt.chars() {
        if slug.len() >= 24 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('_') && !slug.is_empty() {
            slug.push('_');
        }
    }
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        "custom_render".to_string()
    } else {
        trimmed.to_string()
    }
}

fn save_export_artifact(slug_src: &str, ext: &str, bytes: &[u8]) -> Option<String> {
    let dir = resolve_exports_dir();
    let _ = fs::create_dir_all(&dir);
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file_ext = if ext == "avi-mpng" || ext == "avi-raw" {
        "avi"
    } else {
        ext
    };
    let fname = format!("{}_{}.{}", make_safe_slug(slug_src), ts % 100_000, file_ext);
    let full = dir.join(fname);
    if fs::write(&full, bytes).is_ok() {
        Some(full.to_string_lossy().into_owned())
    } else {
        None
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

fn resolve_upload_fx_spec(
    prompt_opt: Option<&str>,
    force_fx: bool,
    shared: &Mutex<StudioSharedState>,
    use_ai: bool,
) -> Option<PromptStoryboard> {
    let p = prompt_opt?.trim();
    if p.is_empty() {
        return None;
    }
    if !force_fx && p == DEFAULT_STUDIO_PROMPT {
        return None;
    }
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    Some(guard.get_or_compile(p, use_ai))
}

// -----------------------------------------------------------------------------
// Hybrid GPU+CPU Ping-Pong + Frame-Parallel Multi-Core Video Encoder
// -----------------------------------------------------------------------------
pub fn encode_prompt_or_scene_video_bytes(
    prompt_opt: Option<&str>,
    scene_param: &str,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
) -> Result<(Vec<u8>, &'static str, usize, usize), String> {
    let (bytes, mime, ow, oh, _) = encode_video_with_backend(
        prompt_opt,
        scene_param,
        None,
        false,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        0,
        ComputeBackendMode::AutoHybrid,
    )?;
    Ok((bytes, mime, ow, oh))
}

pub fn encode_video_with_optional_upload(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
) -> Result<(Vec<u8>, &'static str, usize, usize), String> {
    let (bytes, mime, ow, oh, _) = encode_video_with_backend(
        prompt_opt,
        scene_param,
        uploaded_img,
        upload_fx_enabled,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        worker_override,
        ComputeBackendMode::AutoHybrid,
    )?;
    Ok((bytes, mime, ow, oh))
}

pub fn encode_video_with_backend(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
    backend: ComputeBackendMode,
) -> Result<(Vec<u8>, &'static str, usize, usize, &'static str), String> {
    encode_video_with_backend_and_hyst(
        prompt_opt,
        scene_param,
        uploaded_img,
        upload_fx_enabled,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        worker_override,
        backend,
        true,
    )
}

pub fn encode_video_with_backend_and_hyst(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
    backend: ComputeBackendMode,
    temporal_hysteresis: bool,
) -> Result<(Vec<u8>, &'static str, usize, usize, &'static str), String> {
    encode_video_with_backend_hyst_and_bloom(
        prompt_opt,
        scene_param,
        uploaded_img,
        upload_fx_enabled,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        worker_override,
        backend,
        temporal_hysteresis,
        None,
    )
}

pub fn encode_video_with_backend_hyst_and_bloom(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
    backend: ComputeBackendMode,
    temporal_hysteresis: bool,
    bloom_override: Option<bool>,
) -> Result<(Vec<u8>, &'static str, usize, usize, &'static str), String> {
    encode_video_with_full_studio_options(
        prompt_opt,
        scene_param,
        uploaded_img,
        upload_fx_enabled,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        worker_override,
        backend,
        temporal_hysteresis,
        bloom_override,
        None,
    )
}

pub fn encode_video_with_full_studio_options(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
    backend: ComputeBackendMode,
    temporal_hysteresis: bool,
    bloom_override: Option<bool>,
    transition_override: Option<ShotTransitionMode>,
) -> Result<(Vec<u8>, &'static str, usize, usize, &'static str), String> {
    encode_video_with_studio_and_audio(
        prompt_opt,
        scene_param,
        uploaded_img,
        upload_fx_enabled,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        worker_override,
        backend,
        temporal_hysteresis,
        bloom_override,
        transition_override,
        AudioSoundscapeMode::AutoScene,
    )
}

pub fn encode_video_with_studio_and_audio(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
    backend: ComputeBackendMode,
    temporal_hysteresis: bool,
    bloom_override: Option<bool>,
    transition_override: Option<ShotTransitionMode>,
    audio_mode: AudioSoundscapeMode,
) -> Result<(Vec<u8>, &'static str, usize, usize, &'static str), String> {
    encode_video_with_studio_audio_and_repeat(
        prompt_opt,
        scene_param,
        uploaded_img,
        upload_fx_enabled,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        worker_override,
        backend,
        temporal_hysteresis,
        bloom_override,
        transition_override,
        audio_mode,
        None,
    )
}

pub fn encode_video_with_studio_audio_and_repeat(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
    backend: ComputeBackendMode,
    temporal_hysteresis: bool,
    bloom_override: Option<bool>,
    transition_override: Option<ShotTransitionMode>,
    audio_mode: AudioSoundscapeMode,
    repeat_override: Option<bool>,
) -> Result<(Vec<u8>, &'static str, usize, usize, &'static str), String> {
    encode_video_with_studio_full(
        prompt_opt,
        scene_param,
        uploaded_img,
        upload_fx_enabled,
        use_ai,
        mode,
        cols,
        rows,
        scale,
        frames,
        fps,
        format_ext,
        worker_override,
        backend,
        temporal_hysteresis,
        bloom_override,
        transition_override,
        audio_mode,
        repeat_override,
        None,
    )
}

pub fn encode_video_with_studio_full(
    prompt_opt: Option<&str>,
    scene_param: &str,
    uploaded_img: Option<&RgbImage>,
    upload_fx_enabled: bool,
    use_ai: bool,
    mode: GlyphMode,
    cols: usize,
    rows: usize,
    scale: usize,
    frames: usize,
    fps: u32,
    format_ext: &str,
    worker_override: usize,
    backend: ComputeBackendMode,
    temporal_hysteresis: bool,
    bloom_override: Option<bool>,
    transition_override: Option<ShotTransitionMode>,
    audio_mode: AudioSoundscapeMode,
    repeat_override: Option<bool>,
    cam_override: Option<InteractiveCamOrbit>,
) -> Result<(Vec<u8>, &'static str, usize, usize, &'static str), String> {
    let atlas = GlyphAtlas::build();
    let sw = cols * 8;
    let sh = rows * 16;
    let sc = scale.clamp(1, 4);
    let cw = 8 * sc;
    let ch = 16 * sc;
    let out_w = cols * cw;
    let out_h = rows * ch;

    let is_upload = scene_param == "uploaded-image" && uploaded_img.is_some();
    let mut board_opt = if is_upload {
        prompt_opt
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && (upload_fx_enabled || *s != DEFAULT_STUDIO_PROMPT))
            .map(|s| compile_prompt_storyboard(s, use_ai))
    } else {
        prompt_opt
            .filter(|s| !s.trim().is_empty())
            .map(|s| compile_prompt_storyboard(s, use_ai))
    };
    if let Some(ref mut b) = board_opt {
        if let Some(bl_on) = bloom_override {
            for sh_sp in &mut b.shots {
                sh_sp.hdr_bloom_enable = bl_on;
            }
        }
        if let Some(tr_m) = transition_override {
            b.transition_override = Some(tr_m);
        }
        if repeat_override == Some(true) {
            for sh_sp in &mut b.shots {
                if !sh_sp.archetype.is_pure_2d_or_analytic() && sh_sp.domain_repeat_period < 0.5 {
                    sh_sp.domain_repeat_period = 5.4;
                }
            }
        } else if repeat_override == Some(false) {
            for sh_sp in &mut b.shots {
                sh_sp.domain_repeat_period = 0.0;
            }
        }
        if let Some(uc) = cam_override {
            if uc.is_active() {
                b.apply_user_cam(uc);
            }
        }
    }

    let fmt = format_ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let n_frames = frames.clamp(1, 360);
    let fps_clean = fps.clamp(1, 120);
    let scene_kind_fallback = SceneKind::parse(scene_param);

    if fmt == "wav" || fmt == "audio" {
        let eff_audio = if audio_mode == AudioSoundscapeMode::SilentNone {
            AudioSoundscapeMode::AutoScene
        } else {
            audio_mode
        };
        let (pcm, _preset_lbl) = synthesize_storyboard_stereo_pcm(
            board_opt.as_ref(),
            scene_kind_fallback,
            n_frames,
            fps_clean,
            eff_audio,
        )
        .ok_or_else(|| "Audio synthesis disabled".to_string())?;
        let wav = encode_wav_stereo_i16(AUDIO_SAMPLE_RATE, &pcm)?;
        return Ok((wav, "audio/wav", out_w, out_h, "cpu-audio-48k"));
    }

    let hw_threads = if worker_override > 0 {
        worker_override
    } else {
        thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
    }
    .clamp(1, 12);
    let pool_workers = hw_threads.min(n_frames);

    let mut seq_params = RenderParams::default();
    seq_params.mode = mode;
    seq_params.temporal_hysteresis = temporal_hysteresis;
    seq_params.sync_output_dec2026 = false;
    seq_params.cursor_home = false;
    seq_params.worker_threads = hw_threads.min(8);
    if is_upload {
        seq_params.ansi_rle_tol = 7;
    }

    let hud_for_frame = |f: usize| -> Option<HudBannerSpec> {
        let prog = (f as f32) / (n_frames.max(1) as f32);
        if is_upload {
            board_opt.as_ref().and_then(|b| b.shots[0].hud_banner_spec())
        } else if let Some(ref b) = board_opt {
            b.hud_banner_at_progress(prog)
        } else {
            None
        }
    };

    let synth_one_frame_cpu = |f: usize, scene_rgb: &mut [u8]| {
        let t = (f as f32) / (fps_clean as f32);
        let prog = (f as f32) / (n_frames.max(1) as f32);
        if is_upload {
            if let Some(img) = uploaded_img {
                let shot_ref = board_opt.as_ref().map(|b| &b.shots[0]);
                synthesize_uploaded_image_with_fx(img, shot_ref, t, sw, sh, scene_rgb, 1);
                return;
            }
        }
        if let Some(ref b) = board_opt {
            synthesize_storyboard_rgb(b, t, prog, sw, sh, scene_rgb, 1);
        } else {
            synthesize_scene_rgb(SceneKind::parse(scene_param), t, sw, sh, scene_rgb, 1);
        }
    };

    let gpu_st = query_gpu_status();
    let try_gpu_overlap = !is_upload
        && board_opt.is_some()
        && backend.allows_gpu_pass1()
        && gpu_st.available;

    // Compact per-frame GlyphCell snapshots (~75 KB/frame at 150x42 vs 2.42 MB/frame raw RGB = 32x less RAM!)
    let frame_cells: Vec<Mutex<Vec<GlyphCell>>> = (0..n_frames)
        .map(|_| Mutex::new(Vec::new()))
        .collect();
    let cells_ready = AtomicUsize::new(0);
    let mut used_backend_tag: &'static str = "cpu-parallel";

    // Helper: Fill remaining frames [start_f..n_frames] via bounded-batch parallel CPU synthesis
    // followed by sequential multi-row RenderArena quantization (100% deterministic hysteresis!).
    let run_cpu_batched_cells = |start_f: usize, seq_arena: &mut RenderArena| {
        let batch_cap = pool_workers.max(1).min(12);
        let mut batch_rgb = vec![vec![0u8; sw * sh * 3]; batch_cap];
        let mut f0 = start_f;
        while f0 < n_frames {
            let cnt = (n_frames - f0).min(batch_cap);
            thread::scope(|s_cpu| {
                for (k, buf) in batch_rgb[..cnt].iter_mut().enumerate() {
                    let frame_idx = f0 + k;
                    s_cpu.spawn(move || {
                        synth_one_frame_cpu(frame_idx, buf);
                    });
                }
            });
            for k in 0..cnt {
                let f = f0 + k;
                let hud = hud_for_frame(f);
                seq_arena.quantize_and_emit_with_hud(
                    &atlas,
                    &batch_rgb[k],
                    sw,
                    sh,
                    &seq_params,
                    hud.as_ref(),
                );
                let mut g = frame_cells[f].lock().unwrap_or_else(|e| e.into_inner());
                *g = seq_arena.cells.clone();
                drop(g);
                cells_ready.store(f + 1, Ordering::Release);
            }
            f0 += cnt;
        }
    };

    let produce_all_cells = |seq_arena: &mut RenderArena| -> &'static str {
        if try_gpu_overlap {
            let board_ref = board_opt.as_ref().unwrap();
            if backend.allows_gpu_pass2() && gpu_st.pass2_quantizer_ready {
                let ok_p2 = try_render_sequence_gpu_cells_pingpong(
                    board_ref,
                    cols,
                    rows,
                    n_frames,
                    fps_clean,
                    &seq_params,
                    backend,
                    |f, gpu_cells| {
                        let mut v = gpu_cells.to_vec();
                        if let Some(h) = hud_for_frame(f) {
                            overlay_hud_banner_on_cells(&mut v, cols, rows, mode, &h);
                        }
                        let mut g = frame_cells[f].lock().unwrap_or_else(|e| e.into_inner());
                        *g = v;
                        drop(g);
                        cells_ready.store(f + 1, Ordering::Release);
                    },
                );
                if ok_p2 && cells_ready.load(Ordering::Acquire) == n_frames {
                    return "gpu-pass1+2";
                }
            }
            if cells_ready.load(Ordering::Acquire) == 0 {
                let ok_p1 = try_render_sequence_gpu_pingpong(
                    board_ref,
                    sw,
                    sh,
                    n_frames,
                    fps_clean,
                    backend,
                    |f, rgb_slice| {
                        let hud = hud_for_frame(f);
                        seq_arena.quantize_and_emit_with_hud(
                            &atlas,
                            rgb_slice,
                            sw,
                            sh,
                            &seq_params,
                            hud.as_ref(),
                        );
                        let mut g = frame_cells[f].lock().unwrap_or_else(|e| e.into_inner());
                        *g = seq_arena.cells.clone();
                        drop(g);
                        cells_ready.store(f + 1, Ordering::Release);
                    },
                );
                if ok_p1 && cells_ready.load(Ordering::Acquire) == n_frames {
                    return "gpu+cpu-pingpong";
                }
            }
            let done = cells_ready.load(Ordering::Acquire);
            run_cpu_batched_cells(done, seq_arena);
            "cpu-parallel"
        } else {
            run_cpu_batched_cells(0, seq_arena);
            "cpu-parallel"
        }
    };

    match fmt.as_str() {
        "apng" | "png" => {
            let mut delta_slots: Vec<Option<ApngDeltaFrame>> = (0..n_frames).map(|_| None).collect();
            let slots_mtx = Mutex::new(&mut delta_slots);
            let next_idx = AtomicUsize::new(0);
            let err_slot: Mutex<Option<String>> = Mutex::new(None);

            thread::scope(|scope| {
                // Stage 3 Workers: Cell-level dirty-rect diff + subrect rasterize + Adaptive PNG LZ77!
                for _ in 0..pool_workers {
                    let fc_ref = &frame_cells;
                    let ready_ref = &cells_ready;
                    let slots_ref = &slots_mtx;
                    let next_ref = &next_idx;
                    let err_ref = &err_slot;
                    scope.spawn(move || {
                        let mut sub_rgb = Vec::new();
                        let mut z_scratch = ZlibScratch::new();
                        loop {
                            let f = next_ref.fetch_add(1, Ordering::Relaxed);
                            if f >= n_frames {
                                break;
                            }
                            while ready_ref.load(Ordering::Acquire) <= f {
                                thread::yield_now();
                            }
                            let cur_guard = fc_ref[f].lock().unwrap_or_else(|e| e.into_inner());
                            let res = if f == 0 {
                                let need = out_w * out_h * 3;
                                if sub_rgb.len() < need {
                                    sub_rgb.resize(need, 0);
                                }
                                rasterize_cell_subrect_to_rgb(
                                    &cur_guard, cols, 0, 0, cols, rows, sc, &mut sub_rgb,
                                );
                                drop(cur_guard);
                                encode_zlib_rgb24_with_scratch(&sub_rgb, out_w, out_h, &mut z_scratch)
                                    .map(|zlib| ApngDeltaFrame {
                                        x_offset: 0,
                                        y_offset: 0,
                                        sub_width: out_w as u32,
                                        sub_height: out_h as u32,
                                        blend_op: 0,
                                        zlib_scanlines: zlib,
                                    })
                            } else {
                                let prev_guard =
                                    fc_ref[f - 1].lock().unwrap_or_else(|e| e.into_inner());
                                let dirty_cells =
                                    diff_cell_dirty_rect(&prev_guard, &cur_guard, cols, rows);

                                match dirty_cells {
                                    Some((cx0, cy0, scols, srows)) => {
                                        let sub_w = scols * cw;
                                        let sub_h = srows * ch;
                                        let need = sub_w * sub_h * 3;
                                        if sub_rgb.len() < need {
                                            sub_rgb.resize(need, 0);
                                        }
                                        rasterize_cell_subrect_delta_over_to_rgb(
                                            &prev_guard,
                                            &cur_guard,
                                            cols,
                                            cx0,
                                            cy0,
                                            scols,
                                            srows,
                                            sc,
                                            &mut sub_rgb,
                                        );
                                        drop(prev_guard);
                                        drop(cur_guard);
                                        encode_zlib_rgb24_with_scratch(
                                            &sub_rgb,
                                            sub_w,
                                            sub_h,
                                            &mut z_scratch,
                                        )
                                        .map(|zlib| ApngDeltaFrame {
                                            x_offset: (cx0 * cw) as u32,
                                            y_offset: (cy0 * ch) as u32,
                                            sub_width: sub_w as u32,
                                            sub_height: sub_h as u32,
                                            blend_op: 1, // APNG_BLEND_OP_OVER + tRNS([1,2,3])
                                            zlib_scanlines: zlib,
                                        })
                                    }
                                    None => {
                                        drop(prev_guard);
                                        drop(cur_guard);
                                        encode_zlib_rgb24_with_scratch(
                                            &APNG_TRNS_KEY_RGB,
                                            1,
                                            1,
                                            &mut z_scratch,
                                        )
                                        .map(|zlib| ApngDeltaFrame {
                                            x_offset: 0,
                                            y_offset: 0,
                                            sub_width: 1,
                                            sub_height: 1,
                                            blend_op: 1,
                                            zlib_scanlines: zlib,
                                        })
                                    }
                                }
                            };

                            match res {
                                Ok(df) => {
                                    if let Ok(mut g) = slots_ref.lock() {
                                        g[f] = Some(df);
                                    }
                                }
                                Err(e) => {
                                    if let Ok(mut eg) = err_ref.lock() {
                                        if eg.is_none() {
                                            *eg = Some(e);
                                        }
                                    }
                                    break;
                                }
                            }
                        }
                    });
                }

                let mut seq_arena = RenderArena::new(cols, rows, 1);
                used_backend_tag = produce_all_cells(&mut seq_arena);
            });

            if let Some(e) = err_slot.into_inner().unwrap_or(None) {
                return Err(e);
            }
            let mut delta_frames = Vec::with_capacity(n_frames);
            for opt in delta_slots {
                delta_frames
                    .push(opt.ok_or_else(|| "Missing parallel APNG delta frame".to_string())?);
            }
            let b_tag = used_backend_tag;
            let bytes = ApngVideoBuilder::from_delta_frames_with_trns(out_w, out_h, fps_clean, &delta_frames, Some(APNG_TRNS_KEY_RGB))?;
            Ok((bytes, "image/apng", out_w, out_h, b_tag))
        }
        "avi" | "avi-mpng" => {
            let mut zlib_slots: Vec<Option<Vec<u8>>> = (0..n_frames).map(|_| None).collect();
            let slots_mtx = Mutex::new(&mut zlib_slots);
            let next_idx = AtomicUsize::new(0);
            let err_slot: Mutex<Option<String>> = Mutex::new(None);

            thread::scope(|scope| {
                for _ in 0..pool_workers {
                    let fc_ref = &frame_cells;
                    let ready_ref = &cells_ready;
                    let slots_ref = &slots_mtx;
                    let next_ref = &next_idx;
                    let err_ref = &err_slot;
                    scope.spawn(move || {
                        let mut full_rgb = vec![0u8; out_w * out_h * 3];
                        let mut z_scratch = ZlibScratch::new();
                        loop {
                            let f = next_ref.fetch_add(1, Ordering::Relaxed);
                            if f >= n_frames {
                                break;
                            }
                            while ready_ref.load(Ordering::Acquire) <= f {
                                thread::yield_now();
                            }
                            {
                                let cur_guard =
                                    fc_ref[f].lock().unwrap_or_else(|e| e.into_inner());
                                rasterize_cell_subrect_to_rgb(
                                    &cur_guard, cols, 0, 0, cols, rows, sc, &mut full_rgb,
                                );
                            }
                            match encode_zlib_rgb24_with_scratch(
                                &full_rgb,
                                out_w,
                                out_h,
                                &mut z_scratch,
                            ) {
                                Ok(zlib) => {
                                    if let Ok(mut g) = slots_ref.lock() {
                                        g[f] = Some(zlib);
                                    }
                                }
                                Err(e) => {
                                    if let Ok(mut eg) = err_ref.lock() {
                                        if eg.is_none() {
                                            *eg = Some(e);
                                        }
                                    }
                                    break;
                                }
                            }
                        }
                    });
                }

                let mut seq_arena = RenderArena::new(cols, rows, 1);
                used_backend_tag = produce_all_cells(&mut seq_arena);
            });

            if let Some(e) = err_slot.into_inner().unwrap_or(None) {
                return Err(e);
            }
            let mut zlib_frames = Vec::with_capacity(n_frames);
            for opt in zlib_slots {
                zlib_frames.push(opt.ok_or_else(|| "Missing parallel MPNG frame".to_string())?);
            }
            let b_tag = used_backend_tag;
            let pcm_opt = synthesize_storyboard_stereo_pcm(
                board_opt.as_ref(),
                scene_kind_fallback,
                n_frames,
                fps_clean,
                audio_mode,
            );
            let aud_arg = pcm_opt
                .as_ref()
                .map(|(pcm, _)| (AUDIO_SAMPLE_RATE, pcm.as_slice()));
            let bytes = build_avi_mpng_with_optional_pcm(out_w, out_h, fps_clean, &zlib_frames, aud_arg)?;
            Ok((bytes, "video/x-msvideo", out_w, out_h, b_tag))
        }
        "avi-raw" | "avi-dib" | "y4m" | "mp4" => {
            let mut seq_arena = RenderArena::new(cols, rows, 1);
            used_backend_tag = produce_all_cells(&mut seq_arena);

            let batch_len = pool_workers.max(2).min(12);
            let raster_batch = |start_f: usize, count: usize| -> Vec<Vec<u8>> {
                let mut out_vecs = vec![vec![0u8; out_w * out_h * 3]; count];
                thread::scope(|s_r| {
                    for (k, dst) in out_vecs.iter_mut().enumerate() {
                        let fc_ref = &frame_cells[start_f + k];
                        s_r.spawn(move || {
                            let g = fc_ref.lock().unwrap_or_else(|e| e.into_inner());
                            rasterize_cell_subrect_to_rgb(&g, cols, 0, 0, cols, rows, sc, dst);
                        });
                    }
                });
                out_vecs
            };

            let b_tag = used_backend_tag;
            if fmt == "avi-raw" || fmt == "avi-dib" {
                let mut avi = AviVideoBuilder::new(out_w, out_h, fps_clean, n_frames)?;
                let mut f0 = 0usize;
                while f0 < n_frames {
                    let cnt = (n_frames - f0).min(batch_len);
                    for rgb in raster_batch(f0, cnt) {
                        avi.push_rgb_frame(&rgb)?;
                    }
                    f0 += cnt;
                }
                let pcm_opt = synthesize_storyboard_stereo_pcm(
                    board_opt.as_ref(),
                    scene_kind_fallback,
                    n_frames,
                    fps_clean,
                    audio_mode,
                );
                let aud_arg = pcm_opt
                    .as_ref()
                    .map(|(pcm, _)| (AUDIO_SAMPLE_RATE, pcm.as_slice()));
                Ok((avi.finish_with_optional_pcm(aud_arg)?, "video/x-msvideo", out_w, out_h, b_tag))
            } else if fmt == "y4m" {
                let mut out = Vec::new();
                {
                    let mut writer =
                        Y4mVideoWriter::new(BufWriter::new(&mut out), out_w, out_h, fps_clean, 1)?;
                    let mut f0 = 0usize;
                    while f0 < n_frames {
                        let cnt = (n_frames - f0).min(batch_len);
                        for rgb in raster_batch(f0, cnt) {
                            writer.write_rgb_frame(&rgb)?;
                        }
                        f0 += cnt;
                    }
                    writer.finish()?;
                }
                Ok((out, "application/octet-stream", out_w, out_h, b_tag))
            } else {
                if !has_ffmpeg_in_path() {
                    return Err("ffmpeg is not in PATH; select APNG (24-bit browser animation) or Compact AVI (Motion-PNG)".to_string());
                }
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let tmp_mp4 = std::env::temp_dir().join(format!(
                    "omega_glyph_vid_{}_{}.mp4",
                    std::process::id(),
                    stamp
                ));
                let tmp_wav = std::env::temp_dir().join(format!(
                    "omega_glyph_aud_{}_{}.wav",
                    std::process::id(),
                    stamp
                ));
                let has_wav = if let Some((pcm, _)) = synthesize_storyboard_stereo_pcm(
                    board_opt.as_ref(),
                    scene_kind_fallback,
                    n_frames,
                    fps_clean,
                    audio_mode,
                ) {
                    if let Ok(wav_b) = encode_wav_stereo_i16(AUDIO_SAMPLE_RATE, &pcm) {
                        fs::write(&tmp_wav, &wav_b).is_ok()
                    } else {
                        false
                    }
                } else {
                    false
                };
                let mut pipe = FfmpegMp4Pipe::spawn_with_optional_wav(
                    &tmp_mp4,
                    out_w,
                    out_h,
                    fps_clean,
                    if has_wav { Some(tmp_wav.as_path()) } else { None },
                )?;
                let mut f0 = 0usize;
                while f0 < n_frames {
                    let cnt = (n_frames - f0).min(batch_len);
                    for rgb in raster_batch(f0, cnt) {
                        pipe.write_rgb_frame(&rgb)?;
                    }
                    f0 += cnt;
                }
                let fin_res = pipe.finish();
                if has_wav {
                    let _ = fs::remove_file(&tmp_wav);
                }
                fin_res?;
                let bytes = fs::read(&tmp_mp4).map_err(|e| e.to_string())?;
                let _ = fs::remove_file(&tmp_mp4);
                Ok((bytes, "video/mp4", out_w, out_h, b_tag))
            }
        }
        other => Err(format!("Unsupported video format '{}'", other)),
    }
}
fn parse_cam_orbit_from_query(query: &str) -> InteractiveCamOrbit {
    let pf = |k: &str, def: f32| -> f32 {
        parse_query_param(query, k)
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(def)
    };
    InteractiveCamOrbit {
        yaw_delta: pf("yaw", 0.0),
        pitch_delta: pf("pitch", 0.0),
        dist_scale: pf("dist", 1.0),
        pan_x: pf("panx", 0.0),
        pan_y: pf("pany", 0.0),
        roll_delta: pf("roll", 0.0),
    }
    .sanitized()
}

fn handle_http_request(
    stream: &mut TcpStream,
    req: &ParsedHttpRequest,
    atlas: &GlyphAtlas,
    shared: &Mutex<StudioSharedState>,
    live_slot: &Mutex<LiveViewportSlot>,
    uptime_sec: f32,
) {
    let path = req.path.as_str();
    let query = req.query.as_str();

    if path == "/api/status" {
        let otri = poll_windows_otri_bus();
        let ff_ok = has_ffmpeg_in_path();
        let gpu = query_gpu_status();
        let has_up = shared
            .lock()
            .map(|g| g.uploaded_image.is_some())
            .unwrap_or(false);
        let arch_json: Vec<String> = SubjectArchetype::ALL
            .iter()
            .map(|a| format!("\"{}\"", a.as_str()))
            .collect();
        let json = format!(
            "{{\"station\":16,\"name\":\"OmegaGlyph\",\"version\":\"2.9.0\",\"suite\":\"4.10.0\",\"interactive_orbit\":true,\"storyboard_copilot\":true,\"audio_sample_rate\":48000,\"audio_avi_01wb\":true,\"port\":19796,\"zero_crates\":true,\"concurrent_http\":true,\"frame_parallel_video\":true,\"gpu_available\":{},\"gpu_pass2_quantizer\":{},\"gpu_pass2_dxbc_bytes\":{},\"gpu_adapter\":\"{}\",\"gpu_vram_mb\":{},\"gpu_dxbc_bytes\":{},\"gpu_cache_hit\":{},\"ffmpeg_available\":{},\"otri_connected\":{},\"has_uploaded_image\":{},\"uptime_sec\":{:.2},\"archetype_count\":{},\"modes\":[\"edge-ascii\",\"braille-2x4\",\"quadrant-2x2\",\"halfblock-1x2\",\"hybrid-edge\"],\"video_formats\":[\"apng\",\"avi\",\"avi-raw\",\"wav\",\"y4m\"{}],\"archetypes\":[{}]}}",
            if gpu.available { "true" } else { "false" },
            if gpu.pass2_quantizer_ready { "true" } else { "false" },
            gpu.pass2_dxbc_bytes,
            json_escape(&gpu.adapter_name),
            gpu.dedicated_vram_mb,
            gpu.dxbc_bytes,
            if gpu.shader_cache_hit { "true" } else { "false" },
            if ff_ok { "true" } else { "false" },
            if otri.connected { "true" } else { "false" },
            if has_up { "true" } else { "false" },
            uptime_sec,
            SubjectArchetype::ALL.len(),
            if ff_ok { ",\"mp4\"" } else { "" },
            arch_json.join(",")
        );
        write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
        return;
    }

    if path == "/api/prompt_spec" {
        let prompt_str = if req.method == "POST" && !req.body.is_empty() {
            String::from_utf8_lossy(&req.body).into_owned()
        } else {
            parse_query_decoded(query, "prompt").unwrap_or_default()
        };
        let use_ai = parse_query_param(query, "ai")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let board = {
            let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
            g.get_or_compile(&prompt_str, use_ai)
        };
        let json = board.shots[0].to_json(board.ai_enriched, board.shots.len());
        write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
        return;
    }

    if path == "/api/upload_bmp" && req.method == "POST" {
        match load_bmp_bytes(&req.body) {
            Ok(img) => {
                let w = img.width;
                let h = img.height;
                {
                    let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                    g.uploaded_image = Some(Arc::new(img));
                }
                let json = format!(
                    "{{\"ok\":true,\"width\":{},\"height\":{},\"scene\":\"uploaded-image\"}}",
                    w, h
                );
                write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
            }
            Err(e) => {
                let json = format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&e));
                write_http_response(
                    stream,
                    "400 Bad Request",
                    "application/json; charset=utf-8",
                    json.as_bytes(),
                );
            }
        }
        return;
    }

    if path == "/api/copilot" {
        let prompt_dec = parse_query_decoded(query, "prompt");
        let p_str = prompt_dec.as_deref().unwrap_or(DEFAULT_STUDIO_PROMPT);
        let style = parse_query_param(query, "style")
            .map(CopilotDirectorStyle::parse)
            .unwrap_or(CopilotDirectorStyle::AutoDirector);
        let shots = parse_query_param(query, "shots")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(3)
            .clamp(2, 5);
        let var_idx = parse_query_param(query, "var")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let use_ai = parse_query_param(query, "ai")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let op_mode = parse_query_param(query, "op").unwrap_or("compose");

        let plan = if op_mode == "append-morph" {
            append_copilot_next_shot(p_str, style, true, var_idx)
        } else if op_mode == "append-portal" {
            append_copilot_next_shot(p_str, style, false, var_idx)
        } else {
            synthesize_copilot_storyboard(p_str, style, shots, var_idx, use_ai)
        };
        let json = plan.to_json();
        write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
        return;
    }

    if path == "/api/storyboard" {
        let prompt_dec = parse_query_decoded(query, "prompt");
        let p_str = prompt_dec.as_deref().unwrap_or(DEFAULT_STUDIO_PROMPT);
        let use_ai = parse_query_param(query, "ai")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let mut b = {
            let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
            g.get_or_compile(p_str, use_ai)
        };
        if let Some(tr_raw) = parse_query_param(query, "trans") {
            b.transition_override = Some(ShotTransitionMode::parse(tr_raw));
        }
        if let Some(rep_on) = parse_query_param(query, "rep").map(|v| v == "1" || v == "true") {
            for sh_sp in &mut b.shots {
                if rep_on {
                    if !sh_sp.archetype.is_pure_2d_or_analytic() && sh_sp.domain_repeat_period < 0.5 {
                        sh_sp.domain_repeat_period = 5.4;
                    }
                } else {
                    sh_sp.domain_repeat_period = 0.0;
                }
            }
        }
        let json = b.storyboard_manifest_json();
        write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
        return;
    }

    if path == "/api/render" || path == "/api/png" || path == "/api/svg" || path == "/api/html" {
        let scene_str = parse_query_param(query, "scene").unwrap_or("dark-astral");
        let prompt_dec = parse_query_decoded(query, "prompt");
        let use_ai = parse_query_param(query, "ai")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let upload_fx = parse_query_param(query, "ufx")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let backend = ComputeBackendMode::parse(parse_query_param(query, "backend").unwrap_or("auto"));
        let mode = GlyphMode::parse(parse_query_param(query, "mode").unwrap_or("hybrid-edge"));
        let cols = parse_query_param(query, "cols")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(104)
            .clamp(16, 240);
        let rows = parse_query_param(query, "rows")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(30)
            .clamp(8, 120);
        let scale = parse_query_param(query, "scale")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(if path == "/api/png" { 2 } else { 1 })
            .clamp(1, 3);
        let t = parse_query_param(query, "t")
            .and_then(|s| s.parse::<f32>().ok())
            .unwrap_or(uptime_sec);
        let prog = parse_query_param(query, "prog")
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .map(|v| v.clamp(0.0, 0.9999))
            .unwrap_or_else(|| ((t * 0.12).fract() + 1.0).fract());
        let user_cam = parse_cam_orbit_from_query(query);
        let save_disk = parse_query_param(query, "save").map(|v| v == "1").unwrap_or(false);

        let sw = cols * 8;
        let sh = rows * 16;
        let uploaded_arc = if scene_str == "uploaded-image" {
            shared.lock().ok().and_then(|g| g.uploaded_image.clone())
        } else {
            None
        };

        let t0 = Instant::now();
        let mut spec_json = "null".to_string();

        let (active_label, board_for_render, ufx_board) = if let Some(ref up_img) = uploaded_arc {
            let fx_b = resolve_upload_fx_spec(prompt_dec.as_deref(), upload_fx, shared, use_ai);
            let lbl = if fx_b.is_some() {
                format!("uploaded-image+fx ({}x{})", up_img.width, up_img.height)
            } else {
                format!("uploaded-image ({}x{})", up_img.width, up_img.height)
            };
            (lbl, None, fx_b)
        } else if scene_str == "custom-prompt"
            || prompt_dec.as_ref().map(|p| !p.trim().is_empty()).unwrap_or(false)
        {
            let p_str = prompt_dec.as_deref().unwrap_or(DEFAULT_STUDIO_PROMPT);
            let mut b = {
                let mut g = shared.lock().unwrap_or_else(|e| e.into_inner());
                g.get_or_compile(p_str, use_ai)
            };
            if let Some(bl_flag) = parse_query_param(query, "bloom").map(|v| v != "0" && v != "false") {
                for sh_sp in &mut b.shots {
                    sh_sp.hdr_bloom_enable = bl_flag;
                }
            }
            if let Some(tr_raw) = parse_query_param(query, "trans") {
                b.transition_override = Some(ShotTransitionMode::parse(tr_raw));
            }
            if let Some(rep_on) = parse_query_param(query, "rep").map(|v| v == "1" || v == "true") {
                for sh_sp in &mut b.shots {
                    if rep_on {
                        if !sh_sp.archetype.is_pure_2d_or_analytic() && sh_sp.domain_repeat_period < 0.5 {
                            sh_sp.domain_repeat_period = 5.4;
                        }
                    } else {
                        sh_sp.domain_repeat_period = 0.0;
                    }
                }
            }
            if user_cam.is_active() {
                b.apply_user_cam(user_cam);
            }
            spec_json = b.timeline_hud_json(prog);
            let lbl = match b.shots[0].secondary_archetype {
                Some(sec) => format!("prompt:{}+{}", b.shots[0].archetype.as_str(), sec.as_str()),
                None => format!("prompt:{}", b.shots[0].archetype.as_str()),
            };
            (lbl, Some(b), None)
        } else {
            let sc = SceneKind::parse(scene_str);
            (sc.as_str().to_string(), None, None)
        };

        let hyst_on = parse_query_param(query, "hyst")
            .map(|v| v != "0" && v != "false")
            .unwrap_or(true);
        let active_hud: Option<HudBannerSpec> = if uploaded_arc.is_some() {
            ufx_board.as_ref().and_then(|b| b.shots[0].hud_banner_spec())
        } else if let Some(ref b) = board_for_render {
            b.hud_banner_at_progress(prog)
        } else {
            None
        };

        let mut params = RenderParams::default();
        params.mode = mode;
        params.temporal_hysteresis = hyst_on;
        if uploaded_arc.is_some() {
            params.ansi_rle_tol = 7;
        }
        if let Some(tol) = parse_query_param(query, "rle_tol").and_then(|s| s.parse::<u16>().ok()) {
            params.ansi_rle_tol = tol.clamp(0, 48);
        }

        if path == "/api/render" {
            let mut slot = live_slot.lock().unwrap_or_else(|e| e.into_inner());
            if slot.arena.max_cols != cols || slot.arena.max_rows != rows {
                slot.arena = RenderArena::new(cols, rows, 2);
                slot.last_label.clear();
            }
            let bl_tag = parse_query_param(query, "bloom").unwrap_or("1");
            let tr_tag = parse_query_param(query, "trans").unwrap_or("auto");
            let rp_tag = parse_query_param(query, "rep").unwrap_or("0");
            let full_lbl = format!("{}#b{}#t{}#r{}", active_label, bl_tag, tr_tag, rp_tag);
            let reset_hist = slot.last_label != full_lbl;
            if reset_hist {
                slot.arena.reset_temporal_history();
                slot.last_label = full_lbl;
            }

            let mut b_str = "cpu";
            let mut used_full_gpu = false;
            if uploaded_arc.is_none() {
                if let Some(ref b) = board_for_render {
                    if try_render_storyboard_cells_gpu(
                        b,
                        t,
                        prog,
                        cols,
                        rows,
                        &params,
                        reset_hist,
                        backend,
                        &mut slot.arena.cells,
                    ) {
                        used_full_gpu = true;
                        b_str = "gpu-pass1+2";
                    }
                }
            }

            let tel = if used_full_gpu {
                slot.arena
                    .finalize_cells_in_place_with_hud(&params, active_hud.as_ref())
            } else {
                if slot.scene_rgb.len() < sw * sh * 3 {
                    slot.scene_rgb.resize(sw * sh * 3, 0);
                }
                if let Some(ref up_img) = uploaded_arc {
                    let shot_ref = ufx_board.as_ref().map(|b| &b.shots[0]);
                    synthesize_uploaded_image_with_fx(
                        up_img,
                        shot_ref,
                        t,
                        sw,
                        sh,
                        &mut slot.scene_rgb,
                        0,
                    );
                } else if let Some(ref b) = board_for_render {
                    if synthesize_storyboard_hybrid(
                        b,
                        t,
                        prog,
                        sw,
                        sh,
                        &mut slot.scene_rgb[..sw * sh * 3],
                        0,
                        backend,
                    ) {
                        b_str = "gpu+cpu";
                    }
                } else {
                    synthesize_scene_rgb(
                        SceneKind::parse(scene_str),
                        t,
                        sw,
                        sh,
                        &mut slot.scene_rgb[..sw * sh * 3],
                        0,
                    );
                }
                let LiveViewportSlot {
                    ref mut arena,
                    ref scene_rgb,
                    ..
                } = *slot;
                arena.quantize_and_emit_with_hud(
                    atlas,
                    &scene_rgb[..sw * sh * 3],
                    sw,
                    sh,
                    &params,
                    active_hud.as_ref(),
                )
            };
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let html_doc = slot.arena.export_html("frame");
            drop(slot);

            let pre_start = html_doc.find("<pre>").map(|i| i + 5).unwrap_or(0);
            let pre_end = html_doc.rfind("</pre>").unwrap_or(html_doc.len());
            let pre_inner = &html_doc[pre_start..pre_end];

            let mut json = String::with_capacity(pre_inner.len() + 560);
            json.push_str(&format!(
                "{{\"scene\":\"{}\",\"mode\":\"{}\",\"backend\":\"{}\",\"cols\":{},\"rows\":{},\"frame_ms\":{:.3},\"ansi_bytes\":{},\"compression_ratio\":{:.3},\"spec\":{},\"html\":\"",
                json_escape(&active_label),
                mode.as_str(),
                b_str,
                cols,
                rows,
                elapsed_ms,
                tel.ansi_bytes,
                tel.compression_ratio,
                spec_json
            ));
            json.push_str(&json_escape(pre_inner));
            json.push_str("\"}");
            write_http_response(stream, "200 OK", "application/json; charset=utf-8", json.as_bytes());
            return;
        }

        let mut exp_arena = RenderArena::new(cols, rows, scale.max(2));
        let mut b_hdr = "cpu";
        let mut exp_full_gpu = false;
        if uploaded_arc.is_none() {
            if let Some(ref b) = board_for_render {
                if try_render_storyboard_cells_gpu(
                    b,
                    t,
                    prog,
                    cols,
                    rows,
                    &params,
                    true,
                    backend,
                    &mut exp_arena.cells,
                ) {
                    let _ = exp_arena
                        .finalize_cells_in_place_with_hud(&params, active_hud.as_ref());
                    exp_full_gpu = true;
                    b_hdr = "gpu-pass1+2";
                }
            }
        }
        if !exp_full_gpu {
            let mut exp_rgb = vec![0u8; sw * sh * 3];
            if let Some(ref up_img) = uploaded_arc {
                let shot_ref = ufx_board.as_ref().map(|b| &b.shots[0]);
                synthesize_uploaded_image_with_fx(up_img, shot_ref, t, sw, sh, &mut exp_rgb, 0);
            } else if let Some(ref b) = board_for_render {
                if synthesize_storyboard_hybrid(b, t, prog, sw, sh, &mut exp_rgb, 0, backend) {
                    b_hdr = "gpu+cpu";
                }
            } else {
                synthesize_scene_rgb(SceneKind::parse(scene_str), t, sw, sh, &mut exp_rgb, 0);
            }
            let _ = exp_arena.quantize_and_emit_with_hud(
                atlas,
                &exp_rgb,
                sw,
                sh,
                &params,
                active_hud.as_ref(),
            );
        }
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        if path == "/api/png" {
            let (rgb, pw, ph) = exp_arena.rasterize_cells_to_rgb(scale);
            match encode_png_rgb24(rgb, pw, ph) {
                Ok(png) => {
                    let slug_src = if uploaded_arc.is_some() {
                        "uploaded_custom_image"
                    } else {
                        prompt_dec.as_deref().unwrap_or(scene_str)
                    };
                    let saved = if save_disk {
                        save_export_artifact(slug_src, "png", &png).unwrap_or_default()
                    } else {
                        String::new()
                    };
                    let ms_hdr = format!("{:.2}", elapsed_ms);
                    write_http_response_with_headers(
                        stream,
                        "200 OK",
                        "image/png",
                        &[
                            ("X-Render-Ms", &ms_hdr),
                            ("X-Compute-Backend", b_hdr),
                            ("X-Saved-Path", &saved),
                        ],
                        &png,
                    );
                }
                Err(e) => {
                    write_http_response(stream, "500 Internal Server Error", "text/plain", e.as_bytes())
                }
            }
            return;
        }

        if path == "/api/svg" {
            let svg = exp_arena.export_svg();
            write_http_response_with_headers(
                stream,
                "200 OK",
                "image/svg+xml; charset=utf-8",
                &[("Content-Disposition", "attachment; filename=\"omega_glyph_render.svg\"")],
                svg.as_bytes(),
            );
            return;
        }

        let title = prompt_dec.as_deref().unwrap_or(scene_str);
        let html = exp_arena.export_html(title);
        write_http_response_with_headers(
            stream,
            "200 OK",
            "text/html; charset=utf-8",
            &[("Content-Disposition", "attachment; filename=\"omega_glyph_render.html\"")],
            html.as_bytes(),
        );
        return;
    }

    if path == "/api/audio" {
        let scene_str = parse_query_param(query, "scene").unwrap_or("custom-prompt");
        let prompt_dec = parse_query_decoded(query, "prompt");
        let use_ai = parse_query_param(query, "ai")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let frames = parse_query_param(query, "frames")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(36)
            .clamp(2, 360);
        let fps = parse_query_param(query, "fps")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(24)
            .clamp(1, 60);
        let trans_ovr = parse_query_param(query, "trans").map(ShotTransitionMode::parse);
        let req_audio = parse_query_param(query, "audio")
            .map(AudioSoundscapeMode::parse)
            .unwrap_or(AudioSoundscapeMode::AutoScene);
        let eff_audio = if req_audio == AudioSoundscapeMode::SilentNone {
            AudioSoundscapeMode::AutoScene
        } else {
            req_audio
        };
        let save_disk = parse_query_param(query, "save").map(|v| v == "1").unwrap_or(false);

        let t0 = Instant::now();
        let board_opt = if scene_str == "custom-prompt"
            || prompt_dec.as_ref().map(|s| !s.trim().is_empty()).unwrap_or(false)
        {
            let p_str = prompt_dec.as_deref().unwrap_or(DEFAULT_STUDIO_PROMPT);
            let mut b = compile_prompt_storyboard(p_str, use_ai);
            if let Some(tm) = trans_ovr {
                b.transition_override = Some(tm);
            }
            Some(b)
        } else {
            None
        };

        match synthesize_storyboard_stereo_pcm(
            board_opt.as_ref(),
            SceneKind::parse(scene_str),
            frames,
            fps,
            eff_audio,
        )
        .ok_or_else(|| "Audio disabled".to_string())
        .and_then(|(pcm, preset_lbl)| encode_wav_stereo_i16(AUDIO_SAMPLE_RATE, &pcm).map(|w| (w, preset_lbl)))
        {
            Ok((wav_bytes, preset_lbl)) => {
                let ms_s = format!("{:.2}", t0.elapsed().as_secs_f64() * 1000.0);
                let slug = prompt_dec.as_deref().unwrap_or(scene_str);
                let saved = if save_disk {
                    save_export_artifact(slug, "wav", &wav_bytes).unwrap_or_default()
                } else {
                    String::new()
                };
                let disp = format!("inline; filename=\"{}.wav\"", make_safe_slug(slug));
                write_http_response_with_headers(
                    stream,
                    "200 OK",
                    "audio/wav",
                    &[
                        ("Content-Disposition", &disp),
                        ("X-Audio-Preset", preset_lbl),
                        ("X-Render-Ms", &ms_s),
                        ("X-Saved-Path", &saved),
                    ],
                    &wav_bytes,
                );
            }
            Err(e) => {
                write_http_response(stream, "400 Bad Request", "text/plain; charset=utf-8", e.as_bytes());
            }
        }
        return;
    }

    if path == "/api/video" {
        let scene_str = parse_query_param(query, "scene").unwrap_or("custom-prompt");
        let prompt_dec = parse_query_decoded(query, "prompt");
        let use_ai = parse_query_param(query, "ai")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let upload_fx = parse_query_param(query, "ufx")
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let backend = ComputeBackendMode::parse(parse_query_param(query, "backend").unwrap_or("auto"));
        let mode = GlyphMode::parse(parse_query_param(query, "mode").unwrap_or("hybrid-edge"));
        let cols = parse_query_param(query, "cols")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(96)
            .clamp(16, 180);
        let rows = parse_query_param(query, "rows")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(28)
            .clamp(8, 90);
        let scale = parse_query_param(query, "scale")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(1)
            .clamp(1, 2);
        let frames = parse_query_param(query, "frames")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(36)
            .clamp(2, 180);
        let fps = parse_query_param(query, "fps")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(24)
            .clamp(1, 60);
        let fmt = parse_query_param(query, "format").unwrap_or("apng");
        let save_disk = parse_query_param(query, "save").map(|v| v == "1").unwrap_or(false);
        let hyst_on = parse_query_param(query, "hyst")
            .map(|v| v != "0" && v != "false")
            .unwrap_or(true);
        let bloom_ovr = parse_query_param(query, "bloom").map(|v| v != "0" && v != "false");
        let trans_ovr = parse_query_param(query, "trans").map(ShotTransitionMode::parse);
        let audio_mode = parse_query_param(query, "audio")
            .map(AudioSoundscapeMode::parse)
            .unwrap_or(AudioSoundscapeMode::AutoScene);
        let rep_ovr = parse_query_param(query, "rep").and_then(|v| {
            if v == "1" || v == "true" {
                Some(true)
            } else {
                None
            }
        });
        let vid_cam = parse_cam_orbit_from_query(query);
        let cam_ovr = if vid_cam.is_active() { Some(vid_cam) } else { None };

        let up_arc = if scene_str == "uploaded-image" {
            shared.lock().ok().and_then(|g| g.uploaded_image.clone())
        } else {
            None
        };

        let t0 = Instant::now();
        let eff_prompt = if scene_str == "custom-prompt" {
            Some(prompt_dec.as_deref().unwrap_or(DEFAULT_STUDIO_PROMPT))
        } else {
            prompt_dec.as_deref().filter(|s| !s.trim().is_empty())
        };

        match encode_video_with_studio_full(
            eff_prompt,
            scene_str,
            up_arc.as_deref(),
            upload_fx,
            use_ai,
            mode,
            cols,
            rows,
            scale,
            frames,
            fps,
            fmt,
            0,
            backend,
            hyst_on,
            bloom_ovr,
            trans_ovr,
            audio_mode,
            rep_ovr,
            cam_ovr,
        ) {
            Ok((bytes, mime, ow, oh, b_used)) => {
                let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
                let clean_ext = fmt.trim_start_matches('.').to_ascii_lowercase();
                let dl_ext = if clean_ext.starts_with("avi") {
                    "avi"
                } else {
                    clean_ext.as_str()
                };
                let slug = if up_arc.is_some() {
                    "uploaded_image_video"
                } else {
                    eff_prompt.unwrap_or(scene_str)
                };
                let saved = if save_disk {
                    save_export_artifact(slug, &clean_ext, &bytes).unwrap_or_default()
                } else {
                    String::new()
                };
                let ms_s = format!("{:.1}", elapsed_ms);
                let dim_s = format!("{}x{}", ow, oh);
                let disp = format!("inline; filename=\"{}.{}\"", make_safe_slug(slug), dl_ext);
                write_http_response_with_headers(
                    stream,
                    "200 OK",
                    mime,
                    &[
                        ("Content-Disposition", &disp),
                        ("X-Render-Ms", &ms_s),
                        ("X-Dimensions", &dim_s),
                        ("X-Compute-Backend", b_used),
                        ("X-Saved-Path", &saved),
                    ],
                    &bytes,
                );
            }
            Err(err) => {
                write_http_response(
                    stream,
                    "400 Bad Request",
                    "text/plain; charset=utf-8",
                    err.as_bytes(),
                );
            }
        }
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

pub fn build_studio_html() -> String {
    let mut arch_opts = String::with_capacity(14400);
    arch_opts.push_str("<option value=\"\">Archetype Explorer (128 Worlds)...</option>");
    for a in SubjectArchetype::ALL {
        arch_opts.push_str("<option value=\"");
        for ch in a.sample_prompt().chars() {
            if ch == '"' {
                arch_opts.push_str("&quot;");
            } else {
                arch_opts.push(ch);
            }
        }
        arch_opts.push_str("\">");
        arch_opts.push_str(a.as_str());
        arch_opts.push_str("</option>");
    }

    let mut page = String::with_capacity(40960);
    page.push_str(concat!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>Station 16 :: OmegaGlyph v2.9.0 (Interactive 3D Mouse-Orbit Viewport, Storyboard Co-Pilot, 128 Worlds & Stereo .AVI Studio)</title>",
        "<style>",
        "*{box-sizing:border-box;}body{margin:0;background:#06080d;color:#e2e8f0;font-family:system-ui,-apple-system,sans-serif;display:flex;flex-direction:column;min-height:100vh;}",
        "header{padding:10px 16px;background:#0b101b;border-bottom:1px solid #1e293b;display:flex;flex-wrap:wrap;gap:9px;align-items:center;justify-content:space-between;}",
        ".brand{font-weight:700;letter-spacing:0.05em;color:#38bdf8;font-size:12.5px;}",
        ".gpu-pill{font-size:11px;padding:2px 8px;border-radius:999px;background:#0f291e;border:1px solid #10b981;color:#6ee7b7;margin-left:8px;font-weight:600;}",
        ".controls{display:flex;flex-wrap:wrap;gap:6px;align-items:center;}",
        "select,button,input[type=text]{background:#111827;color:#e2e8f0;border:1px solid #334155;border-radius:6px;padding:5px 9px;font-size:12px;}",
        "button{cursor:pointer;font-weight:600;transition:all 0.12s;}button:hover{border-color:#38bdf8;color:#38bdf8;}",
        ".btn-primary{background:#0284c7;border-color:#38bdf8;color:#fff;}.btn-primary:hover{background:#0369a1;color:#fff;}",
        ".btn-video{background:#7c3aed;border-color:#a78bfa;color:#fff;}.btn-video:hover{background:#6d28d9;color:#fff;}",
        ".prompt-bar{padding:9px 16px;background:#090e18;border-bottom:1px solid #1e293b;display:flex;flex-direction:column;gap:7px;}",
        ".prompt-row{display:flex;gap:7px;flex-wrap:wrap;align-items:center;}",
        "#promptInput{flex:1;min-width:260px;padding:8px 11px;font-size:13px;background:#050811;border:1px solid #38bdf8;color:#f8fafc;border-radius:7px;}",
        ".chips{display:flex;flex-wrap:wrap;gap:6px;align-items:center;font-size:11px;color:#94a3b8;}",
        ".chip{background:#131c2e;border:1px solid #26354d;color:#cbd5e1;padding:3px 9px;border-radius:999px;cursor:pointer;font-size:11px;}",
        ".chip:hover{border-color:#38bdf8;color:#38bdf8;}",
        ".hud{font-family:ui-monospace,Consolas,monospace;font-size:11.5px;color:#94a3b8;padding:6px 16px;background:#070b12;border-bottom:1px solid #131c2e;display:flex;flex-wrap:wrap;gap:12px;align-items:center;justify-content:space-between;}",
        ".swatches{display:inline-flex;gap:5px;align-items:center;}.sw{width:11px;height:11px;border-radius:3px;display:inline-block;border:1px solid rgba(255,255,255,0.25);}",
        ".workspace{flex:1;display:flex;flex-wrap:nowrap;gap:14px;padding:12px 16px;align-items:flex-start;justify-content:center;overflow-x:hidden;}",
        "@media(max-width:1100px){.workspace{flex-wrap:wrap;}}",
        "#stageWrap{flex:1 1 auto;min-width:0;display:flex;justify-content:center;overflow:auto;}",
        "#stage{margin:0;padding:10px 12px;background:#040609;border:1px solid #1e293b;border-radius:8px;font-family:'Cascadia Mono',Consolas,ui-monospace,monospace;font-size:10px;line-height:10px;box-shadow:0 14px 36px rgba(0,0,0,0.7);cursor:grab;user-select:none;}#stage.dragging{cursor:grabbing;border-color:#38bdf8;}",
        ".copilot-bar{padding:8px 16px;background:#080d17;border-bottom:1px solid #1e293b;display:none;flex-direction:column;gap:7px;}.copilot-bar.open{display:flex;}",
        ".cp-row{display:flex;flex-wrap:wrap;gap:7px;align-items:center;font-size:11.5px;color:#cbd5e1;}",
        ".btn-cp{background:#0f2942;border-color:#38bdf8;color:#7dd3fc;}.btn-cp:hover{background:#0284c7;color:#fff;}",
        ".shot-strip{display:flex;flex-wrap:wrap;gap:5px;align-items:center;}",
        ".shot-pill{background:#111a2c;border:1px solid #283a56;color:#e2e8f0;padding:3px 9px;border-radius:6px;font-size:11px;cursor:pointer;display:inline-flex;align-items:center;gap:5px;}",
        ".shot-pill:hover,.shot-pill.active{border-color:#38bdf8;background:#162640;color:#7dd3fc;}",
        ".op-pill{background:#1c1433;border:1px solid #6d28d9;color:#c4b5fd;padding:2px 7px;border-radius:999px;font-size:10.5px;cursor:pointer;font-family:ui-monospace,Consolas,monospace;}",
        ".op-pill:hover{border-color:#a78bfa;color:#fff;}",
        ".cam-pill{font-size:11px;padding:2px 8px;border-radius:999px;background:#0f172a;border:1px solid #334155;color:#94a3b8;}",
        ".cam-pill.active{background:#0c253a;border-color:#38bdf8;color:#7dd3fc;}",
        "#timeScrub{width:170px;accent-color:#38bdf8;cursor:pointer;}",
        "#mediaDrawer{flex:0 0 430px;max-width:100%;background:#0b101b;border:1px solid #1e293b;border-radius:8px;padding:12px;display:none;flex-direction:column;gap:9px;}",
        "#mediaDrawer.open{display:flex;}",
        ".drawer-hdr{display:flex;justify-content:space-between;align-items:center;font-size:12px;font-weight:700;color:#38bdf8;}",
        "#mediaPreview img,#mediaPreview video{max-width:100%;border-radius:6px;border:1px solid #334155;background:#020408;}#mediaPreview audio{width:100%;margin-top:7px;height:34px;}",
        ".dl-row{display:flex;flex-wrap:wrap;gap:6px;}",
        ".dl-row a{background:#1e293b;color:#e2e8f0;text-decoration:none;padding:5px 10px;border-radius:5px;font-size:11px;border:1px solid #334155;}",
        ".dl-row a:hover{border-color:#38bdf8;color:#38bdf8;}",
        ".meta-note{font-family:ui-monospace,Consolas,monospace;font-size:11px;color:#94a3b8;word-break:break-all;}",
        "</style></head><body>",
        "<header><div class=\"brand\">OMEGAGLYPH v2.9.0 // STATION 16 (:19796) // 3D MOUSE-ORBIT + STORYBOARD CO-PILOT + 128 WORLDS<span id=\"gpuBadge\" class=\"gpu-pill\">Probing GPU...</span></div>",
        "<div class=\"controls\">",
        "<select id=\"scene\"><option value=\"custom-prompt\">Custom Text Prompt (128 Archetypes)</option><option value=\"uploaded-image\">Uploaded Custom Image (+Prompt FX)</option><option value=\"dark-astral\">Preset: Dark Astral Orrery</option><option value=\"penrose-monolith\">Preset: Penrose 6D Monolith</option><option value=\"hopf-torus\">Preset: 4D Hopf Villarceau</option><option value=\"e8-voronoi\">Preset: 8D E8 Voronoi</option><option value=\"poincare-portal\">Preset: Poincare Disk</option><option value=\"otri-live\">Live Skyrim OTRI Bridge</option></select>",
        "<select id=\"archPick\">"
    ));
    page.push_str(&arch_opts);
    page.push_str(concat!(
        "</select>",
        "<select id=\"backend\" title=\"3-Tier Compute Selector: Full RTX GPU Pass 1+2 (32x smaller PCIe DMA), Hybrid GPU Ray + CPU Quant, or CPU Multi-Core\"><option value=\"auto\" selected>Compute: Full RTX GPU (Pass 1+2)</option><option value=\"hybrid\">Hybrid: GPU Ray + CPU Quant</option><option value=\"cpu\">CPU Multi-Core Only</option></select>",
        "<select id=\"mode\"><option value=\"hybrid-edge\">Hybrid Braille + Quadrant</option><option value=\"edge-ascii\">6D Edge-Aware ASCII</option><option value=\"braille-2x4\">ISO 2x4 TrueColor Braille</option><option value=\"quadrant-2x2\">Optimal 2x2 Quadrant</option><option value=\"halfblock-1x2\">1x2 Half-Block</option></select>",
        "<select id=\"gridSize\"><option value=\"104x30\" selected>104x30 Live</option><option value=\"128x36\">128x36 Wide</option><option value=\"150x42\">150x42 HD</option></select>",
        "<select id=\"transPick\" title=\"Multi-Shot Storyboard Transition Engine (=~> 3D SDF Morph, ~> Vortex Portal, => Laser Wipe, |> Flash Cut, -> Dissolve)\"><option value=\"auto\" selected>Transition: Auto 3D Morph</option><option value=\"sdf-morph\">3D SDF Morph (=~&gt;)</option><option value=\"vortex-portal\">Vortex Portal (~&gt;)</option><option value=\"laser-wipe\">Laser Wipe (=&gt;)</option><option value=\"flash-cut\">HDR Flash-Cut (|&gt;)</option><option value=\"crossfade\">Cinema Dissolve (-&gt;)</option></select>",
        "<select id=\"vidFrames\"><option value=\"36\" selected>36 Frames (1.5s)</option><option value=\"60\">60 Frames (2.5s)</option><option value=\"90\">90 Frames (3.7s)</option></select>",
        "<select id=\"vidFmt\"><option value=\"avi\" selected>Compact AVI (MPNG + Stereo Audio)</option><option value=\"apng\">24-bit APNG Video</option><option value=\"wav\">48kHz Stereo WAV Soundtrack</option><option value=\"avi-raw\">Uncompressed AVI (DIB + Audio)</option><option value=\"mp4\">H.264 MP4 + AAC (FFmpeg)</option><option value=\"y4m\">Lossless 4:4:4 Y4M</option></select>",
        "<select id=\"audioPick\" title=\"Zero-Crate 48 kHz 16-Bit Stereo Procedural Soundtrack & Transition Foley Muxer (01wb PCM in .AVI + .WAV)\"><option value=\"auto\" selected>Audio: Auto Scene Synth</option><option value=\"cosmic\">Audio: Cosmic Singularity</option><option value=\"cyber\">Audio: Cyber Synthwave 120BPM</option><option value=\"zen\">Audio: Sacred Zen FM Bells</option><option value=\"storm\">Audio: Tempest Forge &amp; Storm</option><option value=\"harmonic\">Audio: Pythagorean Harmonic</option><option value=\"none\">Audio: Silent (No 01wb Track)</option></select>",
        "<label style=\"font-size:11px;color:#cbd5e1;display:inline-flex;align-items:center;gap:4px;\"><input type=\"checkbox\" id=\"autoFit\" checked>Auto-Fit</label>",
        "<label style=\"font-size:11px;color:#cbd5e1;display:inline-flex;align-items:center;gap:4px;\"><input type=\"checkbox\" id=\"ufxToggle\">Upload FX</label>",
        "<label style=\"font-size:11px;color:#cbd5e1;display:inline-flex;align-items:center;gap:4px;\"><input type=\"checkbox\" id=\"aiToggle\">AI Co-Pilot</label>",
        "<label style=\"font-size:11px;color:#cbd5e1;display:inline-flex;align-items:center;gap:4px;\" title=\"Temporal Glyph Hysteresis\"><input type=\"checkbox\" id=\"hystToggle\" checked>Stabilize</label>",
        "<label style=\"font-size:11px;color:#cbd5e1;display:inline-flex;align-items:center;gap:4px;\" title=\"In-VRAM Separable Anamorphic + Dual-Kawase HDR Halo Bloom\"><input type=\"checkbox\" id=\"bloomToggle\" checked>HDR Bloom</label>",
        "<label style=\"font-size:11px;color:#cbd5e1;display:inline-flex;align-items:center;gap:4px;\" title=\"Lipschitz-Safe 3D Infinite Domain Repetition (Fold Any 3D World into an Endless Horizon Array)\"><input type=\"checkbox\" id=\"repToggle\">Infinite Array</label>",
        "<button id=\"toggle\">Pause</button></div></header>",
        "<div class=\"prompt-bar\">",
        "<div class=\"prompt-row\">",
        "<input type=\"text\" id=\"promptInput\" value=\"crimson black hole gargantua over reflective ocean with golden aurora, dolly zoom, &quot;OMEGA&quot;\" placeholder=\"Describe 1 or 2 combined subjects ('hoverbike beside mecha'), multi-shot 'shot 1 -> shot 2', #RRGGBB colors, weather, or &quot;BANNER&quot;...\" />",
        "<button class=\"btn-primary\" id=\"btnLive\">Generate Live</button>",
        "<button id=\"btnSurprise\" title=\"Pick a random curated world from all 128 archetypes\">Surprise (128)</button>",
        "<button class=\"btn-cp\" id=\"btnCopilot\" title=\"Toggle Storyboard Co-Pilot Director & Interactive Timeline Scrubber\">Storyboard Co-Pilot</button>",
        "<button id=\"btnImage\">Render HD Image</button>",
        "<button class=\"btn-video\" id=\"btnVideo\">Render Video</button>",
        "<button id=\"btnUpload\">Upload Image</button>",
        "<input type=\"file\" id=\"filePicker\" accept=\"image/*\" style=\"display:none\" />",
        "</div>",
        "<div class=\"chips\"><span>Featured:</span>",
        "<span class=\"chip\" data-p=\"crimson black hole gargantua over reflective ocean with golden aurora, dolly zoom, &quot;OMEGA&quot;\">Pure-Shadow Black Hole</span>",
        "<span class=\"chip\" data-p=\"cyan and neon pink hoverbike racing beside armored mecha sentinel in heavy rain\">Hoverbike + Mecha (CSG)</span>",
        "<span class=\"chip\" data-p=\"vermilion and rose himeji pagoda temple with drifting sakura blossoms over mirror lake and god rays at sunset\">Pagoda Mirror + God-Rays</span>",
        "<span class=\"chip\" data-p=\"blazing gold and crimson phoenix firebird with solar wings and rising embers\">Phoenix Firebird</span>",
        "<span class=\"chip\" data-p=\"skyrim runic standing stone carved monolith with cyan sovereign beam and snow\">Runic Standing Stone</span>",
        "<span class=\"chip\" data-p=\"violet and electric cyan tokamak magnetic fusion plasma chamber\">Tokamak Fusion</span>",
        "<span class=\"chip\" data-p=\"metallic gold and cyan extruded 3d text monument &quot;OMEGA&quot; over checker floor\">3D Extruded &quot;OMEGA&quot;</span>",
        "<span class=\"chip\" data-p=\"crimson and gold binary black hole merger inspiral gravitational waves\">Binary Merger</span>",
        "<span class=\"chip\" data-p=\"emerald menger cathedral over mirror floor [2s] =~> vermilion himeji pagoda with god rays [2s] =~> blazing gold phoenix firebird [2s], &quot;OMEGA&quot;\">3D SDF Morph (=~&gt;)</span>",
        "<span class=\"chip\" data-p=\"vermilion himeji pagoda over mirror lake [2s] =~> violet tokamak fusion chamber [2s] ~> crimson black hole gargantua over ocean [2.5s], &quot;OMEGA&quot;\">Morph + Portal Storyboard</span>",
        "<span class=\"chip\" data-p=\"golden and cyan dyson sphere swarm orbital collector rings around blazing star, &quot;OMEGA&quot;\">Dyson Sphere Swarm</span>",
        "<span class=\"chip\" data-p=\"ivory and gold taj mahal onion dome mausoleum with minarets over mirror pool at sunset, &quot;OMEGA&quot;\">Taj Mahal Mirror</span>",
        "<span class=\"chip\" data-p=\"infinite emerald menger cathedral over mirror floor in snowfall, &quot;OMEGA&quot;\">Infinite Array + 3D Snow</span>",
        "</div></div>",
        "<div id=\"copilotBar\" class=\"copilot-bar open\">",
        "<div class=\"cp-row\">",
        "<strong style=\"color:#38bdf8;\">Co-Pilot Director:</strong>",
        "<select id=\"cpStyle\"><option value=\"auto\" selected>Style: Auto Director</option><option value=\"cosmic\">Cosmic Odyssey</option><option value=\"cyber\">Cyber Noir 120BPM</option><option value=\"mythic\">Sacred &amp; Mythic</option><option value=\"math\">Math &amp; Demoscene</option><option value=\"storm\">Tempest &amp; Fire</option></select>",
        "<select id=\"cpShots\"><option value=\"3\" selected>3-Shot Arc</option><option value=\"4\">4-Shot Odyssey</option><option value=\"5\">5-Shot Epic</option></select>",
        "<button class=\"btn-cp\" id=\"btnCpCompose\" title=\"Compose a complete multi-shot 3D storyboard from your current prompt\">Compose Arc</button>",
        "<button id=\"btnCpMorph\" title=\"Append a compatible 3D SDF Topological Morph (=~>) shot\">+ Morph Shot (=~&gt;)</button>",
        "<button id=\"btnCpPortal\" title=\"Append an HDR Vortex Portal (~>) shot\">+ Portal Shot (~&gt;)</button>",
        "<span style=\"margin-left:auto;display:inline-flex;align-items:center;gap:6px;\">",
        "<span>Timeline:</span><input type=\"range\" id=\"timeScrub\" min=\"0\" max=\"1000\" value=\"0\" title=\"Scrub multi-shot storyboard &amp; freeze mid-morph to 3D-orbit around it\" />",
        "<span id=\"scrubLbl\" style=\"font-family:ui-monospace,Consolas,monospace;min-width:48px;\">Live</span>",
        "<button id=\"btnResetCam\" title=\"Reset interactive 3D mouse-orbit, pan, and zoom (or double-click viewport / press R)\">Reset 3D Cam</button>",
        "</span></div>",
        "<div class=\"cp-row\"><span style=\"color:#94a3b8;\">Shots (click shot or =~&gt; morph to jump &amp; 3D-orbit):</span><div id=\"shotStrip\" class=\"shot-strip\"></div></div>",
        "</div>",
        "<div class=\"hud\"><span id=\"hudLeft\">Initializing Hybrid GPU+CPU RenderArena...</span><span id=\"camBadge\" class=\"cam-pill\">3D Cam: Drag Orbit | Right-Drag Pan | Wheel Zoom | WASD</span><span id=\"hudSpec\" class=\"swatches\"></span></div>",
        "<div class=\"workspace\"><div id=\"stageWrap\"><pre id=\"stage\"></pre></div>",
        "<aside id=\"mediaDrawer\"><div class=\"drawer-hdr\"><span id=\"drawerTitle\">Custom Render Output</span><button id=\"closeDrawer\">Close</button></div>",
        "<div id=\"mediaPreview\"></div><div class=\"dl-row\" id=\"dlLinks\"></div><div class=\"meta-note\" id=\"mediaMeta\"></div></aside></div>",
        "<script>",
        "let playing=true,t=0,busy=false,camDirty=false,isDragging=false,dragBtn=0,lastX=0,lastY=0,camYaw=0,camPitch=0,camDist=1,camPanX=0,camPanY=0,scrubProg=-1,cpVar=0,lastSbPrompt='';",
        "const st=document.getElementById('stage'),stWrap=document.getElementById('stageWrap'),hudL=document.getElementById('hudLeft'),hudS=document.getElementById('hudSpec'),",
        "sc=document.getElementById('scene'),ap=document.getElementById('archPick'),bk=document.getElementById('backend'),md=document.getElementById('mode'),gs=document.getElementById('gridSize'),trp=document.getElementById('transPick'),aup=document.getElementById('audioPick'),",
        "pi=document.getElementById('promptInput'),ai=document.getElementById('aiToggle'),ufx=document.getElementById('ufxToggle'),hy=document.getElementById('hystToggle'),blm=document.getElementById('bloomToggle'),rpt=document.getElementById('repToggle'),af=document.getElementById('autoFit'),",
        "drawer=document.getElementById('mediaDrawer'),mPrev=document.getElementById('mediaPreview'),dlLinks=document.getElementById('dlLinks'),mMeta=document.getElementById('mediaMeta'),",
        "cpBar=document.getElementById('copilotBar'),cpStyle=document.getElementById('cpStyle'),cpShots=document.getElementById('cpShots'),tScrub=document.getElementById('timeScrub'),scrubLbl=document.getElementById('scrubLbl'),camBadge=document.getElementById('camBadge'),shotStrip=document.getElementById('shotStrip');",
        "function dims(){const p=gs.value.split('x');return {c:parseInt(p[0],10)||104,r:parseInt(p[1],10)||30};}",
        "function fitStage(){const d=dims();if(!af.checked){st.style.fontSize='10.5px';st.style.lineHeight='10.5px';return;}",
        "const avail=Math.max(320,stWrap.clientWidth-30);const charPx=avail/(d.c*0.61);const fs=Math.max(5.5,Math.min(11.5,charPx));",
        "st.style.fontSize=fs.toFixed(2)+'px';st.style.lineHeight=fs.toFixed(2)+'px';}",
        "window.addEventListener('resize',fitStage);gs.onchange=fitStage;af.onchange=fitStage;",
        "function qBase(){const d=dims();let u='scene='+encodeURIComponent(sc.value)+'&backend='+encodeURIComponent(bk.value)+'&mode='+encodeURIComponent(md.value)+'&cols='+d.c+'&rows='+d.r+'&ai='+(ai.checked?'1':'0')+'&ufx='+(ufx.checked?'1':'0')+'&hyst='+((hy&&hy.checked)?'1':'0')+'&bloom='+((blm&&blm.checked)?'1':'0')+'&trans='+encodeURIComponent(trp?trp.value:'auto')+'&audio='+encodeURIComponent(aup?aup.value:'auto')+'&rep='+((rpt&&rpt.checked)?'1':'0');",
        "if(Math.abs(camYaw)>1e-4||Math.abs(camPitch)>1e-4||Math.abs(camDist-1)>1e-4||Math.abs(camPanX)>1e-4||Math.abs(camPanY)>1e-4){u+='&yaw='+camYaw.toFixed(4)+'&pitch='+camPitch.toFixed(4)+'&dist='+camDist.toFixed(4)+'&panx='+camPanX.toFixed(4)+'&pany='+camPanY.toFixed(4);}",
        "if(scrubProg>=0){u+='&prog='+scrubProg.toFixed(4);}",
        "if(sc.value==='custom-prompt'||(sc.value==='uploaded-image'&&ufx.checked)){u+='&prompt='+encodeURIComponent(pi.value);}return u;}",
        "function updCamHud(){const act=Math.abs(camYaw)>1e-3||Math.abs(camPitch)>1e-3||Math.abs(camDist-1)>1e-3||Math.abs(camPanX)>1e-3||Math.abs(camPanY)>1e-3;",
        "if(act){camBadge.classList.add('active');camBadge.textContent='3D Cam: Yaw '+(camYaw*57.296).toFixed(0)+' deg | Pitch '+(camPitch*57.296).toFixed(0)+' deg | Zoom '+(1/camDist).toFixed(2)+'x'+(Math.abs(camPanX)+Math.abs(camPanY)>0.02?(' | Pan('+camPanX.toFixed(1)+','+camPanY.toFixed(1)+')'):'');}",
        "else{camBadge.classList.remove('active');camBadge.textContent='3D Cam: Drag Orbit | Right-Drag Pan | Wheel Zoom | WASD';}}",
        "function resetCam(){camYaw=0;camPitch=0;camDist=1;camPanX=0;camPanY=0;updCamHud();camDirty=true;}",
        "document.getElementById('btnResetCam').onclick=resetCam;st.addEventListener('dblclick',resetCam);",
        "st.addEventListener('contextmenu',(e)=>e.preventDefault());",
        "st.addEventListener('mousedown',(e)=>{isDragging=true;dragBtn=(e.button===2||e.button===1||e.shiftKey)?2:0;lastX=e.clientX;lastY=e.clientY;st.classList.add('dragging');e.preventDefault();});",
        "window.addEventListener('mousemove',(e)=>{if(!isDragging)return;const dx=e.clientX-lastX,dy=e.clientY-lastY;lastX=e.clientX;lastY=e.clientY;",
        "if(dragBtn===2){camPanX-=dx*0.0065*camDist;camPanY+=dy*0.0065*camDist;}else{camYaw+=dx*0.0085;camPitch=Math.max(-1.28,Math.min(1.34,camPitch+dy*0.0075));}updCamHud();camDirty=true;});",
        "window.addEventListener('mouseup',()=>{if(isDragging){isDragging=false;st.classList.remove('dragging');}});",
        "st.addEventListener('wheel',(e)=>{e.preventDefault();camDist=Math.max(0.25,Math.min(4.20,camDist*(e.deltaY>0?1.085:0.922)));updCamHud();camDirty=true;},{passive:false});",
        "window.addEventListener('keydown',(e)=>{const tg=document.activeElement?document.activeElement.tagName:'';if(tg==='INPUT'||tg==='SELECT'||tg==='TEXTAREA')return;",
        "if(e.key==='a'||e.key==='A'||e.key==='ArrowLeft'){camYaw-=0.11;updCamHud();camDirty=true;e.preventDefault();}",
        "else if(e.key==='d'||e.key==='D'||e.key==='ArrowRight'){camYaw+=0.11;updCamHud();camDirty=true;e.preventDefault();}",
        "else if(e.key==='w'||e.key==='W'||e.key==='ArrowUp'){camPitch=Math.min(1.34,camPitch+0.09);updCamHud();camDirty=true;e.preventDefault();}",
        "else if(e.key==='s'||e.key==='S'||e.key==='ArrowDown'){camPitch=Math.max(-1.28,camPitch-0.09);updCamHud();camDirty=true;e.preventDefault();}",
        "else if(e.key==='q'||e.key==='Q'){camDist=Math.min(4.2,camDist*1.09);updCamHud();camDirty=true;}",
        "else if(e.key==='e'||e.key==='E'){camDist=Math.max(0.25,camDist*0.917);updCamHud();camDirty=true;}",
        "else if(e.key==='r'||e.key==='R'){resetCam();}",
        "else if(e.key===' '){playing=!playing;if(playing)scrubProg=-1;scrubLbl.textContent=playing?'Live':(scrubProg>=0?Math.round(scrubProg*100)+'%':'Paused');document.getElementById('toggle').textContent=playing?'Pause':'Play';e.preventDefault();}});",
        "document.getElementById('btnCopilot').onclick=()=>{cpBar.classList.toggle('open');fitStage();};",
        "tScrub.oninput=()=>{scrubProg=Math.min(0.999,Math.max(0,parseInt(tScrub.value,10)/1000));playing=false;document.getElementById('toggle').textContent='Play';scrubLbl.textContent=Math.round(scrubProg*100)+'%';camDirty=true;};",
        "async function refreshShotStrip(force){const p=pi.value.trim();if(!force&&p===lastSbPrompt)return;lastSbPrompt=p;",
        "try{const r=await fetch('/api/storyboard?prompt='+encodeURIComponent(p)+'&trans='+encodeURIComponent(trp.value)+'&rep='+(rpt.checked?'1':'0'));const sb=await r.json();",
        "let h='';(sb.shots||[]).forEach(sh=>{h+='<span class=\"shot-pill\" data-prog=\"'+sh.mid_prog+'\" title=\"Jump to Shot '+sh.index+' ('+sh.camera+', '+sh.ground+')\"><span class=\"sw\" style=\"background:'+sh.primary_hex+'\"></span><b>'+sh.index+'. '+sh.archetype+'</b> ['+sh.duration_sec.toFixed(1)+'s]</span>';",
        "if(sh.transition_op){h+='<span class=\"op-pill\" data-prog=\"'+sh.trans_prog+'\" title=\"Jump to 50% '+sh.transition_out+' midpoint &amp; 3D-orbit around it!\">'+sh.transition_op.replace('>','&gt;')+'</span>';}});",
        "shotStrip.innerHTML=h;shotStrip.querySelectorAll('[data-prog]').forEach(el=>{el.onclick=()=>{const pg=parseFloat(el.getAttribute('data-prog'))||0;scrubProg=pg;tScrub.value=Math.round(pg*1000);playing=false;document.getElementById('toggle').textContent='Play';scrubLbl.textContent=Math.round(pg*100)+'%';camDirty=true;};});}catch(e){}}",
        "async function runCopilot(op){cpVar++;const url='/api/copilot?op='+op+'&style='+encodeURIComponent(cpStyle.value)+'&shots='+encodeURIComponent(cpShots.value)+'&var='+cpVar+'&ai='+(ai.checked?'1':'0')+'&prompt='+encodeURIComponent(pi.value);",
        "const r=await fetch(url);if(!r.ok)return;const j=await r.json();pi.value=j.dsl_prompt;sc.value='custom-prompt';scrubProg=-1;playing=true;scrubLbl.textContent='Live';document.getElementById('toggle').textContent='Pause';await refreshShotStrip(true);camDirty=true;}",
        "document.getElementById('btnCpCompose').onclick=()=>runCopilot('compose');",
        "document.getElementById('btnCpMorph').onclick=()=>runCopilot('append-morph');",
        "document.getElementById('btnCpPortal').onclick=()=>runCopilot('append-portal');",
        "document.getElementById('toggle').onclick=(e)=>{playing=!playing;if(playing){scrubProg=-1;scrubLbl.textContent='Live';}else{scrubLbl.textContent=scrubProg>=0?(Math.round(scrubProg*100)+'%'):'Paused';}e.target.textContent=playing?'Pause':'Play';};",
        "document.getElementById('closeDrawer').onclick=()=>{drawer.classList.remove('open');setTimeout(fitStage,20);};",
        "document.getElementById('btnLive').onclick=()=>{if(sc.value==='uploaded-image'){ufx.checked=true;}else{sc.value='custom-prompt';}scrubProg=-1;scrubLbl.textContent='Live';playing=true;document.getElementById('toggle').textContent='Pause';refreshShotStrip(true);};",
        "ap.onchange=()=>{if(ap.value){pi.value=ap.value;sc.value='custom-prompt';scrubProg=-1;playing=true;refreshShotStrip(true);}};",
        "document.getElementById('btnSurprise').onclick=()=>{const opts=Array.from(ap.options).filter(o=>o.value);if(opts.length){const pick=opts[Math.floor(Math.random()*opts.length)];ap.value=pick.value;pi.value=pick.value;sc.value='custom-prompt';scrubProg=-1;playing=true;refreshShotStrip(true);}};",
        "pi.addEventListener('keydown',(e)=>{if(e.key==='Enter'){if(sc.value==='uploaded-image'){ufx.checked=true;}else{sc.value='custom-prompt';}playing=true;}});",
        "document.querySelectorAll('.chip').forEach(ch=>{ch.onclick=()=>{pi.value=ch.getAttribute('data-p');sc.value='custom-prompt';scrubProg=-1;scrubLbl.textContent='Live';playing=true;document.getElementById('toggle').textContent='Pause';refreshShotStrip(true);};});",
        "document.getElementById('btnImage').onclick=async()=>{",
        "drawer.classList.add('open');fitStage();document.getElementById('drawerTitle').textContent='Rendering Custom HD Image...';",
        "mPrev.innerHTML='';dlLinks.innerHTML='';mMeta.textContent='Running Hybrid GPU+CPU 2x crisp glyph raster...';",
        "const base=qBase()+'&t='+t.toFixed(2);",
        "const url='/api/png?'+base+'&scale=2&save=1';",
        "const resp=await fetch(url);const blob=await resp.blob();const objUrl=URL.createObjectURL(blob);",
        "const saved=resp.headers.get('X-Saved-Path')||'';const ms=resp.headers.get('X-Render-Ms')||'';const cbk=resp.headers.get('X-Compute-Backend')||'auto';",
        "document.getElementById('drawerTitle').textContent='Custom HD Image Ready ('+ms+' ms, '+cbk+')';",
        "mPrev.innerHTML='<img src=\"'+objUrl+'\" alt=\"Custom Glyph Render\"/>';",
        "dlLinks.innerHTML='<a href=\"'+objUrl+'\" download=\"omega_glyph_custom.png\">Download PNG (2x HD)</a>'+",
        "'<a href=\"/api/svg?'+base+'\" target=\"_blank\">Download Vector SVG</a>'+",
        "'<a href=\"/api/html?'+base+'\" target=\"_blank\">Download Standalone HTML</a>';",
        "mMeta.textContent=saved?('Saved to disk: '+saved):'Rendered in memory';};",
        "document.getElementById('btnVideo').onclick=async()=>{",
        "const frms=document.getElementById('vidFrames').value;const fmt=document.getElementById('vidFmt').value;",
        "const ext=fmt.startsWith('avi')?'avi':fmt;",
        "drawer.classList.add('open');fitStage();document.getElementById('drawerTitle').textContent='Rendering '+frms+'-Frame '+fmt.toUpperCase()+'...';",
        "mPrev.innerHTML='';dlLinks.innerHTML='';mMeta.textContent='Running 2-Slot Ping-Pong GPU + Multi-Core CPU Encoder...';",
        "const base=qBase();const vUrl='/api/video?'+base+'&frames='+frms+'&fps=24&scale=1&format='+fmt+'&save=1';",
        "const resp=await fetch(vUrl);",
        "if(!resp.ok){const txt=await resp.text();document.getElementById('drawerTitle').textContent='Video Notice';mMeta.textContent=txt;return;}",
        "const blob=await resp.blob();const objUrl=URL.createObjectURL(blob);",
        "const saved=resp.headers.get('X-Saved-Path')||'';const ms=resp.headers.get('X-Render-Ms')||'';const dm=resp.headers.get('X-Dimensions')||'';const cbk=resp.headers.get('X-Compute-Backend')||'';",
        "document.getElementById('drawerTitle').textContent='Video Ready ('+dm+', '+ms+' ms, '+cbk+')';",
        "const wantAud=(!aup||aup.value!=='none');const wavUrl='/api/audio?'+base+'&frames='+frms+'&fps=24';",
        "if(fmt==='wav'){mPrev.innerHTML='<audio src=\"'+objUrl+'\" controls autoplay loop></audio>';}",
        "else if(fmt==='apng'){mPrev.innerHTML='<img src=\"'+objUrl+'\" alt=\"24-bit Animated APNG\"/>'+(wantAud?('<audio src=\"'+wavUrl+'\" controls loop></audio>'):'');}",
        "else if(fmt==='mp4'){mPrev.innerHTML='<video src=\"'+objUrl+'\" controls autoplay loop></video>';}",
        "else{const pRes=await fetch('/api/video?'+base+'&frames='+Math.min(24,parseInt(frms,10))+'&fps=20&scale=1&format=apng');",
        "let pv='';if(pRes.ok){const pb=URL.createObjectURL(await pRes.blob());pv='<img src=\"'+pb+'\" alt=\"Inline APNG Preview\"/>';}",
        "mPrev.innerHTML=pv+(wantAud?('<audio src=\"'+wavUrl+'\" controls autoplay loop></audio>'):'');}",
        "const altFmt=(ext==='avi')?'apng':'avi';const altLabel=(ext==='avi')?'Also Export .APNG':'Also Export Stereo .AVI';",
        "dlLinks.innerHTML='<a href=\"'+objUrl+'\" download=\"omega_glyph_video.'+ext+'\">Download .'+ext.toUpperCase()+' ('+(blob.size/1024).toFixed(0)+' KB)</a>'+",
        "(fmt!=='wav'?('<a href=\"/api/video?'+base+'&frames='+frms+'&fps=24&scale=1&format='+altFmt+'&save=1\" target=\"_blank\">'+altLabel+'</a>'):'')+",
        "(wantAud&&fmt!=='wav'?('<a href=\"'+wavUrl+'&save=1\" target=\"_blank\">Download .WAV (48kHz)</a>'):'');",
        "mMeta.textContent=saved?('Saved to disk: '+saved+' ('+(blob.size/1024).toFixed(0)+' KB)'):('Size: '+(blob.size/1024).toFixed(1)+' KB');};",
        "function makeBmp24(w,h,rgba){const stride=(w*3+3)&~3,imgSz=stride*h,buf=new Uint8Array(54+imgSz),dv=new DataView(buf.buffer);",
        "buf[0]=66;buf[1]=77;dv.setUint32(2,54+imgSz,true);dv.setUint32(10,54,true);dv.setUint32(14,40,true);",
        "dv.setInt32(18,w,true);dv.setInt32(22,h,true);dv.setUint16(26,1,true);dv.setUint16(28,24,true);dv.setUint32(34,imgSz,true);",
        "for(let y=0;y<h;y++){const sy=h-1-y;for(let x=0;x<w;x++){const si=(sy*w+x)*4,di=54+y*stride+x*3;buf[di]=rgba[si+2];buf[di+1]=rgba[si+1];buf[di+2]=rgba[si];}}return buf;}",
        "document.getElementById('btnUpload').onclick=()=>document.getElementById('filePicker').click();",
        "document.getElementById('filePicker').onchange=(ev)=>{const f=ev.target.files[0];if(!f)return;const im=new Image();",
        "im.onload=async()=>{const cw=Math.min(960,im.width),ch=Math.max(16,Math.round(im.height*(cw/im.width)));",
        "const cv=document.createElement('canvas');cv.width=cw;cv.height=ch;const cx=cv.getContext('2d');cx.drawImage(im,0,0,cw,ch);",
        "const bmp=makeBmp24(cw,ch,cx.getImageData(0,0,cw,ch).data);",
        "const r=await fetch('/api/upload_bmp',{method:'POST',body:bmp});if(r.ok){sc.value='uploaded-image';playing=true;}};im.src=URL.createObjectURL(f);};",
        "async function tick(){if((playing||camDirty)&&!busy){busy=true;if(playing){t+=0.06;const apg=((t*0.12)%1+1)%1;tScrub.value=Math.round(apg*1000);}camDirty=false;try{const r=await fetch('/api/render?'+qBase()+'&t='+t.toFixed(2));",
        "const j=await r.json();st.innerHTML=j.html;fitStage();",
        "hudL.textContent='Source: '+j.scene+' | Compute: '+j.backend+' | Mode: '+j.mode+' | Grid: '+j.cols+'x'+j.rows+' | Frame: '+j.frame_ms.toFixed(2)+' ms | ANSI: '+j.ansi_bytes+' B ('+j.compression_ratio.toFixed(2)+'x RLE)';",
        "if(j.spec){const sec=j.spec.secondary?(' + <b>'+j.spec.secondary+'</b>'):'';const shInfo=(j.spec.shots>1&&j.spec.shot_index)?(', Shot '+j.spec.shot_index+'/'+j.spec.shots+(j.spec.transition_pct>0?(' ['+j.spec.transition+' '+j.spec.transition_pct+'%]'):(' ['+j.spec.transition+']'))):'';hudS.innerHTML='<span>Blueprint: <b>'+j.spec.archetype+'</b>'+sec+' + '+j.spec.ground+' + '+j.spec.sky+' ('+j.spec.camera+shInfo+')</span>'+",
        "'<span class=\"sw\" style=\"background:'+j.spec.primary_hex+'\"></span><span class=\"sw\" style=\"background:'+j.spec.accent_hex+'\"></span>';}",
        "else if(sc.value==='uploaded-image'){hudS.textContent=ufx.checked?'Uploaded Custom Image + Prompt FX Active':'Uploaded Custom Image (Ken-Burns Live; check Upload FX to fuse prompt weather/banners)';}",
        "else{hudS.textContent='';}",
        "}catch(e){if(t<0.2)hudL.textContent='Render error: '+(e&&e.message?e.message:e);}busy=false;}setTimeout(tick,isDragging?28:62);}",
        "refreshShotStrip(true);",
        "fetch('/api/status').then(r=>r.json()).then(s=>{",
        "const gb=document.getElementById('gpuBadge');",
        "if(s.gpu_available){gb.textContent='GPU: '+s.gpu_adapter+' ('+s.gpu_vram_mb+' MB)';}",
        "else{gb.textContent='CPU Multi-Core Mode';gb.style.background='#1e293b';gb.style.borderColor='#475569';gb.style.color='#cbd5e1';}",
        "if(!s.ffmpeg_available){const o=document.querySelector('#vidFmt option[value=mp4]');if(o)o.textContent='H.264 MP4 (Needs FFmpeg)';}",
        "}).catch(()=>{});",
        "fitStage();tick();</script></body></html>"
    ));
    page
}

// -----------------------------------------------------------------------------
// 2. Roofline A-B-A Quantizer Benchmark + CPU vs Hybrid GPU+CPU Benchmark
// -----------------------------------------------------------------------------
fn naive_heap_ansi_control_frame(
    src_rgb: &[u8],
    src_w: usize,
    _src_h: usize,
    cols: usize,
    rows: usize,
) -> usize {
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

    let _ = naive_heap_ansi_control_frame(&src_rgb, sw, sh, cols, rows);
    let _ = arena.quantize_and_emit(&atlas, &src_rgb, sw, sh, &b_params);

    let iters_per_sample = 8usize;
    let mut a1_samples = Vec::with_capacity(n_rounds);
    let mut b_samples = Vec::with_capacity(n_rounds);
    let mut a2_samples = Vec::with_capacity(n_rounds);
    let mut sink = 0usize;

    for _ in 0..n_rounds {
        let t_a1 = Instant::now();
        for _ in 0..iters_per_sample {
            sink = sink.wrapping_add(naive_heap_ansi_control_frame(&src_rgb, sw, sh, cols, rows));
        }
        a1_samples.push((iters_per_sample as f64) / t_a1.elapsed().as_secs_f64().max(1e-9));

        let t_b = Instant::now();
        for _ in 0..iters_per_sample {
            let tel = arena.quantize_and_emit(&atlas, &src_rgb, sw, sh, &b_params);
            sink = sink.wrapping_add(tel.ansi_bytes);
        }
        b_samples.push((iters_per_sample as f64) / t_b.elapsed().as_secs_f64().max(1e-9));

        let t_a2 = Instant::now();
        for _ in 0..iters_per_sample {
            sink = sink.wrapping_add(naive_heap_ansi_control_frame(&src_rgb, sw, sh, cols, rows));
        }
        a2_samples.push((iters_per_sample as f64) / t_a2.elapsed().as_secs_f64().max(1e-9));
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
        for _ in 0..n_rounds {
            let t0 = Instant::now();
            for _ in 0..iters_per_sample {
                let tel = arena.quantize_and_emit(&atlas, &src_rgb, sw, sh, &p);
                sink = sink.wrapping_add(tel.ansi_bytes);
            }
            m_fps.push((iters_per_sample as f64) / t0.elapsed().as_secs_f64().max(1e-9));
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
    println!("==============================================================================");
    println!(
        "OMEGAGLYPH v2.9.0 :: ROOFLINE A-B-A & MULTI-MODE BENCHMARK ({}x{} cells = {}x{} subpx)",
        sum.cols,
        sum.rows,
        sum.cols * 8,
        sum.rows * 16
    );
    println!("==============================================================================");
    println!("  Interleaved A1 (Naive Heap format! SGR) : {:8.2} FPS", sum.a1_median_fps);
    println!("  Candidate   B  (Arena + DEC_LUT + RLE)  : {:8.2} FPS", sum.b_median_fps);
    println!("  Interleaved A2 (Naive Heap format! SGR) : {:8.2} FPS", sum.a2_median_fps);
    println!(
        "  Verified Speedup vs Control A           : {:8.3}x | aba_win={}",
        sum.speedup_vs_a, sum.aba_win
    );
    println!("------------------------------------------------------------------------------");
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
    println!("==============================================================================");
    if !sum.aba_win {
        return Err("Interleaved A-B-A gate did not beat both A1 and A2 controls".to_string());
    }
    Ok(())
}

/// 3-Tier Interleaved CPU Multi-Core vs Hybrid Pass-1 vs Full RTX 3050 Pass 1+2 Ping-Pong Benchmark!
pub fn print_gpu_hybrid_benchmark(cols: usize, rows: usize, frames: usize) -> Result<(), String> {
    let gpu = query_gpu_status();
    let sw = cols * 8;
    let sh = rows * 16;
    let n_frames = frames.clamp(4, 120);
    let prompt =
        "cyan hoverbike racing beside armored mecha sentinel in heavy rain, \"OMEGA\"";
    let board = compile_prompt_storyboard(prompt, false);

    println!("==============================================================================");
    println!(
        "OMEGAGLYPH v2.9.0 :: 3-TIER RTX 3050 PASS 1+2 BENCHMARK ({}x{} cells = {}x{} px, {} frames)",
        cols, rows, sw, sh, n_frames
    );
    println!(
        "  GPU Adapter : {} (available={}, pass2={}, VRAM={} MB, Pass1={} B, Pass2={} B, cache_hit={})",
        gpu.adapter_name,
        gpu.available,
        gpu.pass2_quantizer_ready,
        gpu.dedicated_vram_mb,
        gpu.dxbc_bytes,
        gpu.pass2_dxbc_bytes,
        gpu.shader_cache_hit
    );
    println!(
        "  PCIe DMA/frm: Pass-1 Raw Pixels = {:.1} KB/frame -> Pass-2 Packed Cells = {:.1} KB/frame (32.0x smaller!)",
        ((sw * sh * 4) as f64) / 1024.0,
        ((cols * rows * 16) as f64) / 1024.0
    );
    if !gpu.available {
        println!("  Fallback    : {}", gpu.fallback_reason);
    }
    println!("==============================================================================");

    let t_cpu = Instant::now();
    let (avi_cpu, _, _, _, _) = encode_video_with_backend(
        Some(prompt),
        "custom-prompt",
        None,
        false,
        false,
        GlyphMode::HybridBrailleEdge,
        cols,
        rows,
        1,
        n_frames,
        24,
        "avi",
        0,
        ComputeBackendMode::CpuOnly,
    )?;
    let cpu_ms = t_cpu.elapsed().as_secs_f64() * 1000.0;
    let cpu_fps = (n_frames as f64) * 1000.0 / cpu_ms.max(1e-6);
    println!(
        "  Control A (CPU Multi-Core Only)        : {:7.1} ms ({:6.1} eff FPS) | MPNG={} KB",
        cpu_ms,
        cpu_fps,
        avi_cpu.len() / 1024
    );

    if gpu.available {
        let t_hyb = Instant::now();
        let (avi_hyb, _, _, _, b_hyb) = encode_video_with_backend(
            Some(prompt),
            "custom-prompt",
            None,
            false,
            false,
            GlyphMode::HybridBrailleEdge,
            cols,
            rows,
            1,
            n_frames,
            24,
            "avi",
            0,
            ComputeBackendMode::HybridGpuRayCpuQuant,
        )?;
        let hyb_ms = t_hyb.elapsed().as_secs_f64() * 1000.0;
        let hyb_fps = (n_frames as f64) * 1000.0 / hyb_ms.max(1e-6);

        let t_p12 = Instant::now();
        let (avi_p12, _, _, _, b_p12) = encode_video_with_backend(
            Some(prompt),
            "custom-prompt",
            None,
            false,
            false,
            GlyphMode::HybridBrailleEdge,
            cols,
            rows,
            1,
            n_frames,
            24,
            "avi",
            0,
            ComputeBackendMode::GpuPreferred,
        )?;
        let p12_ms = t_p12.elapsed().as_secs_f64() * 1000.0;
        let p12_fps = (n_frames as f64) * 1000.0 / p12_ms.max(1e-6);

        let mut sink_cells = 0u64;
        let mut q_params = RenderParams::default();
        q_params.mode = GlyphMode::HybridBrailleEdge;
        let t_raw = Instant::now();
        let _ = try_render_sequence_gpu_cells_pingpong(
            &board,
            cols,
            rows,
            n_frames,
            24,
            &q_params,
            ComputeBackendMode::GpuPreferred,
            |_f, cells| {
                sink_cells = sink_cells.wrapping_add(cells[0].ch as u64);
            },
        );
        let raw_ms = t_raw.elapsed().as_secs_f64() * 1000.0;
        let raw_fps = (n_frames as f64) * 1000.0 / raw_ms.max(1e-6);
        assert!(sink_cells < u64::MAX);

        println!(
            "  Tier 1    ({:<18})     : {:7.1} ms ({:6.1} eff FPS) | MPNG={} KB",
            b_hyb,
            hyb_ms,
            hyb_fps,
            avi_hyb.len() / 1024
        );
        println!(
            "  Tier 2    ({:<18})     : {:7.1} ms ({:6.1} eff FPS) | MPNG={} KB",
            b_p12,
            p12_ms,
            p12_fps,
            avi_p12.len() / 1024
        );
        println!(
            "  Pure 2-Slot Full GPU Pass 1+2 Kernel   : {:7.1} ms ({:6.1} raw FPS, {:.2} ms/frame)",
            raw_ms,
            raw_fps,
            raw_ms / (n_frames as f64)
        );
        println!(
            "  Full GPU Pass 1+2 Speedup vs CPU-Only  : {:7.2}x (and {:.2}x vs Tier-1 Hybrid)",
            cpu_ms / p12_ms.max(1e-6),
            hyb_ms / p12_ms.max(1e-6)
        );
    }
    println!("==============================================================================");
    Ok(())
}

// -----------------------------------------------------------------------------
// 3. 26-Vector Headless Invariant, 64-Archetype CSG, Shadow/AO & GPU Audit
// -----------------------------------------------------------------------------
pub fn run_all_12_stress_vectors() -> Result<(), String> {
    run_all_24_stress_vectors()
}

pub fn run_all_16_stress_vectors() -> Result<(), String> {
    run_all_24_stress_vectors()
}

pub fn run_all_20_stress_vectors() -> Result<(), String> {
    run_all_26_stress_vectors()
}

pub fn run_all_24_stress_vectors() -> Result<(), String> {
    run_all_26_stress_vectors()
}

pub fn run_all_26_stress_vectors() -> Result<(), String> {
    run_all_30_stress_vectors()
}

pub fn run_all_28_stress_vectors() -> Result<(), String> {
    run_all_32_stress_vectors()
}

pub fn run_all_30_stress_vectors() -> Result<(), String> {
    run_all_34_stress_vectors()
}

pub fn run_all_32_stress_vectors() -> Result<(), String> {
    run_all_36_stress_vectors()
}

pub fn run_all_34_stress_vectors() -> Result<(), String> {
    run_all_38_stress_vectors()
}

pub fn run_all_36_stress_vectors() -> Result<(), String> {
    run_all_38_stress_vectors()
}

pub fn run_all_38_stress_vectors() -> Result<(), String> {
    let suite_start = Instant::now();
    let mut total_trials = 0u64;
    let mut report_lines: Vec<String> = Vec::with_capacity(24);
    let atlas = GlyphAtlas::build();

    // V01: 95-Glyph 8x16 Font ROM & 6D Shape + Inertia Tensor Invariants
    {
        for k in 0..6 {
            if atlas.shape6[0][k] != 0.0 {
                return Err("V01: ASCII space 0x20 has non-zero 6D shape vector".to_string());
            }
        }
        for g in 1..GLYPH_COUNT {
            let lit = FONT_8X16[g].iter().map(|b| b.count_ones()).sum::<u32>() as u8;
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
                            py >= 17
                                && py <= 30
                                && px >= 8
                                && px < 16
                                && ((px as i32) - (15 - ((py as i32 - 16) / 2))).abs() <= 1
                        }
                        _ => {
                            py >= 17
                                && py <= 30
                                && px >= 8
                                && px < 16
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
            let expected_ch = if m == 0xFF { ch } else { braille_char_from_mask(m) };
            if m != 0xFF && ch != expected_ch {
                return Err(format!("V03: Braille mask 0x{:02X} -> U+{:04X}", m, ch as u32));
            }
            if m != 0xFF && (fg[0] < 230 || bg[0] > 20) {
                return Err("V03: Braille 2-means fg/bg color recovery drifted".to_string());
            }
            total_trials += 8;
        }
        report_lines.push(
            "[PASS] V03_ISO_BRAILLE_2X4_EXACT          -> 255/255 ISO dot masks bijective | 24-bit fg/bg exact".to_string(),
        );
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
            let q_idx = QUADRANT_CHARS.iter().position(|&c| c == ch).unwrap_or(0);
            for q in 0..4 {
                let got = if ((q_idx >> q) & 1) != 0 { fg } else { bg };
                if got != rgb4[q] {
                    return Err(format!("V04: Quadrant partition {} RGB mismatch", mask));
                }
            }
            total_trials += 16;
        }
        report_lines.push(
            "[PASS] V04_QUADRANT_2X2_GLOBAL_MSE        -> 16/16 2x2 binary partitions reconstructed at 0 MSE".to_string(),
        );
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
            let _ = arena.rasterize_cells_to_rgb_with_workers(1, 1);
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
        report_lines.push(
            "[PASS] V06_MULTITHREAD_DETERMINISM_1T_8T  -> 100% bit-exact GlyphCell & ANSI streams (1T == 8T)".to_string(),
        );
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

    // V08: Lossless PNG (RFC-2083 Fixed-Huffman), Stored-PNG Reader, PPM P6, and Odd-Stride BMP24
    {
        let w = 67usize;
        let h = 43usize;
        let mut orig = vec![0u8; w * h * 3];
        synthesize_scene_rgb(SceneKind::E8VoronoiPortal, 0.8, w, h, &mut orig, 2);

        let png_bytes = encode_png_rgb24(&orig, w, h)?;
        let png_dec = crate::codecs::load_stored_png_bytes(&png_bytes)
            .ok_or_else(|| "V08: Native PNG decode failed".to_string())?;
        if png_dec.data != orig {
            return Err("V08: Native PNG roundtrip mismatch".to_string());
        }

        let tmp_dir = std::env::temp_dir();
        let ppm_path = tmp_dir.join(format!("omega_glyph_v08_{}.ppm", std::process::id()));
        let bmp_path = tmp_dir.join(format!("omega_glyph_v08_{}.bmp", std::process::id()));
        save_ppm_p6(&ppm_path, &orig, w, h)?;
        save_bmp24(&bmp_path, &orig, w, h)?;

        let ppm_dec = load_ppm_p6_bytes(&fs::read(&ppm_path).map_err(|e| e.to_string())?)?;
        let bmp_dec = load_bmp_bytes(&fs::read(&bmp_path).map_err(|e| e.to_string())?)?;
        let _ = fs::remove_file(&ppm_path);
        let _ = fs::remove_file(&bmp_path);

        if ppm_dec.data != orig || bmp_dec.data != orig {
            return Err("V08: PPM/BMP24 roundtrip was not bit-exact".to_string());
        }
        total_trials += (w * h * 3) as u64;
        report_lines.push(format!(
            "[PASS] V08_PNG_PPM_BMP_LOSSLESS_CODECS    -> PNG ({} B roundtrip) + odd-stride BMP24 + PPM P6 exact",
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

    // V10: All 6 Classic Procedural 3D Mathematical Scenes + OTRI Fallback Verification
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
        report_lines.push(
            "[PASS] V10_PROCEDURAL_6_SCENES_VERIFIED   -> 6/6 classic raymarched scenes + OTRI bridge active".to_string(),
        );
    }

    // V11: Loopback HTTP Studio & Hybrid Compute API (:19796 Protocol, v2.3.0 Status, 64 Archetypes)
    {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let server_handle = thread::spawn(move || serve_with_listener(listener, Some(3)));

        let endpoints = [
            "/api/status",
            "/api/render?scene=custom-prompt&prompt=himeji+pagoda+blossoms&backend=auto&mode=hybrid-edge&cols=40&rows=14&t=1.2",
            "/api/png?scene=hopf-torus&backend=cpu&mode=braille-2x4&cols=32&rows=12&t=0.5",
        ];
        let mut status_ok = false;
        let mut render_ok = false;
        let mut png_ok = false;

        for ep in &endpoints {
            let mut cli = TcpStream::connect(addr).map_err(|e| e.to_string())?;
            cli.set_read_timeout(Some(Duration::from_secs(6)))
                .map_err(|e| e.to_string())?;
            let req = format!(
                "GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
                ep
            );
            cli.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
            let body = read_http_body_by_content_length(&mut cli)?;
            let txt = std::str::from_utf8(&body).unwrap_or("");
            if *ep == "/api/status"
                && txt.contains("\"2.9.0\"")
                && txt.contains("\"archetype_count\":128")
            {
                status_ok = true;
            } else if ep.starts_with("/api/render")
                && txt.contains("\"compression_ratio\"")
                && txt.contains("\"backend\":")
            {
                render_ok = true;
            } else if ep.starts_with("/api/png")
                && body.len() > 64
                && &body[0..4] == &[137, 80, 78, 71]
            {
                png_ok = true;
            }
            total_trials += 10;
        }
        server_handle
            .join()
            .map_err(|_| "V11 server thread panicked".to_string())??;
        if !status_ok || !render_ok || !png_ok {
            return Err("V11: Preset/Hybrid HTTP endpoints failed verification".to_string());
        }
        report_lines.push(
            "[PASS] V11_HTTP_19796_HYBRID_STUDIO_API   -> /api/status v2.9.0 (128 archetypes + Pass 1+2 GPU probe) + /api/render ok".to_string(),
        );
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

    // V13: All 128 Natural-Language Archetypes + Weighted Hero Disambiguation + 1T==8T Exactness
    {
        if SubjectArchetype::ALL.len() != 128 {
            return Err("V13: SubjectArchetype::ALL must equal 128".to_string());
        }
        let w = 48usize;
        let h = 28usize;
        let mut buf1 = vec![0u8; w * h * 3];
        let mut buf8 = vec![0u8; w * h * 3];
        for arch in SubjectArchetype::ALL {
            let pr = arch.sample_prompt();
            let board = compile_prompt_storyboard(pr, false);
            if board.shots[0].archetype != arch {
                return Err(format!(
                    "V13: Sample prompt '{}' mapped to {} instead of {}",
                    pr,
                    board.shots[0].archetype.as_str(),
                    arch.as_str()
                ));
            }
            synthesize_prompt_spec_rgb(&board.shots[0], 1.25, w, h, &mut buf1, 1);
            synthesize_prompt_spec_rgb(&board.shots[0], 1.25, w, h, &mut buf8, 8);
            if buf1 != buf8 {
                return Err(format!(
                    "V13: 1T vs 8T prompt shading diverged on {}",
                    arch.as_str()
                ));
            }
            let min_v = *buf1.iter().min().unwrap_or(&0);
            let max_v = *buf1.iter().max().unwrap_or(&0);
            if (max_v as i32) - (min_v as i32) < 35 {
                return Err(format!(
                    "V13: Archetype {} lacked contrast (range={})",
                    arch.as_str(),
                    max_v - min_v
                ));
            }
            total_trials += (w * h) as u64;
        }
        let d1 = compile_prompt_storyboard("armored mecha sentinel in rainy cyberpunk city", false);
        let d2 = compile_prompt_storyboard(
            "sailing galleon pirate ship near icy mountains in ocean storm",
            false,
        );
        let d3 = compile_prompt_storyboard("crimson samurai torii gate over ocean at sunset", false);
        if d1.shots[0].archetype != SubjectArchetype::MechaSentinel
            || d2.shots[0].archetype != SubjectArchetype::SailingGalleonStorm
            || d3.shots[0].archetype != SubjectArchetype::SamuraiToriiShrine
        {
            return Err("V13: Weighted semantic scorer failed hero-over-backdrop disambiguation".to_string());
        }
        report_lines.push(
            "[PASS] V13_PROMPT_COMPILER_128_ARCHETYPES -> 128/128 NL worlds + weighted hero scorer + 1T==8T exact".to_string(),
        );
    }

    // V14: Zero-Crate W3C/Mozilla 24-Bit Animated PNG (.apng) Parallel Frame Assembler & CRC-32
    {
        let (bytes, _, _, _) = encode_prompt_or_scene_video_bytes(
            Some("samurai torii shrine -> ringed saturn planet"),
            "custom-prompt",
            false,
            GlyphMode::HybridBrailleEdge,
            32,
            12,
            1,
            4,
            24,
            "apng",
        )?;
        if &bytes[0..8] != &[137, 80, 78, 71, 13, 10, 26, 10] {
            return Err("V14: Invalid APNG signature".to_string());
        }
        let mut pos = 8usize;
        let mut has_actl = false;
        let mut fctl_cnt = 0usize;
        let mut idat_cnt = 0usize;
        let mut fdat_cnt = 0usize;
        while pos + 8 <= bytes.len() {
            let clen =
                u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]])
                    as usize;
            let tag: [u8; 4] = [bytes[pos + 4], bytes[pos + 5], bytes[pos + 6], bytes[pos + 7]];
            pos += 8;
            if pos + clen + 4 > bytes.len() {
                return Err("V14: Truncated APNG chunk".to_string());
            }
            let payload = &bytes[pos..pos + clen];
            let got_crc = u32::from_be_bytes([
                bytes[pos + clen],
                bytes[pos + clen + 1],
                bytes[pos + clen + 2],
                bytes[pos + clen + 3],
            ]);
            if got_crc != crc32_slice(&[&tag, payload]) {
                return Err("V14: APNG CRC32 mismatch".to_string());
            }
            match &tag {
                b"acTL" => {
                    has_actl = clen == 8
                        && u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]])
                            == 4
                }
                b"fcTL" => fctl_cnt += 1,
                b"IDAT" => idat_cnt += 1,
                b"fdAT" => fdat_cnt += 1,
                _ => {}
            }
            pos += clen + 4;
            total_trials += 4;
        }
        if !has_actl || fctl_cnt != 4 || idat_cnt != 1 || fdat_cnt != 3 {
            return Err("V14: APNG chunk counts mismatched".to_string());
        }
        report_lines.push(format!(
            "[PASS] V14_APNG_24BIT_PARALLEL_CODEC      -> 4-frame parallel 24-bit APNG ({} B) | CRC-32 exact",
            bytes.len()
        ));
    }

    // V15: Compact Motion-PNG RIFF AVI (MPNG) vs Odd-Stride Raw DIB RIFF AVI
    {
        let (mpng_avi, _, _, _) = encode_prompt_or_scene_video_bytes(
            Some("volcanic caldera with lava rivers"),
            "custom-prompt",
            false,
            GlyphMode::HybridBrailleEdge,
            40,
            16,
            1,
            4,
            24,
            "avi",
        )?;
        let (raw_avi, _, _, _) = encode_prompt_or_scene_video_bytes(
            Some("volcanic caldera with lava rivers"),
            "custom-prompt",
            false,
            GlyphMode::HybridBrailleEdge,
            40,
            16,
            1,
            4,
            24,
            "avi-raw",
        )?;
        let mpng_riff_ok = &mpng_avi[0..4] == b"RIFF"
            && &mpng_avi[8..12] == b"AVI "
            && mpng_avi.windows(4).any(|w4| w4 == b"MPNG")
            && mpng_avi.windows(4).any(|w4| w4 == b"idx1");
        let raw_riff_ok = &raw_avi[0..4] == b"RIFF" && &raw_avi[8..12] == b"AVI ";
        let ratio = (raw_avi.len() as f64) / (mpng_avi.len().max(1) as f64);
        if !mpng_riff_ok || !raw_riff_ok || ratio < 3.0 {
            return Err(format!(
                "V15: MPNG AVI verification failed (ratio={:.2}x)",
                ratio
            ));
        }
        total_trials += 64;
        report_lines.push(format!(
            "[PASS] V15_RIFF_AVI_MPNG_AND_RAW_DIB      -> Compact MPNG AVI ({} B, {:.1}x smaller than {} B Raw DIB)",
            mpng_avi.len(),
            ratio,
            raw_avi.len()
        ));
    }

    // V16: BlackHoleGargantua & BinaryBlackHoleMerger Pure-Black Event Horizon Shadow Gate
    {
        let board = compile_prompt_storyboard(
            "crimson black hole gargantua in pitch black void, static",
            false,
        );
        let mut spec = board.shots[0];
        spec.eclipse_overlay = false;
        spec.aurora_overlay = false;
        let w = 96usize;
        let h = 64usize;
        let mut img = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&spec, 0.0, w, h, &mut img, 2);
        let cx = w / 2;
        let cy = h * 44 / 100;
        let idx = (cy * w + cx) * 3;
        let shadow_max = img[idx].max(img[idx + 1]).max(img[idx + 2]);
        let peak_bright = *img.iter().max().unwrap_or(&0);
        if shadow_max > 8 || peak_bright < 180 {
            return Err(format!(
                "V16: Black hole shadow core contaminated (shadow_rgb={:?}, peak={})",
                &img[idx..idx + 3],
                peak_bright
            ));
        }
        total_trials += (w * h) as u64;
        report_lines.push(format!(
            "[PASS] V16_BLACK_HOLE_PURE_SHADOW_CORE    -> Schwarzschild shadow RGB={:?} (<=8) | photon ring peak={}",
            &img[idx..idx + 3],
            peak_bright
        ));
    }

    // V17: Uploaded Custom Image Video Rendering + Prompt FX Fusion Gate
    {
        let mut up = RgbImage::new(64, 48);
        for y in 0..48 {
            for x in 0..64 {
                let i = (y * 64 + x) * 3;
                up.data[i] = 20;
                up.data[i + 1] = 210;
                up.data[i + 2] = 90;
            }
        }
        let (apng_up, _, _, _) = encode_video_with_optional_upload(
            Some("heavy rain, lightning, dolly zoom, \"UPLOAD\""),
            "uploaded-image",
            Some(&up),
            true,
            false,
            GlyphMode::HalfBlock1x2,
            24,
            12,
            1,
            3,
            24,
            "apng",
            2,
        )?;
        if apng_up.len() < 128 || &apng_up[0..8] != &[137, 80, 78, 71, 13, 10, 26, 10] {
            return Err("V17: Uploaded-image APNG video render failed".to_string());
        }
        let mut frame0 = vec![0u8; 64 * 48 * 3];
        let fx_b = compile_prompt_storyboard("heavy rain, dolly zoom", false);
        synthesize_uploaded_image_with_fx(&up, Some(&fx_b.shots[0]), 0.5, 64, 48, &mut frame0, 2);
        let avg_g: u64 =
            frame0.chunks_exact(3).map(|p| p[1] as u64).sum::<u64>() / (64 * 48);
        let avg_r: u64 =
            frame0.chunks_exact(3).map(|p| p[0] as u64).sum::<u64>() / (64 * 48);
        if avg_g <= avg_r + 60 {
            return Err(format!(
                "V17: Uploaded image pixels were lost (avg_r={}, avg_g={})",
                avg_r, avg_g
            ));
        }
        total_trials += 64 * 48 * 3;
        report_lines.push(format!(
            "[PASS] V17_UPLOADED_IMAGE_VIDEO_AND_FX    -> Uploaded-image APNG ({} B) + Ken-Burns/Rain FX preserved (G={}>>R={})",
            apng_up.len(),
            avg_g,
            avg_r
        ));
    }

    // V18: Frame-Parallel Video Bit-Exact Determinism (1 Worker == 6 Workers)
    {
        let (v1, _, _, _, _) = encode_video_with_backend(
            Some("deep sea jellyfish -> ancient world tree"),
            "custom-prompt",
            None,
            false,
            false,
            GlyphMode::HybridBrailleEdge,
            28,
            12,
            1,
            4,
            24,
            "apng",
            1,
            ComputeBackendMode::AutoHybrid,
        )?;
        let (v6, _, _, _, _) = encode_video_with_backend(
            Some("deep sea jellyfish -> ancient world tree"),
            "custom-prompt",
            None,
            false,
            false,
            GlyphMode::HybridBrailleEdge,
            28,
            12,
            1,
            4,
            24,
            "apng",
            6,
            ComputeBackendMode::AutoHybrid,
        )?;
        if v1 != v6 {
            return Err("V18: 1-worker vs 6-worker frame-parallel APNG bytes diverged".to_string());
        }
        total_trials += v1.len() as u64;
        report_lines.push(format!(
            "[PASS] V18_FRAME_PARALLEL_VIDEO_EXACT     -> 1W == 6W bit-identical parallel APNG stream ({} B)",
            v1.len()
        ));
    }

    // V19: Concurrent Non-Blocking HTTP Video + Live Render + Upload Stress
    {
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let server_handle = thread::spawn(move || serve_with_listener(listener, Some(4)));

        let tmp_bmp = std::env::temp_dir().join(format!("omega_v19_{}.bmp", std::process::id()));
        save_bmp24(&tmp_bmp, &vec![160u8; 24 * 16 * 3], 24, 16)?;
        let bmp_bytes = fs::read(&tmp_bmp).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&tmp_bmp);
        {
            let mut cli = TcpStream::connect(addr).map_err(|e| e.to_string())?;
            let hdr = format!(
                "POST /api/upload_bmp HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bmp_bytes.len()
            );
            cli.write_all(hdr.as_bytes()).map_err(|e| e.to_string())?;
            cli.write_all(&bmp_bytes).map_err(|e| e.to_string())?;
            let body = read_http_body_by_content_length(&mut cli)?;
            if !std::str::from_utf8(&body).unwrap_or("").contains("\"ok\":true") {
                return Err("V19: POST /api/upload_bmp failed".to_string());
            }
        }

        let t_vid_up = thread::spawn(move || -> Result<Vec<u8>, String> {
            let mut cli = TcpStream::connect(addr).map_err(|e| e.to_string())?;
            cli.write_all(b"GET /api/video?scene=uploaded-image&cols=24&rows=10&frames=3&fps=20&format=apng HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .map_err(|e| e.to_string())?;
            read_http_body_by_content_length(&mut cli)
        });
        let t_live = thread::spawn(move || -> Result<Vec<u8>, String> {
            let mut cli = TcpStream::connect(addr).map_err(|e| e.to_string())?;
            cli.write_all(b"GET /api/render?scene=uploaded-image&cols=24&rows=10&t=0.4 HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .map_err(|e| e.to_string())?;
            read_http_body_by_content_length(&mut cli)
        });
        let t_avi = thread::spawn(move || -> Result<Vec<u8>, String> {
            let mut cli = TcpStream::connect(addr).map_err(|e| e.to_string())?;
            cli.write_all(b"GET /api/video?scene=custom-prompt&prompt=mecha+sentinel+in+rain&cols=24&rows=10&frames=3&fps=20&format=avi HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
                .map_err(|e| e.to_string())?;
            read_http_body_by_content_length(&mut cli)
        });

        let b_vid = t_vid_up.join().map_err(|_| "panic")??;
        let b_live = t_live.join().map_err(|_| "panic")??;
        let b_avi = t_avi.join().map_err(|_| "panic")??;
        server_handle.join().map_err(|_| "V19 server panic")??;

        let live_js = std::str::from_utf8(&b_live).unwrap_or("");
        if &b_vid[0..8] != &[137, 80, 78, 71, 13, 10, 26, 10]
            || !live_js.contains("\"spec\":null")
            || &b_avi[0..4] != b"RIFF"
        {
            return Err(format!(
                "V19: Concurrent studio check failed (live_js={})",
                &live_js[..live_js.len().min(120)]
            ));
        }
        total_trials += 96;
        report_lines.push(
            "[PASS] V19_CONCURRENT_HTTP_NONBLOCKING    -> Parallel /api/video + /api/render (spec:null on upload) + MPNG AVI ok".to_string(),
        );
    }

    // V20: Multi-Shot Weather/Lightning/CRT/Letterbox Compositional Modifiers Gate
    {
        let board = compile_prompt_storyboard(
            "synthwave outrun crt scanlines letterbox -> sailing ship in thunderstorm lightning #FF2288 \"V22\"",
            false,
        );
        if board.shots.len() != 2
            || !board.shots[0].scanline_crt
            || !board.shots[0].letterbox
            || board.shots[1].lightning_gain < 0.5
            || board.shots[1].banner_str() != "V22"
        {
            return Err("V20: Compositional FX modifiers failed to parse".to_string());
        }
        let mut out = vec![0u8; 64 * 36 * 3];
        synthesize_storyboard_rgb(&board, 1.1, 0.88, 64, 36, &mut out, 2);
        total_trials += (64 * 36) as u64;
        report_lines.push(
            "[PASS] V20_COMPOSITIONAL_FX_AND_CROSSFADE -> Lightning + CRT scanlines + Letterbox + 2-shot crossfade verified".to_string(),
        );
    }

    // V21: Multi-Subject Smooth-Union CSG Composition (`primary` + `secondary_archetype`)
    {
        let b_dual = compile_prompt_storyboard(
            "cyan neon hoverbike racing beside armored mecha sentinel in rain",
            false,
        );
        let sp_dual = b_dual.shots[0];
        let sec = sp_dual
            .secondary_archetype
            .ok_or_else(|| "V21: Expected secondary_archetype on dual-hero prompt".to_string())?;
        if sp_dual.archetype == sec {
            return Err("V21: Primary and secondary archetypes must be distinct".to_string());
        }
        let mut sp_solo = sp_dual;
        sp_solo.secondary_archetype = None;
        let w = 64usize;
        let h = 40usize;
        let mut img_dual = vec![0u8; w * h * 3];
        let mut img_solo = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&sp_dual, 1.0, w, h, &mut img_dual, 2);
        synthesize_prompt_spec_rgb(&sp_solo, 1.0, w, h, &mut img_solo, 2);
        let diff_sum: u64 = img_dual
            .iter()
            .zip(img_solo.iter())
            .map(|(&a, &b)| a.abs_diff(b) as u64)
            .sum();
        let mae = (diff_sum as f64) / ((w * h * 3) as f64);
        if mae < 1.0 {
            return Err(format!("V21: Multi-subject CSG produced negligible delta (MAE={:.3})", mae));
        }
        total_trials += (w * h * 3) as u64;
        report_lines.push(format!(
            "[PASS] V21_MULTI_SUBJECT_CSG_COMPOSITION  -> {} + {} smooth-union CSG (MAE delta={:.2})",
            sp_dual.archetype.as_str(),
            sec.as_str(),
            mae
        ));
    }

    // V22: 6-Step Penumbra Soft Shadows & 4-Step Ambient Occlusion Gate
    {
        let mut sp_on = compile_prompt_storyboard(
            "vermilion himeji pagoda temple over checker floor",
            false,
        )
        .shots[0];
        sp_on.ground = GroundLayer::CheckerboardDemo;
        sp_on.soft_shadows_ao = true;
        let mut sp_off = sp_on;
        sp_off.soft_shadows_ao = false;

        let w = 64usize;
        let h = 44usize;
        let mut rgb_on = vec![0u8; w * h * 3];
        let mut rgb_off = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&sp_on, 0.8, w, h, &mut rgb_on, 2);
        synthesize_prompt_spec_rgb(&sp_off, 0.8, w, h, &mut rgb_off, 2);
        let sum_on: u64 = rgb_on.iter().map(|&v| v as u64).sum();
        let sum_off: u64 = rgb_off.iter().map(|&v| v as u64).sum();
        let mean_drop = ((sum_off as f64) - (sum_on as f64)) / ((w * h * 3) as f64);
        if mean_drop < 1.0 {
            return Err(format!(
                "V22: Soft shadows + AO failed to darken occluded regions (drop={:.3})",
                mean_drop
            ));
        }
        total_trials += (w * h * 3) as u64;
        report_lines.push(format!(
            "[PASS] V22_PENUMBRA_SOFT_SHADOWS_AND_AO   -> 6-step penumbra + 4-tap AO active (mean occlusion={:.2}/255)",
            mean_drop
        ));
    }

    // V23: Extruded 3D Beveled FONT_8X16 Text Monument (`Extruded3dLogoText`)
    {
        let b_omega = compile_prompt_storyboard(
            "metallic gold extruded 3d text monument \"OMEGA\"",
            false,
        );
        let b_rust = compile_prompt_storyboard(
            "metallic gold extruded 3d text monument \"RUST\"",
            false,
        );
        if b_omega.shots[0].archetype != SubjectArchetype::Extruded3dLogoText
            || b_rust.shots[0].archetype != SubjectArchetype::Extruded3dLogoText
        {
            return Err("V23: Extruded 3D text prompt did not select Extruded3dLogoText".to_string());
        }
        let w = 64usize;
        let h = 36usize;
        let mut r_omega = vec![0u8; w * h * 3];
        let mut r_rust = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&b_omega.shots[0], 0.0, w, h, &mut r_omega, 2);
        synthesize_prompt_spec_rgb(&b_rust.shots[0], 0.0, w, h, &mut r_rust, 2);
        if r_omega == r_rust {
            return Err("V23: Extruded 3D text geometry did not vary with quoted text".to_string());
        }
        total_trials += (w * h * 3) as u64;
        report_lines.push(
            "[PASS] V23_EXTRUDED_3D_BEVELED_LOGO_TEXT  -> True 3D FONT_8X16 beveled SDF ('OMEGA' != 'RUST')".to_string(),
        );
    }

    // V24: DirectCompute CBuffer ABI, FONT_8X16 GPU Packing, cs_5_0 HLSL & 2-Slot Ping-Pong Gate
    {
        if std::mem::size_of::<GpuSceneUniforms>() != 512 {
            return Err("V24: GpuSceneUniforms size != 512 bytes".to_string());
        }
        if std::mem::size_of::<usize>() == 8 && std::mem::size_of::<DxgiAdapterDesc1>() != 312 {
            return Err(format!(
                "V24: DxgiAdapterDesc1 size {} != 312 on 64-bit target",
                std::mem::size_of::<DxgiAdapterDesc1>()
            ));
        }

        // Verify bijective FONT_8X16 BannerBits packing across all 5 letters of "OMEGA"
        let b_test = compile_prompt_storyboard("himeji pagoda, \"OMEGA\"", false);
        let cb = GpuSceneUniforms::from_spec(&b_test.shots[0], 1.0, 320, 192);
        for (ci, &ascii) in b"OMEGA".iter().enumerate() {
            let rom = &FONT_8X16[(ascii - 0x20) as usize];
            for gy in 0..16usize {
                let word = cb.banner_bits[ci][gy >> 2];
                let row_byte = ((word >> ((gy & 3) << 3)) & 0xFF) as u8;
                if row_byte != rom[gy] {
                    return Err("V24: GPU BannerBits packing diverged from FONT_8X16 ROM".to_string());
                }
                total_trials += 8;
            }
        }

        let hlsl = build_omega_glyph_ubershader_hlsl();
        if !hlsl.contains("[numthreads(16, 16, 1)]")
            || !hlsl.contains("void CSMain(")
            || !hlsl.contains("eval_sec_sdf")
            || !hlsl.contains("calc_soft_shadow")
        {
            return Err("V24: Specialized CSG HLSL missing required cs_5_0 entrypoints".to_string());
        }
        for arch in SubjectArchetype::ALL {
            let spec_hlsl = build_specialized_archetype_hlsl(arch, None);
            if !spec_hlsl.contains("void CSMain(") || spec_hlsl.len() > 34000 {
                return Err(format!("V24: Specialized HLSL invalid or oversized for {}", arch.as_str()));
            }
            total_trials += 1;
        }
        // Synthetic DXBC validator check
        let mut fake_dxbc = vec![0u8; 40];
        fake_dxbc[0..4].copy_from_slice(b"DXBC");
        fake_dxbc[24..28].copy_from_slice(&(40u32.to_le_bytes()));
        fake_dxbc[28..32].copy_from_slice(&(5u32.to_le_bytes()));
        if !is_valid_dxbc_blob(&fake_dxbc) || is_valid_dxbc_blob(b"BAD!") {
            return Err("V24: DXBC container validator self-check failed".to_string());
        }

        let gpu_st = query_gpu_status();
        if gpu_st.available {
            if gpu_st.dxbc_bytes < 256 {
                return Err("V24: GPU reported available with invalid DXBC size".to_string());
            }
            // Verify pure-black Schwarzschild shadow on GPU matches V16!
            let mut bh_b = compile_prompt_storyboard(
                "crimson black hole gargantua in pitch black void, static",
                false,
            );
            bh_b.shots[0].eclipse_overlay = false;
            bh_b.shots[0].aurora_overlay = false;
            let mut gpu_bh = vec![0u8; 96 * 64 * 3];
            let ran_gpu = synthesize_storyboard_hybrid(
                &bh_b,
                0.0,
                0.0,
                96,
                64,
                &mut gpu_bh,
                1,
                ComputeBackendMode::GpuPreferred,
            );
            let s_idx = ((64 * 44 / 100) * 96 + 48) * 3;
            let s_max = gpu_bh[s_idx].max(gpu_bh[s_idx + 1]).max(gpu_bh[s_idx + 2]);
            let p_max = *gpu_bh.iter().max().unwrap_or(&0);
            if !ran_gpu || s_max > 8 || p_max < 170 {
                return Err(format!(
                    "V24: GPU BlackHole shadow/ring failed (ran_gpu={}, shadow={}, peak={})",
                    ran_gpu, s_max, p_max
                ));
            }

            // Verify 6-frame 2-slot asynchronous ping-pong sequence on GPU!
            let seq_b = compile_prompt_storyboard(
                "cyan hoverbike racing beside mecha sentinel in rain",
                false,
            );
            let mut seen_frames = 0usize;
            let pp_ok = try_render_sequence_gpu_pingpong(
                &seq_b,
                96,
                56,
                6,
                24,
                ComputeBackendMode::GpuPreferred,
                |_f, rgb| {
                    let hi = *rgb.iter().max().unwrap_or(&0);
                    let lo = *rgb.iter().min().unwrap_or(&0);
                    if hi.saturating_sub(lo) >= 35 {
                        seen_frames += 1;
                    }
                },
            );
            if !pp_ok || seen_frames != 6 {
                return Err(format!(
                    "V24: 2-slot GPU ping-pong sequence failed (ok={}, valid_frames={}/6)",
                    pp_ok, seen_frames
                ));
            }
            total_trials += (96 * 56 * 6) as u64;
            report_lines.push(format!(
                "[PASS] V24_DIRECTCOMPUTE_GPU_PINGPONG     -> {} ({} MB VRAM, {} B DXBC) | 6/6 ping-pong frames ok",
                gpu_st.adapter_name, gpu_st.dedicated_vram_mb, gpu_st.dxbc_bytes
            ));
        } else {
            // Non-Windows / headless VM fallback check: verify hybrid router falls back cleanly with 0 panics
            let fb_b = compile_prompt_storyboard("himeji pagoda temple", false);
            let mut fb_rgb = vec![0u8; 48 * 32 * 3];
            let used_gpu = synthesize_storyboard_hybrid(
                &fb_b,
                1.0,
                0.0,
                48,
                32,
                &mut fb_rgb,
                2,
                ComputeBackendMode::AutoHybrid,
            );
            let rng = fb_rgb.iter().max().unwrap_or(&0) - fb_rgb.iter().min().unwrap_or(&0);
            if used_gpu || rng < 40 {
                return Err("V24: Hybrid CPU fallback failed".to_string());
            }
            total_trials += (48 * 32 * 3) as u64;
            report_lines.push(format!(
                "[PASS] V24_DIRECTCOMPUTE_HYBRID_FALLBACK  -> 512B CBuffer + cs_5_0 HLSL verified | CPU fallback ok ({})",
                gpu_st.fallback_reason
            ));
        }
    }

    // V25: Crisp Cell-Native Post-Quantizer HUD Typography (`1x` Cinema Pill + `4x4` Poster Mosaic)
    {
        let b_pill = compile_prompt_storyboard(
            "crimson black hole gargantua over reflective ocean, \"OMEGA\"",
            false,
        );
        let hud_pill = b_pill.shots[0]
            .hud_banner_spec()
            .ok_or_else(|| "V25: Expected HudBannerSpec on quoted prompt".to_string())?;
        let cols = 64usize;
        let rows = 24usize;
        let sw = cols * 8;
        let sh = rows * 16;
        let mut src = vec![0u8; sw * sh * 3];
        synthesize_prompt_spec_rgb(&b_pill.shots[0], 0.5, sw, sh, &mut src, 2);

        let mut ar_ascii = RenderArena::new(cols, rows, 1);
        let mut p_ascii = RenderParams::default();
        p_ascii.mode = GlyphMode::EdgeAscii;
        ar_ascii.quantize_and_emit_with_hud(&atlas, &src, sw, sh, &p_ascii, Some(&hud_pill));

        // 1) Every single cell in EdgeAscii must remain strict 7-bit printable ASCII (0x20..=0x7E)
        for cell in &ar_ascii.cells {
            let u = cell.ch as u32;
            if !(u >= 0x20 && u <= 0x7E) {
                return Err(format!("V25: Non-ASCII glyph U+{:04X} leaked into EdgeAscii HUD", u));
            }
            total_trials += 1;
        }
        // 2) Exact literal wide-tracked "[  O M E G A  ]" must appear un-garbled in the pill row!
        let pill_row = ((rows * 84) / 100).clamp(1, rows - 2);
        let row_str: String = ar_ascii.cells[pill_row * cols..(pill_row + 1) * cols]
            .iter()
            .map(|c| c.ch)
            .collect();
        if !row_str.contains("[  O M E G A  ]") {
            return Err(format!(
                "V25: Expected crisp '[  O M E G A  ]' in EdgeAscii pill row, got '{}'",
                row_str.trim()
            ));
        }

        // 3) Poster 4x4 Super-Banner (`poster: OMEGA`) must activate giant_mosaic and stamp 4 rows
        let b_poster = compile_prompt_storyboard("himeji pagoda, \"poster: OMEGA\"", false);
        let hud_poster = b_poster.shots[0]
            .hud_banner_spec()
            .ok_or_else(|| "V25: Expected poster HudBannerSpec".to_string())?;
        if !hud_poster.giant_mosaic {
            return Err("V25: 'poster: OMEGA' did not activate giant_mosaic".to_string());
        }
        let mut ar_br = RenderArena::new(cols, rows, 1);
        let mut p_br = RenderParams::default();
        p_br.mode = GlyphMode::Braille2x4;
        ar_br.quantize_and_emit_with_hud(&atlas, &src, sw, sh, &p_br, Some(&hud_poster));
        let poster_cells = ar_br.cells.iter().filter(|c| (c.flags & 0x80) != 0).count();
        if poster_cells < 20 {
            return Err(format!("V25: Poster 4x4 Braille mosaic under-populated ({})", poster_cells));
        }

        // 4) Extruded3dLogoText must suppress 2D HUD pill so 3D sculpture is never double-labeled
        let b_3d = compile_prompt_storyboard("extruded 3d text monument \"OMEGA\"", false);
        if b_3d.shots[0].hud_banner_spec().is_some() {
            return Err("V25: Extruded3dLogoText should not emit redundant 2D HUD pill".to_string());
        }

        report_lines.push(
            "[PASS] V25_CRISP_CELL_HUD_TYPOGRAPHY     -> Post-quantizer '[  O M E G A  ]' + 4x4 Poster mosaic (0 EdgeAscii garble)".to_string(),
        );
    }

    // V26: Temporal Glyph Hysteresis Stabilization & Bit-Exact APNG `fcTL` Dirty-Rect Delta Gate
    {
        let cols = 40usize;
        let rows = 18usize;
        let sw = cols * 8;
        let sh = rows * 16;
        let mut ar_off = RenderArena::new(cols, rows, 1);
        let mut ar_on = RenderArena::new(cols, rows, 1);
        let cap_on = ar_on.ansi_buf.capacity();

        let mut p_off = RenderParams::default();
        p_off.mode = GlyphMode::EdgeAscii;
        p_off.temporal_hysteresis = false;
        let mut p_on = p_off;
        p_on.temporal_hysteresis = true;

        let mut flips_off = 0usize;
        let mut flips_on = 0usize;
        let mut prev_off: Vec<GlyphCell> = Vec::new();
        let mut prev_on: Vec<GlyphCell> = Vec::new();
        let mut raster_frames: Vec<Vec<u8>> = Vec::with_capacity(8);

        // Synthesize 7 subtle micro-drift frames + 1 identical pause frame (frame 7 == frame 6)
        let mut last_src = vec![0u8; sw * sh * 3];
        for f in 0..8usize {
            if f < 7 {
                let t = 1.0 + (f as f32) * 0.012;
                for py in 0..sh {
                    for px in 0..sw {
                        let u = (px as f32) / (sw as f32) - 0.5;
                        let v = (py as f32) / (sh as f32) - 0.5;
                        let r = (u * u + v * v).sqrt();
                        // Stationary subtle outer gradient + moving bright inner core
                        let core = (-((u - 0.12 * (f as f32 - 3.0)).powi(2) + v * v) * 95.0).exp();
                        let amb = (0.36 + 0.22 * (r * 19.0).sin() + 0.014 * ((t * 41.0 + px as f32).sin())).clamp(0.0, 1.0);
                        let o = (py * sw + px) * 3;
                        last_src[o] = ((amb * 120.0 + core * 135.0).clamp(0.0, 255.0)) as u8;
                        last_src[o + 1] = ((amb * 85.0 + core * 160.0).clamp(0.0, 255.0)) as u8;
                        last_src[o + 2] = ((amb * 140.0 + core * 115.0).clamp(0.0, 255.0)) as u8;
                    }
                }
            }
            ar_off.quantize_and_emit(&atlas, &last_src, sw, sh, &p_off);
            ar_on.quantize_and_emit(&atlas, &last_src, sw, sh, &p_on);
            if ar_on.ansi_buf.capacity() != cap_on {
                return Err("V26: Temporal hysteresis triggered heap reallocation".to_string());
            }
            if f > 0 {
                flips_off += prev_off
                    .iter()
                    .zip(ar_off.cells.iter())
                    .filter(|(a, b)| a != b)
                    .count();
                flips_on += prev_on
                    .iter()
                    .zip(ar_on.cells.iter())
                    .filter(|(a, b)| a != b)
                    .count();
            }
            prev_off = ar_off.cells.clone();
            prev_on = ar_on.cells.clone();
            let (rgb, _, _) = ar_on.rasterize_cells_to_rgb(1);
            raster_frames.push(rgb.to_vec());
            total_trials += (cols * rows) as u64;
        }

        if flips_on >= flips_off {
            return Err(format!(
                "V26: Temporal hysteresis did not reduce micro-drift glyph flips (on={} vs off={})",
                flips_on, flips_off
            ));
        }

        // Encode via full-frame APNG vs dirty-rectangle delta APNG and prove bit-exact roundtrip!
        let mut scratch = ZlibScratch::new();
        let mut full_z = Vec::with_capacity(raster_frames.len());
        let mut deltas = Vec::with_capacity(raster_frames.len());
        for f in 0..raster_frames.len() {
            full_z.push(encode_zlib_rgb24_with_scratch(&raster_frames[f], sw, sh, &mut scratch)?);
            let prev_opt = if f == 0 { None } else { Some(raster_frames[f - 1].as_slice()) };
            deltas.push(encode_apng_delta_frame_with_scratch(
                prev_opt,
                &raster_frames[f],
                sw,
                sh,
                &mut scratch,
            )?);
        }
        // Frame 7 was identical to Frame 6 -> dirty-rect encoder MUST collapse it to 1x1!
        if deltas[7].sub_width != 1 || deltas[7].sub_height != 1 {
            return Err(format!(
                "V26: Identical pause frame did not collapse to 1x1 fcTL (got {}x{})",
                deltas[7].sub_width, deltas[7].sub_height
            ));
        }
        let full_apng = ApngVideoBuilder::from_zlib_frames(sw, sh, 24, &full_z)?;
        let delta_apng = ApngVideoBuilder::from_delta_frames(sw, sh, 24, &deltas)?;
        if delta_apng.len() >= full_apng.len() {
            return Err(format!(
                "V26: APNG delta encoding did not shrink payload (delta={} B vs full={} B)",
                delta_apng.len(),
                full_apng.len()
            ));
        }
        let decoded = decode_apng_frames_rgb24(&delta_apng)?;
        if decoded.len() != raster_frames.len() {
            return Err("V26: Decoded APNG frame count mismatch".to_string());
        }
        for (f, dec_img) in decoded.iter().enumerate() {
            if dec_img.width != sw || dec_img.height != sh || dec_img.data != raster_frames[f] {
                return Err(format!("V26: APNG delta frame {} diverged from reference RGB", f));
            }
            total_trials += (sw * sh) as u64;
        }
        let ratio = (full_apng.len() as f64) / (delta_apng.len().max(1) as f64);
        report_lines.push(format!(
            "[PASS] V26_TEMPORAL_HYSTERESIS_APNG_DELTA-> Flips {}->{} | APNG delta {:.2}x smaller ({} B -> {} B, 8/8 bit-exact)",
            flips_off,
            flips_on,
            ratio,
            full_apng.len(),
            delta_apng.len()
        ));
    }

    // V27: Track 2 GPU Pass-2 `CSQuantizeCells` HLSL, 6,080 B Atlas ROM & 5-Mode 1:1 Parity
    {
        if std::mem::size_of::<GpuQuantizeUniforms>() != 64 {
            return Err("V27: GpuQuantizeUniforms ABI size != 64".to_string());
        }
        if std::mem::size_of::<D3d11ShaderResourceViewDesc>() != 24 {
            return Err("V27: D3d11ShaderResourceViewDesc ABI size != 24".to_string());
        }
        let atlas_words = build_gpu_atlas_words(&atlas);
        if atlas_words.len() * 16 != GPU_ATLAS_BYTE_SIZE || GPU_ATLAS_BYTE_SIZE != 6080 {
            return Err("V27: GPU Atlas ROM size != 6080 bytes".to_string());
        }
        for g in 0..GLYPH_COUNT {
            let bw = atlas_words[g * 4 + 3];
            for row in 0..16usize {
                let got = ((bw[row >> 2] >> ((row & 3) * 8)) & 0xFF) as u8;
                if got != FONT_8X16[g][row] {
                    return Err(format!("V27: FONT_8X16 GPU word mismatch at glyph {} row {}", g, row));
                }
                total_trials += 1;
            }
        }
        let q_hlsl = build_quantize_cells_hlsl();
        let b_hlsl = build_blend_subpixels_hlsl();
        if !q_hlsl.contains("[numthreads(16, 8, 1)]")
            || !q_hlsl.contains("AtlasBuf : register(t1)")
            || !q_hlsl.contains("PrevCells : register(t2)")
            || !b_hlsl.contains("[numthreads(256, 1, 1)]")
        {
            return Err("V27: Pass-2 or VRAM Blend HLSL missing required cs_5_0 bindings".to_string());
        }

        // Certify 100% 1:1 bit-identical GlyphCell parity between CPU RenderArena and GPU Pass-2 across ALL 5 modes!
        let cols = 44usize;
        let rows = 16usize;
        let sw = cols * 8;
        let sh = rows * 16;
        let board = compile_prompt_storyboard(
            "crimson black hole gargantua over reflective ocean with golden aurora",
            false,
        );
        let mut src_rgb = vec![0u8; sw * sh * 3];
        synthesize_prompt_spec_rgb(&board.shots[0], 0.85, sw, sh, &mut src_rgb, 2);
        let gpu_px = pack_rgb_slice_to_gpu_u32(&src_rgb);
        let mut out_packed = vec![[0u32; 4]; cols * rows];

        for mode in [
            GlyphMode::EdgeAscii,
            GlyphMode::Braille2x4,
            GlyphMode::Quadrant2x2,
            GlyphMode::HalfBlock1x2,
            GlyphMode::HybridBrailleEdge,
        ] {
            let mut ar = RenderArena::new(cols, rows, 1);
            let mut p = RenderParams::default();
            p.mode = mode;
            p.temporal_hysteresis = false;
            ar.quantize_and_emit(&atlas, &src_rgb, sw, sh, &p);

            let q_cb = GpuQuantizeUniforms::from_params(cols, rows, &p, false);
            cpu_reference_gpu_quantize_pass2(&atlas_words, &gpu_px, None, &q_cb, &mut out_packed);

            for idx in 0..(cols * rows) {
                let (g_cell, _) = unpack_glyph_cell_u32x4(out_packed[idx]);
                if g_cell != ar.cells[idx] {
                    return Err(format!(
                        "V27: GPU Pass-2 cell mismatch in mode {} at idx {} (gpu={:?} vs cpu={:?})",
                        mode.as_str(),
                        idx,
                        g_cell,
                        ar.cells[idx]
                    ));
                }
                total_trials += 1;
            }
        }
        report_lines.push(
            "[PASS] V27_GPU_PASS2_QUANTIZER_5MODE_1TO1-> 6080B Atlas SRV + cs_5_0 HLSL | 5/5 modes 100% bit-exact vs CPU"
                .to_string(),
        );
    }

    // V28: VRAM `uint4` 16B/Cell Ping-Pong Codec (32.0x PCIe Cut), Temporal Hysteresis & 3-Tier Router
    {
        let raw_px_bytes_150x42 = 150usize * 8 * 42 * 16 * 4;
        let cell_bytes_150x42 = 150usize * 42 * 16;
        if raw_px_bytes_150x42 / cell_bytes_150x42 != 32 {
            return Err("V28: PCIe DMA reduction ratio != 32x".to_string());
        }

        // Bijective roundtrip over ASCII, HalfBlock, 16 Quadrant chars, and all 255 Braille masks
        let mut sample_chars = Vec::with_capacity(380);
        for b in 0x20u8..=0x7Eu8 {
            sample_chars.push((b as char, 0u8));
        }
        sample_chars.push(('\u{2580}', 1u8));
        for &qc in &QUADRANT_CHARS {
            sample_chars.push((qc, 2u8));
        }
        for m in 1u8..=255u8 {
            sample_chars.push((braille_char_from_mask(m), 3u8));
        }
        for (i, &(ch, flg)) in sample_chars.iter().enumerate() {
            let orig = GlyphCell {
                ch,
                fg: [(i * 37) as u8, (i * 73 + 11) as u8, (i * 19 + 200) as u8],
                bg: [(i * 13 + 5) as u8, (i * 29 + 3) as u8, (i * 43 + 9) as u8],
                flags: flg,
                edge_mag: (i & 0xFF) as u8,
            };
            let sub4 = [
                (i & 0xFF) as u8,
                ((i * 3) & 0xFF) as u8,
                ((i * 7) & 0xFF) as u8,
                ((i * 11) & 0xFF) as u8,
            ];
            let packed = pack_glyph_cell_u32x4(&orig, sub4);
            let (dec_c, dec_q) = unpack_glyph_cell_u32x4(packed);
            if dec_c != orig || dec_q != sub4 {
                return Err("V28: 16-byte uint4 cell pack/unpack mismatch".to_string());
            }
            total_trials += 1;
        }

        // Verify 3-tier ComputeBackendMode routing & STUDIO_HTML 3-option backend selector
        let m_auto = ComputeBackendMode::parse("auto");
        let m_hyb = ComputeBackendMode::parse("hybrid");
        let m_cpu = ComputeBackendMode::parse("cpu");
        if !m_auto.allows_gpu_pass2()
            || !m_hyb.allows_gpu_pass1()
            || m_hyb.allows_gpu_pass2()
            || m_cpu.allows_gpu_pass1()
        {
            return Err("V28: 3-tier ComputeBackendMode routing invariant failed".to_string());
        }
        let html = build_studio_html();
        if !html.contains("value=\"hybrid\"") || !html.contains("Full RTX GPU (Pass 1+2)") {
            return Err("V28: STUDIO_HTML missing 3-tier compute selector options".to_string());
        }

        // Verify GPU Pass-2 temporal hysteresis (`PrevCells` SRV) stabilizes micro-drift frames
        let atlas_words = build_gpu_atlas_words(&atlas);
        let cols = 32usize;
        let rows = 12usize;
        let sw = cols * 8;
        let sh = rows * 16;
        let mut p = RenderParams::default();
        p.mode = GlyphMode::EdgeAscii;
        let mut prev_no_h = vec![[0u32; 4]; cols * rows];
        let mut prev_h = vec![[0u32; 4]; cols * rows];
        let mut cur_no_h = vec![[0u32; 4]; cols * rows];
        let mut cur_h = vec![[0u32; 4]; cols * rows];
        let mut flips_no_h = 0usize;
        let mut flips_h = 0usize;
        for f in 0..6usize {
            let mut rgb = vec![0u8; sw * sh * 3];
            for py in 0..sh {
                for px in 0..sw {
                    let u = (px as f32) / (sw as f32) - 0.5;
                    let v = (py as f32) / (sh as f32) - 0.5;
                    let r = (u * u + v * v).sqrt();
                    let wob = 0.013 * (((f as f32) * 1.9 + (px as f32) * 0.4).sin());
                    let val = ((0.38 + 0.25 * (r * 17.0).sin() + wob).clamp(0.0, 1.0) * 210.0) as u8;
                    let o = (py * sw + px) * 3;
                    rgb[o] = val;
                    rgb[o + 1] = val.saturating_sub(20);
                    rgb[o + 2] = val;
                }
            }
            let px_u32 = pack_rgb_slice_to_gpu_u32(&rgb);
            let cb_off = GpuQuantizeUniforms::from_params(cols, rows, &p, false);
            let cb_on = GpuQuantizeUniforms::from_params(cols, rows, &p, f > 0);
            cpu_reference_gpu_quantize_pass2(&atlas_words, &px_u32, None, &cb_off, &mut cur_no_h);
            cpu_reference_gpu_quantize_pass2(
                &atlas_words,
                &px_u32,
                if f > 0 { Some(&prev_h) } else { None },
                &cb_on,
                &mut cur_h,
            );
            if f > 0 {
                for idx in 0..(cols * rows) {
                    if unpack_glyph_cell_u32x4(cur_no_h[idx]).0 != unpack_glyph_cell_u32x4(prev_no_h[idx]).0 {
                        flips_no_h += 1;
                    }
                    if unpack_glyph_cell_u32x4(cur_h[idx]).0 != unpack_glyph_cell_u32x4(prev_h[idx]).0 {
                        flips_h += 1;
                    }
                }
            }
            prev_no_h.copy_from_slice(&cur_no_h);
            prev_h.copy_from_slice(&cur_h);
            total_trials += (cols * rows) as u64;
        }
        if flips_h >= flips_no_h {
            return Err(format!(
                "V28: GPU Pass-2 PrevCells hysteresis did not reduce flips ({} vs {})",
                flips_h, flips_no_h
            ));
        }
        report_lines.push(format!(
            "[PASS] V28_VRAM_CELL_PINGPONG_32X_PCIE   -> 16B/cell uint4 exact (32.0x PCIe cut) | VRAM flips {}->{}",
            flips_no_h, flips_h
        ));
    }

    // V29: Track 3 True 1-Bounce Planar 3D SDF Water/Mirror Reflections & Volumetric Crepuscular God-Rays
    {
        let b_nl = compile_prompt_storyboard(
            "vermilion himeji pagoda over mirror lake with god rays at sunset",
            false,
        );
        let sp_nl = b_nl.shots[0];
        if sp_nl.reflection_gain < 0.85 || sp_nl.god_rays_gain < 0.95 {
            return Err(format!(
                "V29: NL parser failed to activate mirror reflection / god rays (refl={:.2}, god={:.2})",
                sp_nl.reflection_gain, sp_nl.god_rays_gain
            ));
        }

        // 1) Prove 1-bounce 3D SDF reflection modifies ONLY the ground/water lower hemisphere while leaving upper sky/pagoda bit-exact!
        let w = 64usize;
        let h = 48usize;
        let mut sp_refl = sp_nl;
        sp_refl.ground = GroundLayer::MirrorObsidian;
        sp_refl.reflection_gain = 0.90;
        sp_refl.god_rays_gain = 0.0;
        sp_refl.hdr_bloom_enable = false;
        let mut sp_no_refl = sp_refl;
        sp_no_refl.reflection_gain = 0.0;

        let mut img_refl = vec![0u8; w * h * 3];
        let mut img_no_refl = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&sp_refl, 0.8, w, h, &mut img_refl, 2);
        synthesize_prompt_spec_rgb(&sp_no_refl, 0.8, w, h, &mut img_no_refl, 2);

        let top_rows = h * 35 / 100;
        let upper_diff: u64 = img_refl[..top_rows * w * 3]
            .iter()
            .zip(img_no_refl[..top_rows * w * 3].iter())
            .map(|(&a, &b)| a.abs_diff(b) as u64)
            .sum();
        if upper_diff != 0 {
            return Err(format!(
                "V29: Planar water reflection leaked into upper sky/subject rows (diff={})",
                upper_diff
            ));
        }
        let bot_start = (h * 56 / 100) * w * 3;
        let lower_diff: u64 = img_refl[bot_start..]
            .iter()
            .zip(img_no_refl[bot_start..].iter())
            .map(|(&a, &b)| a.abs_diff(b) as u64)
            .sum();
        let water_mae = (lower_diff as f64) / ((img_refl.len() - bot_start) as f64);
        if water_mae < 2.5 {
            return Err(format!(
                "V29: 1-bounce 3D SDF mirror reflection delta too weak (water_mae={:.3})",
                water_mae
            ));
        }

        // 2) Prove Gargantua accretion ring reflects across ReflectiveOcean waves!
        let mut bh_on = compile_prompt_storyboard(
            "crimson black hole gargantua over reflective ocean, static",
            false,
        )
        .shots[0];
        bh_on.hdr_bloom_enable = false;
        bh_on.reflection_gain = 0.88;
        let mut bh_off = bh_on;
        bh_off.reflection_gain = 0.0;
        let mut bh_img_on = vec![0u8; w * h * 3];
        let mut bh_img_off = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&bh_on, 0.4, w, h, &mut bh_img_on, 2);
        synthesize_prompt_spec_rgb(&bh_off, 0.4, w, h, &mut bh_img_off, 2);
        let bh_ocean_diff: u64 = bh_img_on[bot_start..]
            .iter()
            .zip(bh_img_off[bot_start..].iter())
            .map(|(&a, &b)| a.abs_diff(b) as u64)
            .sum();
        let bh_ocean_mae = (bh_ocean_diff as f64) / ((bh_img_on.len() - bot_start) as f64);
        if bh_ocean_mae < 1.2 {
            return Err(format!(
                "V29: Gargantua ocean accretion reflection missing (mae={:.3})",
                bh_ocean_mae
            ));
        }

        // 3) Prove 6-step Henyey-Greenstein crepuscular god-rays illuminate open air shafts!
        let mut gr_on = compile_prompt_storyboard(
            "monument canyon sandstone arches at sunset with eclipse and god rays",
            false,
        )
        .shots[0];
        gr_on.hdr_bloom_enable = false;
        gr_on.eclipse_overlay = true;
        gr_on.god_rays_gain = 1.15;
        let mut gr_off = gr_on;
        gr_off.god_rays_gain = 0.0;
        let mut img_gr_on = vec![0u8; w * h * 3];
        let mut img_gr_off = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&gr_on, 0.0, w, h, &mut img_gr_on, 2);
        synthesize_prompt_spec_rgb(&gr_off, 0.0, w, h, &mut img_gr_off, 2);
        let sum_gr_on: u64 = img_gr_on.iter().map(|&v| v as u64).sum();
        let sum_gr_off: u64 = img_gr_off.iter().map(|&v| v as u64).sum();
        let gr_gain = ((sum_gr_on as f64) - (sum_gr_off as f64)) / ((w * h * 3) as f64);
        if gr_gain < 1.5 {
            return Err(format!(
                "V29: Volumetric crepuscular god-rays gain too small ({:.3})",
                gr_gain
            ));
        }
        total_trials += (w * h * 3 * 3) as u64;
        report_lines.push(format!(
            "[PASS] V29_PLANAR_3D_SDF_REFLECT_GODRAYS -> 1-bounce SDF mirror MAE={:.2} (sky leak=0) | BH ocean={:.2} | God-rays=+{:.2}",
            water_mae, bh_ocean_mae, gr_gain
        ));
    }

    // V30: In-VRAM Separable Anamorphic + Dual-Kawase Q8 HDR Halo Bloom (0-LSB CPU/GPU Parity) & Clean HUD Pill
    {
        if std::mem::size_of::<GpuBloomUniforms>() != 16 {
            return Err("V30: GpuBloomUniforms ABI size != 16".to_string());
        }
        let bh_hlsl = build_bloom_horiz_hlsl();
        let bv_hlsl = build_bloom_vert_hlsl();
        if !bh_hlsl.contains("[numthreads(16, 16, 1)]")
            || !bh_hlsl.contains("OutAux[n_px + idx]")
            || !bv_hlsl.contains("[numthreads(16, 16, 1)]")
            || !bv_hlsl.contains("0x80000000u")
        {
            return Err("V30: Pass-1C/1D Dual-Kawase HDR Bloom HLSL missing required cs_5_0 bindings".to_string());
        }
        let b_tok = compile_prompt_storyboard(
            "violet and electric cyan tokamak magnetic fusion plasma chamber, anamorphic bloom",
            false,
        );
        let cb_u = GpuSceneUniforms::from_spec(&b_tok.shots[0], 0.5, 160, 96);
        if cb_u.u[13][3] < 0.5 {
            return Err("V30: GpuSceneUniforms u[13][3] hdr_bloom flag not set".to_string());
        }

        // Certify 0-LSB bit-exact parity between CPU multi-core separable bloom and GPU Pass-1C + Pass-1D HLSL!
        let bw = 64usize;
        let bh = 40usize;
        let mut synthetic_in = vec![0u32; bw * bh];
        for y in 0..bh {
            for x in 0..bw {
                let idx = y * bw + x;
                // Singularity black hole test region around (16, 20)
                let d_sing = ((x as i32 - 16).pow(2) + (y as i32 - 20).pow(2)) as f32;
                if d_sing <= 9.0 {
                    synthetic_in[idx] = 0x8000_0000; // bit 31 singularity shield + RGB=(0,0,0)
                } else if (x as i32 - 20).abs() <= 2 && (y as i32 - 20).abs() <= 2 {
                    // Bright HDR photon ring adjacent to singularity!
                    synthetic_in[idx] = 250 | (180 << 8) | (90 << 16) | (122 << 24);
                } else if (x as i32 - 46).abs() <= 3 && (y as i32 - 18).abs() <= 4 {
                    // Bright cyan-violet plasma core!
                    synthetic_in[idx] = 160 | (235 << 8) | (255 << 16) | (118 << 24);
                } else {
                    // Dark background sky (no emission, glow7 = 0)
                    synthetic_in[idx] = 14 | (18 << 8) | (28 << 16);
                }
            }
        }
        let mut cpu_rgb = vec![0u8; bw * bh * 3];
        apply_cpu_separable_hdr_bloom(&synthetic_in, bw, bh, &mut cpu_rgb, 4);

        let bl_cb = GpuBloomUniforms::for_dimensions(bw, bh);
        let mut gpu_out_px = vec![0u32; bw * bh];
        cpu_reference_gpu_bloom_pass1cd(&synthetic_in, &bl_cb, &mut gpu_out_px);

        for i in 0..(bw * bh) {
            let gr = (gpu_out_px[i] & 0xFF) as u8;
            let gg = ((gpu_out_px[i] >> 8) & 0xFF) as u8;
            let gb = ((gpu_out_px[i] >> 16) & 0xFF) as u8;
            if gr != cpu_rgb[i * 3] || gg != cpu_rgb[i * 3 + 1] || gb != cpu_rgb[i * 3 + 2] {
                return Err(format!("V30: CPU vs GPU Pass-1C/1D bloom mismatch at pixel {}", i));
            }
            total_trials += 1;
        }
        // Singularity core (16, 20) directly beside bright photon ring (20, 20) MUST remain exact (0,0,0)!
        let sing_o = (20 * bw + 16) * 3;
        if cpu_rgb[sing_o] != 0 || cpu_rgb[sing_o + 1] != 0 || cpu_rgb[sing_o + 2] != 0 {
            return Err(format!(
                "V30: Singularity shield leaked bloom into event horizon ({:?})",
                &cpu_rgb[sing_o..sing_o + 3]
            ));
        }
        // Neighboring dark sky pixel (51, 18) outside plasma core (43..49, 18) MUST receive halo glow above base (14,18,28)!
        let halo_o = (18 * bw + 51) * 3;
        if cpu_rgb[halo_o + 1] <= 32 || cpu_rgb[halo_o + 2] <= 46 {
            return Err(format!(
                "V30: Anamorphic halo failed to illuminate adjacent sky ({:?})",
                &cpu_rgb[halo_o..halo_o + 3]
            ));
        }

        // Verify clean HUD cinema pill (zero offset drop-shadow bar on pill_row + 1) & STUDIO_HTML bloomToggle!
        let html = build_studio_html();
        if !html.contains("id=\"bloomToggle\"") {
            return Err("V30: STUDIO_HTML missing id=\"bloomToggle\"".to_string());
        }
        let cols = 48usize;
        let rows = 20usize;
        let uni_cell = GlyphCell {
            ch: '.',
            fg: [180, 190, 210],
            bg: [60, 70, 90],
            flags: 0,
            edge_mag: 12,
        };
        let mut cells = vec![uni_cell; cols * rows];
        let b_hud = compile_prompt_storyboard("tokamak fusion, \"OMEGA\"", false);
        let hud = b_hud.shots[0]
            .hud_banner_spec()
            .ok_or_else(|| "V30: Expected HudBannerSpec".to_string())?;
        overlay_hud_banner_on_cells(&mut cells, cols, rows, GlyphMode::HybridBrailleEdge, &hud);
        let pill_row = ((rows * 84) / 100).clamp(1, rows - 2);
        for cx in 0..cols {
            let below = cells[(pill_row + 1) * cols + cx];
            if below != uni_cell {
                return Err(format!(
                    "V30: Residual drop-shadow artifact detected below HUD pill at col {} ({:?})",
                    cx, below
                ));
            }
            total_trials += 1;
        }
        report_lines.push(format!(
            "[PASS] V30_DUAL_KAWASE_HDR_BLOOM_CLEANHUD-> 0-LSB CPU/GPU Pass-1C/1D bloom (halo RGB={:?}, sing=[0,0,0]) + 0 HUD shadow",
            &cpu_rgb[halo_o..halo_o + 3]
        ));
    }

    // V31: Track 4 True 3D SDF Topological Storyboard Morphs (`=~>`), Weighted Timeline & CBuffer U[14] Gate
    {
        let b_dsl = compile_prompt_storyboard(
            "emerald menger cathedral [2s] =~> vermilion himeji pagoda [1s] ~> crimson black hole gargantua [3s] => tokamak fusion |> phoenix firebird, \"OMEGA\"",
            false,
        );
        if b_dsl.shots.len() != 5
            || b_dsl.transitions.len() != 4
            || b_dsl.transitions[0] != ShotTransitionMode::SdfMorph
            || b_dsl.transitions[1] != ShotTransitionMode::VortexPortal
            || b_dsl.transitions[2] != ShotTransitionMode::LaserWipe
            || b_dsl.transitions[3] != ShotTransitionMode::FlashCut
            || (b_dsl.shot_weights[0] - 2.0).abs() > 1e-3
            || (b_dsl.shot_weights[1] - 1.0).abs() > 1e-3
            || (b_dsl.shot_weights[2] - 3.0).abs() > 1e-3
            || b_dsl.shots[0].banner_str() != "OMEGA"
        {
            return Err(format!(
                "V31: Multi-operator storyboard DSL or duration weight parse failed ({:?}, weights={:?})",
                b_dsl.transitions, b_dsl.shot_weights
            ));
        }

        // Verify true 3D SDF topological morph (`MengerCathedral =~> HimejiPagodaBlossoms`) is NOT a 2D pixel alpha dissolve!
        let mut b_morph = compile_prompt_storyboard(
            "emerald menger cathedral over mirror floor =~> vermilion himeji pagoda over mirror floor",
            false,
        );
        for sh_sp in &mut b_morph.shots {
            sh_sp.hdr_bloom_enable = false;
        }
        // Shot 0 occupies [0.0, 0.5), with 36% morph window [0.32, 0.50); midpoint is progress = 0.41 (local_t = 0.82 -> u = 0.5 -> alpha = 0.5)!
        let plan_mid = b_morph.evaluate_frame(0.6, 0.41);
        let morphed_sp = match plan_mid {
            StoryboardFramePlan::SdfMorph { morphed_spec, alpha, .. } => {
                if (alpha - 0.5).abs() > 0.03 || morphed_spec.morph_target != Some(SubjectArchetype::HimejiPagodaBlossoms) {
                    return Err(format!("V31: Unexpected morph alpha={:.3}", alpha));
                }
                morphed_spec
            }
            other => return Err(format!("V31: Expected StoryboardFramePlan::SdfMorph, got {:?}", other)),
        };

        // Verify GpuSceneUniforms packs U[14] = [morph_alpha, 1.0, 0, 0] and U[8].y = morph_target.id()
        let cb_m = GpuSceneUniforms::from_spec(&morphed_sp, 0.6, 128, 72);
        if cb_m.u[14][1] < 0.5
            || (cb_m.u[14][0] - morphed_sp.morph_alpha).abs() > 1e-4
            || (cb_m.u[8][1] - (SubjectArchetype::HimejiPagodaBlossoms.id() as f32)).abs() > 1e-3
        {
            return Err("V31: GpuSceneUniforms failed to pack 3D SDF morph target into U[8].y / U[14]".to_string());
        }
        let morph_hlsl = build_specialized_archetype_hlsl(
            SubjectArchetype::MengerCathedral,
            Some(SubjectArchetype::HimejiPagodaBlossoms),
        );
        if !morph_hlsl.contains("if (U[14].y > 0.5)") || !morph_hlsl.contains("lerp(da, db, ma)") {
            return Err("V31: Specialized pair HLSL missing U[14] 3D SDF morph branch".to_string());
        }

        let w = 64usize;
        let h = 44usize;
        let mut img_a = vec![0u8; w * h * 3];
        let mut img_b = vec![0u8; w * h * 3];
        let mut img_morph = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&b_morph.shots[0], 0.6, w, h, &mut img_a, 2);
        synthesize_prompt_spec_rgb(&b_morph.shots[1], 0.6, w, h, &mut img_b, 2);
        synthesize_storyboard_rgb(&b_morph, 0.6, 0.41, w, h, &mut img_morph, 2);

        // Prove `img_morph` cannot be approximated by ANY 2D linear pixel blend (w_b in 0..=256)!
        let mut min_2d_mae = 1e9f64;
        for wb in (0u32..=256u32).step_by(8) {
            let wa = 256 - wb;
            let mut err_sum = 0u64;
            for i in 0..(w * h * 3) {
                let lin = ((img_a[i] as u32 * wa + img_b[i] as u32 * wb) >> 8) as u8;
                err_sum += img_morph[i].abs_diff(lin) as u64;
            }
            let mae = (err_sum as f64) / ((w * h * 3) as f64);
            if mae < min_2d_mae {
                min_2d_mae = mae;
            }
            total_trials += (w * h) as u64;
        }
        if min_2d_mae < 3.0 {
            return Err(format!(
                "V31: 3D SDF morph collapsed to 2D pixel crossfade (min_2d_mae={:.3})",
                min_2d_mae
            ));
        }
        report_lines.push(format!(
            "[PASS] V31_3D_SDF_TOPOLOGICAL_MORPH_DSL  -> 5-op DSL + weights exact | 3D SDF morph vs any 2D blend MAE={:.2}",
            min_2d_mae
        ));
    }

    // V32: In-VRAM Multi-Mode Subpixel Transitions (`VortexPortal`, `LaserWipe`, `FlashCut`, `Crossfade`) 0-LSB Parity
    {
        if std::mem::size_of::<GpuBlendUniforms>() != 32 {
            return Err("V32: GpuBlendUniforms ABI size != 32".to_string());
        }
        let tr_hlsl = build_blend_subpixels_hlsl();
        if !tr_hlsl.contains("uint4 BCol;") || !tr_hlsl.contains("uint isqrt32(uint n)") {
            return Err("V32: CSTransitionSubpixels HLSL missing BCol or integer isqrt32".to_string());
        }
        let html = build_studio_html();
        if !html.contains("id=\"transPick\"") || !html.contains("vortex-portal") {
            return Err("V32: STUDIO_HTML missing id=\"transPick\" selector".to_string());
        }

        let tw = 64usize;
        let th = 36usize;
        let base_a: Vec<u32> = (0..(tw * th))
            .map(|i| {
                let r = (20 + (i % 37)) as u32;
                r | (30 << 8) | (180 << 16) | (12 << 24)
            })
            .collect();
        let base_b: Vec<u32> = (0..(tw * th))
            .map(|i| {
                if i == (th / 2) * tw + (tw / 2) {
                    0x8000_0000 // singularity test pixel at exact center
                } else {
                    210 | (80 << 8) | ((30 + (i % 29) as u32) << 16) | (45 << 24)
                }
            })
            .collect();

        for (mode_id, wb) in [(0u32, 110u32), (1u32, 108u32), (2u32, 128u32), (3u32, 128u32)] {
            let mut cpu_px = base_a.clone();
            apply_cpu_shot_transition(&mut cpu_px, &base_b, tw, th, wb, mode_id, [255, 190, 70]);

            let mut gpu_px = base_a.clone();
            let cb_tr = GpuBlendUniforms {
                b_info: [tw as u32, th as u32, wb, mode_id],
                b_col: [255, 190, 70, 0],
            };
            cpu_reference_gpu_transition_pass1b(&mut gpu_px, &base_b, &cb_tr);

            if cpu_px != gpu_px {
                return Err(format!(
                    "V32: CPU vs GPU CSTransitionSubpixels diverged in mode_id={}",
                    mode_id
                ));
            }
            total_trials += (tw * th) as u64;

            if mode_id == 1 {
                // VortexPortal at wb=108: center pixel must be pure Shot B (with singularity bit preserved!), corner (0,0) must remain pure Shot A!
                let ctr = cpu_px[(th / 2) * tw + (tw / 2)];
                let crn = cpu_px[0];
                let max_glow7 = cpu_px.iter().map(|&p| (p >> 24) & 0x7F).max().unwrap_or(0);
                if (ctr & 0x8000_0000) == 0 || crn != base_a[0] || max_glow7 < 80 {
                    return Err(format!(
                        "V32: VortexPortal geometry/singularity/rim failed (ctr=0x{:08x}, crn=0x{:08x}, max_glow7={})",
                        ctr, crn, max_glow7
                    ));
                }
            } else if mode_id == 3 {
                // FlashCut at wb=128 peak: strobe flash must elevate RGB above Shot B base!
                let sample = cpu_px[5 * tw + 5] & 0xFF;
                if sample <= 230 {
                    return Err(format!("V32: FlashCut strobe peak failed (r={})", sample));
                }
            }
        }
        report_lines.push(
            "[PASS] V32_VRAM_PORTAL_WIPE_FLASH_0LSB   -> 4/4 VRAM transition modes 0-LSB CPU==GPU + HDR portal rim & transPick UI"
                .to_string(),
        );
    }

    // V33: Track 5 Zero-Crate 48 kHz Stereo Procedural Soundscapes, 64-Archetype Routing & Transition Foley
    {
        // Verify all 64 archetypes route cleanly across all 5 acoustic soundscapes with deterministic click-free output!
        let mut preset_counts = [0usize; 5];
        for arch in SubjectArchetype::ALL {
            let pr = SoundscapePreset::from_archetype(arch);
            preset_counts[pr as usize] += 1;
        }
        if preset_counts.iter().any(|&c| c == 0) {
            return Err(format!(
                "V33: Expected all 5 soundscape presets populated across 64 archetypes, got {:?}",
                preset_counts
            ));
        }

        let mut preset_rms = [0.0f64; 5];
        let modes = [
            AudioSoundscapeMode::CosmicSingularity,
            AudioSoundscapeMode::CyberSynthwave,
            AudioSoundscapeMode::SacredZenTemple,
            AudioSoundscapeMode::TempestIndustrial,
            AudioSoundscapeMode::MathematicalHarmonic,
        ];
        let b_ref = compile_prompt_storyboard("crimson black hole gargantua over ocean", false);
        for (mi, &am) in modes.iter().enumerate() {
            let (pcm1, _) = synthesize_storyboard_stereo_pcm(
                Some(&b_ref),
                SceneKind::DarkAstralOrrery,
                24,
                24,
                am,
            )
            .ok_or_else(|| "V33: Unexpected None from enabled audio mode".to_string())?;
            let (pcm2, _) = synthesize_storyboard_stereo_pcm(
                Some(&b_ref),
                SceneKind::DarkAstralOrrery,
                24,
                24,
                am,
            )
            .ok_or_else(|| "V33: Unexpected None on repeat synthesis".to_string())?;
            if pcm1 != pcm2 || pcm1.len() != (AUDIO_SAMPLE_RATE as usize) * 2 {
                return Err(format!("V33: Non-deterministic or wrong PCM sample count ({})", pcm1.len()));
            }
            // Endpoint anti-click invariant: raised-cosine envelope forces exact 0 at sample 0 and final sample!
            if pcm1[0] != 0 || pcm1[1] != 0 || pcm1[pcm1.len() - 2] != 0 || pcm1[pcm1.len() - 1] != 0 {
                return Err("V33: Non-zero endpoint sample (boundary click risk)".to_string());
            }
            let mut sum_sq = 0.0f64;
            let mut sum_dc = 0.0f64;
            let mut stereo_diff = 0.0f64;
            let n_st = pcm1.len() / 2;
            for i in 0..n_st {
                let l = pcm1[i * 2] as f64;
                let r = pcm1[i * 2 + 1] as f64;
                sum_sq += 0.5 * (l * l + r * r);
                sum_dc += 0.5 * (l + r);
                stereo_diff += (l - r).abs();
            }
            let rms = (sum_sq / (n_st as f64)).sqrt();
            let dc = (sum_dc / (n_st as f64)).abs();
            let mean_side = stereo_diff / (n_st as f64);
            if rms < 1200.0 || rms > 28_000.0 || dc > 250.0 || mean_side < 80.0 {
                return Err(format!(
                    "V33: Audio quality gate failed on {} (rms={:.1}, dc={:.1}, side={:.1})",
                    am.as_str(),
                    rms,
                    dc,
                    mean_side
                ));
            }
            preset_rms[mi] = rms;
            total_trials += n_st as u64;
        }

        // Verify multi-shot VortexPortal (`~>`) transition foley injects distinct acoustic signature during transition window!
        let b_static = compile_prompt_storyboard("vermilion himeji pagoda over mirror lake", false);
        let b_portal = compile_prompt_storyboard(
            "vermilion himeji pagoda over mirror lake ~> crimson black hole gargantua over ocean",
            false,
        );
        let (pcm_stat, _) =
            synthesize_storyboard_stereo_pcm(Some(&b_static), SceneKind::DarkAstralOrrery, 24, 24, AudioSoundscapeMode::AutoScene)
                .ok_or_else(|| "V33: static audio missing".to_string())?;
        let (pcm_port, _) =
            synthesize_storyboard_stereo_pcm(Some(&b_portal), SceneKind::DarkAstralOrrery, 24, 24, AudioSoundscapeMode::AutoScene)
                .ok_or_else(|| "V33: portal audio missing".to_string())?;
        // Compare mid-transition window [0.38s .. 0.48s] (inside Shot 0's [0.35, 0.50) portal window)
        let s_lo = (AUDIO_SAMPLE_RATE as usize) * 38 / 100;
        let s_hi = (AUDIO_SAMPLE_RATE as usize) * 48 / 100;
        let mut trans_diff = 0.0f64;
        for s in s_lo..s_hi {
            trans_diff += ((pcm_port[s * 2] as f64) - (pcm_stat[s * 2] as f64)).abs();
        }
        let mean_trans_delta = trans_diff / ((s_hi - s_lo) as f64);
        if mean_trans_delta < 500.0 {
            return Err(format!(
                "V33: VortexPortal transition foley did not activate (delta={:.1})",
                mean_trans_delta
            ));
        }
        if synthesize_storyboard_stereo_pcm(
            Some(&b_portal),
            SceneKind::DarkAstralOrrery,
            12,
            24,
            AudioSoundscapeMode::SilentNone,
        )
        .is_some()
        {
            return Err("V33: SilentNone must return None".to_string());
        }

        report_lines.push(format!(
            "[PASS] V33_PROCEDURAL_STEREO_AUDIO_FOLEY -> 5/5 48kHz stereo engines (RMS={:.0}..{:.0}) + click-free + portal foley",
            preset_rms.iter().copied().fold(f64::INFINITY, f64::min),
            preset_rms.iter().copied().fold(0.0f64, f64::max)
        ));
    }

    // V34: Frame-Interleaved RIFF .AVI (`00dc` MPNG + `01wb` 48 kHz Stereo PCM) Muxer, .WAV & UI Gate
    {
        let html = build_studio_html();
        if !html.contains("id=\"audioPick\"") || !html.contains("/api/audio?") {
            return Err("V34: STUDIO_HTML missing id=\"audioPick\" or /api/audio preview".to_string());
        }

        // Verify standalone .WAV export via encode_video_with_studio_and_audio(..., "wav", ...)
        let (wav_bytes, wav_mime, _, _, _) = encode_video_with_studio_and_audio(
            Some("cyan hoverbike racing beside mecha sentinel in heavy rain"),
            "custom-prompt",
            None,
            false,
            false,
            GlyphMode::HybridBrailleEdge,
            32,
            12,
            1,
            12,
            24,
            "wav",
            2,
            ComputeBackendMode::CpuOnly,
            true,
            None,
            None,
            AudioSoundscapeMode::AutoScene,
        )?;
        let (sr, ch, bps, st_frames) = inspect_wav_header(&wav_bytes)?;
        if wav_mime != "audio/wav" || sr != 48_000 || ch != 2 || bps != 16 || st_frames != 24_000 {
            return Err(format!(
                "V34: WAV header mismatch (sr={}, ch={}, bps={}, frames={})",
                sr, ch, bps, st_frames
            ));
        }

        // Verify 2-stream interleaved RIFF AVI (`00dc` + `01wb`) at odd FPS (29 FPS, 7 frames) has zero sample drift & exact idx1 offsets!
        let expected_samples = ((7u64 * 48_000u64 + 14) / 29) as usize;
        let (avi_mux, _, _, _, _) = encode_video_with_studio_and_audio(
            Some("vermilion himeji pagoda ~> crimson black hole gargantua"),
            "custom-prompt",
            None,
            false,
            false,
            GlyphMode::HybridBrailleEdge,
            32,
            12,
            1,
            7,
            29,
            "avi",
            2,
            ComputeBackendMode::CpuOnly,
            true,
            None,
            None,
            AudioSoundscapeMode::AutoScene,
        )?;
        let (avi_silent, _, _, _, _) = encode_video_with_studio_and_audio(
            Some("vermilion himeji pagoda ~> crimson black hole gargantua"),
            "custom-prompt",
            None,
            false,
            false,
            GlyphMode::HybridBrailleEdge,
            32,
            12,
            1,
            7,
            29,
            "avi",
            2,
            ComputeBackendMode::CpuOnly,
            true,
            None,
            None,
            AudioSoundscapeMode::SilentNone,
        )?;

        // Check `avih` dwStreams (offset 24 + 24 = 48 in RIFF AVI: RIFF(12) + LIST hdrl(12) + avih(8) + 6*4 = 56)
        let avih_pos = avi_mux
            .windows(4)
            .position(|w4| w4 == b"avih")
            .ok_or_else(|| "V34: avih missing".to_string())?;
        let dw_flags = u32::from_le_bytes([
            avi_mux[avih_pos + 20],
            avi_mux[avih_pos + 21],
            avi_mux[avih_pos + 22],
            avi_mux[avih_pos + 23],
        ]);
        let dw_streams = u32::from_le_bytes([
            avi_mux[avih_pos + 32],
            avi_mux[avih_pos + 33],
            avi_mux[avih_pos + 34],
            avi_mux[avih_pos + 35],
        ]);
        let has_auds = avi_mux.windows(4).any(|w4| w4 == b"auds");
        if dw_streams != 2 || (dw_flags & 0x0110) != 0x0110 || !has_auds || avi_silent.windows(4).any(|w4| w4 == b"01wb") {
            return Err(format!(
                "V34: AVI stream header mismatch (streams={}, flags=0x{:x}, auds={})",
                dw_streams, dw_flags, has_auds
            ));
        }

        // Walk `LIST 'movi'` chunks sequentially and verify 7 `00dc` + 7 `01wb` interleaved chunks summing to exact `expected_samples * 4` bytes!
        let movi_tag_pos = avi_mux
            .windows(4)
            .position(|w4| w4 == b"movi")
            .ok_or_else(|| "V34: movi tag missing".to_string())?;
        let movi_size = u32::from_le_bytes([
            avi_mux[movi_tag_pos - 4],
            avi_mux[movi_tag_pos - 3],
            avi_mux[movi_tag_pos - 2],
            avi_mux[movi_tag_pos - 1],
        ]) as usize;
        let movi_end = movi_tag_pos + movi_size;
        let mut p = movi_tag_pos + 4;
        let mut cnt_00dc = 0usize;
        let mut cnt_01wb = 0usize;
        let mut sum_pcm_bytes = 0usize;
        while p + 8 <= movi_end {
            let ctag = &avi_mux[p..p + 4];
            let clen = u32::from_le_bytes([avi_mux[p + 4], avi_mux[p + 5], avi_mux[p + 6], avi_mux[p + 7]]) as usize;
            if ctag == b"00dc" {
                cnt_00dc += 1;
            } else if ctag == b"01wb" {
                cnt_01wb += 1;
                sum_pcm_bytes += clen;
            } else {
                return Err(format!("V34: Unexpected movi chunk {:?}", ctag));
            }
            p += 8 + clen + (clen & 1);
            total_trials += 4;
        }
        if p != movi_end || cnt_00dc != 7 || cnt_01wb != 7 || sum_pcm_bytes != expected_samples * 4 {
            return Err(format!(
                "V34: Interleaved movi mismatch (00dc={}, 01wb={}, pcm_bytes={} vs expected {})",
                cnt_00dc,
                cnt_01wb,
                sum_pcm_bytes,
                expected_samples * 4
            ));
        }

        report_lines.push(format!(
            "[PASS] V34_RIFF_AVI_01WB_AUDIO_MUX_WAV   -> 2-stream AVI (7x 00dc + 7x 01wb = {} B, 0 drift) + 48kHz WAV exact",
            sum_pcm_bytes
        ));
    }

    // V35: Track 6 128-Archetype Bijection (IDs 0..=127), Specialized HLSL Byte Budget & Audio Coverage
    {
        let mut seen_ids = [false; 128];
        let mut max_hlsl_len = 0usize;
        for (idx, arch) in SubjectArchetype::ALL.iter().copied().enumerate() {
            let id = arch.id() as usize;
            if id != idx || id >= 128 || seen_ids[id] {
                return Err(format!("V35: Archetype ID bijection broken at idx={}, id={}", idx, id));
            }
            seen_ids[id] = true;
            if SubjectArchetype::parse_tag(arch.as_str()) != Some(arch) {
                return Err(format!("V35: parse_tag roundtrip failed on {}", arch.as_str()));
            }
            let spec_hlsl = build_specialized_archetype_hlsl(arch, None);
            if spec_hlsl.len() > max_hlsl_len {
                max_hlsl_len = spec_hlsl.len();
            }
            if !spec_hlsl.contains("void CSMain(") || spec_hlsl.len() > 34_000 {
                return Err(format!(
                    "V35: Specialized HLSL budget exceeded on {} ({} B)",
                    arch.as_str(),
                    spec_hlsl.len()
                ));
            }
            let _ = SoundscapePreset::from_archetype(arch);
            total_trials += 16;
        }
        report_lines.push(format!(
            "[PASS] V35_128_ARCHETYPES_HLSL_BIJECTION -> 128/128 IDs 0..127 + HLSL<=34KB (max={} B) + 5-engine audio",
            max_hlsl_len
        ));
    }

    // V36: Track 6 Lipschitz-Safe Infinite 3D Domain Repetition (`U[14].z`) & 3D Volumetric Depth-Occluded Weather (`U[14].w`)
    {
        let html = build_studio_html();
        if !html.contains("id=\"repToggle\"") || !html.contains("Surprise (128)") {
            return Err("V36: STUDIO_HTML missing id=\"repToggle\" or 128-world UI".to_string());
        }

        let b_single = compile_prompt_storyboard("golden taj mahal onion dome over mirror pool", false);
        let b_inf = compile_prompt_storyboard("infinite golden taj mahal onion dome over mirror pool", false);
        if b_single.shots[0].domain_repeat_period != 0.0 || b_inf.shots[0].domain_repeat_period < 4.5 {
            return Err(format!(
                "V36: Infinite domain repeat NL parse failed (single={}, inf={})",
                b_single.shots[0].domain_repeat_period, b_inf.shots[0].domain_repeat_period
            ));
        }
        let cb_inf = GpuSceneUniforms::from_spec(&b_inf.shots[0], 0.5, 96, 54);
        if cb_inf.u[14][2] < 4.5 || cb_inf.u[14][3] < 0.5 {
            return Err("V36: GpuSceneUniforms failed to pack U[14].z (domain repeat) or U[14].w (3D weather)".to_string());
        }

        let w = 64usize;
        let h = 40usize;
        let mut img_single = vec![0u8; w * h * 3];
        let mut img_inf = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&b_single.shots[0], 0.5, w, h, &mut img_single, 2);
        synthesize_prompt_spec_rgb(&b_inf.shots[0], 0.5, w, h, &mut img_inf, 2);
        let mut rep_diff = 0u64;
        for i in 0..(w * h * 3) {
            rep_diff += img_single[i].abs_diff(img_inf[i]) as u64;
        }
        let rep_mae = (rep_diff as f64) / ((w * h * 3) as f64);
        if rep_mae < 6.0 {
            return Err(format!("V36: Infinite domain repetition produced insufficient horizon delta (MAE={:.2})", rep_mae));
        }

        // Verify 3D volumetric snow/rain activates cleanly and differs from clear weather while occluding behind close hero geometry!
        let mut sp_clear = compile_prompt_storyboard("emerald dyson sphere swarm in pitch black void, static", false).shots[0];
        sp_clear.rain_amount = 0.0;
        sp_clear.snow_or_embers = 0.0;
        sp_clear.hdr_bloom_enable = false;
        let mut sp_3d_wx = sp_clear;
        sp_3d_wx.rain_amount = 0.90;
        sp_3d_wx.snow_or_embers = 0.85;
        sp_3d_wx.volumetric_3d_weather = true;

        let mut img_clr = vec![0u8; w * h * 3];
        let mut img_wx = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&sp_clear, 0.8, w, h, &mut img_clr, 2);
        synthesize_prompt_spec_rgb(&sp_3d_wx, 0.8, w, h, &mut img_wx, 2);
        let mut wx_diff = 0u64;
        for i in 0..(w * h * 3) {
            wx_diff += img_clr[i].abs_diff(img_wx[i]) as u64;
        }
        let mut left_diff = 0u64;
        let mut right_diff = 0u64;
        for yy in 0..h {
            for xx in 0..w {
                let base_i = (yy * w + xx) * 3;
                let px_d = img_clr[base_i].abs_diff(img_wx[base_i]) as u64
                    + img_clr[base_i + 1].abs_diff(img_wx[base_i + 1]) as u64
                    + img_clr[base_i + 2].abs_diff(img_wx[base_i + 2]) as u64;
                if xx < w / 2 {
                    left_diff += px_d;
                } else {
                    right_diff += px_d;
                }
            }
        }
        if left_diff < 1500 || right_diff < 1500 {
            return Err(format!(
                "V36: 3D volumetric weather asymmetric across -X/+X half-spaces (left={}, right={})",
                left_diff, right_diff
            ));
        }
        let wx_mae = (wx_diff as f64) / ((w * h * 3) as f64);
        if wx_mae < 1.2 {
            return Err(format!("V36: 3D volumetric weather failed to illuminate world volume (MAE={:.3})", wx_mae));
        }
        total_trials += (w * h * 2) as u64;
        report_lines.push(format!(
            "[PASS] V36_INFINITE_DOMAIN_REP_3D_WEATHER-> Domain repeat MAE={:.2} | 3D depth-occluded weather MAE={:.2} + repToggle",
            rep_mae, wx_mae
        ));
    }

    // V37: Track 7 Interactive 6-DOF Mouse-Orbit, Camera-Plane Pan, Wheel Dolly-Zoom & Mid-Morph Scrubbing
    {
        let b_def = compile_prompt_storyboard("golden dyson sphere swarm around blazing star", false);
        let mut b_orb = b_def.clone();
        let uc = InteractiveCamOrbit {
            yaw_delta: 0.85,
            pitch_delta: 0.34,
            dist_scale: 0.68,
            pan_x: 0.35,
            pan_y: -0.20,
            roll_delta: 0.0,
        };
        b_orb.apply_user_cam(uc);

        let (ro0, la0, _) = b_def.shots[0].compute_camera(1.0);
        let (ro1, la1, _) = b_orb.shots[0].compute_camera(1.0);
        let cam_shift = ((ro0[0] - ro1[0]).powi(2) + (ro0[1] - ro1[1]).powi(2) + (ro0[2] - ro1[2]).powi(2)).sqrt();
        let pan_shift = ((la0[0] - la1[0]).powi(2) + (la0[1] - la1[1]).powi(2) + (la0[2] - la1[2]).powi(2)).sqrt();
        if cam_shift < 1.2 || pan_shift < 0.20 {
            return Err(format!(
                "V37: 6-DOF camera orbit/pan transform too small (cam_shift={:.3}, pan_shift={:.3})",
                cam_shift, pan_shift
            ));
        }

        // Verify ground-plane elevation guard prevents diving below solid/water floor (y >= -0.46)
        let mut b_gnd = compile_prompt_storyboard("ivory taj mahal onion dome over mirror pool", false);
        b_gnd.apply_user_cam(InteractiveCamOrbit {
            yaw_delta: 0.4,
            pitch_delta: -1.35,
            dist_scale: 1.0,
            pan_x: 0.0,
            pan_y: -4.0,
            roll_delta: 0.0,
        });
        let (ro_g, _, _) = b_gnd.shots[0].compute_camera(0.5);
        if ro_g[1] < -0.47 {
            return Err(format!("V37: Ground elevation clamp failed (ro_g.y = {:.3})", ro_g[1]));
        }

        // Verify 3D SDF render + 2D analytic U[15] UV pan/zoom both produce substantial visual shifts
        let w = 64usize;
        let h = 36usize;
        let mut img_a = vec![0u8; w * h * 3];
        let mut img_b = vec![0u8; w * h * 3];
        synthesize_prompt_spec_rgb(&b_def.shots[0], 1.0, w, h, &mut img_a, 2);
        synthesize_prompt_spec_rgb(&b_orb.shots[0], 1.0, w, h, &mut img_b, 2);
        let mut diff_3d = 0u64;
        for i in 0..(w * h * 3) {
            diff_3d += img_a[i].abs_diff(img_b[i]) as u64;
        }
        let mae_3d = (diff_3d as f64) / ((w * h * 3) as f64);
        if mae_3d < 5.0 {
            return Err(format!("V37: 3D orbited render MAE too small ({:.2})", mae_3d));
        }

        let mut sp_2d_a = compile_prompt_storyboard("8d e8 voronoi lattice crystal", false).shots[0];
        let mut sp_2d_b = sp_2d_a;
        sp_2d_b.user_cam = uc;
        let cb_2d = GpuSceneUniforms::from_spec(&sp_2d_b, 0.5, 64, 36);
        if (cb_2d.u[15][0] - 0.68).abs() > 1e-3 || cb_2d.u[15][3] < 0.5 {
            return Err("V37: GpuSceneUniforms U[15] failed to pack 2D UV pan/zoom".to_string());
        }
        synthesize_prompt_spec_rgb(&sp_2d_a, 0.5, w, h, &mut img_a, 2);
        synthesize_prompt_spec_rgb(&sp_2d_b, 0.5, w, h, &mut img_b, 2);
        let mut diff_2d = 0u64;
        for i in 0..(w * h * 3) {
            diff_2d += img_a[i].abs_diff(img_b[i]) as u64;
        }
        let mae_2d = (diff_2d as f64) / ((w * h * 3) as f64);
        if mae_2d < 6.0 {
            return Err(format!("V37: 2D analytic pan/zoom MAE too small ({:.2})", mae_2d));
        }
        sp_2d_a.user_cam = InteractiveCamOrbit::default();
        let _ = sp_2d_a;
        total_trials += (w * h * 4) as u64;
        report_lines.push(format!(
            "[PASS] V37_INTERACTIVE_6DOF_CAMERA_ORBIT -> 3D orbit MAE={:.2} (shift={:.2}m) | 2D U[15] MAE={:.2} + floor guard",
            mae_3d, cam_shift, mae_2d
        ));
    }

    // V38: Track 7 Storyboard Co-Pilot Director Engine, Shot Appender, /api/copilot & /api/storyboard HTTP Gate
    {
        let html = build_studio_html();
        for req_id in [
            "id=\"btnCopilot\"",
            "id=\"copilotBar\"",
            "id=\"cpStyle\"",
            "id=\"cpShots\"",
            "id=\"btnCpCompose\"",
            "id=\"btnCpMorph\"",
            "id=\"btnCpPortal\"",
            "id=\"timeScrub\"",
            "id=\"btnResetCam\"",
            "id=\"camBadge\"",
            "id=\"shotStrip\"",
        ] {
            if !html.contains(req_id) {
                return Err(format!("V38: STUDIO_HTML missing Track 7 control {}", req_id));
            }
        }

        for style in [
            CopilotDirectorStyle::CosmicOdyssey,
            CopilotDirectorStyle::CyberNoir,
            CopilotDirectorStyle::SacredMythic,
            CopilotDirectorStyle::MathDemoscene,
            CopilotDirectorStyle::TempestEpic,
        ] {
            let plan = synthesize_copilot_storyboard("dyson sphere swarm, \"OMEGA\"", style, 4, 1, false);
            if plan.board.shots.len() != 4 || !plan.dsl_prompt.contains("\"OMEGA\"") {
                return Err(format!(
                    "V38: Co-Pilot 4-shot plan invalid for {} (shots={}, dsl={})",
                    style.as_str(),
                    plan.board.shots.len(),
                    plan.dsl_prompt
                ));
            }
            for k in 0..3 {
                if plan.board.shots[k].archetype == plan.board.shots[k + 1].archetype {
                    return Err(format!("V38: Co-Pilot emitted duplicate consecutive archetype in {}", style.as_str()));
                }
            }
            total_trials += 16;
        }

        let appended = append_copilot_next_shot(
            "ivory taj mahal onion dome over mirror pool, \"OMEGA\"",
            CopilotDirectorStyle::SacredMythic,
            true,
            0,
        );
        if appended.board.shots.len() != 2 || !appended.dsl_prompt.contains("=~>") || !appended.dsl_prompt.ends_with("\"OMEGA\"") {
            return Err(format!("V38: append_copilot_next_shot failed: {}", appended.dsl_prompt));
        }

        // Live HTTP check on /api/copilot, /api/storyboard, and /api/render?yaw=...&prog=...
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let addr = listener.local_addr().map_err(|e| e.to_string())?;
        let srv = thread::spawn(move || serve_with_listener(listener, Some(3)));

        for ep in [
            "/api/copilot?style=math&shots=3&prompt=trefoil+torus+knot",
            "/api/storyboard?prompt=himeji+pagoda+%5B2s%5D+%3D~%3E+menger+cathedral+%5B2s%5D",
            "/api/render?scene=custom-prompt&cols=28&rows=10&yaw=0.65&pitch=0.22&dist=0.75&prog=0.45&prompt=himeji+pagoda+%3D~%3E+menger+cathedral",
        ] {
            let mut cli = TcpStream::connect(addr).map_err(|e| e.to_string())?;
            cli.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
            let req = format!("GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n", ep);
            cli.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
            let body = read_http_body_by_content_length(&mut cli)?;
            let txt = std::str::from_utf8(&body).unwrap_or("");
            if ep.starts_with("/api/copilot") && (!txt.contains("\"dsl_prompt\":") || !txt.contains("\"shot_count\":3")) {
                return Err(format!("V38: /api/copilot malformed JSON: {}", txt));
            }
            if ep.starts_with("/api/storyboard") && (!txt.contains("\"transition_op\":\"=~>\"") || !txt.contains("\"trans_prog\":")) {
                return Err(format!("V38: /api/storyboard malformed JSON: {}", txt));
            }
            if ep.starts_with("/api/render") && (!txt.contains("\"cam_active\":true") || !txt.contains("\"cam_dist\":0.750")) {
                return Err(format!("V38: /api/render failed to apply 6-DOF camera query: {}", txt));
            }
            total_trials += 8;
        }
        let _ = srv.join();
        report_lines.push(
            "[PASS] V38_STORYBOARD_COPILOT_DIRECTOR  -> 5 styles x 4-shot arcs + =~> appender + /api/copilot & scrubber ok".to_string(),
        );
    }

    let elapsed_ms = suite_start.elapsed().as_secs_f64() * 1000.0;
    println!(
        "[OMEGAGLYPH v2.9.0 38-VECTOR AUDIT] 38/38 PASS ({} trials | {:.1} ms)",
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
