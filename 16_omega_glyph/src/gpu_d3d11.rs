// =============================================================================
// gpu_d3d11.rs - Zero-Crate DirectCompute (D3D11 + DXGI + D3DCompile cs_5_0)
// RTX 3050 + i5-12450HX Full 2-Pass GPU Raymarch + Subpixel-to-Cell Glyph
// Quantizer, 3D SDF Morphs, Shot Transitions, Reflections & HDR Bloom (v2.6.0 / Track 4)
//   - Raw extern "system" COM vtables for dxgi.dll, d3d11.dll, d3dcompiler_47.dll
//   - Pass 1: Per-Archetype Specialized Modular HLSL Raymarcher (~8 ms FXC, ~18 KB)
//     + Optional In-VRAM Multi-Shot Crossfade (`CSBlendSubpixels`)
//   - Pass 2: Zero-Spill `CSQuantizeCells` (`cs_5_0`, all 5 Glyph Modes + 6,080 B
//     95-Glyph 6D/Structure-Tensor/Bitmap VRAM SRV + GPU-Resident `PrevCells`
//     Temporal Hysteresis & 3-LSB Perceptual RGB Deadzone)
//   - 32.0x Smaller PCIe Readback (`16 B/cell` `uint4` 2-Slot `cell_stg_buf`
//     Ring: 98.4 KB/frame vs 3.08 MB/frame raw pixels at 150x42 HD!)
// =============================================================================

use std::collections::HashMap;
use std::ffi::c_void;
use std::fs;
use std::path::PathBuf;
use std::ptr;
use std::sync::{Mutex, Once};
use std::time::Instant;

use crate::arena_render::{GlyphCell, RenderParams};
use crate::font_atlas::{GlyphAtlas, FONT_8X16, GLYPH_COUNT, SUBCELL_BOUNDS_8X16};
use crate::prompt_engine::{
    isqrt32_exact, synthesize_storyboard_rgb, PromptSceneSpec, PromptStoryboard,
    ShotTransitionMode, StoryboardFramePlan, SubjectArchetype,
};
use crate::subpixel::{
    braille_char_from_mask, rgb_to_luma_u8, BAYER_4X4, BRAILLE_DOT_BITS, QUADRANT_CHARS,
};

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ComputeBackendMode {
    AutoHybrid = 0,            // Default: Full RTX GPU (Pass 1 + Pass 2) -> fallback Pass 1 + CPU -> CPU
    GpuPreferred = 1,          // Explicit Full RTX GPU (Pass 1 + Pass 2)
    CpuOnly = 2,               // 100% Multi-Core Software Path
    HybridGpuRayCpuQuant = 3,  // Tier 1 A/B Path: Pass 1 RTX GPU Raymarch + Pass 2 CPU RenderArena
}

impl ComputeBackendMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "cpu" | "cpu-only" | "software" => Self::CpuOnly,
            "hybrid" | "gpu+cpu" | "gpu-ray" | "pass1" | "pass1-only" => {
                Self::HybridGpuRayCpuQuant
            }
            "gpu" | "gpu-full" | "pass1+2" | "d3d11" | "directcompute" | "gpu-preferred" => {
                Self::GpuPreferred
            }
            _ => Self::AutoHybrid,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AutoHybrid => "auto-gpu-pass1+2",
            Self::GpuPreferred => "gpu-pass1+2",
            Self::HybridGpuRayCpuQuant => "gpu+cpu-hybrid",
            Self::CpuOnly => "cpu-only",
        }
    }

    #[inline]
    pub fn allows_gpu_pass1(self) -> bool {
        self != Self::CpuOnly
    }

    #[inline]
    pub fn allows_gpu_pass2(self) -> bool {
        matches!(self, Self::AutoHybrid | Self::GpuPreferred)
    }
}

#[derive(Clone, Debug)]
pub struct GpuDeviceStatus {
    pub available: bool,
    pub adapter_name: String,
    pub vendor_id: u32,
    pub dedicated_vram_mb: u64,
    pub shader_cache_hit: bool,
    pub shader_compile_ms: f64,
    pub dxbc_bytes: usize,
    pub pass2_quantizer_ready: bool,
    pub pass2_dxbc_bytes: usize,
    pub fallback_reason: String,
}

impl Default for GpuDeviceStatus {
    fn default() -> Self {
        Self {
            available: false,
            adapter_name: "CPU Multi-Core Fallback".to_string(),
            vendor_id: 0,
            dedicated_vram_mb: 0,
            shader_cache_hit: false,
            shader_compile_ms: 0.0,
            dxbc_bytes: 0,
            pass2_quantizer_ready: false,
            pass2_dxbc_bytes: 0,
            fallback_reason: "uninitialized".to_string(),
        }
    }
}

/// Exact 512-byte D3D11 Constant Buffer (`cbuffer SceneCB : register(b0)`):
///   - `u`: 16 x `float4` (256 bytes)
///   - `banner_bits`: 16 x `uint4` (256 bytes, packing 16 glyphs x 16 rows of FONT_8X16)
#[repr(C)]
#[derive(Copy, Clone)]
pub struct GpuSceneUniforms {
    pub u: [[f32; 4]; 16],
    pub banner_bits: [[u32; 4]; 16],
}

impl GpuSceneUniforms {
    pub const BYTE_SIZE: usize = 512;

    pub fn from_spec(spec: &PromptSceneSpec, time_sec: f32, width: usize, height: usize) -> Self {
        assert_eq!(std::mem::size_of::<Self>(), Self::BYTE_SIZE);
        let w_f = width.max(1) as f32;
        let h_f = height.max(1) as f32;
        let aspect = w_f / h_f;
        let ts = time_sec * spec.speed;

        let (ro, look_at, roll) = spec.compute_camera(time_sec);
        let fwd = norm3([
            look_at[0] - ro[0],
            look_at[1] - ro[1],
            look_at[2] - ro[2],
        ]);
        let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
        let up = cross3(fwd, right);
        let (sin_r, cos_r) = roll.sin_cos();

        let sec_id = if let Some(mt) = spec.morph_target {
            mt.id() as f32
        } else {
            match spec.secondary_archetype {
                Some(sa) => sa.id() as f32,
                None => 255.0,
            }
        };
        let extrude_len = if spec.banner_len > 0 {
            (spec.banner_len as usize).clamp(1, 10)
        } else {
            5
        };

        let mut u = [[0.0f32; 4]; 16];
        u[0] = [w_f, h_f, ts, aspect];
        u[1] = [ro[0], ro[1], ro[2], spec.zoom];
        u[2] = [fwd[0], fwd[1], fwd[2], cos_r];
        u[3] = [right[0], right[1], right[2], sin_r];
        u[4] = [up[0], up[1], up[2], spec.fog_density];
        u[5] = [
            spec.primary_rgb[0],
            spec.primary_rgb[1],
            spec.primary_rgb[2],
            spec.bloom_gain,
        ];
        u[6] = [
            spec.accent_rgb[0],
            spec.accent_rgb[1],
            spec.accent_rgb[2],
            spec.rain_amount,
        ];
        u[7] = [
            spec.bg_rgb[0],
            spec.bg_rgb[1],
            spec.bg_rgb[2],
            spec.snow_or_embers,
        ];
        u[8] = [
            spec.archetype.id() as f32,
            sec_id,
            (spec.ground as u8) as f32,
            (spec.sky as u8) as f32,
        ];
        u[9] = [
            spec.lightning_gain,
            spec.shockwave_gain,
            if spec.warm_particles { 1.0 } else { 0.0 },
            if spec.soft_shadows_ao { 1.0 } else { 0.0 },
        ];
        u[10] = [
            if spec.scanline_crt { 1.0 } else { 0.0 },
            if spec.letterbox { 1.0 } else { 0.0 },
            if spec.eclipse_overlay { 1.0 } else { 0.0 },
            if spec.aurora_overlay { 1.0 } else { 0.0 },
        ];
        u[11] = [
            if spec.monochrome { 1.0 } else { 0.0 },
            (spec.banner_len.min(16)) as f32,
            (spec.seed & 0xFF) as f32,
            (spec.seed & 0x3F) as f32,
        ];
        u[12] = [look_at[0], look_at[1], look_at[2], extrude_len as f32];
        u[13] = [
            if spec.archetype.is_pure_2d_or_analytic() {
                1.0
            } else {
                0.0
            },
            spec.reflection_gain,
            spec.god_rays_gain,
            if spec.hdr_bloom_enable { 1.0 } else { 0.0 },
        ];
        u[14] = [
            spec.morph_alpha.clamp(0.0, 1.0),
            if spec.morph_target.is_some() { 1.0 } else { 0.0 },
            if spec.archetype.is_pure_2d_or_analytic() {
                0.0
            } else {
                spec.domain_repeat_period.max(0.0)
            },
            if spec.volumetric_3d_weather && !spec.archetype.is_pure_2d_or_analytic() {
                1.0
            } else {
                0.0
            },
        ];
        let uv2d = spec.uv_2d_transform();
        u[15] = [
            uv2d[0],
            uv2d[1],
            uv2d[2],
            if spec.user_cam.is_active() { 1.0 } else { 0.0 },
        ];

        let mut banner_bits = [[0u32; 4]; 16];
        let default_omega = b"OMEGA";
        for ci in 0..16usize {
            let ascii = if (ci as u8) < spec.banner_len {
                spec.banner_bytes[ci].clamp(0x20, 0x7E)
            } else if spec.banner_len == 0 && ci < 5 {
                default_omega[ci]
            } else {
                0x20
            };
            let glyph = &FONT_8X16[(ascii - 0x20) as usize];
            for w_idx in 0..4usize {
                let r0 = glyph[w_idx * 4] as u32;
                let r1 = glyph[w_idx * 4 + 1] as u32;
                let r2 = glyph[w_idx * 4 + 2] as u32;
                let r3 = glyph[w_idx * 4 + 3] as u32;
                banner_bits[ci][w_idx] = r0 | (r1 << 8) | (r2 << 16) | (r3 << 24);
            }
        }

        Self { u, banner_bits }
    }
}

/// Exact 64-byte D3D11 Constant Buffer for Pass-2 `CSQuantizeCells` (`register(b0)`).
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct GpuQuantizeUniforms {
    pub q_dim: [u32; 4], // [cols, rows, sw, sh]
    pub q_cfg: [u32; 4], // [mode_id, dither_enable, use_temporal, bg_dim_scale_q8]
    pub q_flt: [f32; 4], // [dir_contrast_exp, edge_orient_weight, 0.0, 0.0]
    pub q_pad: [u32; 4],
}

impl GpuQuantizeUniforms {
    pub const BYTE_SIZE: usize = 64;

    pub fn from_params(cols: usize, rows: usize, params: &RenderParams, use_temporal: bool) -> Self {
        assert_eq!(std::mem::size_of::<Self>(), Self::BYTE_SIZE);
        let c = cols.max(1) as u32;
        let r = rows.max(1) as u32;
        Self {
            q_dim: [c, r, c * 8, r * 16],
            q_cfg: [
                params.mode.mode_id(),
                if params.dither_enable { 1 } else { 0 },
                if use_temporal { 1 } else { 0 },
                (params.bg_dim_scale_q8 as u32).min(256),
            ],
            q_flt: [
                params.dir_contrast_exp.clamp(0.5, 8.0),
                params.edge_orient_weight.clamp(0.0, 4.0),
                0.0,
                0.0,
            ],
            q_pad: [0; 4],
        }
    }
}

/// Exact 32-byte D3D11 Constant Buffer for In-VRAM Multi-Mode Shot Transitions (`CSTransitionSubpixels`).
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct GpuBlendUniforms {
    pub b_info: [u32; 4], // [width, height, weight_b_q8 (0..=256), subpixel_mode_id (0..=3)]
    pub b_col: [u32; 4],  // [accent_r8, accent_g8, accent_b8, 0]
}

impl GpuBlendUniforms {
    pub const BYTE_SIZE: usize = 32;
}

#[derive(Copy, Clone)]
struct GpuTransitionDispatch {
    cs_b: *mut c_void,
    cb_b: GpuSceneUniforms,
    wb_q8: u32,
    subpixel_mode_id: u32,
    accent_srgb: [u8; 3],
}

/// Exact 16-byte D3D11 Constant Buffer for In-VRAM Pass-1C/1D Separable HDR Bloom.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct GpuBloomUniforms {
    pub b_dim: [u32; 4], // [width, height, step_x, step_y]
}

impl GpuBloomUniforms {
    pub const BYTE_SIZE: usize = 16;

    #[inline]
    pub fn for_dimensions(width: usize, height: usize) -> Self {
        let sx = (width / 220).clamp(1, 6) as u32;
        let sy = (height / 190).clamp(1, 4) as u32;
        Self {
            b_dim: [width.max(1) as u32, height.max(1) as u32, sx, sy],
        }
    }
}

/// Builds the 6,080-byte (`95 * 4 * 16 B`) `StructuredBuffer<uint4>` VRAM Glyph Atlas ROM.
/// Words `0..3` hold IEEE-754 finite `f32::to_bits()` (`shape6`, `tangent_xy`, `anisotropy`,
/// `density`) and Word `3` holds raw integer `FONT_8X16[g]` rows (`4 rows/u32`), avoiding any
/// floating-point NaN canonicalization of raw bitmap patterns.
pub const GPU_ATLAS_UINT4_COUNT: usize = GLYPH_COUNT * 4;
pub const GPU_ATLAS_BYTE_SIZE: usize = GPU_ATLAS_UINT4_COUNT * 16;

pub fn build_gpu_atlas_words(atlas: &GlyphAtlas) -> Vec<[u32; 4]> {
    let mut out = Vec::with_capacity(GPU_ATLAS_UINT4_COUNT);
    for g in 0..GLYPH_COUNT {
        let s = &atlas.shape6[g];
        let t = &atlas.tangent_xy[g];
        let bmp = &FONT_8X16[g];
        out.push([
            s[0].to_bits(),
            s[1].to_bits(),
            s[2].to_bits(),
            s[3].to_bits(),
        ]);
        out.push([
            s[4].to_bits(),
            s[5].to_bits(),
            t[0].to_bits(),
            t[1].to_bits(),
        ]);
        out.push([
            atlas.anisotropy[g].to_bits(),
            atlas.density[g].to_bits(),
            0,
            0,
        ]);
        let mut bw = [0u32; 4];
        for w_idx in 0..4usize {
            let r0 = bmp[w_idx * 4] as u32;
            let r1 = bmp[w_idx * 4 + 1] as u32;
            let r2 = bmp[w_idx * 4 + 2] as u32;
            let r3 = bmp[w_idx * 4 + 3] as u32;
            bw[w_idx] = r0 | (r1 << 8) | (r2 << 16) | (r3 << 24);
        }
        out.push(bw);
    }
    assert_eq!(out.len() * 16, GPU_ATLAS_BYTE_SIZE);
    out
}

/// Packs a `GlyphCell` + 4-quadrant `sub4` luma fingerprint into a single 16-byte `uint4`.
#[inline]
pub fn pack_glyph_cell_u32x4(cell: &GlyphCell, sub4: [u8; 4]) -> [u32; 4] {
    let w0 = cell.ch as u32;
    let w1 = (cell.fg[0] as u32)
        | ((cell.fg[1] as u32) << 8)
        | ((cell.fg[2] as u32) << 16)
        | ((cell.flags as u32) << 24);
    let w2 = (cell.bg[0] as u32)
        | ((cell.bg[1] as u32) << 8)
        | ((cell.bg[2] as u32) << 16)
        | ((cell.edge_mag as u32) << 24);
    let w3 = (sub4[0] as u32)
        | ((sub4[1] as u32) << 8)
        | ((sub4[2] as u32) << 16)
        | ((sub4[3] as u32) << 24);
    [w0, w1, w2, w3]
}

/// Unpacks a 16-byte `uint4` from `cell_stg_buf` into `(GlyphCell, [u8; 4])`.
#[inline]
pub fn unpack_glyph_cell_u32x4(w: [u32; 4]) -> (GlyphCell, [u8; 4]) {
    let ch = char::from_u32(w[0]).filter(|&c| c != '\0').unwrap_or(' ');
    let fg = [
        (w[1] & 0xFF) as u8,
        ((w[1] >> 8) & 0xFF) as u8,
        ((w[1] >> 16) & 0xFF) as u8,
    ];
    let flags = ((w[1] >> 24) & 0xFF) as u8;
    let bg = [
        (w[2] & 0xFF) as u8,
        ((w[2] >> 8) & 0xFF) as u8,
        ((w[2] >> 16) & 0xFF) as u8,
    ];
    let edge_mag = ((w[2] >> 24) & 0xFF) as u8;
    let sub4 = [
        (w[3] & 0xFF) as u8,
        ((w[3] >> 8) & 0xFF) as u8,
        ((w[3] >> 16) & 0xFF) as u8,
        ((w[3] >> 24) & 0xFF) as u8,
    ];
    (
        GlyphCell {
            ch,
            fg,
            bg,
            flags,
            edge_mag,
        },
        sub4,
    )
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

// -----------------------------------------------------------------------------
// Raw Win64 DXGI + D3D11 + D3DCompile COM ABI Structs & Vtable Layouts
// -----------------------------------------------------------------------------
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const IID_IDXGI_FACTORY1: Guid = Guid {
    data1: 0x770a_ae78,
    data2: 0xf26f,
    data3: 0x4dba,
    data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
};

#[repr(C)]
#[derive(Copy, Clone)]
pub struct DxgiAdapterDesc1 {
    pub description: [u16; 128],
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub revision: u32,
    pub dedicated_video_memory: usize,
    pub dedicated_system_memory: usize,
    pub shared_system_memory: usize,
    pub adapter_luid_low: u32,
    pub adapter_luid_high: i32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11BufferDesc {
    pub byte_width: u32,
    pub usage: u32,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
    pub structure_byte_stride: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11BufferUav {
    pub first_element: u32,
    pub num_elements: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11UnorderedAccessViewDesc {
    pub format: u32,
    pub view_dimension: u32,
    pub buffer: D3d11BufferUav,
}

/// Exact 24-byte `D3D11_SHADER_RESOURCE_VIEW_DESC` ABI layout (`d3d11.h`):
/// 4B `Format` + 4B `ViewDimension` + 16B largest union (`D3D11_TEX2D_ARRAY_SRV`).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11ShaderResourceViewDesc {
    pub format: u32,
    pub view_dimension: u32,
    pub first_element: u32,
    pub num_elements: u32,
    pub pad0: u32,
    pub pad1: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11MappedSubresource {
    pub p_data: *mut c_void,
    pub row_pitch: u32,
    pub depth_pitch: u32,
}

const D3D_DRIVER_TYPE_UNKNOWN: u32 = 0;
const D3D_DRIVER_TYPE_HARDWARE: u32 = 1;
const D3D11_SDK_VERSION: u32 = 7;
const D3D11_USAGE_DEFAULT: u32 = 0;
const D3D11_USAGE_STAGING: u32 = 3;
const D3D11_BIND_CONSTANT_BUFFER: u32 = 0x4;
const D3D11_BIND_SHADER_RESOURCE: u32 = 0x8;
const D3D11_BIND_UNORDERED_ACCESS: u32 = 0x80;
const D3D11_CPU_ACCESS_READ: u32 = 0x20000;
const D3D11_RESOURCE_MISC_BUFFER_STRUCTURED: u32 = 0x40;
const D3D11_SRV_DIMENSION_BUFFER: u32 = 1;
const D3D11_UAV_DIMENSION_BUFFER: u32 = 1;
const DXGI_FORMAT_UNKNOWN: u32 = 0;
const D3D11_MAP_READ: u32 = 1;
const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;
const D3DCOMPILE_OPTIMIZATION_LEVEL0: u32 = 0x4000;

type CreateDxgiFactory1Fn = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> i32;
type D3d11CreateDeviceFn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *mut c_void,
    u32,
    *const u32,
    u32,
    u32,
    *mut *mut c_void,
    *mut u32,
    *mut *mut c_void,
) -> i32;
type D3dCompileFn = unsafe extern "system" fn(
    *const u8,
    usize,
    *const u8,
    *const c_void,
    *mut c_void,
    *const u8,
    *const u8,
    u32,
    u32,
    *mut *mut c_void,
    *mut *mut c_void,
) -> i32;

type ComReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
type BlobGetPtrFn = unsafe extern "system" fn(*mut c_void) -> *const u8;
type BlobGetSizeFn = unsafe extern "system" fn(*mut c_void) -> usize;
type FactoryEnumAdapters1Fn = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type AdapterGetDesc1Fn = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> i32;

type DevCreateBufferFn =
    unsafe extern "system" fn(*mut c_void, *const D3d11BufferDesc, *const c_void, *mut *mut c_void) -> i32;
type DevCreateSrvFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *const D3d11ShaderResourceViewDesc,
    *mut *mut c_void,
) -> i32;
type DevCreateUavFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    *const D3d11UnorderedAccessViewDesc,
    *mut *mut c_void,
) -> i32;
type DevCreateComputeShaderFn =
    unsafe extern "system" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> i32;

type CtxMapFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    u32,
    u32,
    u32,
    *mut D3d11MappedSubresource,
) -> i32;
type CtxUnmapFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32);
type CtxDispatchFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32);
type CtxCopyResourceFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void);
type CtxUpdateSubresourceFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const c_void, *const c_void, u32, u32);
type CtxCsSetSrvsFn =
    unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
type CtxCsSetUavsFn =
    unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void, *const u32);
type CtxCsSetShaderFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *const *mut c_void, u32);
type CtxCsSetConstantBuffersFn =
    unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);

#[derive(Copy, Clone)]
struct WinD3d11Entrypoints {
    create_dxgi_factory1: Option<CreateDxgiFactory1Fn>,
    d3d11_create_device: D3d11CreateDeviceFn,
    d3d_compile: Option<D3dCompileFn>,
}

#[cfg(windows)]
fn load_win_d3d11_entrypoints() -> Result<WinD3d11Entrypoints, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(lp_lib_file_name: *const u8) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const u8) -> *mut c_void;
    }

    unsafe {
        let h_d3d11 = LoadLibraryA(b"d3d11.dll\0".as_ptr());
        if h_d3d11.is_null() {
            return Err("d3d11.dll not found".to_string());
        }
        let p_create = GetProcAddress(h_d3d11, b"D3D11CreateDevice\0".as_ptr());
        if p_create.is_null() {
            return Err("D3D11CreateDevice symbol missing".to_string());
        }
        let d3d11_create_device: D3d11CreateDeviceFn = std::mem::transmute(p_create);

        let h_dxgi = LoadLibraryA(b"dxgi.dll\0".as_ptr());
        let create_dxgi_factory1 = if !h_dxgi.is_null() {
            let p_fac = GetProcAddress(h_dxgi, b"CreateDXGIFactory1\0".as_ptr());
            if !p_fac.is_null() {
                Some(std::mem::transmute::<*mut c_void, CreateDxgiFactory1Fn>(p_fac))
            } else {
                None
            }
        } else {
            None
        };

        let mut d3d_compile = None;
        for &dll in &[
            b"d3dcompiler_47.dll\0" as &[u8],
            b"d3dcompiler_43.dll\0" as &[u8],
        ] {
            let h_comp = LoadLibraryA(dll.as_ptr());
            if !h_comp.is_null() {
                let p_comp = GetProcAddress(h_comp, b"D3DCompile\0".as_ptr());
                if !p_comp.is_null() {
                    d3d_compile = Some(std::mem::transmute::<*mut c_void, D3dCompileFn>(p_comp));
                    break;
                }
            }
        }

        Ok(WinD3d11Entrypoints {
            create_dxgi_factory1,
            d3d11_create_device,
            d3d_compile,
        })
    }
}

#[cfg(not(windows))]
fn load_win_d3d11_entrypoints() -> Result<WinD3d11Entrypoints, String> {
    Err("non-Windows platform (CPU multi-core path active)".to_string())
}

#[inline]
unsafe fn vtable_slot(obj: *mut c_void, index: usize) -> *const c_void {
    let vtbl = *(obj as *const *const *const c_void);
    *vtbl.add(index)
}

#[inline]
unsafe fn com_release(obj: &mut *mut c_void) {
    if !(*obj).is_null() {
        let rel: ComReleaseFn = std::mem::transmute(vtable_slot(*obj, 2));
        let _ = rel(*obj);
        *obj = ptr::null_mut();
    }
}

/// Validates a compiled DirectCompute `.dxbc` bytecode container before `CreateComputeShader`.
pub fn is_valid_dxbc_blob(bytes: &[u8]) -> bool {
    if bytes.len() < 36 || bytes.len() > 4 * 1024 * 1024 || &bytes[0..4] != b"DXBC" {
        return false;
    }
    let total_sz = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
    let chunk_cnt = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);
    total_sz == bytes.len() && (1..=64).contains(&chunk_cnt)
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h
}

#[inline]
pub fn archetype_pair_key(prim: SubjectArchetype, sec: Option<SubjectArchetype>) -> u16 {
    let p = prim.id() as u16;
    let s = sec.map(|a| a.id() as u16).unwrap_or(255u16);
    p | (s << 8)
}

fn resolve_shader_cache_dir() -> PathBuf {
    let base = if let Ok(exe) = std::env::current_exe() {
        exe.parent()
            .map(|p| p.join("shader_cache"))
            .unwrap_or_else(|| PathBuf::from("shader_cache"))
    } else {
        PathBuf::from("shader_cache")
    };
    let _ = fs::create_dir_all(&base);
    base
}

fn resolve_shader_cache_path(key: u16, hlsl_hash: u64) -> PathBuf {
    let prim_id = key & 0xFF;
    let sec_id = (key >> 8) & 0xFF;
    resolve_shader_cache_dir().join(format!(
        "og290_p{:03}_s{:03}_{:016x}.dxbc",
        prim_id, sec_id, hlsl_hash
    ))
}

fn resolve_utility_shader_cache_path(tag: &str, hlsl_hash: u64) -> PathBuf {
    resolve_shader_cache_dir().join(format!("og290_util_{}_{:016x}.dxbc", tag, hlsl_hash))
}

fn utf16_cstr_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

pub struct DirectComputeHybridEngine {
    device: *mut c_void,
    context: *mut c_void,
    d3d_compile: Option<D3dCompileFn>,
    shader_map: HashMap<u16, *mut c_void>,
    quantize_cs: *mut c_void,
    blend_cs: *mut c_void,
    bloom_h_cs: *mut c_void,
    bloom_v_cs: *mut c_void,
    cbuffer: *mut c_void,
    quant_cbuffer: *mut c_void,
    blend_cbuffer: *mut c_void,
    bloom_cbuffer: *mut c_void,
    atlas_buf: *mut c_void,
    atlas_srv: *mut c_void,
    gpu_out_buf: *mut c_void,
    gpu_out_uav: *mut c_void,
    gpu_out_srv: *mut c_void,
    gpu_aux_buf: *mut c_void,
    gpu_aux_uav: *mut c_void,
    gpu_aux_srv: *mut c_void,
    stg_buf: [*mut c_void; 2],
    gpu_cell_buf: [*mut c_void; 2],
    gpu_cell_uav: [*mut c_void; 2],
    gpu_cell_srv: [*mut c_void; 2],
    cell_stg_buf: [*mut c_void; 2],
    alloc_pixels: usize,
    alloc_cells: usize,
    cell_hist_parity: usize,
    cell_hist_valid: bool,
    last_quant_cfg: (usize, usize, u32),
    pub status: GpuDeviceStatus,
}

unsafe impl Send for DirectComputeHybridEngine {}

impl Drop for DirectComputeHybridEngine {
    fn drop(&mut self) {
        unsafe {
            for (_, mut cs) in self.shader_map.drain() {
                com_release(&mut cs);
            }
            com_release(&mut self.quantize_cs);
            com_release(&mut self.blend_cs);
            com_release(&mut self.bloom_h_cs);
            com_release(&mut self.bloom_v_cs);
            for slot in 0..2 {
                com_release(&mut self.cell_stg_buf[slot]);
                com_release(&mut self.gpu_cell_srv[slot]);
                com_release(&mut self.gpu_cell_uav[slot]);
                com_release(&mut self.gpu_cell_buf[slot]);
                com_release(&mut self.stg_buf[slot]);
            }
            com_release(&mut self.gpu_aux_srv);
            com_release(&mut self.gpu_aux_uav);
            com_release(&mut self.gpu_aux_buf);
            com_release(&mut self.gpu_out_srv);
            com_release(&mut self.gpu_out_uav);
            com_release(&mut self.gpu_out_buf);
            com_release(&mut self.atlas_srv);
            com_release(&mut self.atlas_buf);
            com_release(&mut self.bloom_cbuffer);
            com_release(&mut self.blend_cbuffer);
            com_release(&mut self.quant_cbuffer);
            com_release(&mut self.cbuffer);
            com_release(&mut self.context);
            com_release(&mut self.device);
        }
    }
}

impl DirectComputeHybridEngine {
    pub fn try_initialize() -> Result<Self, GpuDeviceStatus> {
        let ep = match load_win_d3d11_entrypoints() {
            Ok(e) => e,
            Err(reason) => {
                let mut st = GpuDeviceStatus::default();
                st.fallback_reason = reason;
                return Err(st);
            }
        };

        unsafe {
            // 1. Enumerate DXGI hardware adapters and pick highest DedicatedVideoMemory (RTX 3050)
            let mut best_adapter: *mut c_void = ptr::null_mut();
            let mut best_score: u64 = 0;
            let mut best_name = String::from("Default D3D11 Hardware Adapter");
            let mut best_vendor = 0u32;
            let mut best_vram_mb = 0u64;

            if let Some(create_fac) = ep.create_dxgi_factory1 {
                let mut factory: *mut c_void = ptr::null_mut();
                if create_fac(&IID_IDXGI_FACTORY1, &mut factory) >= 0 && !factory.is_null() {
                    let enum_adapters1: FactoryEnumAdapters1Fn =
                        std::mem::transmute(vtable_slot(factory, 12));
                    for idx in 0..16u32 {
                        let mut adapter: *mut c_void = ptr::null_mut();
                        if enum_adapters1(factory, idx, &mut adapter) < 0 || adapter.is_null() {
                            break;
                        }
                        let get_desc1: AdapterGetDesc1Fn =
                            std::mem::transmute(vtable_slot(adapter, 10));
                        let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
                        if get_desc1(adapter, &mut desc) >= 0
                            && (desc.flags & DXGI_ADAPTER_FLAG_SOFTWARE) == 0
                        {
                            let vram_mb = (desc.dedicated_video_memory as u64) / (1024 * 1024);
                            let vendor_bonus = if desc.vendor_id == 0x10DE || desc.vendor_id == 0x1002
                            {
                                1_000_000u64
                            } else {
                                0u64
                            };
                            let score = vram_mb.saturating_add(vendor_bonus);
                            if best_adapter.is_null() || score > best_score {
                                com_release(&mut best_adapter);
                                best_adapter = adapter;
                                best_score = score;
                                best_name = utf16_cstr_to_string(&desc.description);
                                best_vendor = desc.vendor_id;
                                best_vram_mb = vram_mb;
                                adapter = ptr::null_mut();
                            }
                        }
                        com_release(&mut adapter);
                    }
                    com_release(&mut factory);
                }
            }

            // 2. D3D11CreateDevice
            let feature_levels: [u32; 3] = [0xb000, 0xa100, 0xa000];
            let mut device: *mut c_void = ptr::null_mut();
            let mut context: *mut c_void = ptr::null_mut();
            let mut fl_out: u32 = 0;

            let driver_type = if best_adapter.is_null() {
                D3D_DRIVER_TYPE_HARDWARE
            } else {
                D3D_DRIVER_TYPE_UNKNOWN
            };

            let mut hr = (ep.d3d11_create_device)(
                best_adapter,
                driver_type,
                ptr::null_mut(),
                0,
                feature_levels.as_ptr(),
                feature_levels.len() as u32,
                D3D11_SDK_VERSION,
                &mut device,
                &mut fl_out,
                &mut context,
            );
            com_release(&mut best_adapter);

            if hr < 0 || device.is_null() || context.is_null() {
                hr = (ep.d3d11_create_device)(
                    ptr::null_mut(),
                    D3D_DRIVER_TYPE_HARDWARE,
                    ptr::null_mut(),
                    0,
                    feature_levels.as_ptr(),
                    feature_levels.len() as u32,
                    D3D11_SDK_VERSION,
                    &mut device,
                    &mut fl_out,
                    &mut context,
                );
            }

            if hr < 0 || device.is_null() || context.is_null() || fl_out < 0xb000 {
                com_release(&mut context);
                com_release(&mut device);
                let mut st = GpuDeviceStatus::default();
                st.fallback_reason = format!(
                    "D3D11CreateDevice failed or feature level < 11_0 (hr=0x{:08x}, fl=0x{:x})",
                    hr as u32, fl_out
                );
                return Err(st);
            }

            let create_buf: DevCreateBufferFn = std::mem::transmute(vtable_slot(device, 3));
            let create_srv: DevCreateSrvFn = std::mem::transmute(vtable_slot(device, 7));
            let update_sub: CtxUpdateSubresourceFn = std::mem::transmute(vtable_slot(context, 48));

            let make_cb = |byte_sz: usize| -> Result<*mut c_void, String> {
                let desc = D3d11BufferDesc {
                    byte_width: byte_sz as u32,
                    usage: D3D11_USAGE_DEFAULT,
                    bind_flags: D3D11_BIND_CONSTANT_BUFFER,
                    cpu_access_flags: 0,
                    misc_flags: 0,
                    structure_byte_stride: 0,
                };
                let mut cb_ptr: *mut c_void = ptr::null_mut();
                let hrc = create_buf(device, &desc, ptr::null(), &mut cb_ptr);
                if hrc < 0 || cb_ptr.is_null() {
                    Err(format!("CreateBuffer(CB {}) failed (0x{:08x})", byte_sz, hrc as u32))
                } else {
                    Ok(cb_ptr)
                }
            };

            let cbuffer = match make_cb(GpuSceneUniforms::BYTE_SIZE) {
                Ok(p) => p,
                Err(e) => {
                    com_release(&mut context);
                    com_release(&mut device);
                    let mut st = GpuDeviceStatus::default();
                    st.fallback_reason = e;
                    return Err(st);
                }
            };
            let quant_cbuffer = match make_cb(GpuQuantizeUniforms::BYTE_SIZE) {
                Ok(p) => p,
                Err(e) => {
                    let mut cb0 = cbuffer;
                    com_release(&mut cb0);
                    com_release(&mut context);
                    com_release(&mut device);
                    let mut st = GpuDeviceStatus::default();
                    st.fallback_reason = e;
                    return Err(st);
                }
            };
            let blend_cbuffer = match make_cb(GpuBlendUniforms::BYTE_SIZE) {
                Ok(p) => p,
                Err(e) => {
                    let mut cb1 = quant_cbuffer;
                    let mut cb0 = cbuffer;
                    com_release(&mut cb1);
                    com_release(&mut cb0);
                    com_release(&mut context);
                    com_release(&mut device);
                    let mut st = GpuDeviceStatus::default();
                    st.fallback_reason = e;
                    return Err(st);
                }
            };
            let bloom_cbuffer = match make_cb(GpuBloomUniforms::BYTE_SIZE) {
                Ok(p) => p,
                Err(e) => {
                    let mut cb2 = blend_cbuffer;
                    let mut cb1 = quant_cbuffer;
                    let mut cb0 = cbuffer;
                    com_release(&mut cb2);
                    com_release(&mut cb1);
                    com_release(&mut cb0);
                    com_release(&mut context);
                    com_release(&mut device);
                    let mut st = GpuDeviceStatus::default();
                    st.fallback_reason = e;
                    return Err(st);
                }
            };

            // 3. Upload 6,080-byte 95-Glyph 6D + Structure-Tensor + Bitmap ROM (`AtlasBuf` SRV t1)
            let atlas = GlyphAtlas::build();
            let atlas_words = build_gpu_atlas_words(&atlas);
            let atlas_desc = D3d11BufferDesc {
                byte_width: GPU_ATLAS_BYTE_SIZE as u32,
                usage: D3D11_USAGE_DEFAULT,
                bind_flags: D3D11_BIND_SHADER_RESOURCE,
                cpu_access_flags: 0,
                misc_flags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED,
                structure_byte_stride: 16,
            };
            let mut atlas_buf: *mut c_void = ptr::null_mut();
            let hr_ab = create_buf(device, &atlas_desc, ptr::null(), &mut atlas_buf);
            let mut atlas_srv: *mut c_void = ptr::null_mut();
            if hr_ab >= 0 && !atlas_buf.is_null() {
                update_sub(
                    context,
                    atlas_buf,
                    0,
                    ptr::null(),
                    atlas_words.as_ptr() as *const c_void,
                    0,
                    0,
                );
                let srv_desc = D3d11ShaderResourceViewDesc {
                    format: DXGI_FORMAT_UNKNOWN,
                    view_dimension: D3D11_SRV_DIMENSION_BUFFER,
                    first_element: 0,
                    num_elements: GPU_ATLAS_UINT4_COUNT as u32,
                    pad0: 0,
                    pad1: 0,
                };
                let _ = create_srv(device, atlas_buf, &srv_desc, &mut atlas_srv);
            }

            let status = GpuDeviceStatus {
                available: true,
                adapter_name: best_name,
                vendor_id: best_vendor,
                dedicated_vram_mb: best_vram_mb,
                shader_cache_hit: false,
                shader_compile_ms: 0.0,
                dxbc_bytes: 0,
                pass2_quantizer_ready: false,
                pass2_dxbc_bytes: 0,
                fallback_reason: String::new(),
            };

            let mut eng = Self {
                device,
                context,
                d3d_compile: ep.d3d_compile,
                shader_map: HashMap::with_capacity(64),
                quantize_cs: ptr::null_mut(),
                blend_cs: ptr::null_mut(),
                bloom_h_cs: ptr::null_mut(),
                bloom_v_cs: ptr::null_mut(),
                cbuffer,
                quant_cbuffer,
                blend_cbuffer,
                bloom_cbuffer,
                atlas_buf,
                atlas_srv,
                gpu_out_buf: ptr::null_mut(),
                gpu_out_uav: ptr::null_mut(),
                gpu_out_srv: ptr::null_mut(),
                gpu_aux_buf: ptr::null_mut(),
                gpu_aux_uav: ptr::null_mut(),
                gpu_aux_srv: ptr::null_mut(),
                stg_buf: [ptr::null_mut(), ptr::null_mut()],
                gpu_cell_buf: [ptr::null_mut(), ptr::null_mut()],
                gpu_cell_uav: [ptr::null_mut(), ptr::null_mut()],
                gpu_cell_srv: [ptr::null_mut(), ptr::null_mut()],
                cell_stg_buf: [ptr::null_mut(), ptr::null_mut()],
                alloc_pixels: 0,
                alloc_cells: 0,
                cell_hist_parity: 0,
                cell_hist_valid: false,
                last_quant_cfg: (0, 0, u32::MAX),
                status,
            };

            // Warm 1 Pass-1 shader + Pass-2 `CSQuantizeCells` + `CSBlendSubpixels`
            let t0 = Instant::now();
            if let Err(e) = eng.get_or_compile_shader(SubjectArchetype::BlackHoleGargantua, None) {
                let mut st = eng.status.clone();
                st.available = false;
                st.fallback_reason = e;
                return Err(st);
            }
            if !eng.atlas_srv.is_null() {
                if let Ok((q_cs, q_sz, _)) =
                    eng.compile_utility_shader("quantize_cells", build_quantize_cells_hlsl())
                {
                    eng.quantize_cs = q_cs;
                    eng.status.pass2_dxbc_bytes = q_sz;
                    if let Ok((b_cs, _, _)) =
                        eng.compile_utility_shader("blend_subpx", build_blend_subpixels_hlsl())
                    {
                        eng.blend_cs = b_cs;
                        eng.status.pass2_quantizer_ready = true;
                    }
                    if let Ok((bh_cs, _, _)) =
                        eng.compile_utility_shader("bloom_horiz", build_bloom_horiz_hlsl())
                    {
                        if let Ok((bv_cs, _, _)) =
                            eng.compile_utility_shader("bloom_vert", build_bloom_vert_hlsl())
                        {
                            eng.bloom_h_cs = bh_cs;
                            eng.bloom_v_cs = bv_cs;
                        } else {
                            let mut tmp = bh_cs;
                            com_release(&mut tmp);
                        }
                    }
                }
            }
            eng.status.shader_compile_ms = t0.elapsed().as_secs_f64() * 1000.0;

            if let Err(e) = eng.ensure_pixel_buffers(104 * 8 * 30 * 16) {
                let mut st = eng.status.clone();
                st.available = false;
                st.fallback_reason = e;
                return Err(st);
            }
            if eng.status.pass2_quantizer_ready {
                if eng.ensure_cell_buffers(104 * 30).is_err() {
                    eng.status.pass2_quantizer_ready = false;
                }
            }
            Ok(eng)
        }
    }

    fn compile_hlsl_to_dxbc(&self, hlsl_src: &str, source_label: &[u8]) -> Result<Vec<u8>, String> {
        let d3d_compile = self
            .d3d_compile
            .ok_or_else(|| "d3dcompiler_47.dll missing and no cached .dxbc".to_string())?;
        unsafe {
            let mut code_blob: *mut c_void = ptr::null_mut();
            let mut err_blob: *mut c_void = ptr::null_mut();
            let hr_c = d3d_compile(
                hlsl_src.as_ptr(),
                hlsl_src.len(),
                source_label.as_ptr(),
                ptr::null(),
                ptr::null_mut(),
                b"CSMain\0".as_ptr(),
                b"cs_5_0\0".as_ptr(),
                D3DCOMPILE_OPTIMIZATION_LEVEL0,
                0,
                &mut code_blob,
                &mut err_blob,
            );
            if hr_c < 0 || code_blob.is_null() {
                let mut err_msg = format!("D3DCompile failed (hr=0x{:08x})", hr_c as u32);
                if !err_blob.is_null() {
                    let get_ptr: BlobGetPtrFn = std::mem::transmute(vtable_slot(err_blob, 3));
                    let get_sz: BlobGetSizeFn = std::mem::transmute(vtable_slot(err_blob, 4));
                    let p = get_ptr(err_blob);
                    let n = get_sz(err_blob);
                    if !p.is_null() && n > 0 {
                        let slice = std::slice::from_raw_parts(p, n);
                        err_msg.push_str(": ");
                        err_msg.push_str(String::from_utf8_lossy(slice).trim());
                    }
                }
                com_release(&mut err_blob);
                com_release(&mut code_blob);
                return Err(err_msg);
            }
            let get_ptr: BlobGetPtrFn = std::mem::transmute(vtable_slot(code_blob, 3));
            let get_sz: BlobGetSizeFn = std::mem::transmute(vtable_slot(code_blob, 4));
            let p = get_ptr(code_blob);
            let n = get_sz(code_blob);
            let vec_dxbc = std::slice::from_raw_parts(p, n).to_vec();
            com_release(&mut err_blob);
            com_release(&mut code_blob);
            Ok(vec_dxbc)
        }
    }

    fn compile_utility_shader(
        &self,
        tag: &str,
        hlsl_src: &str,
    ) -> Result<(*mut c_void, usize, bool), String> {
        let hlsl_hash = fnv1a_64(hlsl_src.as_bytes());
        let cache_path = resolve_utility_shader_cache_path(tag, hlsl_hash);
        let mut disk_hit = false;
        let dxbc_bytes = match fs::read(&cache_path) {
            Ok(cached) if is_valid_dxbc_blob(&cached) => {
                disk_hit = true;
                cached
            }
            _ => {
                let compiled = self.compile_hlsl_to_dxbc(hlsl_src, b"omega_glyph_pass2.hlsl\0")?;
                if is_valid_dxbc_blob(&compiled) {
                    let _ = fs::write(&cache_path, &compiled);
                }
                compiled
            }
        };
        unsafe {
            let create_cs: DevCreateComputeShaderFn =
                std::mem::transmute(vtable_slot(self.device, 18));
            let mut cs_shader: *mut c_void = ptr::null_mut();
            let hr_cs = create_cs(
                self.device,
                dxbc_bytes.as_ptr(),
                dxbc_bytes.len(),
                ptr::null_mut(),
                &mut cs_shader,
            );
            if hr_cs < 0 || cs_shader.is_null() {
                return Err(format!(
                    "CreateComputeShader({}) failed (hr=0x{:08x})",
                    tag, hr_cs as u32
                ));
            }
            Ok((cs_shader, dxbc_bytes.len(), disk_hit))
        }
    }

    fn get_or_compile_shader(
        &mut self,
        prim: SubjectArchetype,
        sec: Option<SubjectArchetype>,
    ) -> Result<*mut c_void, String> {
        let eff_sec = if prim.is_pure_2d_or_analytic() {
            None
        } else {
            sec.filter(|s| !s.is_pure_2d_or_analytic())
        };
        let key = archetype_pair_key(prim, eff_sec);
        if let Some(&cs) = self.shader_map.get(&key) {
            if !cs.is_null() {
                return Ok(cs);
            }
        }

        if self.shader_map.len() >= 160 {
            unsafe {
                for (_, mut cs) in self.shader_map.drain() {
                    com_release(&mut cs);
                }
            }
        }

        let hlsl_src = build_specialized_archetype_hlsl(prim, eff_sec);
        let hlsl_hash = fnv1a_64(hlsl_src.as_bytes());
        let cache_path = resolve_shader_cache_path(key, hlsl_hash);

        let mut disk_hit = false;
        let dxbc_bytes = match fs::read(&cache_path) {
            Ok(cached) if is_valid_dxbc_blob(&cached) => {
                disk_hit = true;
                cached
            }
            _ => {
                let compiled = self.compile_hlsl_to_dxbc(&hlsl_src, b"omega_glyph_spec.hlsl\0")?;
                if is_valid_dxbc_blob(&compiled) {
                    let _ = fs::write(&cache_path, &compiled);
                }
                compiled
            }
        };

        unsafe {
            let create_cs: DevCreateComputeShaderFn =
                std::mem::transmute(vtable_slot(self.device, 18));
            let mut cs_shader: *mut c_void = ptr::null_mut();
            let hr_cs = create_cs(
                self.device,
                dxbc_bytes.as_ptr(),
                dxbc_bytes.len(),
                ptr::null_mut(),
                &mut cs_shader,
            );
            if hr_cs < 0 || cs_shader.is_null() {
                return Err(format!(
                    "CreateComputeShader({:?}) failed (hr=0x{:08x})",
                    prim, hr_cs as u32
                ));
            }

            if self.status.dxbc_bytes == 0 {
                self.status.dxbc_bytes = dxbc_bytes.len();
                self.status.shader_cache_hit = disk_hit;
            }
            self.shader_map.insert(key, cs_shader);
            Ok(cs_shader)
        }
    }

    fn ensure_pixel_buffers(&mut self, needed_pixels: usize) -> Result<(), String> {
        let cap = needed_pixels.max(4096);
        if cap <= self.alloc_pixels
            && !self.gpu_out_buf.is_null()
            && !self.gpu_out_uav.is_null()
            && !self.gpu_out_srv.is_null()
            && !self.gpu_aux_buf.is_null()
            && !self.gpu_aux_uav.is_null()
            && !self.gpu_aux_srv.is_null()
            && !self.stg_buf[0].is_null()
            && !self.stg_buf[1].is_null()
        {
            return Ok(());
        }

        let new_cap = cap.next_power_of_two().max(65536);
        let byte_w = (new_cap * 4) as u32;

        unsafe {
            com_release(&mut self.stg_buf[0]);
            com_release(&mut self.stg_buf[1]);
            com_release(&mut self.gpu_aux_srv);
            com_release(&mut self.gpu_aux_uav);
            com_release(&mut self.gpu_aux_buf);
            com_release(&mut self.gpu_out_srv);
            com_release(&mut self.gpu_out_uav);
            com_release(&mut self.gpu_out_buf);

            let create_buf: DevCreateBufferFn = std::mem::transmute(vtable_slot(self.device, 3));
            let create_srv: DevCreateSrvFn = std::mem::transmute(vtable_slot(self.device, 7));
            let create_uav: DevCreateUavFn = std::mem::transmute(vtable_slot(self.device, 8));

            let rw_buf_desc = D3d11BufferDesc {
                byte_width: byte_w,
                usage: D3D11_USAGE_DEFAULT,
                bind_flags: D3D11_BIND_UNORDERED_ACCESS | D3D11_BIND_SHADER_RESOURCE,
                cpu_access_flags: 0,
                misc_flags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED,
                structure_byte_stride: 4,
            };
            let uav_desc = D3d11UnorderedAccessViewDesc {
                format: DXGI_FORMAT_UNKNOWN,
                view_dimension: D3D11_UAV_DIMENSION_BUFFER,
                buffer: D3d11BufferUav {
                    first_element: 0,
                    num_elements: new_cap as u32,
                    flags: 0,
                },
            };
            let srv_desc = D3d11ShaderResourceViewDesc {
                format: DXGI_FORMAT_UNKNOWN,
                view_dimension: D3D11_SRV_DIMENSION_BUFFER,
                first_element: 0,
                num_elements: new_cap as u32,
                pad0: 0,
                pad1: 0,
            };

            let hr_b = create_buf(self.device, &rw_buf_desc, ptr::null(), &mut self.gpu_out_buf);
            if hr_b < 0 || self.gpu_out_buf.is_null() {
                return Err(format!("CreateBuffer(OutPixels) failed: 0x{:08x}", hr_b as u32));
            }
            if create_uav(self.device, self.gpu_out_buf, &uav_desc, &mut self.gpu_out_uav) < 0
                || self.gpu_out_uav.is_null()
            {
                return Err("CreateUAV(OutPixels) failed".to_string());
            }
            if create_srv(self.device, self.gpu_out_buf, &srv_desc, &mut self.gpu_out_srv) < 0
                || self.gpu_out_srv.is_null()
            {
                return Err("CreateSRV(OutPixels) failed".to_string());
            }

            let aux_cap = new_cap * 2;
            let aux_buf_desc = D3d11BufferDesc {
                byte_width: (aux_cap * 4) as u32,
                usage: D3D11_USAGE_DEFAULT,
                bind_flags: D3D11_BIND_UNORDERED_ACCESS | D3D11_BIND_SHADER_RESOURCE,
                cpu_access_flags: 0,
                misc_flags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED,
                structure_byte_stride: 4,
            };
            let aux_uav_desc = D3d11UnorderedAccessViewDesc {
                format: DXGI_FORMAT_UNKNOWN,
                view_dimension: D3D11_UAV_DIMENSION_BUFFER,
                buffer: D3d11BufferUav {
                    first_element: 0,
                    num_elements: aux_cap as u32,
                    flags: 0,
                },
            };
            let aux_srv_desc = D3d11ShaderResourceViewDesc {
                format: DXGI_FORMAT_UNKNOWN,
                view_dimension: D3D11_SRV_DIMENSION_BUFFER,
                first_element: 0,
                num_elements: aux_cap as u32,
                pad0: 0,
                pad1: 0,
            };
            let hr_aux = create_buf(self.device, &aux_buf_desc, ptr::null(), &mut self.gpu_aux_buf);
            if hr_aux < 0 || self.gpu_aux_buf.is_null() {
                return Err(format!("CreateBuffer(AuxPixels) failed: 0x{:08x}", hr_aux as u32));
            }
            if create_uav(self.device, self.gpu_aux_buf, &aux_uav_desc, &mut self.gpu_aux_uav) < 0
                || self.gpu_aux_uav.is_null()
            {
                return Err("CreateUAV(AuxPixels) failed".to_string());
            }
            if create_srv(self.device, self.gpu_aux_buf, &aux_srv_desc, &mut self.gpu_aux_srv) < 0
                || self.gpu_aux_srv.is_null()
            {
                return Err("CreateSRV(AuxPixels) failed".to_string());
            }

            let stg_desc = D3d11BufferDesc {
                byte_width: byte_w,
                usage: D3D11_USAGE_STAGING,
                bind_flags: 0,
                cpu_access_flags: D3D11_CPU_ACCESS_READ,
                misc_flags: 0,
                structure_byte_stride: 0,
            };
            for slot in 0..2 {
                let hr_s = create_buf(self.device, &stg_desc, ptr::null(), &mut self.stg_buf[slot]);
                if hr_s < 0 || self.stg_buf[slot].is_null() {
                    return Err(format!(
                        "CreateBuffer(STAGING[{}]) failed: 0x{:08x}",
                        slot, hr_s as u32
                    ));
                }
            }

            self.alloc_pixels = new_cap;
            Ok(())
        }
    }

    fn ensure_cell_buffers(&mut self, needed_cells: usize) -> Result<(), String> {
        let cap = needed_cells.max(1024);
        if cap <= self.alloc_cells
            && !self.gpu_cell_buf[0].is_null()
            && !self.gpu_cell_buf[1].is_null()
            && !self.gpu_cell_uav[0].is_null()
            && !self.gpu_cell_uav[1].is_null()
            && !self.gpu_cell_srv[0].is_null()
            && !self.gpu_cell_srv[1].is_null()
            && !self.cell_stg_buf[0].is_null()
            && !self.cell_stg_buf[1].is_null()
        {
            return Ok(());
        }

        let new_cap = cap.next_power_of_two().max(8192);
        let byte_w = (new_cap * 16) as u32;

        unsafe {
            for slot in 0..2 {
                com_release(&mut self.cell_stg_buf[slot]);
                com_release(&mut self.gpu_cell_srv[slot]);
                com_release(&mut self.gpu_cell_uav[slot]);
                com_release(&mut self.gpu_cell_buf[slot]);
            }

            let create_buf: DevCreateBufferFn = std::mem::transmute(vtable_slot(self.device, 3));
            let create_srv: DevCreateSrvFn = std::mem::transmute(vtable_slot(self.device, 7));
            let create_uav: DevCreateUavFn = std::mem::transmute(vtable_slot(self.device, 8));
            let update_sub: CtxUpdateSubresourceFn =
                std::mem::transmute(vtable_slot(self.context, 48));

            let cell_desc = D3d11BufferDesc {
                byte_width: byte_w,
                usage: D3D11_USAGE_DEFAULT,
                bind_flags: D3D11_BIND_UNORDERED_ACCESS | D3D11_BIND_SHADER_RESOURCE,
                cpu_access_flags: 0,
                misc_flags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED,
                structure_byte_stride: 16,
            };
            let uav_desc = D3d11UnorderedAccessViewDesc {
                format: DXGI_FORMAT_UNKNOWN,
                view_dimension: D3D11_UAV_DIMENSION_BUFFER,
                buffer: D3d11BufferUav {
                    first_element: 0,
                    num_elements: new_cap as u32,
                    flags: 0,
                },
            };
            let srv_desc = D3d11ShaderResourceViewDesc {
                format: DXGI_FORMAT_UNKNOWN,
                view_dimension: D3D11_SRV_DIMENSION_BUFFER,
                first_element: 0,
                num_elements: new_cap as u32,
                pad0: 0,
                pad1: 0,
            };
            let stg_desc = D3d11BufferDesc {
                byte_width: byte_w,
                usage: D3D11_USAGE_STAGING,
                bind_flags: 0,
                cpu_access_flags: D3D11_CPU_ACCESS_READ,
                misc_flags: 0,
                structure_byte_stride: 0,
            };

            let zero_init = vec![0u8; new_cap * 16];
            for slot in 0..2 {
                if create_buf(
                    self.device,
                    &cell_desc,
                    ptr::null(),
                    &mut self.gpu_cell_buf[slot],
                ) < 0
                    || self.gpu_cell_buf[slot].is_null()
                {
                    return Err("CreateBuffer(GpuCellBuf) failed".to_string());
                }
                update_sub(
                    self.context,
                    self.gpu_cell_buf[slot],
                    0,
                    ptr::null(),
                    zero_init.as_ptr() as *const c_void,
                    0,
                    0,
                );
                if create_uav(
                    self.device,
                    self.gpu_cell_buf[slot],
                    &uav_desc,
                    &mut self.gpu_cell_uav[slot],
                ) < 0
                    || self.gpu_cell_uav[slot].is_null()
                {
                    return Err("CreateUAV(GpuCellBuf) failed".to_string());
                }
                if create_srv(
                    self.device,
                    self.gpu_cell_buf[slot],
                    &srv_desc,
                    &mut self.gpu_cell_srv[slot],
                ) < 0
                    || self.gpu_cell_srv[slot].is_null()
                {
                    return Err("CreateSRV(GpuCellBuf) failed".to_string());
                }
                if create_buf(
                    self.device,
                    &stg_desc,
                    ptr::null(),
                    &mut self.cell_stg_buf[slot],
                ) < 0
                    || self.cell_stg_buf[slot].is_null()
                {
                    return Err("CreateBuffer(CellStaging) failed".to_string());
                }
            }

            self.alloc_cells = new_cap;
            self.cell_hist_parity = 0;
            self.cell_hist_valid = false;
            Ok(())
        }
    }

    #[inline]
    unsafe fn submit_pass1_raymarch(
        &mut self,
        cs_a: *mut c_void,
        cb_a: &GpuSceneUniforms,
        blend_b: Option<&GpuTransitionDispatch>,
        width: usize,
        height: usize,
    ) {
        let update_sub: CtxUpdateSubresourceFn = std::mem::transmute(vtable_slot(self.context, 48));
        let set_srvs: CtxCsSetSrvsFn = std::mem::transmute(vtable_slot(self.context, 67));
        let set_uav: CtxCsSetUavsFn = std::mem::transmute(vtable_slot(self.context, 68));
        let set_cs: CtxCsSetShaderFn = std::mem::transmute(vtable_slot(self.context, 69));
        let set_cb: CtxCsSetConstantBuffersFn = std::mem::transmute(vtable_slot(self.context, 71));
        let dispatch: CtxDispatchFn = std::mem::transmute(vtable_slot(self.context, 41));

        let null_srvs: [*mut c_void; 3] = [ptr::null_mut(), ptr::null_mut(), ptr::null_mut()];
        let null_uav: [*mut c_void; 1] = [ptr::null_mut()];
        set_srvs(self.context, 0, 3, null_srvs.as_ptr());
        set_uav(self.context, 0, 1, null_uav.as_ptr(), ptr::null());

        let gx = ((width as u32) + 15) / 16;
        let gy = ((height as u32) + 15) / 16;

        // Pass 1A: Primary Shot -> gpu_out_uav
        update_sub(
            self.context,
            self.cbuffer,
            0,
            ptr::null(),
            cb_a as *const GpuSceneUniforms as *const c_void,
            0,
            0,
        );
        let cbs_scene = [self.cbuffer];
        let uav_main = [self.gpu_out_uav];
        set_cb(self.context, 0, 1, cbs_scene.as_ptr());
        set_uav(self.context, 0, 1, uav_main.as_ptr(), ptr::null());
        set_cs(self.context, cs_a, ptr::null(), 0);
        dispatch(self.context, gx, gy, 1);
        set_uav(self.context, 0, 1, null_uav.as_ptr(), ptr::null());

        // Optional Pass 1B: Multi-Mode Storyboard Transition (`Crossfade`, `VortexPortal`, `LaserWipe`, `FlashCut`) 100% in VRAM!
        if let Some(tr) = blend_b {
            if !self.blend_cs.is_null() && tr.wb_q8 > 0 {
                update_sub(
                    self.context,
                    self.cbuffer,
                    0,
                    ptr::null(),
                    &tr.cb_b as *const GpuSceneUniforms as *const c_void,
                    0,
                    0,
                );
                let uav_aux = [self.gpu_aux_uav];
                set_cb(self.context, 0, 1, cbs_scene.as_ptr());
                set_uav(self.context, 0, 1, uav_aux.as_ptr(), ptr::null());
                set_cs(self.context, tr.cs_b, ptr::null(), 0);
                dispatch(self.context, gx, gy, 1);
                set_uav(self.context, 0, 1, null_uav.as_ptr(), ptr::null());

                let n_px = (width * height) as u32;
                let b_cb = GpuBlendUniforms {
                    b_info: [
                        width.max(1) as u32,
                        height.max(1) as u32,
                        tr.wb_q8.min(256),
                        tr.subpixel_mode_id,
                    ],
                    b_col: [
                        tr.accent_srgb[0] as u32,
                        tr.accent_srgb[1] as u32,
                        tr.accent_srgb[2] as u32,
                        0,
                    ],
                };
                update_sub(
                    self.context,
                    self.blend_cbuffer,
                    0,
                    ptr::null(),
                    &b_cb as *const GpuBlendUniforms as *const c_void,
                    0,
                    0,
                );
                let cbs_blend = [self.blend_cbuffer];
                let srv_aux = [self.gpu_aux_srv];
                set_cb(self.context, 0, 1, cbs_blend.as_ptr());
                set_srvs(self.context, 0, 1, srv_aux.as_ptr());
                set_uav(self.context, 0, 1, uav_main.as_ptr(), ptr::null());
                set_cs(self.context, self.blend_cs, ptr::null(), 0);
                dispatch(self.context, (n_px + 255) / 256, 1, 1);
                set_uav(self.context, 0, 1, null_uav.as_ptr(), ptr::null());
                set_srvs(self.context, 0, 1, null_srvs.as_ptr());
            }
        }

        // Optional Pass 1C + 1D: In-VRAM Separable Anamorphic + Dual-Kawase HDR Halo Bloom!
        let bloom_on = cb_a.u[13][3] > 0.5
            || blend_b.map(|tr| tr.wb_q8 > 0 && tr.cb_b.u[13][3] > 0.5).unwrap_or(false);
        if bloom_on && !self.bloom_h_cs.is_null() && !self.bloom_v_cs.is_null() {
            let bl_cb = GpuBloomUniforms::for_dimensions(width, height);
            update_sub(
                self.context,
                self.bloom_cbuffer,
                0,
                ptr::null(),
                &bl_cb as *const GpuBloomUniforms as *const c_void,
                0,
                0,
            );
            let cbs_bl = [self.bloom_cbuffer];
            let srv_main = [self.gpu_out_srv];
            let uav_aux = [self.gpu_aux_uav];
            let srv_aux = [self.gpu_aux_srv];

            // Pass 1C: Horizontal 9-Tap Anamorphic Gather (gpu_out_srv -> gpu_aux_uav)
            set_cb(self.context, 0, 1, cbs_bl.as_ptr());
            set_srvs(self.context, 0, 1, srv_main.as_ptr());
            set_uav(self.context, 0, 1, uav_aux.as_ptr(), ptr::null());
            set_cs(self.context, self.bloom_h_cs, ptr::null(), 0);
            dispatch(self.context, gx, gy, 1);
            set_uav(self.context, 0, 1, null_uav.as_ptr(), ptr::null());
            set_srvs(self.context, 0, 1, null_srvs.as_ptr());

            // Pass 1D: Vertical 7-Tap Dual-Kawase Halo Composite (gpu_aux_srv -> gpu_out_uav)
            set_srvs(self.context, 0, 1, srv_aux.as_ptr());
            set_uav(self.context, 0, 1, uav_main.as_ptr(), ptr::null());
            set_cs(self.context, self.bloom_v_cs, ptr::null(), 0);
            dispatch(self.context, gx, gy, 1);
            set_uav(self.context, 0, 1, null_uav.as_ptr(), ptr::null());
            set_srvs(self.context, 0, 1, null_srvs.as_ptr());
        }
    }

    #[inline]
    unsafe fn submit_dispatch_to_staging(
        &mut self,
        cs_shader: *mut c_void,
        cb: &GpuSceneUniforms,
        width: usize,
        height: usize,
        stg_slot: usize,
    ) {
        self.submit_pass1_raymarch(cs_shader, cb, None, width, height);
        let copy_res: CtxCopyResourceFn = std::mem::transmute(vtable_slot(self.context, 47));
        copy_res(self.context, self.stg_buf[stg_slot & 1], self.gpu_out_buf);
    }

    #[inline]
    unsafe fn submit_full_pass1_and_pass2_to_cell_staging(
        &mut self,
        cs_a: *mut c_void,
        cb_a: &GpuSceneUniforms,
        blend_b: Option<&GpuTransitionDispatch>,
        cols: usize,
        rows: usize,
        params: &RenderParams,
        allow_temporal: bool,
        stg_slot: usize,
    ) {
        let sw = cols * 8;
        let sh = rows * 16;
        self.submit_pass1_raymarch(cs_a, cb_a, blend_b, sw, sh);

        let update_sub: CtxUpdateSubresourceFn = std::mem::transmute(vtable_slot(self.context, 48));
        let set_srvs: CtxCsSetSrvsFn = std::mem::transmute(vtable_slot(self.context, 67));
        let set_uav: CtxCsSetUavsFn = std::mem::transmute(vtable_slot(self.context, 68));
        let set_cs: CtxCsSetShaderFn = std::mem::transmute(vtable_slot(self.context, 69));
        let set_cb: CtxCsSetConstantBuffersFn = std::mem::transmute(vtable_slot(self.context, 71));
        let dispatch: CtxDispatchFn = std::mem::transmute(vtable_slot(self.context, 41));
        let copy_res: CtxCopyResourceFn = std::mem::transmute(vtable_slot(self.context, 47));

        let mode_id = params.mode.mode_id();
        let cfg_tuple = (cols, rows, mode_id);
        let use_temp = allow_temporal
            && params.temporal_hysteresis
            && self.cell_hist_valid
            && self.last_quant_cfg == cfg_tuple;

        let q_cb = GpuQuantizeUniforms::from_params(cols, rows, params, use_temp);
        update_sub(
            self.context,
            self.quant_cbuffer,
            0,
            ptr::null(),
            &q_cb as *const GpuQuantizeUniforms as *const c_void,
            0,
            0,
        );

        let cur_p = self.cell_hist_parity & 1;
        let prev_p = 1 - cur_p;

        let cbs_q = [self.quant_cbuffer];
        let srvs_q = [self.gpu_out_srv, self.atlas_srv, self.gpu_cell_srv[prev_p]];
        let uav_q = [self.gpu_cell_uav[cur_p]];
        let null_srvs: [*mut c_void; 3] = [ptr::null_mut(), ptr::null_mut(), ptr::null_mut()];
        let null_uav: [*mut c_void; 1] = [ptr::null_mut()];

        set_cb(self.context, 0, 1, cbs_q.as_ptr());
        set_srvs(self.context, 0, 3, srvs_q.as_ptr());
        set_uav(self.context, 0, 1, uav_q.as_ptr(), ptr::null());
        set_cs(self.context, self.quantize_cs, ptr::null(), 0);

        let gx = ((cols as u32) + 15) / 16;
        let gy = ((rows as u32) + 7) / 8;
        dispatch(self.context, gx, gy, 1);

        // Unbind UAV & SRVs cleanly before CopyResource & parity flip!
        set_uav(self.context, 0, 1, null_uav.as_ptr(), ptr::null());
        set_srvs(self.context, 0, 3, null_srvs.as_ptr());

        copy_res(
            self.context,
            self.cell_stg_buf[stg_slot & 1],
            self.gpu_cell_buf[cur_p],
        );

        self.cell_hist_parity = prev_p;
        self.cell_hist_valid = params.temporal_hysteresis;
        self.last_quant_cfg = cfg_tuple;
    }

    #[inline]
    unsafe fn readback_cell_staging_to_slice(
        &mut self,
        stg_slot: usize,
        cell_count: usize,
        out_cells: &mut [GlyphCell],
    ) -> Result<(), String> {
        let map_fn: CtxMapFn = std::mem::transmute(vtable_slot(self.context, 14));
        let unmap_fn: CtxUnmapFn = std::mem::transmute(vtable_slot(self.context, 15));
        let stg = self.cell_stg_buf[stg_slot & 1];
        let mut mapped = D3d11MappedSubresource {
            p_data: ptr::null_mut(),
            row_pitch: 0,
            depth_pitch: 0,
        };
        let hr = map_fn(self.context, stg, 0, D3D11_MAP_READ, 0, &mut mapped);
        if hr < 0 || mapped.p_data.is_null() {
            return Err(format!(
                "ID3D11DeviceContext::Map(CellStaging) failed: 0x{:08x}",
                hr as u32
            ));
        }
        let src_u4 = std::slice::from_raw_parts(mapped.p_data as *const [u32; 4], cell_count);
        for i in 0..cell_count {
            let (cell, _) = unpack_glyph_cell_u32x4(src_u4[i]);
            out_cells[i] = cell;
        }
        unmap_fn(self.context, stg, 0);
        Ok(())
    }

    #[inline]
    unsafe fn readback_staging_to_rgb(
        &mut self,
        stg_slot: usize,
        pixel_count: usize,
        out_rgb: &mut [u8],
    ) -> Result<(), String> {
        let map_fn: CtxMapFn = std::mem::transmute(vtable_slot(self.context, 14));
        let unmap_fn: CtxUnmapFn = std::mem::transmute(vtable_slot(self.context, 15));
        let stg = self.stg_buf[stg_slot & 1];
        let mut mapped = D3d11MappedSubresource {
            p_data: ptr::null_mut(),
            row_pitch: 0,
            depth_pitch: 0,
        };
        let hr = map_fn(self.context, stg, 0, D3D11_MAP_READ, 0, &mut mapped);
        if hr < 0 || mapped.p_data.is_null() {
            return Err(format!("ID3D11DeviceContext::Map failed: 0x{:08x}", hr as u32));
        }

        let src_u32 = std::slice::from_raw_parts(mapped.p_data as *const u32, pixel_count);
        let dst = &mut out_rgb[..pixel_count * 3];
        for i in 0..pixel_count {
            let p = src_u32[i];
            let o = i * 3;
            dst[o] = (p & 0xFF) as u8;
            dst[o + 1] = ((p >> 8) & 0xFF) as u8;
            dst[o + 2] = ((p >> 16) & 0xFF) as u8;
        }
        unmap_fn(self.context, stg, 0);
        Ok(())
    }

    fn prewarm_storyboard_shaders(&mut self, board: &PromptStoryboard) -> Result<(), String> {
        for sh_spec in &board.shots {
            let _ = self.get_or_compile_shader(sh_spec.archetype, sh_spec.secondary_archetype)?;
        }
        for idx in 0..board.shots.len().saturating_sub(1) {
            if board.resolve_pair_transition(idx) == ShotTransitionMode::SdfMorph {
                let _ = self.get_or_compile_shader(
                    board.shots[idx].archetype,
                    Some(board.shots[idx + 1].archetype),
                )?;
            }
        }
        Ok(())
    }

    fn resolve_shot_dispatches(
        &mut self,
        board: &PromptStoryboard,
        time_sec: f32,
        progress_0_to_1: f32,
        width: usize,
        height: usize,
    ) -> Result<(*mut c_void, GpuSceneUniforms, Option<GpuTransitionDispatch>), String> {
        match board.evaluate_frame(time_sec, progress_0_to_1) {
            StoryboardFramePlan::Single(sp) => {
                let cs = self.get_or_compile_shader(sp.archetype, sp.secondary_archetype)?;
                let cb = GpuSceneUniforms::from_spec(&sp, time_sec, width, height);
                Ok((cs, cb, None))
            }
            StoryboardFramePlan::SdfMorph { morphed_spec, .. } => {
                let cs = self.get_or_compile_shader(
                    morphed_spec.archetype,
                    morphed_spec.morph_target,
                )?;
                let cb = GpuSceneUniforms::from_spec(&morphed_spec, time_sec, width, height);
                Ok((cs, cb, None))
            }
            StoryboardFramePlan::SubpixelTransition {
                shot_a,
                shot_b,
                mode,
                weight_b_q8,
                accent_srgb,
                ..
            } => {
                let cs_a = self.get_or_compile_shader(shot_a.archetype, shot_a.secondary_archetype)?;
                let cb_a = GpuSceneUniforms::from_spec(&shot_a, time_sec, width, height);
                let cs_b = self.get_or_compile_shader(shot_b.archetype, shot_b.secondary_archetype)?;
                let cb_b = GpuSceneUniforms::from_spec(&shot_b, time_sec, width, height);
                Ok((
                    cs_a,
                    cb_a,
                    Some(GpuTransitionDispatch {
                        cs_b,
                        cb_b,
                        wb_q8: weight_b_q8,
                        subpixel_mode_id: mode.gpu_subpixel_mode_id(),
                        accent_srgb,
                    }),
                ))
            }
        }
    }

    /// Full 2-Pass GPU Single-Frame Synthesis + Subpixel-to-Cell Quantization (`32x` smaller PCIe DMA!).
    pub fn render_storyboard_cells_gpu(
        &mut self,
        board: &PromptStoryboard,
        time_sec: f32,
        progress_0_to_1: f32,
        cols: usize,
        rows: usize,
        params: &RenderParams,
        reset_history: bool,
        out_cells: &mut [GlyphCell],
    ) -> Result<(), String> {
        if !self.status.pass2_quantizer_ready || self.quantize_cs.is_null() {
            return Err("Pass-2 GPU glyph quantizer not initialized".to_string());
        }
        let n_cells = cols * rows;
        assert!(out_cells.len() >= n_cells);
        let sw = cols * 8;
        let sh = rows * 16;
        self.ensure_pixel_buffers(sw * sh)?;
        self.ensure_cell_buffers(n_cells)?;
        if reset_history {
            self.cell_hist_valid = false;
        }

        let (cs_a, cb_a, opt_b) =
            self.resolve_shot_dispatches(board, time_sec, progress_0_to_1, sw, sh)?;
        unsafe {
            self.submit_full_pass1_and_pass2_to_cell_staging(
                cs_a,
                &cb_a,
                opt_b.as_ref(),
                cols,
                rows,
                params,
                !reset_history,
                0,
            );
            self.readback_cell_staging_to_slice(0, n_cells, &mut out_cells[..n_cells])?;
        }
        Ok(())
    }

    /// Full 2-Slot Asynchronous GPU Pass 1 (+ VRAM Crossfade) + Pass 2 `CSQuantizeCells` Sequence Pipeline!
    /// Overlaps Frame `f` GPU raymarch + quantization in VRAM with Frame `f - 1` `16 B/cell` PCIe readback
    /// & multi-core APNG/AVI compression (`32.0x` less PCIe traffic than raw pixel readback!).
    pub fn render_storyboard_cells_sequence_pingpong<F>(
        &mut self,
        board: &PromptStoryboard,
        cols: usize,
        rows: usize,
        n_frames: usize,
        fps: u32,
        params: &RenderParams,
        mut on_cells_ready: F,
    ) -> Result<(), String>
    where
        F: FnMut(usize, &[GlyphCell]),
    {
        if n_frames == 0 {
            return Ok(());
        }
        if !self.status.pass2_quantizer_ready || self.quantize_cs.is_null() {
            return Err("Pass-2 GPU glyph quantizer not initialized".to_string());
        }
        let n_cells = cols * rows;
        let sw = cols * 8;
        let sh = rows * 16;
        self.ensure_pixel_buffers(sw * sh)?;
        self.ensure_cell_buffers(n_cells)?;
        self.prewarm_storyboard_shaders(board)?;
        self.cell_hist_valid = false;

        let fps_f = fps.max(1) as f32;
        let denom_f = n_frames.max(1) as f32;
        let mut unpack_cells = vec![GlyphCell::default(); n_cells];

        unsafe {
            let (cs0, cb0, opt_b0) = self.resolve_shot_dispatches(board, 0.0, 0.0, sw, sh)?;
            self.submit_full_pass1_and_pass2_to_cell_staging(
                cs0,
                &cb0,
                opt_b0.as_ref(),
                cols,
                rows,
                params,
                false,
                0,
            );

            for f in 1..n_frames {
                let tf = (f as f32) / fps_f;
                let prog = (f as f32) / denom_f;
                let (csf, cbf, opt_bf) = self.resolve_shot_dispatches(board, tf, prog, sw, sh)?;
                let blendf = opt_bf.as_ref();
                // Enqueue Frame f Pass 1 + Pass 2 on RTX 3050 BEFORE mapping Frame f - 1 cells!
                self.submit_full_pass1_and_pass2_to_cell_staging(
                    csf,
                    &cbf,
                    blendf,
                    cols,
                    rows,
                    params,
                    true,
                    f & 1,
                );
                self.readback_cell_staging_to_slice((f - 1) & 1, n_cells, &mut unpack_cells)?;
                on_cells_ready(f - 1, &unpack_cells);
            }

            self.readback_cell_staging_to_slice((n_frames - 1) & 1, n_cells, &mut unpack_cells)?;
            on_cells_ready(n_frames - 1, &unpack_cells);
        }
        Ok(())
    }

    pub fn render_spec_frame_gpu(
        &mut self,
        spec: &PromptSceneSpec,
        time_sec: f32,
        width: usize,
        height: usize,
        out_rgb: &mut [u8],
    ) -> Result<(), String> {
        let n_px = width * height;
        assert!(out_rgb.len() >= n_px * 3);
        self.ensure_pixel_buffers(n_px)?;
        let cs = self.get_or_compile_shader(spec.archetype, spec.secondary_archetype)?;
        let cb = GpuSceneUniforms::from_spec(spec, time_sec, width, height);
        unsafe {
            self.submit_dispatch_to_staging(cs, &cb, width, height, 0);
            self.readback_staging_to_rgb(0, n_px, out_rgb)?;
        }
        Ok(())
    }

    pub fn render_storyboard_frame_gpu(
        &mut self,
        board: &PromptStoryboard,
        time_sec: f32,
        progress_0_to_1: f32,
        width: usize,
        height: usize,
        out_rgb: &mut [u8],
    ) -> Result<(), String> {
        let n_px = width * height;
        assert!(out_rgb.len() >= n_px * 3);
        self.ensure_pixel_buffers(n_px)?;
        let (cs_a, cb_a, opt_b) =
            self.resolve_shot_dispatches(board, time_sec, progress_0_to_1, width, height)?;
        unsafe {
            if opt_b.is_some() && !self.blend_cs.is_null() {
                self.submit_pass1_raymarch(cs_a, &cb_a, opt_b.as_ref(), width, height);
                let copy_res: CtxCopyResourceFn =
                    std::mem::transmute(vtable_slot(self.context, 47));
                copy_res(self.context, self.stg_buf[0], self.gpu_out_buf);
                self.readback_staging_to_rgb(0, n_px, out_rgb)?;
                return Ok(());
            }
            self.submit_dispatch_to_staging(cs_a, &cb_a, width, height, 0);
            self.readback_staging_to_rgb(0, n_px, out_rgb)?;
        }
        Ok(())
    }

    /// Tier-1 Hybrid 2-Slot Asynchronous GPU Pass-1 + CPU Pass-2 Ping-Pong Pipeline:
    pub fn render_storyboard_sequence_pingpong<F>(
        &mut self,
        board: &PromptStoryboard,
        width: usize,
        height: usize,
        n_frames: usize,
        fps: u32,
        mut on_frame_ready: F,
    ) -> Result<(), String>
    where
        F: FnMut(usize, &[u8]),
    {
        if n_frames == 0 {
            return Ok(());
        }
        let n_px = width * height;
        self.ensure_pixel_buffers(n_px)?;
        self.prewarm_storyboard_shaders(board)?;
        let fps_f = fps.max(1) as f32;
        let denom_f = n_frames.max(1) as f32;
        let mut unpack_buf = vec![0u8; n_px * 3];

        unsafe {
            let copy_res: CtxCopyResourceFn = std::mem::transmute(vtable_slot(self.context, 47));
            let (cs0, cb0, opt_b0) = self.resolve_shot_dispatches(board, 0.0, 0.0, width, height)?;
            self.submit_pass1_raymarch(cs0, &cb0, opt_b0.as_ref(), width, height);
            copy_res(self.context, self.stg_buf[0], self.gpu_out_buf);

            for f in 1..n_frames {
                let tf = (f as f32) / fps_f;
                let prog = (f as f32) / denom_f;
                let (csf, cbf, opt_bf) =
                    self.resolve_shot_dispatches(board, tf, prog, width, height)?;
                let bf = opt_bf.as_ref();
                self.submit_pass1_raymarch(csf, &cbf, bf, width, height);
                copy_res(self.context, self.stg_buf[f & 1], self.gpu_out_buf);
                self.readback_staging_to_rgb((f - 1) & 1, n_px, &mut unpack_buf)?;
                on_frame_ready(f - 1, &unpack_buf);
            }

            self.readback_staging_to_rgb((n_frames - 1) & 1, n_px, &mut unpack_buf)?;
            on_frame_ready(n_frames - 1, &unpack_buf);
        }
        Ok(())
    }
}

// -----------------------------------------------------------------------------
// Global Lazy Singleton Hybrid Compute Router
// -----------------------------------------------------------------------------
struct GlobalGpuHolder {
    engine: Mutex<Option<DirectComputeHybridEngine>>,
    status: GpuDeviceStatus,
}

fn global_gpu() -> &'static GlobalGpuHolder {
    static INIT: Once = Once::new();
    static mut HOLDER: *const GlobalGpuHolder = ptr::null();
    unsafe {
        INIT.call_once(|| {
            let holder = match DirectComputeHybridEngine::try_initialize() {
                Ok(eng) => {
                    let st = eng.status.clone();
                    GlobalGpuHolder {
                        engine: Mutex::new(Some(eng)),
                        status: st,
                    }
                }
                Err(st) => GlobalGpuHolder {
                    engine: Mutex::new(None),
                    status: st,
                },
            };
            HOLDER = Box::into_raw(Box::new(holder));
        });
        &*HOLDER
    }
}

pub fn query_gpu_status() -> GpuDeviceStatus {
    let holder = global_gpu();
    if let Ok(guard) = holder.engine.lock() {
        if let Some(ref eng) = *guard {
            return eng.status.clone();
        }
    }
    holder.status.clone()
}

/// Attempts Full 2-Pass GPU Raymarch + Subpixel-to-Cell Glyph Quantization (`32x` PCIe reduction).
pub fn try_render_storyboard_cells_gpu(
    board: &PromptStoryboard,
    time_sec: f32,
    progress_0_to_1: f32,
    cols: usize,
    rows: usize,
    params: &RenderParams,
    reset_history: bool,
    backend: ComputeBackendMode,
    out_cells: &mut [GlyphCell],
) -> bool {
    if !backend.allows_gpu_pass2() {
        return false;
    }
    let holder = global_gpu();
    if !holder.status.available {
        return false;
    }
    if let Ok(mut guard) = holder.engine.lock() {
        if let Some(ref mut eng) = *guard {
            if eng
                .render_storyboard_cells_gpu(
                    board,
                    time_sec,
                    progress_0_to_1,
                    cols,
                    rows,
                    params,
                    reset_history,
                    out_cells,
                )
                .is_ok()
            {
                return true;
            }
        }
    }
    false
}

/// Attempts Full 2-Slot Ping-Pong GPU Pass-1 + Pass-2 Cell Sequence Rendering.
pub fn try_render_sequence_gpu_cells_pingpong<F>(
    board: &PromptStoryboard,
    cols: usize,
    rows: usize,
    n_frames: usize,
    fps: u32,
    params: &RenderParams,
    backend: ComputeBackendMode,
    on_cells_ready: F,
) -> bool
where
    F: FnMut(usize, &[GlyphCell]),
{
    if !backend.allows_gpu_pass2() {
        return false;
    }
    let holder = global_gpu();
    if !holder.status.available {
        return false;
    }
    if let Ok(mut guard) = holder.engine.lock() {
        if let Some(ref mut eng) = *guard {
            if eng
                .render_storyboard_cells_sequence_pingpong(
                    board,
                    cols,
                    rows,
                    n_frames,
                    fps,
                    params,
                    on_cells_ready,
                )
                .is_ok()
            {
                return true;
            }
        }
    }
    false
}

pub fn synthesize_storyboard_hybrid(
    board: &PromptStoryboard,
    time_sec: f32,
    progress_0_to_1: f32,
    width: usize,
    height: usize,
    out_rgb: &mut [u8],
    worker_threads: usize,
    backend: ComputeBackendMode,
) -> bool {
    if backend.allows_gpu_pass1() {
        let holder = global_gpu();
        if holder.status.available {
            if let Ok(mut guard) = holder.engine.lock() {
                if let Some(ref mut eng) = *guard {
                    if eng
                        .render_storyboard_frame_gpu(
                            board,
                            time_sec,
                            progress_0_to_1,
                            width,
                            height,
                            out_rgb,
                        )
                        .is_ok()
                    {
                        return true;
                    }
                }
            }
        }
    }
    synthesize_storyboard_rgb(
        board,
        time_sec,
        progress_0_to_1,
        width,
        height,
        out_rgb,
        worker_threads,
    );
    false
}

pub fn try_render_sequence_gpu_pingpong<F>(
    board: &PromptStoryboard,
    width: usize,
    height: usize,
    n_frames: usize,
    fps: u32,
    backend: ComputeBackendMode,
    on_frame_ready: F,
) -> bool
where
    F: FnMut(usize, &[u8]),
{
    if !backend.allows_gpu_pass1() {
        return false;
    }
    let holder = global_gpu();
    if !holder.status.available {
        return false;
    }
    if let Ok(mut guard) = holder.engine.lock() {
        if let Some(ref mut eng) = *guard {
            if eng
                .render_storyboard_sequence_pingpong(
                    board,
                    width,
                    height,
                    n_frames,
                    fps,
                    on_frame_ready,
                )
                .is_ok()
            {
                return true;
            }
        }
    }
    false
}

// -----------------------------------------------------------------------------
// Pass-1B VRAM Subpixel Crossfade & Pass-2 Subpixel-to-Cell Glyph Quantizer HLSL
// -----------------------------------------------------------------------------
pub fn build_blend_subpixels_hlsl() -> &'static str {
    BLEND_SUBPIXELS_HLSL
}

pub fn build_bloom_horiz_hlsl() -> &'static str {
    BLOOM_HORIZ_HLSL
}

pub fn build_bloom_vert_hlsl() -> &'static str {
    BLOOM_VERT_HLSL
}

pub fn build_quantize_cells_hlsl() -> &'static str {
    QUANTIZE_CELLS_HLSL
}

const BLEND_SUBPIXELS_HLSL: &str = r#"
cbuffer BlendCB : register(b0) {
    uint4 BInfo;
    uint4 BCol;
};

StructuredBuffer<uint> AuxPixels : register(t0);
RWStructuredBuffer<uint> MainPixels : register(u0);

uint isqrt32(uint n) {
    if (n == 0u) return 0u;
    uint x = n;
    uint y = (x + 1u) >> 1;
    [loop]
    for (int k = 0; k < 14; ++k) {
        if (y >= x) break;
        x = y;
        y = (x + n / x) >> 1;
    }
    return x;
}

[numthreads(256, 1, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID) {
    uint w = max(BInfo.x, 1u);
    uint h = max(BInfo.y, 1u);
    uint n_px = w * h;
    uint i = dtid.x;
    if (i >= n_px) return;

    uint wb = min(BInfo.z, 256u);
    uint mode_id = BInfo.w;
    uint y = i / w;
    uint x = i - y * w;
    int w_i = (int)w;
    int h_i = (int)h;
    int ux = (((int)(x * 2u + 1u) - w_i) * 1024) / h_i;
    int uy = ((h_i - (int)(y * 2u + 1u)) * 1024) / h_i;

    uint w_b = wb;
    uint ring_q8 = 0u;
    if (mode_id == 1u) {
        int r_q10 = (int)isqrt32((uint)(ux * ux + uy * uy));
        int p_rad = ((int)wb * 2320) >> 8;
        int dr = r_q10 - p_rad;
        w_b = (dr <= -112) ? 256u : ((dr >= 112) ? 0u : (uint)(((112 - dr) * 256) / 224));
        uint ad = (uint)abs(dr);
        uint edge_env = min(wb * 4u, min((256u - wb) * 4u, 256u));
        uint r_raw = (ad < 96u) ? (((96u - ad) * 256u) / 96u) : 0u;
        ring_q8 = (r_raw * edge_env) >> 8;
    } else if (mode_id == 2u) {
        int proj = (ux * 180 + uy * 96) >> 8;
        int sweep = -1820 + (((int)wb * 3640) >> 8);
        int dp = proj - sweep;
        w_b = (dp <= -96) ? 256u : ((dp >= 96) ? 0u : (uint)(((96 - dp) * 256) / 192));
        uint ad = (uint)abs(dp);
        uint edge_env = min(wb * 4u, min((256u - wb) * 4u, 256u));
        uint b_raw = (ad < 72u) ? (((72u - ad) * 256u) / 72u) : 0u;
        ring_q8 = (b_raw * edge_env) >> 8;
    } else if (mode_id == 3u) {
        w_b = (wb >= 128u) ? 256u : 0u;
        uint d_mid = (wb >= 128u) ? (wb - 128u) : (128u - wb);
        uint lin_f = (d_mid < 128u) ? ((128u - d_mid) * 2u) : 0u;
        ring_q8 = (lin_f * lin_f) >> 8;
    }

    uint w_a = 256u - w_b;
    uint pa = MainPixels[i];
    uint pb = AuxPixels[i];
    uint ra = pa & 0xFFu;
    uint ga = (pa >> 8) & 0xFFu;
    uint ba = (pa >> 16) & 0xFFu;
    uint ha = (pa >> 24) & 0x7Fu;
    uint rb = pb & 0xFFu;
    uint gb = (pb >> 8) & 0xFFu;
    uint bb = (pb >> 16) & 0xFFu;
    uint hb = (pb >> 24) & 0x7Fu;

    uint ro = (ra * w_a + rb * w_b) >> 8;
    uint go = (ga * w_a + gb * w_b) >> 8;
    uint bo = (ba * w_a + bb * w_b) >> 8;
    uint ho = (ha * w_a + hb * w_b) >> 8;

    if (ring_q8 > 0u) {
        uint3 fc = (mode_id == 3u)
            ? ((BCol.xyz + uint3(255u, 255u, 255u)) >> 1)
            : min(BCol.xyz + uint3(48u, 48u, 48u), uint3(255u, 255u, 255u));
        ro = min(ro + ((fc.x * ring_q8) >> 8), 255u);
        go = min(go + ((fc.y * ring_q8) >> 8), 255u);
        bo = min(bo + ((fc.z * ring_q8) >> 8), 255u);
        ho = min(max(ho, (ring_q8 * 116u) >> 8), 127u);
    }

    uint sing = (ring_q8 > 0u)
        ? 0u
        : ((w_b == 0u) ? (pa & 0x80000000u) : ((w_b == 256u) ? (pb & 0x80000000u) : ((pa & pb) & 0x80000000u)));
    MainPixels[i] = (ro & 0xFFu) | ((go & 0xFFu) << 8) | ((bo & 0xFFu) << 16) | ((ho & 0x7Fu) << 24) | sing;
}
"#;

/// Exact 1:1 CPU simulation of `CSTransitionSubpixels` (`pass1b_blend_subpixels.hlsl`) for V32 parity verification.
pub fn cpu_reference_gpu_transition_pass1b(
    main_pixels: &mut [u32],
    aux_pixels: &[u32],
    cb: &GpuBlendUniforms,
) {
    let w = cb.b_info[0].max(1) as usize;
    let h = cb.b_info[1].max(1) as usize;
    let wb = cb.b_info[2].min(256);
    let mode_id = cb.b_info[3];
    let n_px = w * h;
    assert!(main_pixels.len() >= n_px && aux_pixels.len() >= n_px);
    let w_i = w as i32;
    let h_i = h as i32;
    let cr = cb.b_col[0];
    let cg = cb.b_col[1];
    let cb_c = cb.b_col[2];

    for i in 0..n_px {
        let y = i / w;
        let x = i - y * w;
        let ux = ((((x as i32) * 2 + 1) - w_i) * 1024) / h_i;
        let uy = ((h_i - ((y as i32) * 2 + 1)) * 1024) / h_i;
        let (w_b, ring_q8) = if mode_id == 1 {
            let r_q10 = isqrt32_exact((ux * ux + uy * uy) as u32) as i32;
            let p_rad = ((wb as i32) * 2320) >> 8;
            let dr = r_q10 - p_rad;
            let mix = if dr <= -112 {
                256
            } else if dr >= 112 {
                0
            } else {
                (((112 - dr) * 256) / 224) as u32
            };
            let ad = dr.unsigned_abs();
            let edge_env = (wb * 4).min((256 - wb) * 4).min(256);
            let r_raw = if ad < 96 { ((96 - ad) * 256) / 96 } else { 0 };
            (mix, (r_raw * edge_env) >> 8)
        } else if mode_id == 2 {
            let proj = (ux * 180 + uy * 96) >> 8;
            let sweep = -1820 + (((wb as i32) * 3640) >> 8);
            let dp = proj - sweep;
            let mix = if dp <= -96 {
                256
            } else if dp >= 96 {
                0
            } else {
                (((96 - dp) * 256) / 192) as u32
            };
            let ad = dp.unsigned_abs();
            let edge_env = (wb * 4).min((256 - wb) * 4).min(256);
            let b_raw = if ad < 72 { ((72 - ad) * 256) / 72 } else { 0 };
            (mix, (b_raw * edge_env) >> 8)
        } else if mode_id == 3 {
            let mix = if wb >= 128 { 256 } else { 0 };
            let d_mid = if wb >= 128 { wb - 128 } else { 128 - wb };
            let lin_f = if d_mid < 128 { (128 - d_mid) * 2 } else { 0 };
            (mix, (lin_f * lin_f) >> 8)
        } else {
            (wb, 0)
        };

        let w_a = 256 - w_b;
        let pa = main_pixels[i];
        let pb = aux_pixels[i];
        let mut ro = ((pa & 0xFF) * w_a + (pb & 0xFF) * w_b) >> 8;
        let mut go = (((pa >> 8) & 0xFF) * w_a + ((pb >> 8) & 0xFF) * w_b) >> 8;
        let mut bo = (((pa >> 16) & 0xFF) * w_a + ((pb >> 16) & 0xFF) * w_b) >> 8;
        let mut ho = (((pa >> 24) & 0x7F) * w_a + ((pb >> 24) & 0x7F) * w_b) >> 8;

        if ring_q8 > 0 {
            let (fr, fg, fb) = if mode_id == 3 {
                ((cr + 255) >> 1, (cg + 255) >> 1, (cb_c + 255) >> 1)
            } else {
                ((cr + 48).min(255), (cg + 48).min(255), (cb_c + 48).min(255))
            };
            ro = (ro + ((fr * ring_q8) >> 8)).min(255);
            go = (go + ((fg * ring_q8) >> 8)).min(255);
            bo = (bo + ((fb * ring_q8) >> 8)).min(255);
            ho = ho.max((ring_q8 * 116) >> 8).min(127);
        }

        let sing = if ring_q8 > 0 {
            0
        } else if w_b == 0 {
            pa & 0x8000_0000
        } else if w_b == 256 {
            pb & 0x8000_0000
        } else {
            (pa & pb) & 0x8000_0000
        };
        main_pixels[i] = (ro & 0xFF) | ((go & 0xFF) << 8) | ((bo & 0xFF) << 16) | ((ho & 0x7F) << 24) | sing;
    }
}

const BLOOM_HORIZ_HLSL: &str = r#"
cbuffer BloomCB : register(b0) {
    uint4 BDim;
};

StructuredBuffer<uint> InPixels : register(t0);
RWStructuredBuffer<uint> OutAux : register(u0);

uint horiz_weight_q8(int k) {
    int ak = abs(k);
    return (ak == 0) ? 56u : ((ak == 1) ? 48u : ((ak == 2) ? 36u : ((ak == 3) ? 23u : 13u)));
}

[numthreads(16, 16, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID) {
    uint w = BDim.x;
    uint h = BDim.y;
    if (dtid.x >= w || dtid.y >= h) return;

    uint n_px = w * h;
    uint idx = dtid.y * w + dtid.x;
    uint center_px = InPixels[idx];
    OutAux[idx] = center_px;

    int step_x = (int)max(BDim.z, 1u);
    int w_max = (int)w - 1;
    uint3 acc = uint3(0u, 0u, 0u);
    [loop]
    for (int k = -4; k <= 4; ++k) {
        uint tx = (uint)clamp((int)dtid.x + k * step_x, 0, w_max);
        uint p = InPixels[dtid.y * w + tx];
        uint glow7 = (p >> 24) & 0x7Fu;
        if (glow7 != 0u) {
            uint wk = horiz_weight_q8(k);
            uint3 c = uint3(p & 0xFFu, (p >> 8) & 0xFFu, (p >> 16) & 0xFFu);
            uint3 em = (c * glow7 + uint3(63u, 63u, 63u)) >> 7;
            acc += em * wk;
        }
    }
    uint3 hr = min((acc + uint3(128u, 128u, 128u)) >> 8, uint3(255u, 255u, 255u));
    OutAux[n_px + idx] = hr.x | (hr.y << 8) | (hr.z << 16);
}
"#;

const BLOOM_VERT_HLSL: &str = r#"
cbuffer BloomCB : register(b0) {
    uint4 BDim;
};

StructuredBuffer<uint> InAux : register(t0);
RWStructuredBuffer<uint> OutPixels : register(u0);

uint vert_weight_q8(int k) {
    int ak = abs(k);
    return (ak == 0) ? 64u : ((ak == 1) ? 52u : ((ak == 2) ? 34u : 18u));
}

[numthreads(16, 16, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID) {
    uint w = BDim.x;
    uint h = BDim.y;
    if (dtid.x >= w || dtid.y >= h) return;

    uint n_px = w * h;
    uint idx = dtid.y * w + dtid.x;
    uint center_px = InAux[idx];
    if ((center_px & 0x80000000u) != 0u) {
        OutPixels[idx] = (center_px & 0x00FFFFFFu) | 0xFF000000u;
        return;
    }

    int step_y = (int)max(BDim.w, 1u);
    int h_max = (int)h - 1;
    uint3 acc = uint3(0u, 0u, 0u);
    [loop]
    for (int k = -3; k <= 3; ++k) {
        uint ty = (uint)clamp((int)dtid.y + k * step_y, 0, h_max);
        uint hp = InAux[n_px + ty * w + dtid.x];
        uint wk = vert_weight_q8(k);
        uint3 hc = uint3(hp & 0xFFu, (hp >> 8) & 0xFFu, (hp >> 16) & 0xFFu);
        acc += hc * wk;
    }
    uint3 br = min((acc + uint3(128u, 128u, 128u)) >> 8, uint3(255u, 255u, 255u));
    uint3 base = uint3(center_px & 0xFFu, (center_px >> 8) & 0xFFu, (center_px >> 16) & 0xFFu);
    uint3 atten = (br * (uint3(512u, 512u, 512u) - base)) >> 9;
    uint3 out_c = min(base + atten, uint3(255u, 255u, 255u));
    OutPixels[idx] = out_c.x | (out_c.y << 8) | (out_c.z << 16) | 0xFF000000u;
}
"#;

/// Exact 1:1 CPU simulation of `CSBloomHoriz` + `CSBloomVert` (`pass1c` + `pass1d`) for V30 parity verification.
pub fn cpu_reference_gpu_bloom_pass1cd(
    in_pixels: &[u32],
    cb: &GpuBloomUniforms,
    out_pixels: &mut [u32],
) {
    let w = cb.b_dim[0] as usize;
    let h = cb.b_dim[1] as usize;
    let n_px = w * h;
    assert!(in_pixels.len() >= n_px && out_pixels.len() >= n_px);
    let step_x = cb.b_dim[2].max(1) as isize;
    let step_y = cb.b_dim[3].max(1) as isize;
    let w_max = (w as isize) - 1;
    let h_max = (h as isize) - 1;

    let mut aux = vec![0u32; n_px * 2];
    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            aux[idx] = in_pixels[idx];
            let mut acc = [0u32; 3];
            for k in -4isize..=4isize {
                let tx = ((x as isize) + k * step_x).clamp(0, w_max) as usize;
                let p = in_pixels[y * w + tx];
                let glow7 = (p >> 24) & 0x7F;
                if glow7 != 0 {
                    let ak = k.unsigned_abs();
                    let wk = match ak {
                        0 => 56,
                        1 => 48,
                        2 => 36,
                        3 => 23,
                        _ => 13,
                    };
                    acc[0] += ((((p & 0xFF) * glow7) + 63) >> 7) * wk;
                    acc[1] += (((((p >> 8) & 0xFF) * glow7) + 63) >> 7) * wk;
                    acc[2] += (((((p >> 16) & 0xFF) * glow7) + 63) >> 7) * wk;
                }
            }
            let hr = ((acc[0] + 128) >> 8).min(255);
            let hg = ((acc[1] + 128) >> 8).min(255);
            let hb = ((acc[2] + 128) >> 8).min(255);
            aux[n_px + idx] = hr | (hg << 8) | (hb << 16);
        }
    }

    for y in 0..h {
        for x in 0..w {
            let idx = y * w + x;
            let cp = aux[idx];
            if (cp & 0x8000_0000) != 0 {
                out_pixels[idx] = (cp & 0x00FF_FFFF) | 0xFF00_0000;
                continue;
            }
            let mut acc = [0u32; 3];
            for k in -3isize..=3isize {
                let ty = ((y as isize) + k * step_y).clamp(0, h_max) as usize;
                let hp = aux[n_px + ty * w + x];
                let ak = k.unsigned_abs();
                let wk = match ak {
                    0 => 64,
                    1 => 52,
                    2 => 34,
                    _ => 18,
                };
                acc[0] += (hp & 0xFF) * wk;
                acc[1] += ((hp >> 8) & 0xFF) * wk;
                acc[2] += ((hp >> 16) & 0xFF) * wk;
            }
            let br = ((acc[0] + 128) >> 8).min(255);
            let bg = ((acc[1] + 128) >> 8).min(255);
            let bb = ((acc[2] + 128) >> 8).min(255);
            let r0 = cp & 0xFF;
            let g0 = (cp >> 8) & 0xFF;
            let b0 = (cp >> 16) & 0xFF;
            let ro = (r0 + ((br * (512 - r0)) >> 9)).min(255);
            let go = (g0 + ((bg * (512 - g0)) >> 9)).min(255);
            let bo = (b0 + ((bb * (512 - b0)) >> 9)).min(255);
            out_pixels[idx] = ro | (go << 8) | (bo << 16) | 0xFF00_0000;
        }
    }
}

const QUANTIZE_CELLS_HLSL: &str = r#"
cbuffer QuantizeCB : register(b0) {
    uint4 QDim;
    uint4 QCfg;
    float4 QFlt;
    uint4 QPad;
};

StructuredBuffer<uint> InPixels : register(t0);
StructuredBuffer<uint4> AtlasBuf : register(t1);
StructuredBuffer<uint4> PrevCells : register(t2);
RWStructuredBuffer<uint4> OutCells : register(u0);

uint3 load_px_rgb(uint x, uint y) {
    uint cx = min(x, QDim.z - 1u);
    uint cy = min(y, QDim.w - 1u);
    uint p = InPixels[cy * QDim.z + cx];
    return uint3(p & 0xFFu, (p >> 8) & 0xFFu, (p >> 16) & 0xFFu);
}

uint rgb_luma_u8(uint3 c) {
    return (54u * c.x + 183u * c.y + 19u * c.z + 128u) >> 8;
}

uint load_px_luma(int x, int y) {
    uint cx = (uint)clamp(x, 0, (int)QDim.z - 1);
    uint cy = (uint)clamp(y, 0, (int)QDim.w - 1);
    return rgb_luma_u8(load_px_rgb(cx, cy));
}

void eval_sobel_px(int x, int y, out int gx, out int gy, out uint gmag) {
    int tl = (int)load_px_luma(x - 1, y - 1);
    int tc = (int)load_px_luma(x,     y - 1);
    int tr = (int)load_px_luma(x + 1, y - 1);
    int ml = (int)load_px_luma(x - 1, y);
    int mr = (int)load_px_luma(x + 1, y);
    int bl = (int)load_px_luma(x - 1, y + 1);
    int bc = (int)load_px_luma(x,     y + 1);
    int br = (int)load_px_luma(x + 1, y + 1);
    gx = (tr + 2 * mr + br) - (tl + 2 * ml + bl);
    gy = (bl + 2 * bc + br) - (tl + 2 * tc + tr);
    uint ax = (uint)abs(gx);
    uint ay = (uint)abs(gy);
    gmag = min(255u, (ax + ay) >> 2);
}

int bayer4x4_offset(uint dx, uint dy) {
    uint r0 = 1u  | (17u << 8) | (5u  << 16) | (21u << 24);
    uint r1 = 25u | (9u  << 8) | (29u << 16) | (13u << 24);
    uint r2 = 3u  | (19u << 8) | (1u  << 16) | (17u << 24);
    uint r3 = 27u | (11u << 8) | (23u << 16) | (7u  << 24);
    uint rw = (dy == 0u) ? r0 : ((dy == 1u) ? r1 : ((dy == 2u) ? r2 : r3));
    return (int)((rw >> ((dx & 3u) * 8u)) & 0xFFu) - 16;
}

uint braille_dot_bit(uint idx) {
    uint w = (idx < 4u) ? 0x10020801u : 0x80402004u;
    return (w >> ((idx & 3u) * 8u)) & 0xFFu;
}

uint quad_codepoint(uint mask) {
    if (mask == 0u) return 0x20u;
    uint w0 = 0u    | (0x18u << 8) | (0x1Du << 16) | (0x00u << 24);
    uint w1 = 0x16u | (0x0Cu << 8) | (0x1Eu << 16) | (0x1Bu << 24);
    uint w2 = 0x17u | (0x1Au << 8) | (0x10u << 16) | (0x1Cu << 24);
    uint w3 = 0x04u | (0x19u << 8) | (0x1Fu << 16) | (0x08u << 24);
    uint grp = (mask >> 2) & 3u;
    uint ww = (grp == 0u) ? w0 : ((grp == 1u) ? w1 : ((grp == 2u) ? w2 : w3));
    uint off = (ww >> ((mask & 3u) * 8u)) & 0xFFu;
    return 0x2580u + off;
}

uint abs_diff_u(uint a, uint b) {
    return (a >= b) ? (a - b) : (b - a);
}

uint3 snap_rgb_deadzone(uint3 cur, uint3 prev, uint tol) {
    if (abs_diff_u(cur.x, prev.x) <= tol && abs_diff_u(cur.y, prev.y) <= tol && abs_diff_u(cur.z, prev.z) <= tol) {
        return prev;
    }
    return cur;
}

uint pack_rgb_meta(uint3 c, uint meta8) {
    return (c.x & 0xFFu) | ((c.y & 0xFFu) << 8) | ((c.z & 0xFFu) << 16) | ((meta8 & 0xFFu) << 24);
}

uint3 unpack_rgb_only(uint w) {
    return uint3(w & 0xFFu, (w >> 8) & 0xFFu, (w >> 16) & 0xFFu);
}

uint3 box_avg_4x4_rgb(uint px0, uint py0) {
    uint3 s = uint3(0u, 0u, 0u);
    [loop]
    for (uint dy = 0u; dy < 4u; ++dy) {
        for (uint dx = 0u; dx < 4u; ++dx) {
            s += load_px_rgb(px0 + dx, py0 + dy);
        }
    }
    return (s + uint3(8u, 8u, 8u)) >> 4;
}

uint box_max_4x4_sobel(uint px0, uint py0) {
    uint m = 0u;
    [loop]
    for (uint dy = 0u; dy < 4u; ++dy) {
        for (uint dx = 0u; dx < 4u; ++dx) {
            int gx, gy;
            uint gm;
            eval_sobel_px((int)(px0 + dx), (int)(py0 + dy), gx, gy, gm);
            if (gm > m) m = gm;
        }
    }
    return m;
}

float suppress_ext_1d(float vi_raw, float ve_raw) {
    float vi = clamp(vi_raw, 0.0, 1.0);
    float ve = clamp(ve_raw, 0.0, 1.0);
    float denom = max(vi, ve);
    if (denom > 1e-4) {
        float ratio = clamp(vi / denom, 0.0, 1.0);
        return vi * (0.35 + 0.65 * ratio * ratio);
    }
    return 0.0;
}

float fast_pow_contrast(float x, float exp_v) {
    if (x <= 0.0) return 0.0;
    if (x >= 1.0) return 1.0;
    float s = x * x * (3.0 - 2.0 * x);
    float p2 = s * s;
    float t = clamp((exp_v - 1.0) * 0.35, 0.0, 1.0);
    return s * (1.0 - t) + p2 * t;
}

float sharpen_comp(float v, float vmin, float span, float inv_span, float edge_mix, float exp_v) {
    float norm = clamp((v - vmin) * inv_span, 0.0, 1.0);
    float curved = fast_pow_contrast(norm, exp_v);
    float sharp = vmin + span * curved;
    return v + edge_mix * (sharp - v);
}

void sample_subcell_6d_region(uint px0, uint py0, uint rx0, uint rx1, uint ry0, uint ry1, out float int_v, out float ext_v) {
    uint sum_l = 0u;
    [loop]
    for (uint y = ry0; y < ry1; ++y) {
        for (uint x = rx0; x < rx1; ++x) {
            sum_l += load_px_luma((int)(px0 + x), (int)(py0 + y));
        }
    }
    int_v = (float)sum_l / (20.0 * 255.0);

    int ex_x = (rx0 == 0u) ? ((int)px0 - 2) : ((int)px0 + 9);
    uint ext_sum = 0u;
    [loop]
    for (uint ey = ry0; ey < ry1; ++ey) {
        ext_sum += load_px_luma(ex_x, (int)(py0 + ey));
    }
    ext_v = (float)ext_sum / (5.0 * 255.0);
}

uint quad_err_rgb(uint3 p, uint3 c) {
    int dr = (int)p.x - (int)c.x;
    int dg = (int)p.y - (int)c.y;
    int db = (int)p.z - (int)c.z;
    return (uint)(dr * dr * 2 + dg * dg * 4 + db * db);
}

[numthreads(16, 8, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID) {
    uint cx = dtid.x;
    uint cy = dtid.y;
    if (cx >= QDim.x || cy >= QDim.y) return;

    uint cell_idx = cy * QDim.x + cx;
    uint px0 = cx * 8u;
    uint py0 = cy * 16u;
    uint mode_id = QCfg.x;
    bool need_luma_mode = (mode_id == 0u || mode_id == 1u || mode_id == 4u);

    uint3 sum_q0 = uint3(0u, 0u, 0u);
    uint3 sum_q1 = uint3(0u, 0u, 0u);
    uint3 sum_q2 = uint3(0u, 0u, 0u);
    uint3 sum_q3 = uint3(0u, 0u, 0u);
    uint lum_q0 = 0u, lum_q1 = 0u, lum_q2 = 0u, lum_q3 = 0u;
    [loop]
    for (uint dy = 0u; dy < 8u; ++dy) {
        for (uint dx = 0u; dx < 4u; ++dx) {
            uint3 c0 = load_px_rgb(px0 + dx, py0 + dy);
            uint3 c1 = load_px_rgb(px0 + 4u + dx, py0 + dy);
            uint3 c2 = load_px_rgb(px0 + dx, py0 + 8u + dy);
            uint3 c3 = load_px_rgb(px0 + 4u + dx, py0 + 8u + dy);
            sum_q0 += c0;
            sum_q1 += c1;
            sum_q2 += c2;
            sum_q3 += c3;
            if (need_luma_mode) {
                lum_q0 += rgb_luma_u8(c0);
                lum_q1 += rgb_luma_u8(c1);
                lum_q2 += rgb_luma_u8(c2);
                lum_q3 += rgb_luma_u8(c3);
            }
        }
    }
    uint3 q0_rgb = (sum_q0 + uint3(16u, 16u, 16u)) >> 5;
    uint3 q1_rgb = (sum_q1 + uint3(16u, 16u, 16u)) >> 5;
    uint3 q2_rgb = (sum_q2 + uint3(16u, 16u, 16u)) >> 5;
    uint3 q3_rgb = (sum_q3 + uint3(16u, 16u, 16u)) >> 5;

    uint sq0 = need_luma_mode ? ((lum_q0 + 16u) >> 5) : rgb_luma_u8(q0_rgb);
    uint sq1 = need_luma_mode ? ((lum_q1 + 16u) >> 5) : rgb_luma_u8(q1_rgb);
    uint sq2 = need_luma_mode ? ((lum_q2 + 16u) >> 5) : rgb_luma_u8(q2_rgb);
    uint sq3 = need_luma_mode ? ((lum_q3 + 16u) >> 5) : rgb_luma_u8(q3_rgb);
    uint packed_sub4 = (sq0 & 0xFFu) | ((sq1 & 0xFFu) << 8) | ((sq2 & 0xFFu) << 16) | ((sq3 & 0xFFu) << 24);

    uint prev_ch = 0u;
    uint3 prev_fg = uint3(0u, 0u, 0u);
    uint3 prev_bg = uint3(0u, 0u, 0u);
    uint prev_flags = 255u;
    uint max_q_diff = 255u;
    bool has_sticky = false;
    if (QCfg.z != 0u) {
        uint4 pr = PrevCells[cell_idx];
        prev_ch = pr.x;
        if (prev_ch != 0u) {
            prev_fg = unpack_rgb_only(pr.y);
            prev_flags = (pr.y >> 24) & 0xFFu;
            prev_bg = unpack_rgb_only(pr.z);
            uint ps0 = pr.w & 0xFFu;
            uint ps1 = (pr.w >> 8) & 0xFFu;
            uint ps2 = (pr.w >> 16) & 0xFFu;
            uint ps3 = (pr.w >> 24) & 0xFFu;
            uint d0 = abs_diff_u(sq0, ps0);
            uint d1 = abs_diff_u(sq1, ps1);
            uint d2 = abs_diff_u(sq2, ps2);
            uint d3 = abs_diff_u(sq3, ps3);
            max_q_diff = max(max(d0, d1), max(d2, d3));
            has_sticky = (max_q_diff <= 12u);
        }
    }

    uint max_edge = 0u;
    uint mean_edge = 0u;
    float jxx = 0.0, jyy = 0.0, jxy = 0.0;
    if (mode_id == 0u || mode_id == 4u) {
        uint sm_edge = 0u;
        [loop]
        for (uint sy = 0u; sy < 16u; ++sy) {
            for (uint sx = 0u; sx < 8u; ++sx) {
                int gx_i, gy_i;
                uint gm;
                eval_sobel_px((int)(px0 + sx), (int)(py0 + sy), gx_i, gy_i, gm);
                if (gm > max_edge) max_edge = gm;
                sm_edge += gm;
                if (mode_id == 0u) {
                    float fx = (float)gx_i * (1.0 / 1020.0);
                    float fy = (float)gy_i * (2.0 / 1020.0);
                    jxx += fx * fx;
                    jyy += fy * fy;
                    jxy += fx * fy;
                }
            }
        }
        mean_edge = sm_edge >> 7;
    }

    uint eff_mode = mode_id;
    if (mode_id == 4u) {
        bool was_braille = has_sticky && (prev_flags == 3u);
        bool was_quad = has_sticky && (prev_flags == 2u);
        uint hi_mx = was_braille ? 50u : (was_quad ? 58u : 54u);
        uint hi_mn = was_braille ? 20u : (was_quad ? 24u : 22u);
        eff_mode = (max_edge >= hi_mx || mean_edge >= hi_mn) ? 1u : 2u;
    }

    uint out_ch = 0x20u;
    uint3 out_fg = uint3(0u, 0u, 0u);
    uint3 out_bg = uint3(0u, 0u, 0u);
    uint out_flags = 0u;
    uint out_edge = max_edge;

    if (eff_mode == 3u) {
        out_ch = 0x2580u;
        out_fg = (sum_q0 + sum_q1 + uint3(32u, 32u, 32u)) >> 6;
        out_bg = (sum_q2 + sum_q3 + uint3(32u, 32u, 32u)) >> 6;
        out_flags = 1u;
        if (has_sticky && prev_ch == 0x2580u) {
            out_fg = snap_rgb_deadzone(out_fg, prev_fg, 2u);
            out_bg = snap_rgb_deadzone(out_bg, prev_bg, 2u);
        }
    } else if (eff_mode == 2u) {
        uint3 sum_all = q0_rgb + q1_rgb + q2_rgb + q3_rgb;
        uint3 mean_all = (sum_all + uint3(2u, 2u, 2u)) >> 2;
        uint best_err = quad_err_rgb(q0_rgb, mean_all)
                      + quad_err_rgb(q1_rgb, mean_all)
                      + quad_err_rgb(q2_rgb, mean_all)
                      + quad_err_rgb(q3_rgb, mean_all);
        bool has_prev_quad = has_sticky && (prev_flags == 2u);
        if (best_err > 0u && has_prev_quad && (prev_ch == 0x20u || prev_ch == 0x2588u)) {
            best_err = (best_err * 218u) >> 8;
        }
        uint best_mask = 0u;
        uint3 best_fg = mean_all;
        uint3 best_bg = mean_all;

        if (best_err > 0u) {
            [loop]
            for (uint m = 1u; m < 8u; ++m) {
                uint3 fr = uint3(0u, 0u, 0u);
                uint fn_c = 0u;
                if ((m & 1u) != 0u) { fr += q0_rgb; fn_c += 1u; }
                if ((m & 2u) != 0u) { fr += q1_rgb; fn_c += 1u; }
                if ((m & 4u) != 0u) { fr += q2_rgb; fn_c += 1u; }
                if ((m & 8u) != 0u) { fr += q3_rgb; fn_c += 1u; }
                uint bn_c = 4u - fn_c;
                uint3 br = sum_all - fr;
                uint f_half = fn_c >> 1;
                uint b_half = bn_c >> 1;
                uint3 c_fg = (fr + uint3(f_half, f_half, f_half)) / fn_c;
                uint3 c_bg = (br + uint3(b_half, b_half, b_half)) / bn_c;

                uint err = (((m & 1u) != 0u) ? quad_err_rgb(q0_rgb, c_fg) : quad_err_rgb(q0_rgb, c_bg))
                         + (((m & 2u) != 0u) ? quad_err_rgb(q1_rgb, c_fg) : quad_err_rgb(q1_rgb, c_bg))
                         + (((m & 4u) != 0u) ? quad_err_rgb(q2_rgb, c_fg) : quad_err_rgb(q2_rgb, c_bg))
                         + (((m & 8u) != 0u) ? quad_err_rgb(q3_rgb, c_fg) : quad_err_rgb(q3_rgb, c_bg));
                if (has_prev_quad) {
                    uint cp_a = quad_codepoint(m);
                    uint cp_b = quad_codepoint(15u ^ m);
                    if (prev_ch == cp_a || prev_ch == cp_b) {
                        err = (err * 218u) >> 8;
                    }
                }
                if (err < best_err) {
                    best_err = err;
                    if (rgb_luma_u8(c_fg) >= rgb_luma_u8(c_bg)) {
                        best_mask = m;
                        best_fg = c_fg;
                        best_bg = c_bg;
                    } else {
                        best_mask = 15u ^ m;
                        best_fg = c_bg;
                        best_bg = c_fg;
                    }
                }
            }
        }
        out_ch = quad_codepoint(best_mask);
        out_fg = best_fg;
        out_bg = best_bg;
        out_flags = 2u;
    } else if (eff_mode == 1u) {
        int l_min = 255;
        int l_max = 0;
        int l_sum = 0;
        uint max_grad = 0u;
        uint3 sum_rgb8 = uint3(0u, 0u, 0u);
        [loop]
        for (uint sy = 0u; sy < 4u; ++sy) {
            for (uint sx = 0u; sx < 2u; ++sx) {
                uint3 srgb = box_avg_4x4_rgb(px0 + sx * 4u, py0 + sy * 4u);
                uint sgrd = box_max_4x4_sobel(px0 + sx * 4u, py0 + sy * 4u);
                sum_rgb8 += srgb;
                if (sgrd > max_grad) max_grad = sgrd;
                int base_l = (int)rgb_luma_u8(srgb);
                int dith = (QCfg.y != 0u) ? bayer4x4_offset((cx * 2u + sx) & 3u, (cy * 4u + sy) & 3u) : 0;
                int lv = clamp(base_l + dith, 0, 255);
                if (lv < l_min) l_min = lv;
                if (lv > l_max) l_max = lv;
                l_sum += lv;
            }
        }
        uint bg_q8 = (mode_id == 4u) ? 232u : QCfg.w;
        if ((l_max - l_min) <= 8 && max_grad <= 16u) {
            uint3 avg = (sum_rgb8 + uint3(4u, 4u, 4u)) >> 3;
            if (l_sum >= 8 * 28) {
                if (bg_q8 >= 240u) {
                    out_ch = 0x20u;
                    out_fg = avg;
                    out_bg = avg;
                } else {
                    out_ch = 0x28FFu;
                    out_fg = avg;
                    out_bg = (avg * bg_q8) >> 8;
                }
            } else {
                out_ch = 0x20u;
                out_fg = avg;
                out_bg = (avg * bg_q8) >> 8;
            }
        } else {
            int mean_l = l_sum >> 3;
            int mid_l = (l_min + l_max) >> 1;
            int thresh = (mean_l + mid_l) >> 1;
            uint mask = 0u;
            uint3 fg_s = uint3(0u, 0u, 0u);
            uint fg_n = 0u;
            uint3 bg_s = uint3(0u, 0u, 0u);
            uint bg_n = 0u;
            uint3 first_rgb = uint3(0u, 0u, 0u);
            [loop]
            for (uint sy2 = 0u; sy2 < 4u; ++sy2) {
                for (uint sx2 = 0u; sx2 < 2u; ++sx2) {
                    uint idx = sy2 * 2u + sx2;
                    uint3 srgb = box_avg_4x4_rgb(px0 + sx2 * 4u, py0 + sy2 * 4u);
                    if (idx == 0u) first_rgb = srgb;
                    int base_l = (int)rgb_luma_u8(srgb);
                    int dith = (QCfg.y != 0u) ? bayer4x4_offset((cx * 2u + sx2) & 3u, (cy * 4u + sy2) & 3u) : 0;
                    int lv = clamp(base_l + dith, 0, 255);
                    if (lv >= thresh) {
                        mask |= braille_dot_bit(idx);
                        fg_s += srgb;
                        fg_n += 1u;
                    } else {
                        bg_s += srgb;
                        bg_n += 1u;
                    }
                }
            }
            uint fh = fg_n >> 1;
            uint bh = bg_n >> 1;
            out_fg = (fg_n > 0u) ? ((fg_s + uint3(fh, fh, fh)) / fg_n) : first_rgb;
            uint3 raw_bg = (bg_n > 0u) ? ((bg_s + uint3(bh, bh, bh)) / bg_n) : out_fg;
            out_bg = (raw_bg * bg_q8) >> 8;

            if (has_sticky && prev_flags == 3u && max_q_diff <= 7u && max_grad <= 32u) {
                bool valid_pm = false;
                uint pm = 0u;
                if (prev_ch == 0x20u) { valid_pm = true; pm = 0u; }
                else if (prev_ch >= 0x2800u && prev_ch <= 0x28FFu) { valid_pm = true; pm = prev_ch - 0x2800u; }
                if (valid_pm && countbits(mask ^ pm) <= 1u) {
                    mask = pm;
                }
            }
            out_ch = (mask == 0u) ? 0x20u : (0x2800u + mask);
        }
        out_flags = 3u;
        out_edge = max(max_grad, max_edge);
    } else {
        float v0 = 0.0, v1 = 0.0, v2 = 0.0, v3 = 0.0, v4 = 0.0, v5 = 0.0;
        [loop]
        for (uint k = 0u; k < 6u; ++k) {
            uint rx0 = (k & 1u) * 4u;
            uint ry0 = (k >> 1) * 5u + (k & 1u);
            float ik, ek;
            sample_subcell_6d_region(px0, py0, rx0, rx0 + 4u, ry0, ry0 + 5u, ik, ek);
            float sk = suppress_ext_1d(ik, ek);
            if (k == 0u) v0 = sk;
            else if (k == 1u) v1 = sk;
            else if (k == 2u) v2 = sk;
            else if (k == 3u) v3 = sk;
            else if (k == 4u) v4 = sk;
            else v5 = sk;
        }

        float vmin = min(min(min(v0, v1), min(v2, v3)), min(v4, v5));
        float vmax = max(max(max(v0, v1), max(v2, v3)), max(v4, v5));

        uint best_g = 0u;
        if (vmax >= 0.035) {
            float span = vmax - vmin;
            if (span > 0.045) {
                float inv_span = 1.0 / span;
                float edge_mix = clamp((span - 0.045) * 3.2, 0.0, 1.0);
                v0 = sharpen_comp(v0, vmin, span, inv_span, edge_mix, QFlt.x);
                v1 = sharpen_comp(v1, vmin, span, inv_span, edge_mix, QFlt.x);
                v2 = sharpen_comp(v2, vmin, span, inv_span, edge_mix, QFlt.x);
                v3 = sharpen_comp(v3, vmin, span, inv_span, edge_mix, QFlt.x);
                v4 = sharpen_comp(v4, vmin, span, inv_span, edge_mix, QFlt.x);
                v5 = sharpen_comp(v5, vmin, span, inv_span, edge_mix, QFlt.x);
            }

            float norm_gx = 0.0;
            float norm_gy = 0.0;
            float trace = jxx + jyy;
            if (trace > 1e-5) {
                float diff = jxx - jyy;
                float disc = sqrt(diff * diff + 4.0 * jxy * jxy);
                float lambda1 = 0.5 * (trace + disc);
                float coherence = clamp(disc / (trace + 1e-6), 0.0, 1.0);
                float nx = 0.0, ny = 1.0;
                if (abs(jxy) > 1e-6) {
                    if (jxx >= jyy) { nx = lambda1 - jyy; ny = jxy; }
                    else { nx = jxy; ny = lambda1 - jxx; }
                } else if (jxx >= jyy) {
                    nx = 1.0; ny = 0.0;
                }
                float n_len = max(sqrt(nx * nx + ny * ny), 1e-6);
                float mag = clamp(sqrt(max(lambda1, 0.0) / 24.0) * coherence, 0.0, 1.0);
                norm_gx = (nx / n_len) * mag;
                norm_gy = (ny / n_len) * mag;
            }

            float g_mag = sqrt(norm_gx * norm_gx + norm_gy * norm_gy);
            bool has_edge = (g_mag > 0.06) && (QFlt.y > 0.001);
            float tx = has_edge ? (-norm_gy / g_mag) : 0.0;
            float ty = has_edge ? (norm_gx / g_mag) : 0.0;
            float edge_strength = clamp(g_mag * 1.8, 0.0, 1.0);

            bool has_prev_g = has_sticky && (prev_flags == 0u) && (prev_ch >= 0x20u) && (prev_ch <= 0x7Eu);
            uint prev_g = has_prev_g ? (prev_ch - 0x20u) : 999u;

            float best_cost = 1.0e30;
            [loop]
            for (uint g = 0u; g < 95u; ++g) {
                float4 a0 = asfloat(AtlasBuf[g * 4u + 0u]);
                float4 a1 = asfloat(AtlasBuf[g * 4u + 1u]);
                float4 a2 = asfloat(AtlasBuf[g * 4u + 2u]);
                float4 dv0 = float4(v0, v1, v2, v3) - a0;
                float2 dv1 = float2(v4, v5) - a1.xy;
                float cost = dot(dv0, dv0) + dot(dv1, dv1);
                if (has_edge) {
                    float align = abs(tx * a1.z + ty * a1.w);
                    cost += a2.x * (1.0 - 2.0 * align) * 0.28 * QFlt.y * edge_strength;
                }
                if (g == prev_g) {
                    cost = cost * 0.80 - 0.0022;
                }
                if (cost < best_cost) {
                    best_cost = cost;
                    best_g = g;
                }
            }
        }

        uint4 bmp4 = AtlasBuf[best_g * 4u + 3u];
        uint3 fg_s = uint3(0u, 0u, 0u);
        uint fg_n = 0u;
        uint3 bg_s = uint3(0u, 0u, 0u);
        uint bg_n = 0u;
        [loop]
        for (uint by = 0u; by < 16u; ++by) {
            uint w_sel = by >> 2;
            uint b_word = (w_sel == 0u) ? bmp4.x : ((w_sel == 1u) ? bmp4.y : ((w_sel == 2u) ? bmp4.z : bmp4.w));
            uint row_bits = (b_word >> ((by & 3u) * 8u)) & 0xFFu;
            for (uint bx = 0u; bx < 8u; ++bx) {
                uint3 prgb = load_px_rgb(px0 + bx, py0 + by);
                if ((row_bits & (0x80u >> bx)) != 0u) {
                    fg_s += prgb;
                    fg_n += 1u;
                } else {
                    bg_s += prgb;
                    bg_n += 1u;
                }
            }
        }
        uint bh = bg_n >> 1;
        uint3 raw_bg = (bg_n > 0u) ? ((bg_s + uint3(bh, bh, bh)) / bg_n) : uint3(0u, 0u, 0u);
        if (fg_n > 0u) {
            uint fh = fg_n >> 1;
            uint3 avg_fg = (fg_s + uint3(fh, fh, fh)) / fg_n;
            out_fg = min(uint3(255u, 255u, 255u), (avg_fg * 292u) >> 8);
        } else {
            out_fg = raw_bg;
        }
        out_bg = (raw_bg * QCfg.w) >> 8;
        out_ch = 0x20u + best_g;
        out_flags = 0u;
    }

    if (has_sticky && out_ch == prev_ch && max_q_diff <= 6u) {
        out_fg = snap_rgb_deadzone(out_fg, prev_fg, 3u);
        out_bg = snap_rgb_deadzone(out_bg, prev_bg, 3u);
    }

    OutCells[cell_idx] = uint4(
        out_ch,
        pack_rgb_meta(out_fg, out_flags),
        pack_rgb_meta(out_bg, out_edge),
        packed_sub4
    );
}
"#;

/// Bit-accurate software reference mirror of `CSQuantizeCells` (`InPixels` + `AtlasBuf` +
/// `PrevCells` -> `OutCells`) used by cross-platform unit tests and Stress Vectors V27 & V28
/// to certify 1:1 mathematical parity with `RenderArena` across all 5 glyph modes!
pub fn pack_rgb_slice_to_gpu_u32(rgb: &[u8]) -> Vec<u32> {
    let n = rgb.len() / 3;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let o = i * 3;
        out.push((rgb[o] as u32) | ((rgb[o + 1] as u32) << 8) | ((rgb[o + 2] as u32) << 16));
    }
    out
}

pub fn cpu_reference_gpu_quantize_pass2(
    atlas_words: &[[u32; 4]],
    in_pixels: &[u32],
    prev_cells: Option<&[[u32; 4]]>,
    q_cb: &GpuQuantizeUniforms,
    out_cells: &mut [[u32; 4]],
) {
    assert_eq!(atlas_words.len(), GPU_ATLAS_UINT4_COUNT);
    let cols = q_cb.q_dim[0] as usize;
    let rows = q_cb.q_dim[1] as usize;
    let sw = q_cb.q_dim[2] as usize;
    let sh = q_cb.q_dim[3] as usize;
    assert!(in_pixels.len() >= sw * sh);
    assert!(out_cells.len() >= cols * rows);

    let mode_id = q_cb.q_cfg[0];
    let dither_on = q_cb.q_cfg[1] != 0;
    let use_temp = q_cb.q_cfg[2] != 0;
    let bg_dim_q8 = q_cb.q_cfg[3];
    let dir_exp = q_cb.q_flt[0];
    let orient_w = q_cb.q_flt[1];
    let need_luma_mode = matches!(mode_id, 0 | 1 | 4);

    let load_rgb = |x: usize, y: usize| -> [u32; 3] {
        let cx = x.min(sw - 1);
        let cy = y.min(sh - 1);
        let p = in_pixels[cy * sw + cx];
        [p & 0xFF, (p >> 8) & 0xFF, (p >> 16) & 0xFF]
    };
    let load_lum = |x: isize, y: isize| -> u32 {
        let cx = x.clamp(0, (sw as isize) - 1) as usize;
        let cy = y.clamp(0, (sh as isize) - 1) as usize;
        let c = load_rgb(cx, cy);
        rgb_to_luma_u8(c[0] as u8, c[1] as u8, c[2] as u8) as u32
    };
    let sobel_px = |x: isize, y: isize| -> (i32, i32, u32) {
        let tl = load_lum(x - 1, y - 1) as i32;
        let tc = load_lum(x, y - 1) as i32;
        let tr = load_lum(x + 1, y - 1) as i32;
        let ml = load_lum(x - 1, y) as i32;
        let mr = load_lum(x + 1, y) as i32;
        let bl = load_lum(x - 1, y + 1) as i32;
        let bc = load_lum(x, y + 1) as i32;
        let br = load_lum(x + 1, y + 1) as i32;
        let gx = (tr + 2 * mr + br) - (tl + 2 * ml + bl);
        let gy = (bl + 2 * bc + br) - (tl + 2 * tc + tr);
        let gm = ((gx.unsigned_abs() + gy.unsigned_abs()) >> 2).min(255);
        (gx, gy, gm)
    };
    let snap3 = |cur: [u8; 3], prv: [u8; 3], tol: u8| -> [u8; 3] {
        if cur[0].abs_diff(prv[0]) <= tol
            && cur[1].abs_diff(prv[1]) <= tol
            && cur[2].abs_diff(prv[2]) <= tol
        {
            prv
        } else {
            cur
        }
    };

    for cy in 0..rows {
        for cx in 0..cols {
            let cell_idx = cy * cols + cx;
            let px0 = cx * 8;
            let py0 = cy * 16;

            let mut sum_q = [[0u32; 3]; 4];
            let mut lum_q = [0u32; 4];
            for dy in 0..8usize {
                for dx in 0..4usize {
                    let c0 = load_rgb(px0 + dx, py0 + dy);
                    let c1 = load_rgb(px0 + 4 + dx, py0 + dy);
                    let c2 = load_rgb(px0 + dx, py0 + 8 + dy);
                    let c3 = load_rgb(px0 + 4 + dx, py0 + 8 + dy);
                    for ch_i in 0..3 {
                        sum_q[0][ch_i] += c0[ch_i];
                        sum_q[1][ch_i] += c1[ch_i];
                        sum_q[2][ch_i] += c2[ch_i];
                        sum_q[3][ch_i] += c3[ch_i];
                    }
                    if need_luma_mode {
                        lum_q[0] += rgb_to_luma_u8(c0[0] as u8, c0[1] as u8, c0[2] as u8) as u32;
                        lum_q[1] += rgb_to_luma_u8(c1[0] as u8, c1[1] as u8, c1[2] as u8) as u32;
                        lum_q[2] += rgb_to_luma_u8(c2[0] as u8, c2[1] as u8, c2[2] as u8) as u32;
                        lum_q[3] += rgb_to_luma_u8(c3[0] as u8, c3[1] as u8, c3[2] as u8) as u32;
                    }
                }
            }
            let mut q_rgb = [[0u8; 3]; 4];
            let mut sub4 = [0u8; 4];
            for q in 0..4 {
                q_rgb[q] = [
                    ((sum_q[q][0] + 16) >> 5) as u8,
                    ((sum_q[q][1] + 16) >> 5) as u8,
                    ((sum_q[q][2] + 16) >> 5) as u8,
                ];
                sub4[q] = if need_luma_mode {
                    ((lum_q[q] + 16) >> 5) as u8
                } else {
                    rgb_to_luma_u8(q_rgb[q][0], q_rgb[q][1], q_rgb[q][2])
                };
            }

            let mut sticky_prev: Option<GlyphCell> = None;
            let mut max_q_diff = 255u8;
            if use_temp {
                if let Some(p_slice) = prev_cells {
                    let pr = p_slice[cell_idx];
                    if pr[0] != 0 {
                        let (pc, pq) = unpack_glyph_cell_u32x4(pr);
                        max_q_diff = sub4[0]
                            .abs_diff(pq[0])
                            .max(sub4[1].abs_diff(pq[1]))
                            .max(sub4[2].abs_diff(pq[2]))
                            .max(sub4[3].abs_diff(pq[3]));
                        if max_q_diff <= 12 {
                            sticky_prev = Some(pc);
                        }
                    }
                }
            }

            let mut max_edge = 0u8;
            let mut mean_edge = 0u8;
            let mut jxx = 0.0f32;
            let mut jyy = 0.0f32;
            let mut jxy = 0.0f32;
            if mode_id == 0 || mode_id == 4 {
                let mut sm = 0u32;
                for sy in 0..16usize {
                    for sx in 0..8usize {
                        let (gxi, gyi, gm) = sobel_px((px0 + sx) as isize, (py0 + sy) as isize);
                        if (gm as u8) > max_edge {
                            max_edge = gm as u8;
                        }
                        sm += gm;
                        if mode_id == 0 {
                            let fx = (gxi as f32) * (1.0 / 1020.0);
                            let fy = (gyi as f32) * (2.0 / 1020.0);
                            jxx += fx * fx;
                            jyy += fy * fy;
                            jxy += fx * fy;
                        }
                    }
                }
                mean_edge = (sm >> 7) as u8;
            }

            let eff_mode = if mode_id == 4 {
                let was_b = sticky_prev.map(|c| c.flags == 3).unwrap_or(false);
                let was_q = sticky_prev.map(|c| c.flags == 2).unwrap_or(false);
                let hi_mx = if was_b { 50 } else if was_q { 58 } else { 54 };
                let hi_mn = if was_b { 20 } else if was_q { 24 } else { 22 };
                if max_edge >= hi_mx || mean_edge >= hi_mn { 1 } else { 2 }
            } else {
                mode_id
            };

            let mut cell = if eff_mode == 3 {
                let mut fg = [
                    ((sum_q[0][0] + sum_q[1][0] + 32) >> 6) as u8,
                    ((sum_q[0][1] + sum_q[1][1] + 32) >> 6) as u8,
                    ((sum_q[0][2] + sum_q[1][2] + 32) >> 6) as u8,
                ];
                let mut bg = [
                    ((sum_q[2][0] + sum_q[3][0] + 32) >> 6) as u8,
                    ((sum_q[2][1] + sum_q[3][1] + 32) >> 6) as u8,
                    ((sum_q[2][2] + sum_q[3][2] + 32) >> 6) as u8,
                ];
                if let Some(pc) = sticky_prev {
                    if pc.ch == '\u{2580}' {
                        fg = snap3(fg, pc.fg, 2);
                        bg = snap3(bg, pc.bg, 2);
                    }
                }
                GlyphCell {
                    ch: '\u{2580}',
                    fg,
                    bg,
                    flags: 1,
                    edge_mag: max_edge,
                }
            } else if eff_mode == 2 {
                let sum_r = (q_rgb[0][0] as u32) + (q_rgb[1][0] as u32) + (q_rgb[2][0] as u32) + (q_rgb[3][0] as u32);
                let sum_g = (q_rgb[0][1] as u32) + (q_rgb[1][1] as u32) + (q_rgb[2][1] as u32) + (q_rgb[3][1] as u32);
                let sum_b = (q_rgb[0][2] as u32) + (q_rgb[1][2] as u32) + (q_rgb[2][2] as u32) + (q_rgb[3][2] as u32);
                let mean_all = [((sum_r + 2) >> 2) as u8, ((sum_g + 2) >> 2) as u8, ((sum_b + 2) >> 2) as u8];
                let qerr = |p: [u8; 3], c: [u8; 3]| -> u32 {
                    let dr = (p[0] as i32) - (c[0] as i32);
                    let dg = (p[1] as i32) - (c[1] as i32);
                    let db = (p[2] as i32) - (c[2] as i32);
                    (dr * dr * 2 + dg * dg * 4 + db * db) as u32
                };
                let mut best_err = qerr(q_rgb[0], mean_all) + qerr(q_rgb[1], mean_all) + qerr(q_rgb[2], mean_all) + qerr(q_rgb[3], mean_all);
                let prev_q = sticky_prev.and_then(|c| if c.flags == 2 { Some(c.ch) } else { None });
                if best_err > 0 && (prev_q == Some(' ') || prev_q == Some('\u{2588}')) {
                    best_err = (best_err * 218) >> 8;
                }
                let mut best_mask = 0usize;
                let mut best_fg = mean_all;
                let mut best_bg = mean_all;
                if best_err > 0 {
                    for m in 1..8usize {
                        let mut fr = [0u32; 3];
                        let mut fnc = 0u32;
                        for k in 0..4 {
                            if ((m >> k) & 1) != 0 {
                                fr[0] += q_rgb[k][0] as u32;
                                fr[1] += q_rgb[k][1] as u32;
                                fr[2] += q_rgb[k][2] as u32;
                                fnc += 1;
                            }
                        }
                        let bnc = 4 - fnc;
                        let c_fg = [
                            ((fr[0] + (fnc >> 1)) / fnc) as u8,
                            ((fr[1] + (fnc >> 1)) / fnc) as u8,
                            ((fr[2] + (fnc >> 1)) / fnc) as u8,
                        ];
                        let c_bg = [
                            ((sum_r - fr[0] + (bnc >> 1)) / bnc) as u8,
                            ((sum_g - fr[1] + (bnc >> 1)) / bnc) as u8,
                            ((sum_b - fr[2] + (bnc >> 1)) / bnc) as u8,
                        ];
                        let mut err = 0u32;
                        for k in 0..4 {
                            err += if ((m >> k) & 1) != 0 { qerr(q_rgb[k], c_fg) } else { qerr(q_rgb[k], c_bg) };
                        }
                        if prev_q == Some(QUADRANT_CHARS[m]) || prev_q == Some(QUADRANT_CHARS[15 ^ m]) {
                            err = (err * 218) >> 8;
                        }
                        if err < best_err {
                            best_err = err;
                            if rgb_to_luma_u8(c_fg[0], c_fg[1], c_fg[2]) >= rgb_to_luma_u8(c_bg[0], c_bg[1], c_bg[2]) {
                                best_mask = m;
                                best_fg = c_fg;
                                best_bg = c_bg;
                            } else {
                                best_mask = 15 ^ m;
                                best_fg = c_bg;
                                best_bg = c_fg;
                            }
                        }
                    }
                }
                GlyphCell {
                    ch: QUADRANT_CHARS[best_mask],
                    fg: best_fg,
                    bg: best_bg,
                    flags: 2,
                    edge_mag: max_edge,
                }
            } else if eff_mode == 1 {
                let mut sub_rgb = [[0u8; 3]; 8];
                let mut lum = [0i32; 8];
                let mut l_min = 255i32;
                let mut l_max = 0i32;
                let mut l_sum = 0i32;
                let mut max_grad = 0u8;
                for sy in 0..4usize {
                    for sx in 0..2usize {
                        let idx = sy * 2 + sx;
                        let mut sr = [0u32; 3];
                        let mut mg = 0u32;
                        for dy in 0..4usize {
                            for dx in 0..4usize {
                                let c = load_rgb(px0 + sx * 4 + dx, py0 + sy * 4 + dy);
                                sr[0] += c[0];
                                sr[1] += c[1];
                                sr[2] += c[2];
                                let (_, _, gm) = sobel_px((px0 + sx * 4 + dx) as isize, (py0 + sy * 4 + dy) as isize);
                                if gm > mg { mg = gm; }
                            }
                        }
                        sub_rgb[idx] = [((sr[0] + 8) >> 4) as u8, ((sr[1] + 8) >> 4) as u8, ((sr[2] + 8) >> 4) as u8];
                        if (mg as u8) > max_grad { max_grad = mg as u8; }
                        let bl = rgb_to_luma_u8(sub_rgb[idx][0], sub_rgb[idx][1], sub_rgb[idx][2]) as i32;
                        let dith = if dither_on {
                            BAYER_4X4[(cy * 4 + sy) & 3][(cx * 2 + sx) & 3] as i32
                        } else {
                            0
                        };
                        let lv = (bl + dith).clamp(0, 255);
                        lum[idx] = lv;
                        if lv < l_min { l_min = lv; }
                        if lv > l_max { l_max = lv; }
                        l_sum += lv;
                    }
                }
                let bg_q8 = if mode_id == 4 { 232 } else { bg_dim_q8 };
                let (ch, fg, bg) = if (l_max - l_min) <= 8 && max_grad <= 16 {
                    let mut sr = [0u32; 3];
                    for k in 0..8 {
                        sr[0] += sub_rgb[k][0] as u32;
                        sr[1] += sub_rgb[k][1] as u32;
                        sr[2] += sub_rgb[k][2] as u32;
                    }
                    let avg = [((sr[0] + 4) >> 3) as u8, ((sr[1] + 4) >> 3) as u8, ((sr[2] + 4) >> 3) as u8];
                    let dim_bg = [
                        (((avg[0] as u32) * bg_q8) >> 8) as u8,
                        (((avg[1] as u32) * bg_q8) >> 8) as u8,
                        (((avg[2] as u32) * bg_q8) >> 8) as u8,
                    ];
                    if l_sum >= 8 * 28 {
                        if bg_q8 >= 240 { (' ', avg, avg) } else { (braille_char_from_mask(0xFF), avg, dim_bg) }
                    } else {
                        (' ', avg, dim_bg)
                    }
                } else {
                    let thresh = ((l_sum >> 3) + ((l_min + l_max) >> 1)) >> 1;
                    let mut mask = 0u8;
                    let mut fgs = [0u32; 3];
                    let mut fgn = 0u32;
                    let mut bgs = [0u32; 3];
                    let mut bgn = 0u32;
                    for j in 0..8 {
                        if lum[j] >= thresh {
                            mask |= BRAILLE_DOT_BITS[j];
                            fgs[0] += sub_rgb[j][0] as u32;
                            fgs[1] += sub_rgb[j][1] as u32;
                            fgs[2] += sub_rgb[j][2] as u32;
                            fgn += 1;
                        } else {
                            bgs[0] += sub_rgb[j][0] as u32;
                            bgs[1] += sub_rgb[j][1] as u32;
                            bgs[2] += sub_rgb[j][2] as u32;
                            bgn += 1;
                        }
                    }
                    let fg = if fgn > 0 {
                        [
                            ((fgs[0] + (fgn >> 1)) / fgn) as u8,
                            ((fgs[1] + (fgn >> 1)) / fgn) as u8,
                            ((fgs[2] + (fgn >> 1)) / fgn) as u8,
                        ]
                    } else {
                        sub_rgb[0]
                    };
                    let rbg = if bgn > 0 {
                        [
                            ((bgs[0] + (bgn >> 1)) / bgn) as u8,
                            ((bgs[1] + (bgn >> 1)) / bgn) as u8,
                            ((bgs[2] + (bgn >> 1)) / bgn) as u8,
                        ]
                    } else {
                        fg
                    };
                    let bg = [
                        (((rbg[0] as u32) * bg_q8) >> 8) as u8,
                        (((rbg[1] as u32) * bg_q8) >> 8) as u8,
                        (((rbg[2] as u32) * bg_q8) >> 8) as u8,
                    ];
                    if let Some(pc) = sticky_prev {
                        if pc.flags == 3 && max_q_diff <= 7 && max_grad <= 32 {
                            let pu = pc.ch as u32;
                            let pm_opt = if pc.ch == ' ' {
                                Some(0u8)
                            } else if (0x2800..=0x28FF).contains(&pu) {
                                Some((pu - 0x2800) as u8)
                            } else {
                                None
                            };
                            if let Some(pm) = pm_opt {
                                if (mask ^ pm).count_ones() <= 1 {
                                    mask = pm;
                                }
                            }
                        }
                    }
                    let ch = if mask == 0 { ' ' } else { braille_char_from_mask(mask) };
                    (ch, fg, bg)
                };
                GlyphCell {
                    ch,
                    fg,
                    bg,
                    flags: 3,
                    edge_mag: max_grad.max(max_edge),
                }
            } else {
                let mut v = [0.0f32; 6];
                let mut vmin = 1.0f32;
                let mut vmax = 0.0f32;
                for k in 0..6usize {
                    let (rx0, rx1, ry0, ry1) = SUBCELL_BOUNDS_8X16[k];
                    let mut sl = 0u32;
                    for y in ry0..ry1 {
                        for x in rx0..rx1 {
                            sl += load_lum((px0 + x) as isize, (py0 + y) as isize);
                        }
                    }
                    let vi = ((sl as f32) / (20.0 * 255.0)).clamp(0.0, 1.0);
                    let ex_x = if rx0 == 0 { (px0 as isize) - 2 } else { (px0 + 9) as isize };
                    let mut es = 0u32;
                    for ey in ry0..ry1 {
                        es += load_lum(ex_x, (py0 + ey) as isize);
                    }
                    let ve = ((es as f32) / (5.0 * 255.0)).clamp(0.0, 1.0);
                    let denom = vi.max(ve);
                    let sup = if denom > 1e-4 {
                        let r = (vi / denom).clamp(0.0, 1.0);
                        vi * (0.35 + 0.65 * r * r)
                    } else {
                        0.0
                    };
                    v[k] = sup;
                    if sup < vmin { vmin = sup; }
                    if sup > vmax { vmax = sup; }
                }

                let mut best_g = 0usize;
                if vmax >= 0.035 {
                    let span = vmax - vmin;
                    if span > 0.045 {
                        let inv_s = 1.0 / span;
                        let emix = ((span - 0.045) * 3.2).clamp(0.0, 1.0);
                        let t_exp = ((dir_exp - 1.0) * 0.35).clamp(0.0, 1.0);
                        for val in &mut v {
                            let n = ((*val - vmin) * inv_s).clamp(0.0, 1.0);
                            let s = n * n * (3.0 - 2.0 * n);
                            let curved = s * (1.0 - t_exp) + (s * s) * t_exp;
                            let sharp = vmin + span * curved;
                            *val = *val + emix * (sharp - *val);
                        }
                    }

                    let trace = jxx + jyy;
                    let (ngx, ngy) = if trace > 1e-5 {
                        let diff = jxx - jyy;
                        let disc = (diff * diff + 4.0 * jxy * jxy).sqrt();
                        let l1 = 0.5 * (trace + disc);
                        let coh = (disc / (trace + 1e-6)).clamp(0.0, 1.0);
                        let (nx, ny) = if jxy.abs() > 1e-6 {
                            if jxx >= jyy { (l1 - jyy, jxy) } else { (jxy, l1 - jxx) }
                        } else if jxx >= jyy {
                            (1.0, 0.0)
                        } else {
                            (0.0, 1.0)
                        };
                        let nl = (nx * nx + ny * ny).sqrt().max(1e-6);
                        let mag = ((l1.max(0.0) / 24.0).sqrt() * coh).clamp(0.0, 1.0);
                        ((nx / nl) * mag, (ny / nl) * mag)
                    } else {
                        (0.0, 0.0)
                    };

                    let g_mag = (ngx * ngx + ngy * ngy).sqrt();
                    let has_edge = g_mag > 0.06 && orient_w > 0.001;
                    let (tx, ty) = if has_edge { (-ngy / g_mag, ngx / g_mag) } else { (0.0, 0.0) };
                    let edge_str = (g_mag * 1.8).clamp(0.0, 1.0);

                    let prev_g = sticky_prev.and_then(|c| {
                        let u = c.ch as u32;
                        if c.flags == 0 && (0x20..=0x7E).contains(&u) {
                            Some((u - 0x20) as usize)
                        } else {
                            None
                        }
                    });

                    let mut best_cost = 1.0e30f32;
                    for g in 0..GLYPH_COUNT {
                        let a0 = atlas_words[g * 4];
                        let a1 = atlas_words[g * 4 + 1];
                        let a2 = atlas_words[g * 4 + 2];
                        let s = [
                            f32::from_bits(a0[0]),
                            f32::from_bits(a0[1]),
                            f32::from_bits(a0[2]),
                            f32::from_bits(a0[3]),
                            f32::from_bits(a1[0]),
                            f32::from_bits(a1[1]),
                        ];
                        let mut cost = 0.0f32;
                        for k in 0..6 {
                            let d = v[k] - s[k];
                            cost += d * d;
                        }
                        if has_edge {
                            let gx_t = f32::from_bits(a1[2]);
                            let gy_t = f32::from_bits(a1[3]);
                            let an = f32::from_bits(a2[0]);
                            let align = (tx * gx_t + ty * gy_t).abs();
                            cost += an * (1.0 - 2.0 * align) * 0.28 * orient_w * edge_str;
                        }
                        if prev_g == Some(g) {
                            cost = cost * 0.80 - 0.0022;
                        }
                        if cost < best_cost {
                            best_cost = cost;
                            best_g = g;
                        }
                    }
                }

                let bmp4 = atlas_words[best_g * 4 + 3];
                let mut fgs = [0u32; 3];
                let mut fgn = 0u32;
                let mut bgs = [0u32; 3];
                let mut bgn = 0u32;
                for by in 0..16usize {
                    let row_bits = (bmp4[by >> 2] >> ((by & 3) * 8)) & 0xFF;
                    for bx in 0..8usize {
                        let c = load_rgb(px0 + bx, py0 + by);
                        if (row_bits & (0x80 >> bx)) != 0 {
                            fgs[0] += c[0];
                            fgs[1] += c[1];
                            fgs[2] += c[2];
                            fgn += 1;
                        } else {
                            bgs[0] += c[0];
                            bgs[1] += c[1];
                            bgs[2] += c[2];
                            bgn += 1;
                        }
                    }
                }
                let raw_bg = if bgn > 0 {
                    [
                        ((bgs[0] + (bgn >> 1)) / bgn) as u8,
                        ((bgs[1] + (bgn >> 1)) / bgn) as u8,
                        ((bgs[2] + (bgn >> 1)) / bgn) as u8,
                    ]
                } else {
                    [0, 0, 0]
                };
                let fg = if fgn > 0 {
                    [
                        ((((fgs[0] + (fgn >> 1)) / fgn) * 292) >> 8).min(255) as u8,
                        ((((fgs[1] + (fgn >> 1)) / fgn) * 292) >> 8).min(255) as u8,
                        ((((fgs[2] + (fgn >> 1)) / fgn) * 292) >> 8).min(255) as u8,
                    ]
                } else {
                    raw_bg
                };
                let bg = [
                    (((raw_bg[0] as u32) * bg_dim_q8) >> 8) as u8,
                    (((raw_bg[1] as u32) * bg_dim_q8) >> 8) as u8,
                    (((raw_bg[2] as u32) * bg_dim_q8) >> 8) as u8,
                ];
                GlyphCell {
                    ch: (0x20u8 + (best_g as u8)) as char,
                    fg,
                    bg,
                    flags: 0,
                    edge_mag: max_edge,
                }
            };

            if let Some(pc) = sticky_prev {
                if cell.ch == pc.ch && max_q_diff <= 6 {
                    cell.fg = snap3(cell.fg, pc.fg, 3);
                    cell.bg = snap3(cell.bg, pc.bg, 3);
                }
            }

            out_cells[cell_idx] = pack_glyph_cell_u32x4(&cell, sub4);
        }
    }
}

// -----------------------------------------------------------------------------
// Modular Per-Archetype Specialized HLSL cs_5_0 Shader Synthesizer
//   Emits ONLY the active primary (+ optional CSG secondary) archetype body ->
//   ~15-22 KB bytecode, ~5-12 ms FXC compile time, 0 warp branch divergence!
// -----------------------------------------------------------------------------
pub fn build_omega_glyph_ubershader_hlsl() -> String {
    build_specialized_archetype_hlsl(
        SubjectArchetype::NeonHoverbikeAlley,
        Some(SubjectArchetype::MechaSentinel),
    )
}

pub fn build_specialized_archetype_hlsl(
    prim: SubjectArchetype,
    sec: Option<SubjectArchetype>,
) -> String {
    let mut out = String::with_capacity(14336);
    out.push_str(COMMON_HLSL_HEAD);

    if prim == SubjectArchetype::BlackHoleGargantua {
        out.push_str(GROUND_PLANE_NO_SDF_HLSL);
        out.push_str(BLACK_HOLE_GARGANTUA_HLSL);
        out.push_str(
            r#"
float3 eval_scene_hdr(float3 ro, float3 rd, float u, float v, float ts) {
    return shade_black_hole_gargantua(ro, rd, u, v, ts);
}
"#,
        );
    } else if prim.is_pure_2d_or_analytic() {
        out.push_str(analytic_archetype_hlsl(prim));
        out.push_str(
            r#"
float3 eval_scene_hdr(float3 ro, float3 rd, float u, float v, float ts) {
    return shade_analytic_selected(u, v, ts);
}
"#,
        );
    } else {
        let eff_sec = sec.filter(|s| !s.is_pure_2d_or_analytic());
        if prim == SubjectArchetype::Extruded3dLogoText
            || eff_sec == Some(SubjectArchetype::Extruded3dLogoText)
        {
            out.push_str(EXTRUDED_BANNER_HELPER_HLSL);
        }
        out.push_str("float eval_prim_sdf(float3 p, float ts) {\n");
        out.push_str(sdf_archetype_body_hlsl(prim));
        out.push_str("\n}\n");

        if let Some(sa) = eff_sec {
            out.push_str("float eval_sec_sdf(float3 p, float ts) {\n");
            out.push_str(sdf_archetype_body_hlsl(sa));
            out.push_str("\n}\n");
            out.push_str(
                r#"
float eval_composite_sdf(float3 p_in, float ts) {
    float rep = U[14].z;
    float3 p = p_in;
    if (rep > 0.5) {
        p.x = p_in.x - rep * floor(p_in.x / rep + 0.5);
        p.z = p_in.z - rep * floor(p_in.z / rep + 0.5);
    }
    if (U[14].y > 0.5) {
        float ma = saturate(U[14].x);
        float tw = 0.36 * sin(ma * OM_PI) * (p.y - 0.45);
        float stw = sin(tw), ctw = cos(tw);
        float3 pm = float3(p.x * ctw - p.z * stw, p.y, p.x * stw + p.z * ctw);
        float da = eval_prim_sdf(pm, ts);
        float db = eval_sec_sdf(pm, ts);
        return lerp(da, db, ma);
    }
    float d1 = eval_prim_sdf(float3(p.x + 0.95, p.y, p.z - 0.15), ts);
    float d2 = eval_sec_sdf(float3(p.x - 1.05, p.y, p.z - 0.35), ts);
    return om_smin(d1, d2, 0.22);
}
"#,
            );
        } else {
            out.push_str(
                r#"
float eval_composite_sdf(float3 p_in, float ts) {
    float rep = U[14].z;
    if (rep > 0.5) {
        float px = p_in.x - rep * floor(p_in.x / rep + 0.5);
        float pz = p_in.z - rep * floor(p_in.z / rep + 0.5);
        return eval_prim_sdf(float3(px, p_in.y, pz), ts);
    }
    return eval_prim_sdf(p_in, ts);
}
"#,
            );
        }

        out.push_str(RAYMARCH_3D_WORLD_HLSL);
        out.push_str(
            r#"
float3 eval_scene_hdr(float3 ro, float3 rd, float u, float v, float ts) {
    return shade_3d_raymarched_world((uint)(U[8].x + 0.5), ro, rd, u, v, ts);
}
"#,
        );
    }

    out.push_str(CS_MAIN_TAIL_HLSL);
    out
}

const COMMON_HLSL_HEAD: &str = r#"
cbuffer SceneCB : register(b0) {
    float4 U[16];
    uint4 BannerBits[16];
};

RWStructuredBuffer<uint> OutPixels : register(u0);

static const float OM_PI = 3.14159265359;

float fast_exp_neg(float x) {
    float c = clamp(x, 0.0, 32.0);
    float h = c * 0.25;
    float s = 1.0 + h + 0.5 * h * h;
    float s2 = s * s;
    return 1.0 / (s2 * s2);
}

float om_mod(float x, float m) {
    return x - floor(x / m) * m;
}

float om_atan2(float y, float x) {
    float ax = (abs(x) < 1e-6) ? ((x >= 0.0) ? 1e-6 : -1e-6) : x;
    return atan2(y, ax);
}

float om_hypot2(float a, float b) {
    return sqrt(a * a + b * b);
}

float om_hypot3(float a, float b, float c) {
    return sqrt(a * a + b * b + c * c);
}

float3 om_norm3(float3 v) {
    return v * rsqrt(max(dot(v, v), 1e-12));
}

float om_smin(float a, float b, float k) {
    float h = saturate(0.5 + 0.5 * (b - a) / max(k, 1e-4));
    return lerp(b, a, h) - k * h * (1.0 - h);
}

float hash11(float x) {
    return abs(frac(sin(x * 127.1) * 43758.5453));
}

float hash21(float x, float y) {
    return abs(frac(sin(x * 127.1 + y * 311.7) * 43758.5453));
}

float value_noise2(float x, float y) {
    float ix = floor(x);
    float iy = floor(y);
    float fx = x - ix;
    float fy = y - iy;
    float ux = fx * fx * (3.0 - 2.0 * fx);
    float uy = fy * fy * (3.0 - 2.0 * fy);
    float a = hash21(ix, iy);
    float b = hash21(ix + 1.0, iy);
    float c = hash21(ix, iy + 1.0);
    float d = hash21(ix + 1.0, iy + 1.0);
    return a + (b - a) * ux + (c - a) * uy + (a - b - c + d) * ux * uy;
}

float ridged_fbm(float x, float y) {
    float sum = 0.0;
    float amp = 0.55;
    [loop]
    for (int i = 0; i < 4; ++i) {
        float n = 1.0 - abs(value_noise2(x, y) * 2.0 - 1.0);
        sum += n * n * amp;
        float nx = x * 1.62 - y * 1.18;
        float ny = x * 1.18 + y * 1.62;
        x = nx;
        y = ny;
        amp *= 0.5;
    }
    return sum;
}

float sd_box3(float3 p, float3 b) {
    float3 q = abs(p) - b;
    return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0);
}

float sd_capsule_y(float3 p, float h, float r) {
    p.y -= clamp(p.y, 0.0, h);
    return length(p) - r;
}

float sd_torus_xz(float3 p, float r_maj, float r_min) {
    return om_hypot2(om_hypot2(p.x, p.z) - r_maj, p.y) - r_min;
}

uint sample_glyph_bit(uint ci, uint gx, uint gy) {
    uint4 pack = BannerBits[min(ci, 15u)];
    uint word_idx = gy >> 2u;
    uint byte_shift = (gy & 3u) << 3u;
    uint w = (word_idx == 0u) ? pack.x : ((word_idx == 1u) ? pack.y : ((word_idx == 2u) ? pack.z : pack.w));
    uint row_bits = (w >> byte_shift) & 0xFFu;
    return (row_bits >> (7u - min(gx, 7u))) & 1u;
}

float3 eval_sky_backdrop(float3 rd, float u, float v, float ts) {
    uint sky_id = (uint)(U[8].w + 0.5);
    float3 prim = U[5].xyz;
    float3 acc = U[6].xyz;
    float3 bg = U[7].xyz;
    float up_y = saturate(rd.y);
    float3 col = bg;

    if (sky_id == 3u) {
        float om = 1.0 - up_y;
        float hor = om * om * om;
        col = float3(
            bg.x + prim.x * hor * 0.72,
            bg.y + prim.y * hor * 0.45 + acc.y * 0.12,
            bg.z + acc.z * (0.25 + 0.35 * up_y)
        );
    } else if (sky_id == 4u) {
        float n = ridged_fbm(u * 1.8 + ts * 0.08, v * 1.8 - ts * 0.06);
        col = float3(
            bg.x + prim.x * n * 0.52,
            bg.y + acc.y * (1.0 - n) * 0.38,
            bg.z + (prim.z + acc.z) * n * 0.36
        );
    }

    if (sky_id != 5u) {
        float sx = floor((u + 5.0) * 26.0);
        float sy = floor((v + 5.0) * 26.0);
        float h = hash21(sx, sy);
        if (h > 0.985 && v > -0.15) {
            float tw = 0.65 + 0.35 * sin(ts * 3.5 + h * 40.0);
            float sv = (h - 0.985) * 55.0 * tw;
            col += float3(sv, sv, sv * 1.15);
        }
    }

    if (U[10].w > 0.5 && up_y > 0.01) {
        float q = sin(u * 3.2 + ts * 0.38) + cos(v * 4.4 - ts * 0.26) + sin((u - v) * 2.6 + ts * 0.22);
        float cur = fast_exp_neg(abs(q) * 1.45) * up_y;
        col += acc * float3(0.68, 0.72, 0.76) * cur;
    }

    if (U[10].z > 0.5) {
        float sx = 0.45 * cos(ts * 0.12);
        float sy = 0.52;
        float d_sun = om_hypot2(u - sx, v - sy);
        float d_moon = om_hypot2(u - (sx + 0.03 * sin(ts * 0.4)), v - sy);
        if (d_moon < 0.19) {
            float rim = fast_exp_neg((0.19 - d_moon) * 38.0) * 0.7;
            col = prim * float3(1.0, 0.7, 0.5) * rim;
        } else {
            float cor = fast_exp_neg(max(d_sun - 0.195, 0.0) * 16.5) * 1.35;
            col += float3(prim.x * cor, acc.y * cor * 0.78, acc.z * cor * 0.55);
        }
    }
    return col;
}

float3 shade_ground_surface_pattern(float wx, float wz, float3 rd, float3 sky, float g_shd, float fog, float ts) {
    float3 prim = U[5].xyz;
    float3 acc = U[6].xyz;
    uint g_id = (uint)(U[8].z + 0.5);
    float3 g_col = float3(0.0, 0.0, 0.0);
    if (g_id == 1u) {
        float m = 1.0;
        [loop]
        for (int k = 0; k < 5; ++k) {
            float a = (float)k * (2.0 * OM_PI / 5.0);
            float g = (k < 4) ? (ts * 0.04) : (-ts * 0.16);
            float pu = wx * 1.15 * cos(a) + wz * 1.15 * sin(a) + g;
            m = min(m, abs(pu - floor(pu + 0.5)));
        }
        float seam = fast_exp_neg(m * 18.0);
        g_col = float3(0.02, 0.02, 0.04) + acc * (seam * 0.85);
    } else if (g_id == 2u) {
        float w1 = sin(wx * 2.4 + ts * 2.1) * cos(wz * 1.9 - ts * 1.6);
        float w2 = sin(wx * 5.1 - ts * 3.0 + wz * 3.7) * 0.5;
        float om = 1.0 - saturate(-rd.y);
        float fres = om * om * om;
        float wg = max(w1 + w2, 0.0);
        float wg2 = wg * wg;
        float glint = wg2 * wg2 * 0.95;
        g_col = float3(0.015, 0.028, 0.055) + sky * lerp(float3(0.35, 0.40, 0.45), float3(1.0, 1.0, 1.0), fres) + acc * glint;
    } else if (g_id == 3u) {
        float gx = abs(wx * 1.3 - floor(wx * 1.3 + 0.5));
        float gz_v = (wz + ts * 2.2) * 1.3;
        float gz = abs(gz_v - floor(gz_v + 0.5));
        float ln = fast_exp_neg(min(gx, gz) * 24.0);
        g_col = float3(0.02, 0.01, 0.04) + prim * (ln * 1.05);
    } else if (g_id == 4u) {
        float n0 = ridged_fbm(wx * 0.65, wz * 0.65);
        float n = n0 * n0;
        g_col = float3(0.012, 0.015, 0.024) + prim * float3(0.34, 0.34, 0.38) * n;
    } else if (g_id == 6u) {
        int chk = (((int)floor(wx * 1.2)) + ((int)floor(wz * 1.2))) & 1;
        g_col = (chk == 0) ? (prim * float3(0.72, 0.20, 0.20)) : (acc * float3(0.75, 0.75, 0.78));
    } else {
        float rip = 0.85 + 0.15 * sin(wx * 3.0 + wz * 3.0 + ts);
        g_col = sky * float3(0.55, 0.55, 0.60) * rip;
    }
    g_col *= (0.35 + 0.65 * g_shd);
    return lerp(sky, g_col, fog);
}

float3 eval_ground_wave_normal(uint g_id, float wx, float wz, float ts) {
    if (g_id == 2u) {
        float nx = 0.055 * cos(wx * 2.4 + ts * 2.1) * cos(wz * 1.9 - ts * 1.6) + 0.025 * cos(wx * 5.1 - ts * 3.0 + wz * 3.7);
        float nz = -0.045 * sin(wx * 2.4 + ts * 2.1) * sin(wz * 1.9 - ts * 1.6) + 0.020 * cos(wx * 5.1 - ts * 3.0 + wz * 3.7);
        return om_norm3(float3(nx, 1.0, nz));
    }
    if (g_id == 5u) {
        float r = 0.014 * cos(wx * 3.0 + wz * 3.0 + ts);
        return om_norm3(float3(r, 1.0, r));
    }
    return float3(0.0, 1.0, 0.0);
}
"#;

const GROUND_PLANE_NO_SDF_HLSL: &str = r#"
float3 eval_ground_plane_simple(float3 ro, float3 rd, float ts) {
    float plane_y = -0.65;
    float tp = (plane_y - ro.y) / min(rd.y, -1e-4);
    if (tp <= 0.0 || tp > 30.0) return U[7].xyz;
    float wx = ro.x + rd.x * tp;
    float wz = ro.z + rd.z * tp;
    float fog = fast_exp_neg(tp * max(U[4].w, 0.05));
    float3 sky = eval_sky_backdrop(float3(rd.x, abs(rd.y), rd.z), 0.0, 0.25, ts);
    return shade_ground_surface_pattern(wx, wz, rd, sky, 1.0, fog, ts);
}
"#;

const BLACK_HOLE_GARGANTUA_HLSL: &str = r#"
float3 shade_black_hole_gargantua(float3 ro, float3 rd_in, float u, float v, float ts) {
    float3 prim = U[5].xyz;
    float3 acc = U[6].xyz;
    float3 bh = float3(0.0, 0.55, 0.0);
    float3 cam_to_bh = om_norm3(bh - ro);
    float r_hor = 0.52;
    float3 pos = ro;
    float3 rd = rd_in;
    float3 front_disk = float3(0.0, 0.0, 0.0);
    float3 rear_glow = float3(0.0, 0.0, 0.0);
    float min_r = 99.0;
    bool swallowed = false;
    float tilt = 0.22 * sin(ts * 0.35);
    float st = sin(tilt), ct = cos(tilt);

    [loop]
    for (int it = 0; it < 46; ++it) {
        float3 rel = pos - bh;
        float r2 = max(dot(rel, rel), 1e-4);
        float r = sqrt(r2);
        min_r = min(min_r, r);
        if (r < r_hor) {
            swallowed = true;
            break;
        }
        float dt = clamp(r * 0.15, 0.038, 0.48);
        float pull = 0.24 / (r2 * max(r, 0.35));
        float3 next_rd = om_norm3(rd - rel * (pull * dt));
        float3 next_pos = pos + next_rd * dt;

        float ya = rel.y * ct - rel.z * st;
        float3 rel_b = next_pos - bh;
        float yb = rel_b.y * ct - rel_b.z * st;
        if ((ya * yb <= 0.0 || abs(ya) < 0.045) && r > r_hor * 1.34 && r < 2.95) {
            float dz = rel.y * st + rel.z * ct;
            float rad_d = om_hypot2(rel.x, dz);
            if (rad_d > r_hor * 1.34 && rad_d < 2.90) {
                float phi = om_atan2(dz, rel.x);
                float rings = 0.55 + 0.45 * sin(rad_d * 14.0 - ts * 3.2 + phi * 2.0);
                float dop = clamp(1.0 + 0.45 * cos(phi + ts * 0.5), 0.35, 1.65);
                float fall = fast_exp_neg(abs(rad_d - r_hor * 1.55) * 1.35);
                float e = rings * dop * fall * 0.95;
                float3 c = prim * float3(1.0, 0.85, 0.70) * e + acc * float3(0.45, 0.55, 0.65) * e;
                if (dot(rel, cam_to_bh) < 0.0) front_disk += c;
                else rear_glow += c;
            }
        }
        pos = next_pos;
        rd = next_rd;
        if (r > 14.0 || (r > 3.15 && dot(rel_b, rd) > 0.0)) break;
    }

    if (swallowed) return front_disk;

    float photon = fast_exp_neg(max(min_r - r_hor * 1.04, 0.0) * 26.0) * 1.15;
    rear_glow += acc * photon;
    uint g_id = (uint)(U[8].z + 0.5);
    float3 bg;
    if (rd.y < -0.03 && g_id != 0u) {
        bg = eval_ground_plane_simple(ro, rd, ts);
        float refl_gain = U[13].y;
        float tp = (-0.65 - ro.y) / min(rd.y, -1e-4);
        if (refl_gain > 0.01 && tp > 0.0 && tp <= 30.0) {
            float wx = ro.x + rd.x * tp;
            float wz = ro.z + rd.z * tp;
            float3 gn = eval_ground_wave_normal(g_id, wx, wz, ts);
            float d_rg = dot(rd, gn);
            float3 rd_r = om_norm3(float3(rd.x - 2.0 * d_rg * gn.x, max(rd.y - 2.0 * d_rg * gn.y, 0.015), rd.z - 2.0 * d_rg * gn.z));
            float3 gp = float3(wx, -0.65, wz);
            float3 to_bh = bh - gp;
            float t_ca = max(dot(to_bh, rd_r), 0.0);
            float d_bh = length(to_bh - rd_r * t_ca);
            float gfog = fast_exp_neg(tp * max(U[4].w, 0.05));
            float om_f = 1.0 - saturate(-rd.y);
            float fres_w = clamp((0.30 + 0.70 * om_f * om_f * om_f) * refl_gain, 0.0, 0.90) * gfog;
            if (d_bh < r_hor * 0.98) {
                bg *= (1.0 - 0.78 * fres_w);
            } else {
                bg += acc * (fast_exp_neg(max(d_bh - r_hor * 1.05, 0.0) * 18.0) * 1.05 * fres_w);
            }
            float3 n_disk = float3(0.0, ct, -st);
            float denom_d = dot(rd_r, n_disk);
            if (abs(denom_d) > 1e-3) {
                float t_d = dot(to_bh, n_disk) / denom_d;
                if (t_d > 0.0 && t_d < 18.0) {
                    float3 hp = gp + rd_r * t_d - bh;
                    float dz = hp.y * st + hp.z * ct;
                    float rad_d = om_hypot2(hp.x, dz);
                    if (rad_d > r_hor * 1.30 && rad_d < 2.95) {
                        float phi = om_atan2(dz, hp.x);
                        float rings = 0.55 + 0.45 * sin(rad_d * 14.0 - ts * 3.2 + phi * 2.0);
                        float dop = clamp(1.0 + 0.45 * cos(phi + ts * 0.5), 0.35, 1.65);
                        float fall = fast_exp_neg(abs(rad_d - r_hor * 1.55) * 1.25);
                        float e = rings * dop * fall * 1.05 * fres_w;
                        bg += prim * float3(1.0, 0.85, 0.70) * e + acc * float3(0.45, 0.55, 0.65) * e;
                    }
                }
            }
        }
    } else {
        bg = eval_sky_backdrop(rd, u, v, ts);
    }
    return bg + front_disk + rear_glow;
}
"#;

const EXTRUDED_BANNER_HELPER_HLSL: &str = r#"
float eval_extruded_banner_sdf(float3 p, float ts) {
    float ang = 0.24 * sin(ts * 0.65);
    float sa = sin(ang), ca = cos(ang);
    float x = p.x * ca - p.z * sa;
    float y = p.y - 0.68;
    float z = p.x * sa + p.z * ca;

    int n = clamp((int)(U[12].w + 0.5), 1, 10);
    float cw = clamp(3.4 / (float)max(n, 3), 0.42, 0.76);
    float ch_h = cw * 1.85;
    float half_w = (float)n * cw * 0.5;
    float half_h = ch_h * 0.5;

    float plinth = sd_box3(float3(x, y + half_h + 0.16, z), float3(half_w + 0.22, 0.09, 0.30));
    float slab_bound = sd_box3(float3(x, y, z), float3(half_w + 0.12, half_h + 0.12, 0.24));
    if (slab_bound > 0.16) {
        return min(slab_bound, plinth);
    }

    float lx = x + half_w;
    int base_cx = clamp((int)floor(lx / cw), 0, n - 1);
    float pix_rx = cw / 15.0;
    float pix_ry = ch_h / 30.0;
    float min_2d = 0.095;

    [loop]
    for (int c_off = -1; c_off <= 1; ++c_off) {
        int ci = clamp(base_cx + c_off, 0, n - 1);
        float cell_x0 = -half_w + (float)ci * cw;
        int gx0 = clamp((int)floor(((x - cell_x0) / cw) * 8.0), 0, 7);
        int gy0 = clamp((int)floor(((half_h - y) / ch_h) * 16.0), 0, 15);
        [loop]
        for (int dy = -2; dy <= 2; ++dy) {
            uint ry = (uint)clamp(gy0 + dy, 0, 15);
            [loop]
            for (int dx = -2; dx <= 2; ++dx) {
                uint rx = (uint)clamp(gx0 + dx, 0, 7);
                if (sample_glyph_bit((uint)ci, rx, ry) != 0u) {
                    float px_c = cell_x0 + ((float)rx + 0.5) * (cw / 8.0);
                    float py_c = half_h - ((float)ry + 0.5) * (ch_h / 16.0);
                    float d_box = max(abs(x - px_c) - pix_rx, abs(y - py_c) - pix_ry);
                    min_2d = min(min_2d, d_box);
                }
            }
        }
    }
    float dz = abs(z) - 0.18;
    float outside = om_hypot2(max(min_2d, 0.0), max(dz, 0.0));
    float inside = min(max(min_2d, dz), 0.0);
    float letters = (outside + inside - 0.016) * 0.80;
    return min(letters, plinth);
}
"#;

const RAYMARCH_3D_WORLD_HLSL: &str = r#"
float3 estimate_subject_normal(float3 p, float ts) {
    float3 acc = float3(0.0, 0.0, 0.0);
    [loop]
    for (int k = 0; k < 4; ++k) {
        float3 v = (k == 0) ? float3( 1.0, -1.0, -1.0) :
                   (k == 1) ? float3(-1.0, -1.0,  1.0) :
                   (k == 2) ? float3(-1.0,  1.0, -1.0) :
                              float3( 1.0,  1.0,  1.0);
        acc += v * eval_composite_sdf(p + v * 0.0045, ts);
    }
    return om_norm3(acc);
}

float calc_ao(float3 p, float3 n, float ts) {
    float occ = 0.0;
    float sca = 1.0;
    [loop]
    for (int i = 1; i <= 4; ++i) {
        float h = 0.04 + 0.09 * (float)i;
        float d = eval_composite_sdf(p + n * h, ts);
        occ += max(h - d, 0.0) * sca;
        sca *= 0.68;
    }
    return clamp(1.0 - 2.4 * occ, 0.22, 1.0);
}

float calc_soft_shadow(float3 ro, float3 rd, float ts) {
    float res = 1.0;
    float t = 0.06;
    [loop]
    for (int it = 0; it < 6; ++it) {
        float h = eval_composite_sdf(ro + rd * t, ts);
        if (h < 0.003) return 0.18;
        res = min(res, clamp(8.0 * h / t, 0.18, 1.0));
        t += clamp(h, 0.06, 0.45);
        if (t > 4.2) break;
    }
    return res;
}

float eval_archetype_emissive(uint id, float3 p, float3 n, float ts) {
    if (id == 4u) {
        float wx = abs(frac(p.x * 7.5));
        float wy = abs(frac(p.y * 9.0));
        float wz = abs(frac(p.z * 7.5));
        if (((wx > 0.25 && wx < 0.75) || (wz > 0.25 && wz < 0.75)) && wy > 0.28 && wy < 0.72 && abs(n.y) < 0.4) {
            float h = hash21(floor(p.x * 4.0), floor(p.y * 9.0) + floor(p.z * 4.0));
            return (h > 0.42) ? 1.35 : 0.05;
        }
        return 0.0;
    }
    if (id == 17u || id == 45u) {
        float rxz = om_hypot2(p.x, p.z);
        float crater = fast_exp_neg(rxz * 2.0) * 1.9;
        float ang = om_atan2(p.z, p.x);
        float riv = fast_exp_neg(abs(sin(ang * 4.0 + rxz * 2.5 - ts * 0.8)) * 9.0) * saturate(1.2 - p.y);
        return crater + riv * 1.4;
    }
    if (id == 32u) return 1.15 + 0.55 * sin(p.x * 5.0 - ts * 4.0);
    if (id == 27u || id == 34u) {
        float vis = fast_exp_neg(abs(p.y - 1.18) * 22.0) * ((abs(p.x) < 0.36) ? 2.4 : 0.0);
        float cr = fast_exp_neg(om_hypot2(p.x, p.y - 0.42) * 7.0) * 2.1;
        return vis + cr;
    }
    if (id == 38u || id == 43u) return fast_exp_neg(abs(p.y + 0.28) * 16.0) * 1.65;
    if (id == 61u) {
        float rn = abs(sin(p.y * 14.0) * cos(p.x * 18.0));
        return (rn > 0.68 && abs(p.x) < 0.36) ? 1.95 : 0.08;
    }
    if (id == 28u || id == 50u) return 0.85 + 0.55 * sin(p.y * 6.0 - ts * 3.2);
    if (id == 57u) return 0.95 + 0.75 * sin(om_atan2(p.z, p.x) * 6.0 + p.y * 8.0 - ts * 5.0);
    if (id == 63u) {
        float rn = abs(frac(p.y * 8.0 + ts * 5.0 + hash11(floor(p.x * 6.0)) * 11.0) - 0.5);
        return fast_exp_neg(rn * 14.0) * 1.85;
    }
    if (id == 64u || id == 68u) return fast_exp_neg(max(om_hypot3(p.x, p.y - 0.55, p.z) - 0.50, 0.0) * 3.5) * 1.75;
    if (id == 120u || id == 121u || id == 90u || id == 95u) return 0.95 + 0.65 * sin(p.y * 7.0 - ts * 4.5 + p.x * 3.0);
    if (id == 115u || id == 119u) return fast_exp_neg(max(p.y + 0.45, 0.0) * 2.8) * 1.55;
    return 0.32 * (0.5 + 0.5 * sin(p.x * 4.2 + ts) * cos(p.y * 4.2 - ts * 0.6));
}

float domain_cell_step_cap(float rep, float3 p, float3 rd) {
    if (rep <= 0.5) return 1e9;
    float half_r = rep * 0.5;
    float px = p.x - rep * floor(p.x / rep + 0.5);
    float pz = p.z - rep * floor(p.z / rep + 0.5);
    float sx = (rd.x >= 0.0) ? 1.0 : -1.0;
    float sz = (rd.z >= 0.0) ? 1.0 : -1.0;
    float tx = (half_r - px * sx) / max(abs(rd.x), 1e-3);
    float tz = (half_r - pz * sz) / max(abs(rd.z), 1e-3);
    return max(min(tx, tz), 0.0) + 0.045;
}

float3 shade_3d_raymarched_world(uint id, float3 ro, float3 rd, float u, float v, float ts) {
    float dist = 0.0;
    bool hit = false;
    float glow_accum = 0.0;
    float rep_p = U[14].z;
    int max_it = (rep_p > 0.5) ? 54 : 42;

    [loop]
    for (int it = 0; it < max_it; ++it) {
        float3 p = ro + rd * dist;
        float d = eval_composite_sdf(p, ts);
        glow_accum += fast_exp_neg(abs(d) * 14.0) * 0.008;
        if (d < 0.0055) {
            hit = true;
            break;
        }
        dist += min(d * 0.82, domain_cell_step_cap(rep_p, p, rd));
        if (dist > 20.0) break;
    }

    float3 prim = U[5].xyz;
    float3 acc = U[6].xyz;
    uint g_id = (uint)(U[8].z + 0.5);
    float3 light_dir = om_norm3(float3(0.55, 0.78, -0.32));

    // Unified single-site shadow march (serves EITHER hit surface OR missed ground plane!)
    float3 hit_p = ro + rd * dist;
    float3 hit_n = hit ? estimate_subject_normal(hit_p, ts) : float3(0.0, 1.0, 0.0);
    float ground_tp = (!hit && rd.y < -0.02 && g_id != 0u) ? ((-0.65 - ro.y) / min(rd.y, -1e-4)) : -1.0;
    bool valid_ground = (!hit && ground_tp > 0.0 && ground_tp <= 30.0);

    float shd = 1.0;
    if (U[9].w > 0.5 && (hit || valid_ground)) {
        float3 shd_ro = hit
            ? (hit_p + hit_n * 0.015)
            : float3(ro.x + rd.x * ground_tp, -0.63, ro.z + rd.z * ground_tp);
        shd = calc_soft_shadow(shd_ro, light_dir, ts);
    }

    float3 bg_or_lit;
    if (hit) {
        float ao = (U[9].w > 0.5) ? calc_ao(hit_p, hit_n, ts) : 1.0;
        float ndl = max(dot(hit_n, light_dir), 0.0) * shd;
        float3 view_d = -rd;
        float om = saturate(1.0 - max(dot(hit_n, view_d), 0.0));
        float fres = om * om * om;
        float3 half_v = om_norm3(light_dir + view_d);
        float s_dot = max(dot(hit_n, half_v), 0.0);
        float s2 = s_dot * s_dot;
        float s4 = s2 * s2;
        float s8 = s4 * s4;
        float spec_hi = s8 * s8 * s2 * shd;

        float emissive = eval_archetype_emissive(id, hit_p, hit_n, ts);
        if (U[14].y > 0.5) {
            uint sec_id = (uint)(U[8].y + 0.5);
            emissive = lerp(emissive, eval_archetype_emissive(sec_id, hit_p, hit_n, ts), saturate(U[14].x));
        }
        float fog = fast_exp_neg(dist * U[4].w);
        float3 sky_fog = eval_sky_backdrop(rd, u, v, ts);

        uint body_id = (U[14].y > 0.5 && U[14].x >= 0.5) ? (uint)(U[8].y + 0.5) : id;
        float body_scale = (0.16 * ao) + 0.88 * ndl;
        if (body_id == 4u) body_scale = (0.09 * ao) + 0.24 * ndl;
        else if (body_id == 26u) body_scale = (hit_p.y < 0.12) ? ((0.10 * ao) + 0.28 * ndl) : ((0.35 * ao) + 0.95 * ndl);
        else if (body_id == 52u) body_scale = (0.14 * ao) + 0.64 * ndl;
        else if (body_id == 60u) body_scale = (0.25 * ao) + 0.95 * ndl;

        float3 lit = prim * body_scale + acc * (fres * 1.05 * ao + emissive * 0.82) + float3(0.95, 0.95, 1.05) * spec_hi;
        if (id == 60u) {
            float3 rd_c = om_norm3(rd - hit_n * (2.0 * dot(rd, hit_n)));
            float3 env_c;
            if (rd_c.y < -0.02 && g_id != 0u) {
                float c_tp = (-0.65 - hit_p.y) / min(rd_c.y, -1e-4);
                if (c_tp > 0.0 && c_tp <= 30.0) {
                    float cwx = hit_p.x + rd_c.x * c_tp;
                    float cwz = hit_p.z + rd_c.z * c_tp;
                    float cfog = fast_exp_neg(c_tp * max(U[4].w, 0.05));
                    float3 csky = eval_sky_backdrop(float3(rd_c.x, abs(rd_c.y), rd_c.z), 0.0, 0.25, ts);
                    env_c = shade_ground_surface_pattern(cwx, cwz, rd_c, csky, 1.0, cfog, ts);
                } else {
                    env_c = U[7].xyz;
                }
            } else {
                env_c = eval_sky_backdrop(rd_c, rd_c.x, rd_c.y, ts);
            }
            float cmix = clamp(0.52 + 0.36 * fres, 0.0, 0.88);
            lit = lerp(lit, env_c, cmix) + float3(0.75, 0.75, 0.85) * spec_hi;
        }
        bg_or_lit = lerp(sky_fog, lit, fog);
    } else {
        float3 bg;
        if (valid_ground) {
            float wx = ro.x + rd.x * ground_tp;
            float wz = ro.z + rd.z * ground_tp;
            float gfog = fast_exp_neg(ground_tp * max(U[4].w, 0.05));
            float3 gsky = eval_sky_backdrop(float3(rd.x, abs(rd.y), rd.z), 0.0, 0.25, ts);
            bg = shade_ground_surface_pattern(wx, wz, rd, gsky, shd, gfog, ts);

            float refl_gain = U[13].y;
            if (refl_gain > 0.01 && g_id != 4u) {
                float3 gn = eval_ground_wave_normal(g_id, wx, wz, ts);
                float d_rg = dot(rd, gn);
                float3 rd_refl = om_norm3(float3(rd.x - 2.0 * d_rg * gn.x, max(rd.y - 2.0 * d_rg * gn.y, 0.015), rd.z - 2.0 * d_rg * gn.z));
                float3 ro_refl = float3(wx, -0.632, wz);
                float r_dist = 0.04;
                bool r_hit = false;
                float r_last_d = 1.0;
                float r_glow = 0.0;
                [loop]
                for (int rit = 0; rit < 16; ++rit) {
                    float3 rp = ro_refl + rd_refl * r_dist;
                    float ds = eval_composite_sdf(rp, ts);
                    r_last_d = ds;
                    r_glow += fast_exp_neg(abs(ds) * 12.0) * 0.014;
                    if (ds < 0.012) {
                        r_hit = true;
                        break;
                    }
                    r_dist += min(clamp(ds * 0.90, 0.035, 0.85), domain_cell_step_cap(rep_p, rp, rd_refl));
                    if (r_dist > 11.0) break;
                }
                float om_f = 1.0 - saturate(-rd.y);
                float fres_w = clamp((0.32 + 0.68 * om_f * om_f * om_f) * refl_gain, 0.0, 0.92) * gfog;
                if (r_hit) {
                    float3 rp = ro_refl + rd_refl * r_dist;
                    float r_ndl = saturate((eval_composite_sdf(rp + light_dir * 0.035, ts) - r_last_d) / 0.035);
                    float r_em = eval_archetype_emissive(id, rp, float3(0.0, 1.0, 0.0), ts);
                    if (U[14].y > 0.5) r_em = lerp(r_em, eval_archetype_emissive((uint)(U[8].y + 0.5), rp, float3(0.0, 1.0, 0.0), ts), saturate(U[14].x));
                    float3 r_lit = prim * (0.20 + 0.82 * r_ndl) + acc * (0.24 + r_em * 0.85);
                    float w_mix = clamp(fres_w * fast_exp_neg(r_dist * 0.12), 0.0, 0.90);
                    bg = lerp(bg, r_lit, w_mix);
                }
                bg += acc * (r_glow * refl_gain * 0.65 * gfog);
            }
        } else if (rd.y < -0.02 && g_id != 0u) {
            bg = U[7].xyz;
        } else {
            bg = eval_sky_backdrop(rd, u, v, ts);
        }

        if (id == 47u && v > -0.15) {
            float bang = sin(ts * 1.2) * 0.85;
            float bd = max(abs(u - (v - 0.35) * bang * 2.2) / (0.08 + abs(u) * 0.35), 0.0);
            bg += acc * float3(1.0, 0.95, 0.7) * (fast_exp_neg(bd * 1.8) * 0.85);
        } else if (id == 61u && v > -0.2) {
            float pb = fast_exp_neg(abs(u) * 12.0) * 0.95;
            bg += acc * float3(0.6, 1.0, 1.2) * pb;
        }
        bg += acc * (glow_accum * 0.55);
        bg_or_lit = bg;
    }

    if (U[13].z > 0.01) {
        float2 s_uv = (U[10].z > 0.5) ? float2(0.45 * cos(ts * 0.12), 0.52) : float2(0.32 * cos(ts * 0.10), 0.36);
        float3 sun_dir = om_norm3(U[2].xyz * U[1].w + U[3].xyz * s_uv.x + U[4].xyz * s_uv.y);
        float cos_th = dot(rd, sun_dir);
        if (cos_th > 0.18) {
            float denom = max(1.4624 - 1.36 * cos_th, 0.095);
            float hg = min((0.5376 / (denom * sqrt(denom))) * 0.14, 0.82);
            float ang_s = om_atan2(v - s_uv.y, u - s_uv.x + 1e-5);
            float spk0 = 0.5 + 0.5 * sin(ang_s * 11.0 + ts * 0.35) * cos(ang_s * 7.0 - ts * 0.22);
            float spokes = 0.30 + 0.70 * spk0 * spk0;
            float hit_atten = hit ? 0.34 : 1.0;
            float m_max = min(hit ? dist : (valid_ground ? ground_tp : 7.5), 7.5);
            float jit = hash21(u * 137.0, v * 149.0);
            float sh_acc = 0.0;
            [loop]
            for (int gs = 0; gs < 6; ++gs) {
                float t_s = 0.55 + ((float)gs + jit) * 0.90;
                if (t_s < m_max) {
                    float3 sp = ro + rd * t_s;
                    float d_occ = eval_composite_sdf(sp + sun_dir * 0.48, ts);
                    sh_acc += saturate(d_occ * 4.5 - 0.08) * fast_exp_neg(max(sp.y + 0.55, 0.0) * 0.42) * (1.0 / 6.0);
                }
            }
            bg_or_lit += (prim * float3(0.92, 0.74, 0.52) + acc * float3(0.52, 0.48, 0.36)) * (sh_acc * hg * spokes * hit_atten * U[13].z * 0.54);
        }
    }

    if (U[14].w > 0.5 && (U[6].w > 0.01 || U[7].w > 0.01)) {
        float scene_depth = hit ? dist : (valid_ground ? ground_tp : 14.0);
        float jit_w = hash21(u * 173.0 + 11.0, v * 197.0 + 7.0);
        float seed_f = U[11].z;

        if (U[6].w > 0.01) {
            float r_acc = 0.0;
            [loop]
            for (int sh = 0; sh < 4; ++sh) {
                float t_r = 1.10 + ((float)sh + jit_w * 0.55) * 1.45;
                if (t_r < scene_depth) {
                    float3 wp = ro + rd * t_r;
                    float sc = 2.8 + (float)sh * 0.65;
                    float rx = (wp.x + wp.y * 0.16 + ts * 0.45) * sc;
                    float rz = (wp.z + wp.y * 0.10) * sc;
                    float ix = floor(rx), iz = floor(rz);
                    float h = hash21(ix * 1.7 + seed_f, iz * 2.3 + (float)sh * 19.0);
                    if (h > 0.64) {
                        float cx = 0.22 + 0.56 * h;
                        float cz = 0.22 + 0.56 * hash21(iz + 5.1, ix + 9.7);
                        float d_rad = om_hypot2(frac(rx) - cx, frac(rz) - cz);
                        float drop_y = frac(wp.y * 1.25 + ts * (5.2 + h * 3.2) + h * 13.0);
                        r_acc += fast_exp_neg(d_rad * 13.5) * fast_exp_neg(drop_y * 5.8) / (0.65 + 0.30 * t_r);
                    }
                }
            }
            if (valid_ground && ground_tp < 13.0) {
                float gwx = (ro.x + rd.x * ground_tp) * 2.2;
                float gwz = (ro.z + rd.z * ground_tp) * 2.2;
                float gix = floor(gwx), giz = floor(gwz);
                float rh = hash21(gix, giz);
                if (rh > 0.44) {
                    float rcx = 0.28 + 0.44 * rh;
                    float rcz = 0.28 + 0.44 * hash21(giz + 3.1, gix + 7.9);
                    float rip_r = frac(ts * (1.3 + rh * 0.7) + rh * 5.0) * 0.38;
                    float d_rip = abs(om_hypot2(frac(gwx) - rcx, frac(gwz) - rcz) - rip_r);
                    r_acc += fast_exp_neg(d_rip * 26.0) * max(1.0 - rip_r * 2.4, 0.0) * fast_exp_neg(ground_tp * 0.15) * 0.92;
                }
            }
            bg_or_lit += (float3(0.28, 0.36, 0.48) + acc * float3(0.65, 0.82, 1.05)) * (r_acc * U[6].w * 1.18);
        }

        if (U[7].w > 0.01) {
            float p_dir = (U[9].z > 0.5) ? -1.0 : 1.0;
            float flk_acc = 0.0;
            [loop]
            for (int sh = 0; sh < 4; ++sh) {
                float t_p = 1.05 + ((float)sh + jit_w * 0.50) * 1.48;
                if (t_p < scene_depth) {
                    float3 wp = ro + rd * t_p;
                    float sc = 1.75 + (float)sh * 0.55;
                    float gx = wp.x * sc + sin(ts * 0.55 + wp.y * 0.85 + (float)sh) * 0.38;
                    float gy = wp.y * sc + p_dir * ts * (1.25 + (float)sh * 0.25);
                    float gz = wp.z * sc + cos(ts * 0.48 + wp.x * 0.75 + (float)sh * 1.7) * 0.38;
                    float ix = floor(gx), iy = floor(gy), iz = floor(gz);
                    float h1 = hash21(ix + iz * 17.0 + seed_f, iy + (float)sh * 31.0);
                    if (h1 > 0.70) {
                        float cx = 0.22 + 0.56 * h1;
                        float cy = 0.22 + 0.56 * hash21(iy + 7.3, ix + 13.1);
                        float cz = 0.22 + 0.56 * hash21(iz + 3.7, iy + 19.3);
                        float d3 = om_hypot3(frac(gx) - cx, frac(gy) - cy, frac(gz) - cz);
                        flk_acc += fast_exp_neg(d3 * 14.5) / (0.55 + 0.26 * t_p);
                    }
                }
            }
            float3 p_col = (U[9].z > 0.5) ? float3(1.65, 0.72, 0.18) : float3(1.25, 1.35, 1.50);
            bg_or_lit += p_col * (flk_acc * U[7].w * 1.15);
        }
    }
    return bg_or_lit;
}
"#;

const CS_MAIN_TAIL_HLSL: &str = r#"
[numthreads(16, 16, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID) {
    uint width = (uint)(U[0].x + 0.5);
    uint height = (uint)(U[0].y + 0.5);
    if (dtid.x >= width || dtid.y >= height) return;

    float ts = U[0].z;
    float aspect = U[0].w;
    float raw_u = (2.0 * (((float)dtid.x + 0.5) / U[0].x) - 1.0) * aspect;
    float raw_v = 1.0 - 2.0 * (((float)dtid.y + 0.5) / U[0].y);

    float cos_r = U[2].w;
    float sin_r = U[3].w;
    float u = raw_u * cos_r - raw_v * sin_r;
    float v = raw_u * sin_r + raw_v * cos_r;

    float3 ro = U[1].xyz;
    float zoom = U[1].w;
    float3 fwd = U[2].xyz;
    float3 right = U[3].xyz;
    float3 up = U[4].xyz;
    float3 rd = om_norm3(fwd * zoom + right * u + up * v);

    float u_sc = (U[13].x > 0.5 && U[15].w > 0.5) ? (u * U[15].x + U[15].y) : u;
    float v_sc = (U[13].x > 0.5 && U[15].w > 0.5) ? (v * U[15].x + U[15].z) : v;
    float3 hdr = eval_scene_hdr(ro, rd, u_sc, v_sc, ts);

    float3 acc = U[6].xyz;
    bool use_2d_weather = (U[14].w < 0.5) || (U[13].x > 0.5);
    float rain_amt = U[6].w;
    if (use_2d_weather && rain_amt > 0.01) {
        float ru = u * 18.0 + v * 3.5 + ts * 1.8;
        float h = hash11(floor(ru) * 19.7 + U[11].z);
        float dy = frac(v * 2.5 + ts * (4.5 + h * 3.0) + h * 17.0);
        float r_int = fast_exp_neg(abs(frac(ru) - 0.5) * 26.0) * fast_exp_neg(dy * 7.5) * rain_amt * 0.85;
        hdr += acc * float3(0.6, 0.8, 1.1) * r_int;
    }

    float snow_amt = U[7].w;
    if (use_2d_weather && snow_amt > 0.01) {
        float p_dir = (U[9].z > 0.5) ? -1.0 : 1.0;
        float flk = 0.0;
        [loop]
        for (int ly = 0; ly < 2; ++ly) {
            float sc = (ly == 0) ? 9.0 : 15.0;
            float gx = u * sc + sin(ts * 0.4 + (float)ly * 2.1) * 0.8;
            float gy = v * sc + p_dir * ts * (1.3 + (float)ly * 0.7);
            float ix = floor(gx), iy = floor(gy);
            float jx = hash21(ix, iy + (float)ly * 31.0);
            if (jx > 0.55) {
                float jy = hash21(iy + 7.3, ix + 13.1);
                flk += fast_exp_neg(om_hypot2(frac(gx) - (0.2 + 0.6 * jx), frac(gy) - (0.2 + 0.6 * jy)) * 18.0);
            }
        }
        float3 p_col = (U[9].z > 0.5) ? float3(1.65, 0.72, 0.18) : float3(1.25, 1.35, 1.50);
        hdr += p_col * (flk * snow_amt * 0.75);
    }

    float lgt_gain = U[9].x;
    if (lgt_gain > 0.01) {
        float fc = frac(ts * 1.35 + U[11].w * 0.1);
        float act = (fc < 0.22) ? (1.0 - fc / 0.22) : ((fc > 0.55 && fc < 0.67) ? (1.0 - (fc - 0.55) / 0.12) : 0.0);
        if (act > 0.01 && v > -0.25) {
            float bid = floor(ts * 1.35);
            float bx0 = (hash11(bid * 11.3) - 0.5) * 1.1;
            float jag = sin(v * 11.0 + bid) * 0.07 + cos(v * 27.0) * 0.03;
            float db = abs(u - (bx0 + jag + (1.0 - v) * 0.12));
            float bolt = (fast_exp_neg(db * 55.0) * 2.2 + fast_exp_neg(db * 9.0) * 0.35) * act * lgt_gain;
            hdr += float3(1.15, 1.35, 1.65) * bolt;
        }
    }

    float shk_gain = U[9].y;
    if (shk_gain > 0.01) {
        float r = om_hypot2(u, v);
        float wr = om_mod(ts * 0.75, 1.85);
        float fd = max(1.0 - wr / 1.85, 0.0);
        hdr += acc * (fast_exp_neg(abs(r - wr) * 22.0) * fd * shk_gain);
    }

    if (U[10].x > 0.5 && (dtid.y & 1u) == 1u) {
        hdr *= float3(0.74, 0.74, 0.78);
    }
    if (U[10].y > 0.5 && abs(v) > 0.78) {
        hdr *= float3(0.06, 0.06, 0.08);
    }



    float max_pre = max(hdr.x, max(hdr.y, hdr.z));
    bool is_singularity = (max_pre < 1e-4);

    float vig = clamp(1.0 - 0.16 * (u * u * 0.5 + v * v), 0.32, 1.0);
    hdr *= (vig * U[5].w);

    if (U[11].x > 0.5) {
        float lum = dot(hdr, float3(0.2126, 0.7152, 0.0722));
        hdr = float3(lum, lum, lum * 1.04);
    }

    float max_hdr = max(hdr.x, max(hdr.y, hdr.z));
    uint glow7 = min((uint)(max(max_hdr - 0.78, 0.0) * 72.0 + 0.5), 127u);
    uint meta8 = is_singularity ? 0x80u : glow7;

    float3 x = clamp(hdr, 0.0, 8.0);
    float3 mapped = saturate((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14));
    float3 srgb = pow(max(mapped, 1e-6), 1.0 / 2.2);
    uint3 rgb8 = (uint3)(saturate(srgb) * 255.0 + 0.5);

    OutPixels[dtid.y * width + dtid.x] = rgb8.x | (rgb8.y << 8u) | (rgb8.z << 16u) | (meta8 << 24u);
}
"#;

fn analytic_archetype_hlsl(arch: SubjectArchetype) -> &'static str {
    match arch {
        SubjectArchetype::SpiralGalaxyNebula => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz;
    float gx = u * 1.15, gy = v * 1.85;
    float r = max(om_hypot2(gx, gy), 1e-4);
    float ang = om_atan2(gy, gx) - ts * 0.32;
    float c0 = 0.5 + 0.5 * cos(ang * 2.0 - log(r * 4.8) * 2.6);
    float arm = c0 * c0 * c0 * fast_exp_neg(r * 1.35);
    float dust = ridged_fbm(gx * 3.5 + ts * 0.1, gy * 3.5);
    float core = fast_exp_neg(r * 5.2) * 1.65;
    float3 sky = eval_sky_backdrop(float3(0.0, 0.4, 1.0), u, v, ts);
    return sky + float3(prim.x * (arm * (0.7 + 0.6 * dust)) + acc.x * core, prim.y * (arm * 0.85) + acc.y * core * 0.92, acc.z * (arm * 1.10) + core * 0.85);
}
"#
        }
        SubjectArchetype::E8VoronoiLattice => {
            r#"
float2 d8_pair(float x[8], float shift) {
    int sum_i = 0;
    float d2_base = 0.0, max_abs = 0.0, min_abs = 1.0;
    [unroll]
    for (int i = 0; i < 8; ++i) {
        float u = x[i] - shift;
        float fl = floor(u + 0.5);
        sum_i += (int)fl;
        float af = abs(u - fl);
        d2_base += af * af;
        max_abs = max(max_abs, af);
        min_abs = min(min_abs, af);
    }
    float min_delta = 1.0 - 2.0 * max_abs;
    float max_delta = 2.0 * min_abs - 1.0;
    return ((sum_i & 1) == 0)
        ? float2(d2_base, d2_base + max(min_delta, 0.02))
        : float2(d2_base + min_delta, d2_base + max(min_delta + 0.04, 1.0 + max_delta));
}
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz, bg = U[7].xyz;
    float r = om_hypot2(u, v);
    float zm = 2.6 + 0.35 * sin(ts * 0.5);
    float wx = u * zm + cos(ts * 0.22) * 0.6;
    float wy = v * zm + sin(ts * 0.19) * 0.6;
    float x8[8] = { wx * 0.85, wy * 0.85, (wx + wy) * 0.60, (wx - wy) * 0.60, wx * 0.42 - wy * 0.71, wy * 0.42 + wx * 0.71, ts * 0.32, sin(r * 2.1 - ts * 0.6) * 0.5 };
    float2 fa = d8_pair(x8, 0.0), fb = d8_pair(x8, 0.5);
    float f1 = min(fa.x, fb.x);
    float f2 = min(max(fa.x, fb.x), min(fa.y, fb.y));
    return bg + prim * fast_exp_neg(saturate(f2 - f1) * 15.0) + acc * fast_exp_neg(abs(r - 0.82) * 14.0);
}
"#
        }
        SubjectArchetype::PoincareKleinian => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz, bg = U[7].xyz;
    float r = om_hypot2(u, v);
    if (r >= 0.96) return bg + acc * fast_exp_neg(abs(r - 0.96) * 28.0);
    float sr = sin(ts * 0.24), cr = cos(ts * 0.24);
    float zx = (u * cr - v * sr) * 0.98, zy = (u * sr + v * cr) * 0.98;
    uint inv_cnt = 0u;
    [loop]
    for (int it = 0; it < 12; ++it) {
        bool folded = false;
        [loop]
        for (int k = 0; k < 5; ++k) {
            float a = (float)k * (2.0 * OM_PI / 5.0);
            float cx = cos(a) * 1.14, cy = sin(a) * 1.14;
            float dx = zx - cx, dy = zy - cy;
            float d2 = dx * dx + dy * dy;
            if (d2 < 0.2916) {
                float sc = 0.2916 / max(d2, 1e-5);
                zx = cx + dx * sc; zy = cy + dy * sc;
                inv_cnt += 1u; folded = true;
            }
        }
        if (!folded) break;
    }
    float geo = fast_exp_neg(abs(om_hypot2(zx, zy) - 0.36) * 16.0);
    float par = (float)(inv_cnt & 1u);
    float fade = sqrt(max(1.0 - r * r, 0.0));
    return (bg + prim * geo + acc * float3(0.22 * par, 0.18 * (1.0 - par), 0.26 * (1.0 - par))) * fade;
}
"#
        }
        SubjectArchetype::DarkAstralOrrery => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz, bg = U[7].xyz;
    float r = om_hypot2(u, v), ang = om_atan2(v, u);
    float ro_g = fast_exp_neg(abs(r - 0.82) * 42.0);
    float ri_g = fast_exp_neg(abs(r - 0.62) * 42.0);
    float rn_g = fast_exp_neg(abs(r - 0.90) * 52.0);
    float spk = (r >= 0.62 && r <= 0.82) ? fast_exp_neg(abs(sin((ang + ts * 0.08) * 6.0)) * 28.0) : 0.0;
    float nak = 0.45 * rn_g + ((r >= 0.83 && r <= 0.90) ? fast_exp_neg(abs(sin((ang - ts * 0.05) * 13.5)) * 24.0) : 0.0);
    float d_moon = om_hypot2(u - 0.14 * cos(ts * 0.45), v - 0.06 * sin(ts * 0.45));
    float cor = (d_moon < 0.24) ? (fast_exp_neg((0.24 - d_moon) * 36.0) * 0.8) : (fast_exp_neg(max(r - 0.245, 0.0) * 9.5) * 1.45);
    float rings = ro_g + ri_g + spk * 0.85;
    return bg + acc * rings + prim * float3(cor + nak * 0.4, cor * 0.75 + nak * 0.5, cor * 0.55 + nak * 0.6);
}
"#
        }
        SubjectArchetype::PulsarMagnetosphere => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz;
    float tilt = 0.38 * sin(ts * 1.4);
    float st = sin(tilt), ct = cos(tilt);
    float mu = u * ct - v * st, mv = u * st + v * ct;
    float r = max(om_hypot2(mu, mv), 1e-4);
    float sth = saturate(abs(mu) / r);
    float lsh = r / (sth * sth + 0.04);
    float loops = fast_exp_neg(abs(sin(lsh * 3.2 - ts * 0.8)) * 8.5) * fast_exp_neg(r * 1.1) * sth;
    float jw = 0.045 + abs(mv) * 0.11;
    float jet = fast_exp_neg(abs(mu) / jw * 1.6) * (0.75 + 0.25 * sin(abs(mv) * 14.0 - ts * 8.0)) * fast_exp_neg(max(0.08 - abs(mv), 0.0) * 18.0);
    float core = fast_exp_neg(r * 12.0) * 2.2;
    float3 sky = eval_sky_backdrop(float3(0.0, 0.3, 1.0), u, v, ts);
    return sky + prim * float3(1.1, 1.2, 0.0) * loops + prim * core + acc * float3(1.35 * jet, 1.45 * jet, 1.4 * loops + 1.55 * jet) + float3(0.0, 0.0, core);
}
"#
        }
        SubjectArchetype::RingedGasGiant => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz;
    float3 col = eval_sky_backdrop(float3(u * 0.3, max(v, 0.0), 1.0), u, v, ts);
    float st = sin(0.36), ct = cos(0.36);
    float sr = sin(0.16 * sin(ts * 0.25)), cr = cos(0.16 * sin(ts * 0.25));
    float ru = u * cr - v * sr, rv = u * sr + v * ct + 0.02;
    float rp = 0.46, d2 = ru * ru + rv * rv;
    float3 light = om_norm3(float3(0.75, 0.42, 0.52));
    float rad_r = om_hypot2(ru, rv / max(st, 0.22));
    bool in_r = rad_r > 0.58 && rad_r < 1.22, r_front = rv < 0.0;
    float dc = (rad_r - 0.91) * 32.0;
    float rg = (1.0 - 0.85 * fast_exp_neg(dc * dc)) * (0.58 + 0.42 * sin(rad_r * 46.0) * cos(rad_r * 19.0)) * ((!r_front && ru < 0.18 && ru > -0.45) ? 0.16 : 1.0) * 0.92;
    float3 rcol = float3(acc.x * rg, acc.y * rg * 0.95, prim.z * rg * 0.5 + acc.z * rg * 0.65);
    if (in_r && !r_front && d2 >= rp * rp) col += rcol;
    if (d2 < rp * rp) {
        float pz = sqrt(rp * rp - d2);
        float3 n = float3(ru, rv, pz) / rp;
        float ndl = clamp(dot(n, light) + 0.10, 0.04, 1.15);
        float pb = 0.68 + 0.32 * sin((n.y * ct - n.z * st) * 18.0 + 0.25 * sin(n.x * 6.0 + ts * 0.7));
        float om = 1.0 - n.z;
        float limb = om * om * om * 0.55;
        col = float3(prim.x * pb * ndl + acc.x * limb, prim.y * (0.85 * pb + 0.15) * ndl + acc.y * limb, prim.z * 0.75 * ndl + acc.z * limb * 1.2);
    }
    if (in_r && r_front) col = col * 0.22 + rcol;
    float mx = 1.05 * cos(ts * 0.45), my = 0.32 * sin(ts * 0.45);
    float dm = om_hypot2(ru - mx, rv - my);
    if (dm < 0.055 && (my < 0.0 || d2 >= rp * rp)) col = acc * float3(1.2, 1.2, 1.25) * sqrt(max(1.0 - dm / 0.055, 0.0));
    return col;
}
"#
        }
        SubjectArchetype::SupernovaRemnant => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz;
    float r = max(om_hypot2(u, v), 1e-4), ang = om_atan2(v, u);
    float wp = ridged_fbm(u * 2.8 + ts * 0.15, v * 2.8 - ts * 0.12);
    float sr = 0.62 + 0.14 * wp + 0.05 * sin(ang * 7.0 + ts * 0.6);
    float shk = fast_exp_neg(abs(r - sr) * 11.0) * (0.7 + 0.8 * wp);
    float fil = wp * wp * fast_exp_neg(max(r - 0.55, 0.0) * 3.5) * 1.15;
    float pls = fast_exp_neg(r * 16.0) * 1.8;
    float3 sky = eval_sky_backdrop(float3(0.0, 0.3, 1.0), u, v, ts);
    return sky + float3(prim.x * shk * 1.35 + acc.x * (fil + pls), prim.y * fil * 0.85 + acc.y * (shk * 0.9 + pls), acc.z * (shk * 1.15 + fil * 1.2) + pls);
}
"#
        }
        SubjectArchetype::PineForestAurora => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz, bg = U[7].xyz;
    float lk = -0.22;
    float sv = (v < lk) ? (lk + (lk - v) * 0.88 + 0.025 * sin(u * 18.0 + ts * 2.8) * min((lk - v) * 8.0, 1.0)) : v;
    float3 col = eval_sky_backdrop(float3(u * 0.3, max(sv + 0.25, 0.02), 1.0), u, sv, ts);
    if (sv < -0.05 + 0.32 * ridged_fbm(u * 1.3 + 2.0, 0.5)) col = col * float3(0.22, 0.26, 0.34) + float3(0.02, 0.03, 0.05);
    [loop]
    for (int ly = 0; ly < 2; ++ly) {
        float fr = (ly == 0) ? 11.0 : 16.5;
        float xs = u * fr + (float)ly * 3.7;
        float cid = floor(xs), lx = abs(frac(xs) - 0.5);
        float th = 0.16 + 0.22 * hash11(cid * 17.3 + (float)ly * 9.0);
        float ry = sv - (lk + (float)(1 - ly) * 0.05);
        float tw = (max(th - ry, 0.0) / th) * 0.52 * (0.72 + 0.28 * sin(ry * 42.0));
        if (ry >= 0.0 && ry < th && lx < tw) {
            float sh = (ly == 0) ? 0.14 : 0.05;
            col = float3(prim.x * sh, prim.y * sh * 1.15, bg.z + 0.02);
        }
    }
    if (v < lk) col = col * float3(0.72, 0.78, 0.88) + acc * (fast_exp_neg(abs(u) * 2.5) * (0.5 + 0.5 * sin(v * 48.0 + ts * 4.0)) * 0.22);
    return col;
}
"#
        }
        SubjectArchetype::RetroArcadeCrt => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz, bg = U[7].xyz;
    if (v < -0.08) {
        float tp = 0.65 / max(-v, 0.02);
        float wx = u * tp, wz = tp + ts * 2.8;
        float gx = abs(wx * 1.2 - floor(wx * 1.2 + 0.5)), gz = abs(wz * 1.2 - floor(wz * 1.2 + 0.5));
        float ln = fast_exp_neg(min(gx, gz) * 24.0) * fast_exp_neg(tp * 0.08);
        float gh = fast_exp_neg((-v - 0.08) * 6.0) * 0.45;
        return bg + float3(prim.x * (ln * 1.3 + gh), acc.y * ln * 0.55, acc.z * (ln * 1.25 + gh * 0.8));
    }
    float3 col = eval_sky_backdrop(float3(0.0, v, 1.0), u, v, ts);
    float sy = v - 0.28;
    if (om_hypot2(u, sy) < 0.42 && !(sy < 0.04 && sin(sy * 28.0 - ts * 0.6) > 0.35)) {
        float tg = saturate((v + 0.14) / 0.84);
        col = float3(prim.x * 1.25, prim.y * (0.35 + 0.85 * tg) + acc.y * 0.45 * tg, prim.z * (1.0 - 0.65 * tg));
    }
    float mh = -0.08 + (0.12 + 0.26 * min(abs(u), 1.2)) * ridged_fbm(u * 2.1, 1.3);
    if (v < mh) {
        float wf = max(fast_exp_neg(abs(frac(u * 14.0) - 0.5) * 18.0), fast_exp_neg((mh - v) * 42.0));
        col = float3(0.02, 0.01, 0.04) + acc * float3(0.95, 1.05, 1.20) * wf;
    }
    return col;
}
"#
        }
        SubjectArchetype::LorenzAttractor => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz, bg = U[7].xyz;
    float sa = sin(ts * 0.42), ca = cos(ts * 0.42);
    float lx = 0.1, ly = 0.0, lz = 0.0;
    [loop]
    for (int w = 0; w < 32; ++w) {
        float dx = 10.0 * (ly - lx), dy = lx * (28.0 - lz) - ly, dz = lx * ly - 2.6667 * lz;
        lx += dx * 0.012; ly += dy * 0.012; lz += dz * 0.012;
    }
    float gp = 0.0, ga = 0.0, hp = om_mod(ts * 18.0, 96.0);
    [loop]
    for (int k = 0; k < 96; ++k) {
        float dx = 10.0 * (ly - lx), dy = lx * (28.0 - lz) - ly, dz = lx * ly - 2.6667 * lz;
        lx += dx * 0.011; ly += dy * 0.011; lz += dz * 0.011;
        float d = om_hypot2(u - (lx * ca - ly * sa) * 0.046, v - (lz - 25.0) * 0.046);
        float spk = (abs((float)k - hp) < 6.0) ? 2.2 : 1.0;
        float wt = fast_exp_neg(d * 30.0) * 0.22 * spk;
        if ((k & 1) == 0) gp += wt; else ga += wt;
    }
    return bg + prim * gp + acc * ga;
}
"#
        }
        SubjectArchetype::EldritchEyePortal => {
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz, bg = U[7].xyz;
    float r = max(sqrt(u * u * 0.65 + v * v * 1.45), 1e-4);
    float v_s = v / 0.34;
    if (om_hypot2(abs(u) / 0.11, v_s * v_s) < 1.0) return float3(0.0, 0.0, 0.0);
    float fib = 0.55 + 0.45 * cos(om_atan2(v, u) * 28.0 + sin(r * 9.0 - ts * 1.5) * 2.0);
    float iris = fast_exp_neg(abs(r - 0.48) * 5.5) * fib * 1.55;
    float ring = fast_exp_neg(abs(r - 0.82) * 22.0) * 1.25;
    return bg + float3(prim.x * iris + acc.x * ring, prim.y * iris * 0.65 + acc.y * ring, acc.z * (iris * 0.9 + ring));
}
"#
        }
        _ => {
            // BinaryBlackHoleMerger (id 59)
            r#"
float3 shade_analytic_selected(float u, float v, float ts) {
    float3 prim = U[5].xyz, acc = U[6].xyz;
    float orb = ts * 1.4;
    float2 c1 = float2(cos(orb) * 0.42, sin(orb) * 0.231);
    float2 c2 = -c1;
    float d1 = om_hypot2(u - c1.x, v - c1.y), d2 = om_hypot2(u - c2.x, v - c2.y);
    if (d1 < 0.19 || d2 < 0.16) return float3(0.0, 0.0, 0.0);
    float r1 = fast_exp_neg((d1 - 0.21) * 18.0) * 1.5;
    float r2 = fast_exp_neg((d2 - 0.18) * 18.0) * 1.4;
    float rc = max(om_hypot2(u, v), 1e-4);
    float cw = 0.5 + 0.5 * cos(2.0 * (om_atan2(v, u) - orb) - rc * 14.0);
    float gw = cw * cw * cw * fast_exp_neg(max(rc - 0.35, 0.0) * 1.6);
    float3 sky = eval_sky_backdrop(float3(0.0, 0.3, 1.0), u, v, ts);
    return sky + float3(prim.x * (r1 + gw * 1.15) + acc.x * r2, prim.y * gw * 0.75 + acc.y * (r1 + r2), acc.z * (gw * 0.85 + (r1 + r2) * 0.7));
}
"#
        }
    }
}

fn sdf_archetype_body_hlsl(arch: SubjectArchetype) -> &'static str {
    match arch {
        SubjectArchetype::MonolithGyroid => r#"
    float qy = p.y - 0.58 - 0.10 * sin(ts * 1.2);
    float sa = sin(ts * 0.45), ca = cos(ts * 0.45);
    float qx = p.x * ca - p.z * sa, qz = p.x * sa + p.z * ca;
    float oct = (abs(qx) + abs(qy * 0.62) + abs(qz) - 1.12) * 0.57735;
    float base_d = max(max(oct, max(abs(qx), abs(qz)) - 0.70), abs(qy) - 1.28);
    float gyr = abs(sin(qx * 5.2) * cos(qy * 5.2) + sin(qy * 5.2) * cos(qz * 5.2) + sin(qz * 5.2) * cos(qx * 5.2)) - 0.22;
    return max(base_d, -gyr * 0.14);"#,
        SubjectArchetype::MengerCathedral => r#"
    float sa = sin(ts * 0.28), ca = cos(ts * 0.28);
    float3 q = float3(p.x * ca - p.z * sa, p.y - 0.55, p.x * sa + p.z * ca);
    float bound = length(q) - 2.3;
    if (bound > 0.3) return bound;
    float d = max(abs(q.x), max(abs(q.y), abs(q.z))) - 1.25, s = 1.0;
    [loop]
    for (int k = 0; k < 3; ++k) {
        float3 a = frac((q * s + 1.0) * 0.5) * 2.0 - 1.0;
        s *= 3.0;
        float3 r = abs(1.0 - 3.0 * abs(a));
        d = max(d, (min(max(r.x, r.y), min(max(r.y, r.z), max(r.z, r.x))) - 1.0) / s);
        q *= 1.01;
    }
    return d;"#,
        SubjectArchetype::MandelbulbFractal => r#"
    float sa = sin(ts * 0.32), ca = cos(ts * 0.32);
    float3 q = float3((p.x * ca - p.z * sa) * 0.85, (p.y - 0.55) * 0.85, (p.x * sa + p.z * ca) * 0.85);
    float r0 = length(q);
    if (r0 > 1.75) return (r0 - 1.45) / 0.85;
    float3 z = q;
    float dr = 1.0, r = 0.0;
    [loop]
    for (int k = 0; k < 6; ++k) {
        r = length(z);
        if (r > 2.2) break;
        float theta = acos(clamp(z.z / max(r, 1e-5), -1.0, 1.0)) * 8.0;
        float phi = om_atan2(z.y, z.x) * 8.0;
        float r2 = r * r, r4 = r2 * r2, zr = r4 * r4;
        dr = (r4 * r2 * r) * 8.0 * dr + 1.0;
        z = float3(zr * sin(theta) * cos(phi), zr * sin(theta) * sin(phi), zr * cos(theta)) + q;
    }
    return (0.5 * log(max(r, 1e-5)) * r / dr) / 0.85;"#,
        SubjectArchetype::CyberpunkMetropolis => r#"
    if (p.y > 3.8) return p.y - 3.4;
    float abs_x = abs(p.x);
    if (abs_x < 0.92) return max(1.02 - abs_x, 0.08);
    float gx = floor((abs_x - 1.0) / 1.55), gz = floor(p.z / 1.55);
    float lx = (abs_x - 1.0) - (gx + 0.5) * 1.55, lz = p.z - (gz + 0.5) * 1.55;
    float tower_h = 0.85 + hash21(gx * 3.1 + ((p.x >= 0.0) ? 7.0 : -7.0), gz) * 2.35;
    return sd_box3(float3(lx, (p.y + 0.65) - tower_h * 0.5, lz), float3(0.52, tower_h * 0.5, 0.52)) * 0.75;"#,
        SubjectArchetype::MountainCitadel => r#"
    if (p.y > 3.2) return p.y - 2.8;
    float r_c = om_hypot2(p.x, p.z);
    float th = ridged_fbm(p.x * 0.52, p.z * 0.52) * 1.65 - 0.65;
    return min((p.y - th) * 0.58, max(r_c - max(0.38 - p.y * 0.14, 0.05), p.y - 2.15));"#,
        SubjectArchetype::HopfVillarceau => r#"
    float s = 0.55;
    float3 q = float3(p.x * s, (p.y - 0.45) * s, p.z * s);
    float r2 = dot(q, q), bound = (sqrt(r2) / s) - 3.6;
    if (bound > 0.25) return bound;
    float inv = 1.0 / (1.0 + r2);
    float4 z4 = float4(2.0 * q.x * inv, 2.0 * q.y * inv, 2.0 * q.z * inv, (r2 - 1.0) * inv);
    float sa = sin(ts * 0.45), ca = cos(ts * 0.45);
    z4 = float4(z4.x * ca - z4.y * sa, z4.x * sa + z4.y * ca, z4.z * ca + z4.w * sa, -z4.z * sa + z4.w * ca);
    float bx = 2.0 * (z4.x * z4.z + z4.y * z4.w), by = 2.0 * (z4.y * z4.z - z4.x * z4.w);
    float bz = z4.x * z4.x + z4.y * z4.y - z4.z * z4.z - z4.w * z4.w;
    float conf = (1.0 + r2) * 0.85, min_d = 1e9;
    [loop]
    for (int k = 0; k < 6; ++k) {
        float phi = (float)k * (OM_PI / 3.0), tz = ((k & 1) == 0) ? 0.5 : -0.5;
        min_d = min(min_d, length(float3(bx - cos(phi) * 0.866, by - sin(phi) * 0.866, bz - tz)) * conf * 0.48 - 0.14);
    }
    return min_d;"#,
        SubjectArchetype::Polytope24Cell => r#"
    float3 q = float3(p.x, p.y - 0.55, p.z);
    float r3 = length(q);
    if (r3 > 2.6) return r3 - 2.3;
    float s1 = sin(ts * 0.52), c1 = cos(ts * 0.52), s2 = sin(ts * 0.37), c2 = cos(ts * 0.37), min_s = 10.0;
    [loop]
    for (int k = 0; k < 2; ++k) {
        float w_sgn = (k == 0) ? -0.75 : 0.75;
        float xw_x = abs(q.x * c1 - w_sgn * s1) - 0.82;
        float yz_y = abs(q.y * c2 - q.z * s2) - 0.82, yz_z = abs(q.y * s2 + q.z * c2) - 0.82;
        float e1 = om_hypot2(max(xw_x, 0.0), max(yz_y, 0.0)) + min(max(xw_x, yz_y), 0.0);
        float e2 = om_hypot2(max(yz_y, 0.0), max(yz_z, 0.0)) + min(max(yz_y, yz_z), 0.0);
        float e3 = om_hypot2(max(yz_z, 0.0), max(xw_x, 0.0)) + min(max(yz_z, xw_x), 0.0);
        min_s = min(min_s, max(min(e1, min(e2, e3)) - 0.085, max(abs(q.x), max(abs(q.y), abs(q.z))) - 1.42));
    }
    return min(min_s, (abs(q.x) + abs(q.y) + abs(q.z) - 0.62) * 0.57735);"#,
        SubjectArchetype::GothicRuinsArch => r#"
    float y = p.y + 0.65, zc = clamp(p.z, -1.8, 1.8);
    float zr = max(abs(p.z - zc), om_mod(zc + 0.9, 1.8) - 0.9);
    float col_d = max(max(om_hypot2(abs(p.x) - 1.18, zr) - 0.16, y - 1.55), -y);
    float og = abs(om_hypot2(abs(p.x) + 0.38, max(y - 1.45, 0.0)) - 1.56) - 0.12;
    float arch = max(max(og, abs(zr) - 0.15), max(1.42 - y, y - 2.75));
    float rose = om_hypot2(om_hypot2(p.x, y - 1.65) - 0.52, p.z) - 0.075;
    return min(col_d, min(arch, rose)) * 0.8;"#,
        SubjectArchetype::DragonVortex => r#"
    float y = p.y - 0.55, rxz = om_hypot2(p.x, p.z);
    if (rxz > 2.4 || abs(y) > 2.4) return max(rxz - 2.1, abs(y) - 2.1);
    float tw = y * 2.8 - ts * 2.4, rad = 0.72 + 0.18 * sin(y * 1.6 + ts);
    float h1 = om_hypot2(p.x - cos(tw) * rad, p.z - sin(tw) * rad) - 0.15;
    float h2 = om_hypot2(p.x + cos(tw) * rad, p.z + sin(tw) * rad) - 0.15;
    return min(h1, min(h2, length(float3(p.x, y, p.z)) - 0.42)) * 0.72;"#,
        SubjectArchetype::VolcanicCaldera => r#"
    if (p.y > 2.8) return p.y - 2.4;
    float r = om_hypot2(p.x, p.z);
    float ridges = 0.16 * cos(om_atan2(p.z, p.x) * 7.0 + r * 1.5) + ridged_fbm(p.x * 0.7, p.z * 0.7) * 0.35;
    return (p.y - ((1.65 - r * 0.62 + ridges) - 0.85 * fast_exp_neg(r * r * 3.2))) * 0.62;"#,
        SubjectArchetype::AncientWorldTree => r#"
    float y = p.y + 0.65, r = om_hypot2(p.x, p.z);
    if (r > 3.2 || y > 3.6) return max(r - 2.9, y - 3.3);
    float tw = sin(y * 1.8) * 0.12;
    float rf = 0.36 + 0.42 * fast_exp_neg(y * 2.2) + 0.08 * cos(om_atan2(p.z, p.x) * 5.0 + y * 2.0);
    float trunk = max(max(om_hypot2(p.x - tw, p.z) - rf, y - 2.05), -y);
    float crown = om_hypot3(p.x * 0.62, (y - 2.15) * 1.15, p.z * 0.62) - (1.18 + 0.09 * sin(p.x * 4.0 + ts) * cos(p.z * 4.0));
    return min(trunk, crown) * 0.75;"#,
        SubjectArchetype::CrystalCavern => r#"
    float ceil_h = 2.05 - 0.75 * ridged_fbm(p.x * 1.1, p.z * 1.1);
    float floor_h = -0.65 + 0.55 * ridged_fbm(p.x * 1.1 + 4.2, p.z * 1.1 - 3.1);
    float min_c = min(ceil_h - p.y, p.y - floor_h) * 0.62;
    [loop]
    for (int k = -1; k <= 1; ++k) {
        float fk = (float)k;
        float tx = p.x - fk * 0.48 - (p.y + 0.4) * fk * 0.22, cz = p.z + (fk * fk - 0.5) * 0.25;
        float hex = max(abs(tx) * 0.866 + abs(cz) * 0.5, abs(cz)) - max(0.24 - (p.y + 0.5) * 0.08, 0.03);
        min_c = min(min_c, max(hex, p.y - (1.25 - abs(fk) * 0.28)) * 0.75);
    }
    return min_c;"#,
        SubjectArchetype::FloatingSkyIslands => r#"
    float best = 10.0;
    float3 cs[3] = { float3(0.0, 0.75 + 0.12 * sin(ts * 0.8), 0.0), float3(-1.75, 1.25 + 0.14 * sin(ts * 0.7 + 1.5), 0.85), float3(1.65, 0.42 + 0.10 * sin(ts * 0.9 + 3.0), 0.65) };
    float rs[3] = { 1.25, 0.78, 0.82 };
    [unroll]
    for (int k = 0; k < 3; ++k) {
        float3 d = p - cs[k];
        float top_d = d.y - 0.12 * value_noise2(d.x * 2.5, d.z * 2.5);
        float cone = om_hypot2(d.x, d.z) - max(rs[k] * (1.0 + d.y * 0.85), 0.04);
        best = min(best, max(max(top_d, cone), -d.y - rs[k] * 1.25));
    }
    return min(best, max(max(om_hypot2(p.x, p.z + 0.85) - 0.11, p.y - 0.72), -0.75 - p.y)) * 0.72;"#,
        SubjectArchetype::SamuraiToriiShrine => r#"
    float y = p.y + 0.65, cx = abs(p.x) - (1.05 - y * 0.04);
    float pil = max(max(om_hypot2(cx, p.z) - 0.13, y - 2.15), -y);
    float kas = sd_box3(float3(p.x, y - (2.15 + 0.11 * p.x * p.x), p.z), float3(1.58, 0.10, 0.16));
    float nuk = sd_box3(float3(p.x, y - 1.68, p.z), float3(1.32, 0.075, 0.11));
    float gak = sd_box3(float3(p.x, y - 1.92, p.z), float3(0.10, 0.22, 0.09));
    float lan = sd_box3(float3(abs(p.x) - 1.75, y - 0.35, p.z + 0.4), float3(0.16, 0.35, 0.16));
    return min(pil, min(kas, min(nuk, min(gak, lan)))) * 0.78;"#,
        SubjectArchetype::DesertPyramids => r#"
    float y = p.y + 0.65, best = (p.y - (0.14 * sin(p.x * 1.4 + p.z * 0.8) - 0.65)) * 0.75;
    float3 cs[3] = { float3(0.0, 0.0, 0.35), float3(-1.95, 0.0, 1.35), float3(1.85, 0.0, 1.15) };
    float hs[3] = { 1.65, 1.05, 0.92 };
    [unroll]
    for (int k = 0; k < 3; ++k) {
        float pyr = (max(abs(p.x - cs[k].x), abs(p.z - cs[k].z)) + y * 0.82 - hs[k] * 0.85) * 0.68;
        best = min(best, max(pyr, -y));
    }
    return best;"#,
        SubjectArchetype::SpaceStationRing => r#"
    float st = sin(0.48), ct = cos(0.48);
    float qy = (p.y - 0.55) * ct - p.z * st, qz_t = (p.y - 0.55) * st + p.z * ct;
    float sr = sin(ts * 0.42), cr = cos(ts * 0.42);
    float rx = p.x * cr - qz_t * sr, rz = p.x * sr + qz_t * cr, rr = om_hypot2(rx, rz);
    float tor = om_hypot2(rr - 1.68, qy) - 0.20, hub = max(rr - 0.24, abs(qy) - 0.68);
    float sa = om_mod(om_atan2(rz, rx) + OM_PI / 6.0, OM_PI / 3.0) - OM_PI / 6.0;
    return min(tor, min(hub, max(om_hypot2(rr * sin(sa), qy) - 0.055, rr - 1.65))) * 0.82;"#,
        SubjectArchetype::SailingGalleonStorm => r#"
    float rl = 0.14 * sin(ts * 1.6), sr = sin(rl), cr = cos(rl);
    float syaw = sin(0.55), cyaw = cos(0.55);
    float qx = p.x * cyaw - p.z * syaw, rzw = p.x * syaw + p.z * cyaw;
    float qy = (p.y + 0.25 - 0.08 * cos(ts * 1.9)) * cr - rzw * sr, qz = (p.y + 0.25) * sr + rzw * cr;
    float t_qx = qx / 1.55;
    float beam = max(0.48 * (1.0 - t_qx * t_qx), 0.05) * (0.65 + 0.5 * clamp(qy + 0.3, 0.0, 0.8));
    float hull = max(max(abs(qz) - beam, abs(qx) - 1.48), max(qy - 0.28, -0.42 - qy));
    float sails = 10.0;
    float mxs[3] = { -0.68, 0.05, 0.75 }, mhs[3] = { 1.65, 2.05, 1.55 }, sws[3] = { 0.36, 0.46, 0.34 };
    [unroll]
    for (int k = 0; k < 3; ++k) {
        float mast = sd_capsule_y(float3(qx - mxs[k], qy - 0.2, qz), mhs[k], 0.045);
        float t_s = (qy - 1.05) / (mhs[k] * 0.45);
        float billow = 0.16 * (1.0 - min(t_s * t_s, 1.0));
        float sail = sd_box3(float3(qx - mxs[k] - billow, qy - (0.38 + mhs[k] * 0.45), qz), float3(0.035, mhs[k] * 0.36, sws[k]));
        sails = min(sails, min(mast, sail));
    }
    return min(hull, sails) * 0.72;"#,
        SubjectArchetype::MechaSentinel => r#"
    float a = 0.28 * sin(ts * 0.5), sa = sin(a), ca = cos(a);
    float x = p.x * ca - p.z * sa, y = p.y - 0.25, z = p.x * sa + p.z * ca;
    float chest = sd_box3(float3(x, y - 0.22, z), float3(0.68, 0.52, 0.42));
    float paul = sd_box3(float3(abs(x) - 0.98, y - 0.52 + (abs(x) - 0.98) * 0.25, z), float3(0.34, 0.28, 0.46));
    float head = sd_box3(float3(x, y - 0.98, z + 0.05), float3(0.32, 0.28, 0.32));
    float vfin = sd_box3(float3(abs(x) - 0.36, y - 1.32 - abs(x) * 0.42, z + 0.24), float3(0.34, 0.045, 0.04));
    return min(chest, min(paul, min(head, vfin))) * 0.78;"#,
        SubjectArchetype::DeepSeaJellyfish => r#"
    float pulse = 1.0 + 0.14 * sin(ts * 2.6);
    float x = p.x / pulse, y = p.y - 0.85 - 0.18 * sin(ts * 1.5), z = p.z / pulse;
    float bell = max(abs(om_hypot2(om_hypot2(x, z), y * 1.15) - 0.92) - 0.075, -y - 0.12);
    float tent = 10.0;
    if (y < 0.05 && y > -1.95) {
        [loop]
        for (int k = 0; k < 6; ++k) {
            float a = (float)k * (OM_PI / 3.0);
            float tx = cos(a) * 0.48 + 0.14 * sin(y * 3.5 - ts * 2.8 + (float)k);
            float tz = sin(a) * 0.48 + 0.14 * cos(y * 3.1 - ts * 2.4 + (float)k * 2.0);
            tent = min(tent, om_hypot2(x - tx, z - tz) - (0.055 * max(1.0 + y * 0.35, 0.25)));
        }
    }
    return min(bell, tent) * 0.72;"#,
        SubjectArchetype::SteamLocomotive => r#"
    float y = p.y + 0.65;
    float deck = sd_box3(float3(0.0, y - 0.92, p.z), float3(8.0, 0.10, 0.36));
    float pier = sd_box3(float3(om_mod(p.x + 0.75, 1.5) - 0.75, y - 0.45, p.z), float3(0.16, 0.48, 0.32));
    float rel_x = p.x - (om_mod(ts * 1.15, 6.0) - 3.0);
    float boiler = max(om_hypot2(y - 1.24, p.z) - 0.20, abs(rel_x - 0.45) - 0.55);
    float stack = max(om_hypot2(rel_x - 0.82, p.z) - 0.07, abs(y - 1.52) - 0.18);
    float cars = sd_box3(float3(rel_x + 1.05, y - 1.25, p.z), float3(0.85, 0.20, 0.22));
    return min(deck, min(pier, min(boiler, min(stack, cars)))) * 0.76;"#,
        SubjectArchetype::KleinBottleSurface => r#"
    float sa = sin(ts * 0.38), ca = cos(ts * 0.38);
    float x = p.x * ca - p.z * sa, y = p.y - 0.55, z = p.x * sa + p.z * ca;
    float rxz = om_hypot2(x, z), ha = om_atan2(z, x) * 0.5;
    float sh = sin(ha), ch = cos(ha);
    float lx = (rxz - 1.18) * ch + y * sh, ly = -(rxz - 1.18) * sh + y * ch;
    return (abs(om_hypot2(abs(lx) - 0.32, ly) - 0.26) - 0.055) * 0.68;"#,
        SubjectArchetype::PhoenixSolarWings => r#"
    float span = abs(p.x), flap = 0.26 * sin(ts * 2.6) * span;
    float y = p.y - 0.78 + flap * 0.35;
    float body = sd_capsule_y(float3(p.x, y + 0.42, p.z), 1.05, 0.18);
    float crest = om_hypot3(p.x, y - 0.76, p.z + 0.08) - 0.20;
    float shalo = om_hypot2(abs(om_hypot2(p.x, y - 0.55) - 0.92) - 0.045, p.z - 0.18) - 0.035;
    float wcurve = span * 0.52 - 0.11 * span * span, fth = 0.08 * sin(span * 13.0 - ts * 3.0);
    float wings = sd_box3(float3(span - 1.18, y - wcurve, p.z - span * 0.12), float3(1.18, max(0.34 - span * 0.08, 0.10) + fth * 0.5, 0.065));
    float tail = sd_box3(float3(p.x, y + 0.72, p.z - 0.18), float3(0.28 + abs(y + 0.72) * 0.25, 0.52, 0.05));
    return min(om_smin(min(body, crest), min(wings, tail), 0.16), shalo) * 0.72;"#,
        SubjectArchetype::LeviathanSeaSerpent => r#"
    float best = 10.0;
    [loop]
    for (int k = -1; k <= 1; ++k) {
        float fk = (float)k;
        float wy = 0.35 + 0.55 * sin(fk * 1.4 + ts * 1.8);
        best = min(best, om_hypot2(om_hypot2(p.x - fk * 1.35, p.y - wy) - 0.68, p.z - fk * 0.35) - (0.20 - abs(fk) * 0.03));
    }
    return best * 0.75;"#,
        SubjectArchetype::ColossusStoneGolem => r#"
    float y = p.y + 0.55;
    float torso = sd_box3(float3(p.x, y - 1.15, p.z), float3(0.75, 0.65, 0.45));
    float legs = sd_box3(float3(abs(p.x) - 0.42, y - 0.35, p.z), float3(0.24, 0.45, 0.28));
    float arms = sd_box3(float3(abs(p.x) - 1.12, y - 0.95 + 0.12 * sin(ts * 1.5), p.z - 0.15), float3(0.24, 0.62, 0.26));
    float head = sd_box3(float3(p.x, y - 1.98, p.z + 0.05), float3(0.30, 0.25, 0.28));
    float hole = om_hypot3(p.x, y - 1.22, p.z + 0.45) - 0.24;
    return min(max(torso, -hole * 0.5), min(legs, min(arms, head))) * 0.78;"#,
        SubjectArchetype::ValkyrieHaloStatue => r#"
    float y = p.y + 0.55;
    float robe = max(max(om_hypot2(p.x, p.z) - max(0.52 - y * 0.18, 0.14), y - 1.75), -y);
    float head = om_hypot3(p.x, y - 1.95, p.z) - 0.20;
    float halo = om_hypot2(abs(om_hypot2(p.x, y - 2.02) - 0.62) - 0.045, p.z - 0.18) - 0.03;
    float wing = sd_box3(float3(abs(p.x) - 0.88, y - 1.55 - abs(p.x) * 0.35, p.z - 0.20), float3(0.72, 0.34, 0.04));
    float spear = sd_capsule_y(float3(p.x - 0.62, y, p.z + 0.15), 2.55, 0.035);
    return min(om_smin(robe, head, 0.10), min(halo, min(wing, spear))) * 0.76;"#,
        SubjectArchetype::ClockworkMechanicalOwl => r#"
    float y = p.y - 0.55, r1 = om_hypot2(p.x, y), ang = om_atan2(y, p.x);
    float g1 = om_hypot2(abs(r1 - 1.32 - 0.06 * cos(ang * 16.0 + ts * 1.5)) - 0.11, p.z) - 0.08;
    float g2 = om_hypot2(abs(r1 - 0.86 - 0.05 * cos(ang * 12.0 - ts * 2.2)) - 0.09, p.z + 0.08) - 0.07;
    float body = om_hypot3(p.x * 1.15, y * 0.85, p.z * 1.3) - 0.58;
    float eyes = om_hypot2(om_hypot2(abs(p.x) - 0.22, y - 0.22) - 0.14, p.z + 0.42) - 0.05;
    return min(g1, min(g2, min(body, eyes))) * 0.75;"#,
        SubjectArchetype::OutrunSupercarChase => r#"
    float x = p.x - 0.28 * sin(ts * 1.3), y = p.y + 0.38, z = p.z;
    float chs = sd_box3(float3(x, y, z), float3(0.78, 0.16, 1.48));
    float cab = sd_box3(float3(x, y - 0.24, z - 0.10), float3(0.56, 0.16, 0.68));
    float spl = sd_box3(float3(x, y - 0.28, z + 1.35), float3(0.76, 0.04, 0.14));
    float whl = max(om_hypot2(y + 0.12, abs(z) - 0.92) - 0.22, abs(x) - 0.84);
    return min(om_smin(chs, cab, 0.08), min(spl, whl)) * 0.78;"#,
        SubjectArchetype::StarfighterTrenchRun => r#"
    float bk = 0.35 * sin(ts * 1.4), sb = sin(bk), cb = cos(bk);
    float dx = p.x - 0.25 * cos(ts * 1.1);
    float sx = dx * cb - (p.y - 0.55) * sb, sy = dx * sb + (p.y - 0.55) * cb;
    float fus = max(om_hypot2(sx, sy) - clamp(0.18 - p.z * 0.05, 0.05, 0.24), abs(p.z) - 1.15);
    float w1 = sd_box3(float3(sx, sy - abs(sx) * 0.28, p.z + 0.2), float3(1.25, 0.03, 0.35));
    float w2 = sd_box3(float3(sx, sy + abs(sx) * 0.28, p.z + 0.2), float3(1.25, 0.03, 0.35));
    return min(fus, min(w1, min(w2, max(2.25 - abs(p.x), p.y - 1.85)))) * 0.76;"#,
        SubjectArchetype::SteampunkAirshipFleet => r#"
    float y = p.y - 0.85 - 0.14 * sin(ts * 1.1);
    float hull = om_hypot3(p.x * 0.42, y * 1.15, p.z * 1.15) - 0.78 + 0.025 * cos(om_atan2(p.z, y) * 14.0);
    float gond = sd_box3(float3(p.x, y + 0.82, p.z), float3(0.62, 0.14, 0.18));
    float fin = sd_box3(float3(p.x + 1.45, y, p.z), float3(0.28, 0.45, 0.03));
    return min(hull, min(gond, fin)) * 0.78;"#,
        SubjectArchetype::AbyssalSubmarineTrench => r#"
    float y = p.y - 0.45 - 0.10 * sin(ts * 0.9);
    float hull = om_hypot3(p.x * 0.45, y, p.z) - 0.52;
    float sail = sd_box3(float3(p.x - 0.15, y - 0.52, p.z), float3(0.24, 0.22, 0.10));
    float rock = (2.15 - abs(p.x) - 0.35 * ridged_fbm(p.y, p.z)) * 0.65;
    return min(hull, min(sail, rock)) * 0.78;"#,
        SubjectArchetype::OrbitalSpaceElevator => r#"
    float tether = om_hypot2(p.x, p.z) - 0.14, cy = sin(ts * 0.85) * 1.15 + 0.55;
    return min(tether, min(sd_torus_xz(float3(p.x, p.y - cy, p.z), 0.95, 0.13), sd_torus_xz(float3(p.x, p.y - 0.55, p.z), 1.55, 0.08))) * 0.80;"#,
        SubjectArchetype::NeonHoverbikeAlley => r#"
    float ln = 0.26 * sin(ts * 1.8), sl = sin(ln), cl = cos(ln);
    float bx = (p.x - ln * 0.8) * cl - (p.y + 0.25) * sl, by = (p.x - ln * 0.8) * sl + (p.y + 0.25) * cl;
    float bike = sd_box3(float3(bx, by, p.z), float3(0.18, 0.24, 0.85));
    float wf = max(om_hypot2(by, p.z - 0.72) - 0.28, abs(bx) - 0.12);
    float wr = max(om_hypot2(by, p.z + 0.72) - 0.28, abs(bx) - 0.12);
    float rib = sd_box3(float3(p.x - sin(p.z * 0.15 + ts * 1.8) * 0.22, p.y + 0.22, p.z - 2.2), float3(0.025, 0.28, 1.8));
    return min(bike, min(wf, min(wr, rib))) * 0.78;"#,
        SubjectArchetype::InfiniteBabelLibrary => r#"
    float yr = om_mod(p.y + 0.65, 1.25) - 0.625;
    float r_hex = max(abs(p.x) * 0.866 + abs(p.z) * 0.5, abs(p.z));
    float shaft = max(1.65 - r_hex, -0.25), slab = abs(yr) - 0.08;
    float gal = abs(r_hex - 1.45) - 0.35, lant = om_hypot3(p.x, yr, p.z) - 0.16;
    return min(max(gal, -shaft), min(max(slab, 1.25 - r_hex), lant)) * 0.76;"#,
        SubjectArchetype::DwarvenMoltenForge => r#"
    float y = p.y + 0.65, dh = 1.55 + 0.48 * abs(sin(ts * 2.4));
    float ab = sd_box3(float3(p.x, y - 0.38, p.z), float3(0.62, 0.38, 0.38));
    float at = sd_box3(float3(p.x, y - 0.82, p.z), float3(0.95, 0.16, 0.42));
    float hm = sd_box3(float3(p.x, y - dh, p.z), float3(0.52, 0.28, 0.38));
    return min(ab, min(at, min(hm, om_hypot2(abs(p.x) - 2.1, abs(p.z) - 1.2) - 0.28))) * 0.78;"#,
        SubjectArchetype::HimejiPagodaBlossoms => r#"
    float y = p.y + 0.65;
    if (y > 3.5 || abs(p.x) > 2.6 || abs(p.z) > 2.6) return max(y - 3.2, max(abs(p.x) - 2.3, abs(p.z) - 2.3));
    float best = sd_capsule_y(float3(p.x, y, p.z), 2.95, 0.07);
    [loop]
    for (int tier = 0; tier < 5; ++tier) {
        float ty = 0.42 + (float)tier * 0.50, sw = 1.25 - (float)tier * 0.18;
        float rsq = max(abs(p.x), abs(p.z)) / sw, curl = 0.10 * rsq * rsq;
        best = min(best, min(sd_box3(float3(p.x, y - (ty + curl), p.z), float3(sw, 0.055, sw)), sd_box3(float3(p.x, y - (ty - 0.18), p.z), float3(sw * 0.68, 0.18, sw * 0.68))));
    }
    return best * 0.76;"#,
        SubjectArchetype::TempestLighthouseBeam => r#"
    float y = p.y + 0.65, rxz = om_hypot2(p.x, p.z);
    float clf = max(rxz - (1.25 - y * 0.45) - 0.18 * ridged_fbm(p.x * 2.0, p.z * 2.0), y - 0.72);
    float twr = max(max(rxz - max(0.36 - max(y - 0.65, 0.0) * 0.08, 0.18), y - 2.35), 0.55 - y);
    return min(clf, min(twr, max(rxz - 0.24, abs(y - 2.52) - 0.18))) * 0.78;"#,
        SubjectArchetype::RomanColosseumNave => r#"
    float y = p.y + 0.65, r = om_hypot2(p.x, p.z);
    float wall = max(max(abs(r - 2.05) - 0.18, y - 2.25), -y);
    float ac = abs(frac(om_atan2(p.z, p.x) * 16.0 / OM_PI) - 0.5), sy = frac(y / 0.72);
    return max(wall, (sy > 0.18 && sy < 0.82 && ac < 0.28) ? 0.18 : -1.0) * 0.78;"#,
        SubjectArchetype::ArtDecoUnderseaAtrium => r#"
    float y = p.y + 0.65, zr = om_mod(p.z + 1.0, 2.0) - 1.0;
    float rib = max(om_hypot2(abs(p.x) - 1.45, zr) - 0.14, y - 2.4);
    float arch = max(max(abs(om_hypot2(p.x, y - 1.55) - 1.45) - 0.12, abs(zr) - 0.14), 1.45 - y);
    float sun = om_hypot2(abs(om_hypot2(p.x, y - 1.55) - 0.68) - 0.05, p.z - 1.2) - 0.04;
    return min(rib, min(arch, sun)) * 0.78;"#,
        SubjectArchetype::BioluminescentMushroomGrove => r#"
    float y = p.y + 0.65, best = 10.0;
    float3 cs[3] = { float3(0.0, 1.55, 0.0), float3(-1.35, 1.05, 0.55), float3(1.28, 0.92, 0.45) };
    float rs[3] = { 0.95, 0.62, 0.58 };
    [unroll]
    for (int k = 0; k < 3; ++k) {
        float sx = p.x - cs[k].x - 0.08 * sin(y * 2.0), sz = p.z - cs[k].z, dy = y - cs[k].y;
        float stem = max(max(om_hypot2(sx, sz) - rs[k] * 0.16, dy), -y);
        float cap_d = (om_hypot2(om_hypot2(sx, sz) / rs[k], dy / (rs[k] * 0.48)) - 1.0) * rs[k] * 0.5;
        best = min(best, om_smin(stem, max(cap_d, -dy - 0.08), 0.08));
    }
    return best * 0.76;"#,
        SubjectArchetype::MonumentCanyonArches => r#"
    float y = p.y + 0.65, st = 0.04 * sin(y * 14.0);
    float at = om_hypot2(abs(om_hypot2(p.x, max(y - 0.85, 0.0)) - 1.18) - 0.24 + st, p.z) - 0.22;
    float ml = max(om_hypot2(p.x + 2.4, p.z - 1.2) - (0.85 - y * 0.22) + st, y - 1.85);
    float mr = max(om_hypot2(p.x - 2.3, p.z - 1.4) - (0.78 - y * 0.20) + st, y - 1.65);
    return min(max(at, -y), min(ml, mr)) * 0.76;"#,
        SubjectArchetype::GlacierIcebergLagoon => r#"
    float y = p.y + 0.65, fc = 0.14 * ridged_fbm(p.x * 2.2, p.z * 2.2);
    float b1 = sd_box3(float3(p.x + 0.85, y - 0.825, p.z - 0.2), float3(0.92 - y * 0.22 + fc, 0.825, 0.69));
    float b2 = sd_box3(float3(p.x - 0.95, y - 0.675, p.z - 0.45), float3(0.78 - y * 0.22 + fc, 0.675, 0.585));
    return min(b1, b2) * 0.74;"#,
        SubjectArchetype::BambooMistForest => r#"
    float gx = om_mod(p.x + 0.55, 1.10) - 0.55, gz = om_mod(p.z + 0.55, 1.10) - 0.55;
    float cid = floor(p.x / 1.10) * 7.0 + floor(p.z / 1.10) * 13.0;
    float sw = 0.08 * sin(p.y * 0.8 + ts * 1.4 + cid);
    return (om_hypot2(gx - sw, gz) - (0.095 + 0.018 * fast_exp_neg(abs(frac(p.y * 3.5) - 0.5) * 18.0))) * 0.78;"#,
        SubjectArchetype::CoralReefCaustics => r#"
    float y = p.y + 0.65, r = om_hypot2(p.x, p.z);
    float gyr = abs(sin(p.x * 5.5) * cos(y * 5.5) + sin(y * 5.5) * cos(p.z * 5.5)) - 0.28;
    return max(max(om_hypot2(r, y - 0.65) - 1.38, gyr * 0.18), -y) * 0.72;"#,
        SubjectArchetype::SupercellTornadoFunnel => r#"
    float y = clamp(p.y + 0.65, 0.0, 3.2);
    float sx = 0.28 * sin(y * 1.5 - ts * 2.6), sz = 0.22 * cos(y * 1.3 - ts * 2.2);
    float fr = 0.14 + 0.091 * y * y + 0.05 * sin(y * 9.0 - ts * 6.0);
    return max(max(abs(om_hypot2(p.x - sx, p.z - sz) - fr) - 0.08, p.y - 2.45), -0.65 - p.y) * 0.68;"#,
        SubjectArchetype::FerrofluidMagneticCrown => r#"
    float y = p.y + 0.35, r = om_hypot2(p.x, p.z), ang = om_atan2(p.z, p.x);
    float spk = 0.42 * max(cos(ang * 8.0 + ts * 1.6) * cos(r * 4.5 - ts * 1.2), 0.0) * fast_exp_neg(r * 0.85);
    return (om_hypot3(p.x, y * 1.1, p.z) - (0.92 + spk)) * 0.65;"#,
        SubjectArchetype::TokamakFusionTorus => r#"
    float y = p.y - 0.55, rxz = om_hypot2(p.x, p.z), ang = om_atan2(p.z, p.x);
    float cut = max(abs(om_hypot2(rxz - 1.35, y) - 0.52) - 0.05, -p.z - 0.15);
    float pls = om_hypot2(rxz - (1.35 + 0.12 * cos(ang * 5.0 - ts * 4.0)), y + 0.12 * sin(ang * 5.0 - ts * 4.0)) - 0.18;
    return min(cut, pls) * 0.74;"#,
        SubjectArchetype::ChladniCymaticPlate => r#"
    float y = p.y + 0.25;
    if (abs(p.x) > 2.2 || abs(p.z) > 2.2) return sd_box3(float3(p.x, y, p.z), float3(1.95, 0.15, 1.95));
    float nm = 3.0 + sin(ts * 0.35), mm = 5.0 + cos(ts * 0.27);
    float wv = cos(p.x * nm) * cos(p.z * mm) - cos(p.x * mm) * cos(p.z * nm);
    return abs(y - 0.35 * fast_exp_neg(abs(wv) * 4.5)) - 0.06;"#,
        SubjectArchetype::AmigaChromeCheckers => r#"
    return om_hypot3(p.x - 0.65 * cos(ts * 0.9), p.y - (0.15 + abs(sin(ts * 2.6)) * 1.15), p.z) - 0.78;"#,
        SubjectArchetype::RunicStandingStone => r#"
    float y = p.y + 0.65, tpr = max(0.48 - y * 0.09, 0.16);
    float stn = sd_box3(float3(p.x, y - 1.15, p.z), float3(tpr, 1.18, 0.20));
    return min(max(stn, -(om_hypot2(p.x, y - 1.68) - 0.16)), sd_torus_xz(float3(p.x, y - 0.08, p.z), 1.05, 0.10)) * 0.78;"#,
        SubjectArchetype::Extruded3dLogoText => r#"
    return eval_extruded_banner_sdf(p, ts);"#,
        SubjectArchetype::MatrixCathedralCore => r#"
    float gx = om_mod(p.x + 0.95, 1.90) - 0.95, gz = om_mod(p.z + 0.95, 1.90) - 0.95;
    return min(max(max(abs(gx), abs(gz)) - 0.24, 0.85 - om_hypot2(p.x, p.z)), om_hypot3(p.x, p.y - 0.65, p.z) - 0.72) * 0.78;"#,
        SubjectArchetype::DysonSphereSwarm => r#"
    float3 q = float3(p.x, p.y - 0.55, p.z);
    float s1 = sin(ts * 0.45), c1 = cos(ts * 0.45), s2 = sin(ts * 0.31 + 0.8), c2 = cos(ts * 0.31 + 0.8);
    float r1 = sd_torus_xz(float3(q.x * c1 - q.y * s1, q.x * s1 + q.y * c1, q.z), 1.48, 0.085);
    float r2 = sd_torus_xz(float3(q.x, q.y * c2 - q.z * s2, q.y * s2 + q.z * c2), 1.18, 0.075);
    float r3 = sd_torus_xz(float3(q.x * c2 + q.z * s2, q.y, -q.x * s2 + q.z * c2), 1.76, 0.065);
    return min(min(r1, r2), min(r3, length(q) - 0.46)) * 0.80;"#,
        SubjectArchetype::ONeillCylinderHabitat => r#"
    float sr = sin(ts * 0.42), cr = cos(ts * 0.42), y = p.y - 0.55;
    float rx = p.x * cr - y * sr, ry = p.x * sr + y * cr, rad = om_hypot2(rx, ry);
    float shell = max(max(abs(rad - 1.12) - 0.075, abs(p.z) - 1.55), -ry - 0.55);
    float ribs = max(max(abs(rad - 1.04), abs(om_mod(p.z + 0.5, 0.75) - 0.375) - 0.05), abs(p.z) - 1.55);
    return min(min(shell, ribs), max(rad - 0.12, abs(p.z) - 1.75)) * 0.78;"#,
        SubjectArchetype::RingworldHaloArch => r#"
    float st = sin(0.62), ct = cos(0.62);
    float qx = p.x * ct - (p.y - 0.55) * st, qy = p.x * st + (p.y - 0.55) * ct;
    float rr = om_hypot2(qx, p.z);
    float wall = max(abs(rr - 1.72) - 0.065, abs(qy) - 0.28);
    float rim = max(abs(rr - 1.66) - 0.04, abs(abs(qy) - 0.28) - 0.045);
    return min(wall, rim) * 0.80;"#,
        SubjectArchetype::StellarAstrolabeRings => r#"
    float3 q = float3(p.x, p.y - 0.65, p.z);
    float s1 = sin(ts * 0.55), c1 = cos(ts * 0.55), s2 = sin(ts * 0.37), c2 = cos(ts * 0.37);
    float g1 = sd_torus_xz(float3(q.x, q.y * c1 - q.z * s1, q.y * s1 + q.z * c1), 1.32, 0.06);
    float g2 = sd_torus_xz(float3(q.x * c2 - q.y * s2, q.x * s2 + q.y * c2, q.z), 0.98, 0.055);
    float axis = sd_capsule_y(float3(p.x, p.y + 0.65, p.z), 2.55, 0.04);
    return min(min(g1, g2), min(axis, length(q) - 0.28)) * 0.80;"#,
        SubjectArchetype::WarpStargatePortal => r#"
    float y = p.y - 0.68, r = om_hypot2(p.x, y), ang = om_atan2(y, p.x);
    float chev = 0.12 * max(cos(ang * 9.0) - 0.5, 0.0);
    float ring = om_hypot2(r - (1.38 + chev), p.z) - 0.15;
    float puddle = max(r - 1.24, abs(p.z - 0.04 * sin(r * 14.0 - ts * 4.5)) - 0.03);
    float ramp = sd_box3(float3(p.x, p.y + 0.52, p.z + 0.45), float3(0.68, 0.12, 0.75));
    return min(min(ring, puddle), ramp) * 0.78;"#,
        SubjectArchetype::SolarSailClipper => r#"
    float y = p.y - 0.55;
    float dish = p.z - 0.18 * (p.x * p.x + y * y) + 0.25;
    float diamond = ((abs(p.x) + abs(y)) - 1.75) * 0.7071;
    float sail = max(abs(dish) - 0.03, diamond);
    float spars = max(max(min(abs(p.x), abs(y)) - 0.035, abs(dish) - 0.055), diamond);
    float pod = om_hypot3(p.x, y, (p.z + 0.45) * 0.55) - 0.22;
    return min(min(sail, spars), pod) * 0.78;"#,
        SubjectArchetype::OrbitalDrydockShipyard => r#"
    float y = p.y - 0.55, zr = om_mod(p.z + 0.4, 0.80) - 0.40;
    float arch = max(max(abs(om_hypot2(p.x, y) - 1.35) - 0.075, abs(zr) - 0.08), max(abs(p.z) - 1.65, -y - 0.65));
    float spine = sd_box3(float3(p.x, y - 1.35, p.z), float3(0.18, 0.08, 1.75));
    float ship = sd_box3(float3(p.x, y, p.z), float3(0.34 - max(p.z * 0.08, -0.1), 0.22, 1.25));
    return min(min(arch, spine), ship) * 0.78;"#,
        SubjectArchetype::PlanetaryDefenseCannon => r#"
    float y = p.y + 0.65, sy = sin(0.35 * sin(ts * 0.55)), cy = cos(0.35 * sin(ts * 0.55));
    float qx = p.x * cy - p.z * sy, qz = p.x * sy + p.z * cy;
    float base_d = sd_box3(float3(qx, y - 0.35, qz), float3(0.95, 0.35, 0.95));
    float se = sin(0.68), ce = cos(0.68);
    float by = (y - 0.85) * ce - qz * se, bz = (y - 0.85) * se + qz * ce;
    float tur = sd_box3(float3(qx, y - 0.82, qz + 0.1), float3(0.58, 0.28, 0.65));
    float brl = max(om_hypot2(abs(qx) - 0.24, by) - 0.085, abs(bz - 0.95) - 1.05);
    return min(min(base_d, tur), brl) * 0.78;"#,
        SubjectArchetype::MayanStepZiggurat => r#"
    float y = p.y + 0.65, best = 10.0;
    [unroll]
    for (int k = 0; k < 5; ++k) {
        float fk = (float)k, w = 1.68 - fk * 0.28;
        best = min(best, sd_box3(float3(p.x, y - (0.18 + fk * 0.34), p.z), float3(w, 0.17, w)));
    }
    float temple = sd_box3(float3(p.x, y - 1.96, p.z), float3(0.38, 0.24, 0.38));
    float stair = max(sd_box3(float3(p.x, y - 0.88, abs(p.z) - 0.95 + y * 0.45), float3(0.26, 0.92, 0.22)), y - 1.75);
    return min(min(best, temple), stair) * 0.78;"#,
        SubjectArchetype::TajMahalOnionDome => r#"
    float y = p.y + 0.65;
    float plinth = sd_box3(float3(p.x, y - 0.52, p.z), float3(1.12, 0.52, 1.12));
    float acz = max(max(om_hypot2(p.x, max(y - 0.44, 0.0)) - 0.38, abs(p.z) - 1.22), 0.68 - abs(p.z));
    float acx = max(max(om_hypot2(p.z, max(y - 0.44, 0.0)) - 0.38, abs(p.x) - 1.22), 0.68 - abs(p.x));
    float base_d = max(plinth, -min(acz, acx));
    float dy = y - 1.50;
    float orad = min(0.64 * sqrt(max(1.0 - dy * dy * 1.2544, 0.0)) + 0.12 * fast_exp_neg(max(dy + 0.55, 0.0) * 2.6), 0.72);
    float dome = max(om_hypot2(p.x, p.z) - orad, abs(dy) - 0.66);
    float fnl = sd_capsule_y(float3(p.x, y - 2.10, p.z), 0.38, 0.032);
    float mnr = min(sd_capsule_y(float3(abs(p.x) - 1.68, y, abs(p.z) - 1.68), 1.98, 0.095), om_hypot3(abs(p.x) - 1.68, y - 2.08, abs(p.z) - 1.68) - 0.145);
    return min(min(base_d, dome), min(fnl, mnr)) * 0.78;"#,
        SubjectArchetype::ParthenonDoricTemple => r#"
    float y = p.y + 0.65;
    float stylo = sd_box3(float3(p.x, y - 0.14, p.z), float3(1.65, 0.14, 1.25));
    float gx = om_mod(p.x + 0.275, 0.55) - 0.275, gz = om_mod(p.z + 0.275, 0.55) - 0.275;
    float perim = min(abs(abs(p.x) - 1.42), abs(abs(p.z) - 1.02));
    float cols = max(max(om_hypot2(gx, gz) - 0.105, perim - 0.14), max(max(abs(p.x) - 1.55, abs(p.z) - 1.15), max(y - 1.45, 0.24 - y)));
    float ped = max(max(y - (2.02 - abs(p.x) * 0.34), 1.45 - y), max(abs(p.x) - 1.62, abs(p.z) - 1.22));
    return min(min(stylo, cols), ped) * 0.78;"#,
        SubjectArchetype::StonehengeTrilithonCircle => r#"
    float y = p.y + 0.65, r = om_hypot2(p.x, p.z), ang = om_atan2(p.z, p.x);
    float sec = om_mod(ang + OM_PI / 8.0, OM_PI / 4.0) - OM_PI / 8.0;
    float upr = sd_box3(float3(r - 1.58, y - 0.68, r * sin(sec)), float3(0.16, 0.68, 0.20));
    float lnt = max(abs(r - 1.58) - 0.18, abs(y - 1.46) - 0.12);
    float alt = sd_box3(float3(p.x, y - 0.16, p.z), float3(0.48, 0.16, 0.28));
    return min(min(upr, lnt), alt) * 0.78;"#,
        SubjectArchetype::AngkorLotusTowers => r#"
    float y = p.y + 0.65;
    float base_d = sd_box3(float3(p.x, y - 0.28, p.z), float3(1.65, 0.28, 1.65));
    float crad = 0.42 * (1.0 - clamp((y - 0.5) * 0.48, 0.0, 0.85)) + 0.05 * sin(y * 14.0);
    float ct = max(max(om_hypot2(p.x, p.z) - crad, y - 2.35), 0.45 - y);
    float srad = 0.28 * (1.0 - clamp((y - 0.4) * 0.58, 0.0, 0.85)) + 0.04 * sin(y * 14.0);
    float st = max(max(om_hypot2(abs(p.x) - 1.12, abs(p.z) - 1.12) - srad, y - 1.68), 0.45 - y);
    return min(min(base_d, ct), st) * 0.76;"#,
        SubjectArchetype::FloatingToriiLanternWalk => r#"
    float y = p.y + 0.65, zr = om_mod(p.z + 0.45, 0.90) - 0.45;
    float zlim = max(abs(p.z) - 2.75, 0.0);
    float pil = max(max(om_hypot2(abs(p.x) - 0.88, zr) - 0.09, y - 1.75), -y);
    float top_b = sd_box3(float3(p.x, y - (1.78 + 0.07 * p.x * p.x), zr), float3(1.22, 0.075, 0.10));
    float mid_b = sd_box3(float3(p.x, y - 1.44, zr), float3(0.98, 0.055, 0.08));
    return (min(min(pil, top_b), mid_b) + zlim) * 0.78;"#,
        SubjectArchetype::ByzantineChandelierBasilica => r#"
    float y = p.y + 0.65;
    float piers = sd_box3(float3(abs(p.x) - 1.35, y - 1.05, abs(p.z) - 1.35), float3(0.24, 1.05, 0.24));
    float dome = max(abs(om_hypot3(p.x, y - 1.75, p.z) - 1.55) - 0.09, 1.72 - y);
    float sw = 0.12 * sin(ts * 1.1);
    float ring = sd_torus_xz(float3(p.x - sw, y - 0.95, p.z), 0.68, 0.055);
    float chn = sd_capsule_y(float3(p.x - sw * 0.5, y - 0.95, p.z), 1.45, 0.025);
    return min(min(piers, dome), min(ring, chn)) * 0.78;"#,
        SubjectArchetype::SunkenAtlantisObelisks => r#"
    float y = p.y + 0.65;
    float r1 = sd_torus_xz(float3(p.x, y - 0.12, p.z), 1.65, 0.12);
    float r2 = sd_torus_xz(float3(p.x, y - 0.22, p.z), 0.95, 0.10);
    float tap = max(0.28 - y * 0.08, 0.06);
    float cob = sd_box3(float3(p.x, y - 1.15, p.z), float3(tap, 1.15, tap));
    float sob = sd_box3(float3(abs(p.x) - 1.45, y - 0.68, p.z), float3(max(0.20 - y * 0.07, 0.05), 0.68, 0.18));
    return min(min(r1, r2), min(cob, sob)) * 0.78;"#,
        SubjectArchetype::TrefoilTorusKnot => r#"
    float ang = om_atan2(p.z, p.x) + ts * 0.45;
    float rxz = om_hypot2(p.x, p.z) - 0.96, py = p.y - 0.64;
    float u1 = 1.5 * ang, u2 = u1 + OM_PI;
    float d1 = om_hypot2(rxz - 0.38 * cos(u1), py - 0.38 * sin(u1)) - 0.175;
    float d2 = om_hypot2(rxz - 0.38 * cos(u2), py - 0.38 * sin(u2)) - 0.175;
    return min(d1, d2) * 0.68;"#,
        SubjectArchetype::DNAHelixDoubleStrand => r#"
    float y = p.y - 0.55, rxz = om_hypot2(p.x, p.z);
    if (rxz > 1.65 || abs(y) > 2.25) return max(rxz - 1.45, abs(y) - 2.05);
    float a = y * 2.2 - ts * 1.6, sa = sin(a), ca = cos(a);
    float rx = p.x * ca + p.z * sa, rz = -p.x * sa + p.z * ca;
    float s1 = om_hypot2(rx - 0.72, rz) - 0.14, s2 = om_hypot2(rx + 0.72, rz) - 0.14;
    float yr = om_mod(y + 0.20, 0.40) - 0.20;
    float rung = max(om_hypot2(yr, rz) - 0.055, abs(rx) - 0.72);
    return min(min(s1, s2), rung) * 0.74;"#,
        SubjectArchetype::MobiusTwistedRibbon => r#"
    float sr = sin(ts * 0.38), cr = cos(ts * 0.38);
    float x = p.x * cr - p.z * sr, z = p.x * sr + p.z * cr, y = p.y - 0.62;
    float ang = om_atan2(z, x), rr = om_hypot2(x, z) - 1.28;
    float sh = sin(ang * 0.5 + ts * 0.4), ch = cos(ang * 0.5 + ts * 0.4);
    float u = rr * ch + y * sh, v = -rr * sh + y * ch;
    return max(abs(u) - 0.44, abs(v) - 0.075) * 0.76;"#,
        SubjectArchetype::SierpinskiTetrahedron => r#"
    float sr = sin(ts * 0.35), cr = cos(ts * 0.35);
    float3 z = float3((p.x * cr - p.z * sr) * 0.85, (p.y - 0.65) * 0.85, (p.x * sr + p.z * cr) * 0.85);
    float r0 = length(z);
    if (r0 > 2.2) return (r0 - 1.8) / 0.85;
    [unroll]
    for (int k = 0; k < 4; ++k) {
        if (z.x + z.y < 0.0) z.xy = -z.yx;
        if (z.x + z.z < 0.0) z.xz = -z.zx;
        if (z.y + z.z < 0.0) z.yz = -z.zy;
        z = z * 2.0 - 1.0;
    }
    return ((length(z) - 1.25) * 0.0625) / 0.85;"#,
        SubjectArchetype::ApollonianSpherePacking => r#"
    float sr = sin(ts * 0.25), cr = cos(ts * 0.25);
    float3 q0 = float3(p.x * cr - p.z * sr, p.y - 0.62, p.x * sr + p.z * cr);
    float bound = length(q0) - 1.48;
    if (bound > 0.25) return bound;
    float3 q = q0;
    float sc = 1.0;
    [unroll]
    for (int i = 0; i < 4; ++i) {
        q = 2.0 * frac(q * 0.5 + 0.5) - 1.0;
        float k = 1.35 / max(dot(q, q), 0.18);
        q *= k; sc *= k;
    }
    return max((min(abs(q.x), min(abs(q.y), abs(q.z))) - 0.12) / sc, bound) * 0.75;"#,
        SubjectArchetype::CostaMinimalCathedral => r#"
    float sr = sin(ts * 0.30), cr = cos(ts * 0.30);
    float3 q = float3(p.x * cr - p.z * sr, p.y - 0.58, p.x * sr + p.z * cr);
    float bb = sd_box3(q, float3(1.42, 1.32, 1.42));
    if (bb > 0.25) return bb;
    float sp = abs(cos(q.x * 3.2) + cos(q.y * 3.2) + cos(q.z * 3.2)) - 0.26;
    return max(bb, sp * 0.24);"#,
        SubjectArchetype::BoySurfaceImmersion => r#"
    float sr = sin(ts * 0.40), cr = cos(ts * 0.40);
    float x = p.x * cr - p.z * sr, z = p.x * sr + p.z * cr, y = p.y - 0.62;
    float r = om_hypot2(x, z), ang = om_atan2(z, x), lobe = 0.92 + 0.42 * cos(3.0 * ang);
    return (abs(om_hypot2(r - lobe, y * 1.15 - 0.22 * sin(3.0 * ang)) - 0.34) - 0.065) * 0.74;"#,
        SubjectArchetype::HyperbolicOctahedron120 => r#"
    float sr = sin(ts * 0.36), cr = cos(ts * 0.36);
    float3 q = float3(p.x * cr - p.z * sr, p.y - 0.62, p.x * sr + p.z * cr);
    float oct_o = (abs(q.x) + abs(q.y) + abs(q.z) - 1.85) * 0.57735;
    float crv = min(om_hypot2(q.x, q.y), min(om_hypot2(q.y, q.z), om_hypot2(q.z, q.x))) - 0.52;
    float inn = (abs(q.x) + abs(q.y) + abs(q.z) - 0.85) * 0.57735;
    return min(max(oct_o, -crv), inn) * 0.80;"#,
        SubjectArchetype::QuantumDilutionChandelier => r#"
    float y = p.y + 0.45, r = om_hypot2(p.x, p.z), plates = 10.0;
    [unroll]
    for (int k = 0; k < 4; ++k) {
        float fk = (float)k;
        plates = min(plates, max(r - (0.48 + fk * 0.24), abs(y - (0.35 + fk * 0.48)) - 0.045));
    }
    float rods = max(max(om_hypot2(abs(p.x) - 0.36, abs(p.z) - 0.36) - 0.035, y - 1.95), 0.25 - y);
    float qpu = sd_box3(float3(p.x, y - 0.14, p.z), float3(0.22, 0.14, 0.22));
    return min(min(plates, rods), qpu) * 0.78;"#,
        SubjectArchetype::SpiderWalkerMech => r#"
    float y = p.y + 0.65, bob = 0.08 * sin(ts * 3.0);
    float dome = om_hypot3(p.x, (y - 0.95 - bob) * 1.4, p.z * 0.9) - 0.68;
    float ang = om_atan2(p.z, p.x), sec = om_mod(ang + OM_PI / 6.0, OM_PI / 3.0) - OM_PI / 6.0;
    float rr = om_hypot2(p.x, p.z), dr = (rr - 1.05) * 1.25;
    float legs = max(max(om_hypot2(y - (0.85 - dr * dr), rr * sin(sec)) - 0.085, rr - 1.78), 0.45 - rr);
    return min(dome, legs) * 0.76;"#,
        SubjectArchetype::HolographicCityTable => r#"
    float y = p.y + 0.65, r = om_hypot2(p.x, p.z);
    float ped = max(max(r - 1.65, y - 0.42), -y);
    float rim = sd_torus_xz(float3(p.x, y - 0.44, p.z), 1.62, 0.08);
    float gx = om_mod(p.x + 0.22, 0.44) - 0.22, gz = om_mod(p.z + 0.22, 0.44) - 0.22;
    float h = 0.55 + 1.15 * hash21(floor(p.x / 0.44), floor(p.z / 0.44));
    float bld = max(sd_box3(float3(gx, y - 0.45 - h * 0.5, gz), float3(0.13, h * 0.5, 0.13)), r - 1.38);
    return min(min(ped, rim), bld) * 0.78;"#,
        SubjectArchetype::ServerRackVault => r#"
    float y = p.y + 0.65, zr = om_mod(p.z + 0.55, 1.10) - 0.55;
    float zlim = max(abs(p.z) - 2.8, 0.0);
    float racks = sd_box3(float3(abs(p.x) - 1.25, y - 1.15, zr), float3(0.38, 1.15, 0.42));
    float brg = sd_box3(float3(p.x, y - 2.35, zr), float3(1.45, 0.08, 0.14));
    return (min(racks, brg) + zlim) * 0.78;"#,
        SubjectArchetype::ParticleColliderDetector => r#"
    float y = p.y - 0.65, r = om_hypot2(p.x, y), ang = om_atan2(y, p.x);
    float w1 = max(abs(r - 1.48) - 0.22, abs(abs(p.z) - 0.75) - 0.12);
    float spk = max(max(abs(r * sin(ang * 4.0)) - 0.065, r - 1.48), abs(abs(p.z) - 0.75) - 0.09);
    float pipe = max(r - 0.14, abs(p.z) - 1.95);
    return min(min(w1, spk), pipe) * 0.78;"#,
        SubjectArchetype::CyberSamuraiKatana => r#"
    float sa = sin(0.25), ca = cos(0.25), y0 = p.y + 0.65;
    float x = p.x * ca - (y0 - 1.1) * sa, y = p.x * sa + (y0 - 1.1) * ca, crv = 0.08 * y * y;
    float blade = sd_box3(float3(x - crv, y + 0.15, p.z), float3(0.09, 1.18, 0.024));
    float tsuba = max(om_hypot2(x - crv, p.z) - 0.24, abs(y - 1.05) - 0.04);
    float hilt = sd_capsule_y(float3(x - 0.09, y - 1.05, p.z), 0.58, 0.055);
    float rock = sd_box3(float3(p.x, y0 - 0.24, p.z), float3(0.85, 0.24, 0.65));
    return min(min(blade, tsuba), min(hilt, rock)) * 0.78;"#,
        SubjectArchetype::DroneSwarmHexGrid => r#"
    float best = 10.0;
    float3 cs[3] = { float3(0.0, 0.85, 0.0), float3(-1.35, 1.15, 0.55), float3(1.35, 0.65, 0.45) };
    [unroll]
    for (int k = 0; k < 3; ++k) {
        float qx = p.x - cs[k].x, qy = p.y - cs[k].y - 0.10 * sin(ts * 2.2 + (float)k), qz = p.z - cs[k].z;
        float body = sd_box3(float3(qx, qy, qz), float3(0.22, 0.08, 0.28));
        float rot = sd_torus_xz(float3(abs(qx) - 0.36, qy - 0.04, abs(qz) - 0.36), 0.18, 0.03);
        best = min(best, min(body, rot));
    }
    return best * 0.78;"#,
        SubjectArchetype::NeuralSynapseNetwork => r#"
    float3 q = float3(p.x, p.y - 0.62, p.z);
    float r = max(length(q), 1e-4);
    float soma = r - (0.52 + 0.06 * sin(q.x * 6.0 + ts * 2.0) * cos(q.y * 6.0));
    float axons = 10.0;
    float3 ds[4] = { float3(0.707, 0.707, 0.0), float3(-0.707, 0.55, 0.44), float3(0.45, -0.65, 0.61), float3(-0.38, -0.52, -0.76) };
    [unroll]
    for (int k = 0; k < 4; ++k) {
        float pr = clamp(dot(q, ds[k]), 0.0, 1.95);
        axons = min(axons, length(q - ds[k] * pr) - max(0.095 - pr * 0.032, 0.025));
    }
    return om_smin(soma, axons, 0.18) * 0.78;"#,
        SubjectArchetype::KrakenTentacleMaelstrom => r#"
    float y = clamp(p.y + 0.65, 0.0, 2.6), best = 10.0;
    [loop]
    for (int k = 0; k < 6; ++k) {
        float fk = (float)k, a = fk * (OM_PI / 3.0) + y * 0.45 + 0.25 * sin(ts * 1.8 + fk);
        float rad = 1.28 - y * 0.22 + 0.18 * sin(y * 2.6 - ts * 2.2);
        best = min(best, max(om_hypot2(p.x - cos(a) * rad, p.z - sin(a) * rad) - max(0.20 - y * 0.055, 0.035), p.y - 1.85));
    }
    return best * 0.74;"#,
        SubjectArchetype::ExcaliburSwordInStone => r#"
    float y = p.y + 0.65;
    float stone = max(max(om_hypot2(p.x, p.z) - (0.95 - y * 0.35) + 0.08 * sin(p.x * 5.0), y - 0.82), -y);
    float blade = sd_box3(float3(p.x, y - 1.35, p.z), float3(0.11, 0.72, 0.028));
    float grd = sd_box3(float3(p.x, y - 1.98, p.z), float3(0.46, 0.045, 0.065));
    float grip = sd_capsule_y(float3(p.x, y - 1.98, p.z), 0.46, 0.048);
    float pom = om_hypot3(p.x, y - 2.48, p.z) - 0.095;
    return min(min(stone, blade), min(grd, min(grip, pom))) * 0.78;"#,
        SubjectArchetype::DraconicSkullThrone => r#"
    float y = p.y + 0.65;
    float dais = sd_box3(float3(p.x, y - 0.18, p.z), float3(1.35, 0.18, 1.15));
    float seat = sd_box3(float3(p.x, y - 0.62, p.z), float3(0.68, 0.32, 0.55));
    float back = sd_box3(float3(p.x, y - 1.45, p.z - 0.42), float3(0.58 - max(y - 1.45, 0.0) * 0.25, 0.88, 0.12));
    float hrn = sd_capsule_y(float3(abs(p.x) - 0.72 - max(y - 1.5, 0.0) * 0.35, y - 1.35, p.z - 0.35), 1.05, 0.075);
    return min(min(dais, seat), min(back, hrn)) * 0.78;"#,
        SubjectArchetype::FloatingGrimoireAltar => r#"
    float y = p.y + 0.65;
    float ped = max(max(om_hypot2(p.x, p.z) - max(0.48 - y * 0.10, 0.28), y - 0.92), -y);
    float hy = y - (1.42 + 0.12 * sin(ts * 1.8));
    float wy = hy - abs(p.x) * 0.24 + 0.04 * sin(abs(p.x) * 5.0);
    float book = sd_box3(float3(abs(p.x) - 0.46, wy, p.z), float3(0.44, 0.06, 0.58));
    float orb = om_hypot3(p.x, hy - 0.48, p.z) - 0.18;
    return min(min(ped, book), orb) * 0.78;"#,
        SubjectArchetype::CrownedLichPhylactery => r#"
    float y = p.y - 0.65, sr = sin(ts * 0.55), cr = cos(ts * 0.55);
    float qx = p.x * cr - p.z * sr, qz = p.x * sr + p.z * cr;
    float gem = (abs(qx) + abs(y * 0.65) + abs(qz) - 0.72) * 0.57735;
    float r = om_hypot2(qx, qz), ang = om_atan2(qz, qx);
    float spk = 0.24 * max(cos(ang * 8.0), 0.0);
    float crn = max(abs(r - 1.15) - 0.075, abs(y - 0.35) - (0.16 + spk));
    return min(gem, crn) * 0.78;"#,
        SubjectArchetype::GargoyleBellTower => r#"
    float y = p.y + 0.65;
    float cols = sd_box3(float3(abs(p.x) - 0.82, y - 1.05, abs(p.z) - 0.82), float3(0.16, 1.05, 0.16));
    float roof = max(max(max(abs(p.x), abs(p.z)) - (1.15 - max(y - 2.05, 0.0) * 1.15), 2.05 - y), y - 3.05);
    float bx = p.x - 0.28 * sin(ts * 2.0) * max(1.85 - y, 0.0);
    float br = 0.26 + 0.22 * clamp(1.45 - y, 0.0, 0.6);
    float bell = max(max(abs(om_hypot2(bx, p.z) - br) - 0.06, y - 1.75), 1.05 - y);
    return min(min(cols, roof), bell) * 0.78;"#,
        SubjectArchetype::AlchemistAlembicLab => r#"
    float y = p.y + 0.65;
    float bulb = om_hypot3(p.x + 0.65, y - 0.72, p.z) - 0.56;
    float neck = max(max(om_hypot2(p.x + 0.65, p.z) - 0.14, y - 1.65), 1.1 - y);
    float ca = y * 9.0 - ts * 3.0;
    float coil = max(max(om_hypot2(p.x - 0.75 - 0.28 * cos(ca), p.z - 0.28 * sin(ca)) - 0.075, y - 1.65), 0.25 - y);
    float brg = max(om_hypot2(y - 1.62, p.z) - 0.08, abs(p.x - 0.05) - 0.75);
    return min(min(bulb, neck), min(coil, brg)) * 0.78;"#,
        SubjectArchetype::WorldSerpentOuroboros => r#"
    float y = p.y - 0.68, r = om_hypot2(p.x, y), ang = om_atan2(y, p.x) - ts * 0.55;
    float thick = 0.18 + 0.06 * abs(cos(ang * 0.5)) + 0.04 * cos(ang * 24.0);
    float ring = om_hypot2(r - 1.32, p.z) - thick;
    float core = (abs(p.x) + abs(y) + abs(p.z) - 0.52) * 0.57735;
    return min(ring, core) * 0.78;"#,
        SubjectArchetype::BulletShinkansenViaduct => r#"
    float y = p.y + 0.65;
    float guide = sd_box3(float3(0.0, y - 0.58, p.z), float3(6.0, 0.09, 0.34));
    float pyl = sd_box3(float3(om_mod(p.x + 0.9, 1.8) - 0.9, y - 0.28, p.z), float3(0.15, 0.28, 0.26));
    float tx = p.x + 0.35 * sin(ts * 1.4);
    float tpr = clamp(1.0 - max(tx - 0.85, 0.0) * 0.55, 0.18, 1.0);
    float body = sd_box3(float3(tx, y - 0.88, p.z), float3(1.75, 0.20 * tpr, 0.24 * tpr));
    return min(min(guide, pyl), body) * 0.78;"#,
        SubjectArchetype::BiplaneBarnstormerCanyon => r#"
    float sb = sin(0.32 * sin(ts * 1.3)), cb = cos(0.32 * sin(ts * 1.3));
    float x = p.x * cb - (p.y - 0.75) * sb, y = p.x * sb + (p.y - 0.75) * cb;
    float fus = max(om_hypot2(x, y) - clamp(0.20 - p.z * 0.06, 0.06, 0.22), abs(p.z) - 1.15);
    float wt = sd_box3(float3(x, y - 0.32, p.z + 0.15), float3(1.45, 0.035, 0.26));
    float wb = sd_box3(float3(x, y + 0.14, p.z + 0.15), float3(1.35, 0.035, 0.26));
    float prp = max(om_hypot2(x, y) - 0.48, abs(p.z + 1.20) - 0.025);
    return min(min(fus, wt), min(wb, prp)) * 0.78;"#,
        SubjectArchetype::ArmoredHovertank => r#"
    float y = p.y + 0.35 - 0.07 * sin(ts * 2.2);
    float hull = sd_box3(float3(p.x, y, p.z), float3(0.92, 0.20, 1.35));
    float pods = sd_box3(float3(abs(p.x) - 1.05, y + 0.05, abs(p.z) - 0.85), float3(0.22, 0.14, 0.42));
    float tur = sd_box3(float3(p.x, y - 0.32, p.z - 0.15), float3(0.54, 0.16, 0.62));
    float gun = max(om_hypot2(p.x, y - 0.34) - 0.075, abs(p.z + 1.05) - 0.75);
    return min(min(hull, pods), min(tur, gun)) * 0.78;"#,
        SubjectArchetype::LunarLanderTouchdown => r#"
    float y = p.y + 0.65;
    float desc = sd_box3(float3(p.x, y - 0.72, p.z), float3(0.68, 0.24, 0.68));
    float asc = max(om_hypot3(p.x, y - 1.28, p.z) - 0.52, sd_box3(float3(p.x, y - 1.28, p.z), float3(0.48, 0.42, 0.48)));
    float sp = 0.62 + max(0.72 - y, 0.0) * 0.85;
    float legs = max(max(om_hypot2(abs(p.x) - sp, abs(p.z) - sp) - 0.055, y - 0.75), -y);
    float pads = sd_torus_xz(float3(abs(p.x) - 1.22, y - 0.04, abs(p.z) - 1.22), 0.16, 0.04);
    return min(min(desc, asc), min(legs, pads)) * 0.78;"#,
        SubjectArchetype::DeepSpaceProbeDish => r#"
    float sr = sin(ts * 0.35), cr = cos(ts * 0.35);
    float x = p.x * cr - p.z * sr, z = p.x * sr + p.z * cr, y = p.y - 0.62, r = om_hypot2(x, y);
    float dish = max(abs(z + 0.28 * r * r) - 0.04, r - 1.25);
    float bus = sd_box3(float3(x, y, z - 0.45), float3(0.34, 0.34, 0.28));
    float boom = max(om_hypot2(y, z - 0.45) - 0.045, abs(x - 1.1) - 1.1);
    float feed = max(r - 0.06, abs(z + 0.35) - 0.38);
    return min(min(dish, bus), min(boom, feed)) * 0.78;"#,
        SubjectArchetype::MonowheelCyberRacer => r#"
    float sl = sin(0.24 * sin(ts * 1.7)), cl = cos(0.24 * sin(ts * 1.7));
    float x = p.x * cl - (p.y - 0.58) * sl, y = p.x * sl + (p.y - 0.58) * cl;
    float whl = om_hypot2(om_hypot2(y, p.z) - 1.18, x) - 0.16;
    float inn = om_hypot2(om_hypot2(y, p.z) - 0.92, x) - 0.07;
    float seat = sd_box3(float3(x, y + 0.15, p.z), float3(0.24, 0.32, 0.45));
    return min(min(whl, inn), seat) * 0.78;"#,
        SubjectArchetype::VikingLongshipFjord => r#"
    float y = p.y + 0.45 + 0.08 * sin(ts * 1.8), tx = p.x / 1.65;
    float tpr = max(1.0 - tx * tx, 0.05);
    float hull = max(max(abs(p.z) - 0.44 * tpr, max(y - 0.24, -0.28 - y)), abs(p.x) - 1.62);
    float prow = max(max(om_hypot2(abs(p.x) - 1.55 - max(y - 0.2, 0.0) * 0.18, p.z) - 0.085, y - 1.05), 0.1 - y);
    float mast = sd_capsule_y(float3(p.x, y, p.z), 1.75, 0.05);
    float sy = (y - 0.95) * 1.4;
    float sail = sd_box3(float3(p.x - 0.14 * (1.0 - min(sy * sy, 1.0)), y - 0.98, p.z), float3(0.035, 0.52, 0.62));
    return min(min(hull, prow), min(mast, sail)) * 0.76;"#,
        SubjectArchetype::GyroscopeTurbineCore => r#"
    float3 q = float3(p.x, p.y - 0.65, p.z);
    float r = om_hypot2(q.x, q.y), ang = om_atan2(q.y, q.x) + ts * 2.8;
    float shr = max(abs(r - 1.38) - 0.11, abs(q.z) - 0.48);
    float bld = max(max(abs(sin(ang * 12.0) * r * 0.25) - 0.038, r - 1.28), max(0.28 - r, abs(q.z) - 0.22));
    float shf = max(r - 0.26, abs(q.z) - 0.92);
    return min(min(shr, bld), shf) * 0.78;"#,
        SubjectArchetype::BasaltHexagonColumns => r#"
    float y = p.y + 0.65;
    if (abs(p.x) > 2.4 || abs(p.z) > 2.2 || y > 2.4) return max(max(abs(p.x) - 2.1, abs(p.z) - 1.9), y - 2.1);
    float gx = om_mod(p.x + 0.26, 0.52) - 0.26, gz = om_mod(p.z + 0.26, 0.52) - 0.26;
    float cid = hash21(floor(p.x / 0.52), floor(p.z / 0.52));
    float h = 0.35 + 1.45 * cid * clamp(1.2 - 0.35 * om_hypot2(p.x, p.z), 0.15, 1.1);
    float hex = max(abs(gx) * 0.866 + abs(gz) * 0.5, abs(gz)) - 0.21;
    return max(max(hex, y - h), -y) * 0.75;"#,
        SubjectArchetype::DesertSandwormDunes => r#"
    float y = p.y + 0.65, sw = 0.22 * sin(y * 1.4 - ts * 1.8);
    float rad = 0.68 - y * 0.10 + 0.05 * sin(y * 16.0);
    float worm = max(max(om_hypot2(p.x - sw, p.z + y * 0.18) - rad, y - 2.15), -y);
    float maw = max(om_hypot2(p.x - sw, p.z + 0.369) - 0.44, 1.85 - y);
    return max(worm, -maw) * 0.76;"#,
        SubjectArchetype::GeyserHotSpringTerrace => r#"
    float y = p.y + 0.65, r = om_hypot2(p.x, p.z);
    float ter = min(max(r - 1.45, y - 0.24), max(r - 0.95, y - 0.48));
    float srg = 1.45 + 0.65 * abs(sin(ts * 2.4));
    float jet = max(max(r - (0.14 + y * 0.08 + 0.05 * sin(y * 9.0 - ts * 7.0)), y - srg), -y);
    return min(ter, jet) * 0.74;"#,
        SubjectArchetype::MeteorCraterImpact => r#"
    float y = p.y + 0.65;
    float rim = sd_torus_xz(float3(p.x, y - 0.22, p.z), 1.55, 0.26);
    float hv = 0.95 + 0.14 * sin(ts * 2.1);
    float rock = om_hypot3(p.x, y - hv, p.z) - (0.52 + 0.08 * sin(p.x * 5.0 + ts) * cos(p.z * 5.0));
    return min(rim, rock) * 0.76;"#,
        SubjectArchetype::IceCrystalSnowflake3d => r#"
    float sr = sin(ts * 0.38), cr = cos(ts * 0.38);
    float x = p.x * cr - p.z * sr, z = p.x * sr + p.z * cr, y = p.y - 0.68;
    float r = om_hypot2(x, y), sec = om_mod(om_atan2(y, x) + OM_PI / 6.0, OM_PI / 3.0) - OM_PI / 6.0;
    float u = r * cos(sec), v = abs(r * sin(sec));
    float arm = max(v - 0.075, u - 1.52);
    float barb = max(max(min(abs(v - (u - 0.55)), abs(v - (u - 0.98))) * 0.7071 - 0.055, v - 0.45), u - 1.45);
    return max(min(arm, barb), abs(z) - 0.085) * 0.78;"#,
        SubjectArchetype::ZenBonsaiMoonGate => r#"
    float y = p.y + 0.65;
    float wall = sd_box3(float3(p.x, y - 1.15, p.z - 0.35), float3(1.95, 1.15, 0.14));
    float gate = max(wall, -(om_hypot2(p.x, y - 1.15) - 0.92));
    float trk = sd_capsule_y(float3(p.x + 0.22 * sin(y * 2.2), y, p.z + 0.15), 1.12, 0.09);
    float cnp = om_hypot3(p.x - 0.18, (y - 1.22) * 1.5, p.z + 0.15) - 0.48;
    return min(gate, om_smin(trk, cnp, 0.12)) * 0.78;"#,
        SubjectArchetype::RedwoodCanopyCathedral => r#"
    float y = p.y + 0.65, best = 10.0;
    float2 cs[3] = { float2(-1.15, 0.15), float2(1.15, -0.10), float2(0.0, 1.25) };
    [unroll]
    for (int k = 0; k < 3; ++k) {
        float dx = p.x - cs[k].x, dz = p.z - cs[k].y;
        float rad = 0.36 + 0.18 * fast_exp_neg(y * 1.8) + 0.03 * cos(om_atan2(dz, dx) * 12.0) - (float)k * 0.02;
        best = min(best, max(max(om_hypot2(dx, dz) - rad, y - 3.2), -y));
    }
    return max(best, -max(om_hypot2(p.x, max(y - 0.35, 0.0)) - 0.42, y - 0.85)) * 0.78;"#,
        SubjectArchetype::SubterraneanLavaTube => r#"
    float y = p.y + 0.65, rgh = 0.14 * sin(p.z * 2.2 + p.x * 1.7) * cos(y * 2.6);
    float arch = max(max(abs(om_hypot2(p.x, y - 0.85) - (1.58 + rgh)) - 0.24, abs(p.z) - 2.6), 0.1 - y);
    float banks = sd_box3(float3(abs(p.x) - 1.15, y - 0.14, p.z), float3(0.55, 0.14, 2.5));
    return min(arch, banks) * 0.76;"#,
        SubjectArchetype::PlasmaGlobeFilaments => r#"
    float y = p.y + 0.65;
    float3 q = float3(p.x, y - 1.25, p.z);
    float r = length(q);
    float base_d = max(max(om_hypot2(p.x, p.z) - max(0.72 - y * 0.25, 0.42), y - 0.42), -y);
    float arcs = 10.0;
    float3 ds[4] = { float3(0.8, 0.6, 0.0), float3(-0.75, 0.55, 0.36), float3(0.2, 0.85, -0.5), float3(-0.3, 0.65, -0.7) };
    [unroll]
    for (int k = 0; k < 4; ++k) {
        float pr = clamp(dot(q, ds[k]), 0.0, 1.15), wig = 0.10 * sin(pr * 8.0 - ts * 5.0 + (float)k * 2.0);
        arcs = min(arcs, om_hypot3(q.x - ds[k].x * pr + wig, q.y - ds[k].y * pr, q.z - ds[k].z * pr - wig) - 0.055);
    }
    float glass = max(abs(r - 1.18) - 0.03, q.z + 0.15);
    return min(min(base_d, r - 0.24), min(arcs, glass)) * 0.78;"#,
        SubjectArchetype::SynthEqualizerCity => r#"
    float y = p.y + 0.65;
    if (abs(p.x) > 2.3 || abs(p.z) > 1.5 || y > 2.6) return max(max(abs(p.x) - 2.0, abs(p.z) - 1.2), y - 2.3);
    float gx = om_mod(p.x + 0.225, 0.45) - 0.225, gz = om_mod(p.z + 0.225, 0.45) - 0.225;
    float ix = floor(p.x / 0.45), iz = floor(p.z / 0.45);
    float h = 0.28 + 1.65 * (0.5 + 0.5 * sin(ts * 4.2 + ix * 0.85 + iz * 1.3)) * fast_exp_neg(abs(iz) * 0.35);
    return sd_box3(float3(gx, y - h * 0.5, gz), float3(0.16, h * 0.5, 0.16)) * 0.78;"#,
        SubjectArchetype::VinylTurntableStylus => r#"
    float y = p.y + 0.55;
    float deck = sd_box3(float3(p.x, y - 0.12, p.z), float3(1.85, 0.12, 1.48));
    float r = om_hypot2(p.x + 0.22, p.z), grv = 0.012 * sin(r * 38.0 - ts * 4.0);
    float disc = max(r - 1.18, abs(y - 0.28 - grv) - 0.04);
    float spn = max(max(r - 0.05, y - 0.46), 0.24 - y);
    float arm = sd_box3(float3(p.x - 1.15, y - 0.42, p.z + 0.05), float3(0.045, 0.045, 0.88));
    return min(min(deck, disc), min(spn, arm)) * 0.78;"#,
        SubjectArchetype::ArcadeCabinetShrine => r#"
    float y = p.y + 0.65, sr = sin(0.35 * sin(ts * 0.55)), cr = cos(0.35 * sin(ts * 0.55));
    float x = p.x * cr - p.z * sr, z = p.x * sr + p.z * cr;
    float base_d = sd_box3(float3(x, y - 1.05, z), float3(0.68, 1.05, 0.62));
    float cut = sd_box3(float3(x, y - 1.38, z + 0.58), float3(0.52, 0.36, 0.18));
    float mrq = sd_box3(float3(x, y - 1.98, z + 0.12), float3(0.70, 0.16, 0.68));
    float dck = sd_box3(float3(x, y - 0.92, z + 0.45), float3(0.68, 0.09, 0.32));
    return min(max(base_d, -cut), min(mrq, dck)) * 0.78;"#,
        SubjectArchetype::RubiksHypercubePuzzle => r#"
    float sr = sin(ts * 0.42), cr = cos(ts * 0.42);
    float3 q = float3(p.x * cr - p.z * sr, p.y - 0.68, p.x * sr + p.z * cr);
    if (q.y > 0.28) {
        float st = sin(ts * 1.4), ct = cos(ts * 1.4);
        q.xz = float2(q.x * ct - q.z * st, q.x * st + q.z * ct);
    }
    float outer = sd_box3(q, float3(0.98, 0.98, 0.98));
    float grv = 0.045 - min(abs(abs(q.x) - 0.33), min(abs(abs(q.y) - 0.33), abs(abs(q.z) - 0.33)));
    return max(outer, grv * 0.65) * 0.80;"#,
        SubjectArchetype::ChessKingCheckmate => r#"
    float y = p.y + 0.65, best = 10.0;
    [unroll]
    for (int k = 0; k < 2; ++k) {
        float sd = (k == 0) ? -0.72 : 0.72, r = om_hypot2(p.x - sd, p.z), dy = (y - 1.35) * 8.0;
        float prof = 0.46 * fast_exp_neg(y * 1.25) + 0.14 + 0.07 * fast_exp_neg(dy * dy);
        float body = max(max(r - prof, y - 1.75), -y);
        float top_d = (k == 0)
            ? min(sd_box3(float3(p.x - sd, y - 1.98, p.z), float3(0.06, 0.24, 0.06)), sd_box3(float3(p.x - sd, y - 2.02, p.z), float3(0.18, 0.055, 0.06)))
            : (om_hypot3(p.x - sd, y - 1.92, p.z) - 0.14);
        best = min(best, min(body, top_d));
    }
    return best * 0.76;"#,
        SubjectArchetype::HourglassChronosSand => r#"
    float y = p.y - 0.58, r = om_hypot2(p.x, p.z), yn = min(abs(y) * 1.15, 1.0);
    float glass = max(abs(r - (0.10 + 0.68 * yn * yn)) - 0.045, abs(y) - 1.15);
    float caps = sd_box3(float3(p.x, abs(y) - 1.20, p.z), float3(0.92, 0.075, 0.92));
    float posts = max(om_hypot2(abs(p.x) - 0.76, abs(p.z) - 0.76) - 0.055, abs(y) - 1.20);
    float strm = max(max(r - 0.045, y - 0.15), -1.05 - y);
    return min(min(glass, caps), min(posts, strm)) * 0.78;"#,
        SubjectArchetype::SovereignCrownReliquary => r#"
    float y = p.y + 0.65;
    float plinth = sd_box3(float3(p.x, y - 0.18, p.z), float3(1.15, 0.18, 1.15));
    float sr = sin(ts * 0.45), cr = cos(ts * 0.45);
    float qx = p.x * cr - p.z * sr, qz = p.x * sr + p.z * cr;
    float cy = y - (0.95 + 0.10 * sin(ts * 1.6)), r = om_hypot2(qx, qz), ang = om_atan2(qz, qx);
    float pts = 0.34 * max(cos(ang * 8.0), 0.0);
    float band = max(abs(r - (0.92 + cy * 0.18)) - 0.075, abs(cy) - (0.24 + pts));
    float jwl = om_hypot3(qx, cy - 0.25, qz) - 0.24;
    return min(min(plinth, band), jwl) * 0.78;"#,
        _ => r#"
    return length(p - float3(0.0, 0.55, 0.0)) - 0.85;"#,
    }
}
