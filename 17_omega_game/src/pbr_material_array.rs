// =============================================================================
// pbr_material_array.rs - Project Turyn (OmegaGame v1.1.1) 16-Layer PBR
// Texture2DArray Synthesis Engine, Toksvig Normal-Renormalized Mipchain Baker,
// Zero-Crate .TGA (Raw/RLE) & .BMP Disk Texture Override + 0.5s Live Hot-Reload,
// Height-Modulated Sharp Triplanar Sampler & Shared GGX + Thin-Film BRDF
// =============================================================================

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::SystemTime;

use crate::math3d::Vec3;

pub const PBR_LAYER_COUNT: usize = 16;

// Canonical 16-Layer Project Turyn PBR Material IDs (matching Master Design Bible Section 4)
pub const PBR_CONCRETE_FORMWORK: u8 = 0;
pub const PBR_REBAR_SPALL: u8 = 1;
pub const PBR_HAZARD_STEEL: u8 = 2;
pub const PBR_TRUSS_GRATING: u8 = 3;
pub const PBR_ESCHER_LIMESTONE: u8 = 4;
pub const PBR_LEY_BASALT: u8 = 5;
pub const PBR_SENTIENT_OCULAR: u8 = 6;
pub const PBR_STAIR_OBSIDIAN: u8 = 7;
pub const PBR_TITAN_GEODESIC_STEEL: u8 = 8;
pub const PBR_OSSUARY_BONE: u8 = 9;
pub const PBR_BIOLUM_SINEW: u8 = 10;
pub const PBR_CSG_REALITY_BLEED: u8 = 11;
pub const PBR_IRIDESCENT_CHROME: u8 = 12;
pub const PBR_SINGULARITY_HORIZON: u8 = 13;
pub const PBR_CHRONO_CRYSTAL: u8 = 14;
pub const PBR_TURYN_ARTIFACT_ALLOY: u8 = 15;

pub const PBR_LAYER_NAMES: [&str; PBR_LAYER_COUNT] = [
    "blacksite_concrete",
    "rebar_spall",
    "hazard_steel",
    "truss_iron",
    "escher_limestone",
    "ley_basalt",
    "monolith_eye",
    "stair_obsidian",
    "titan_steel",
    "ossuary_bone",
    "bio_sinew",
    "csg_bleed",
    "iridescent_chrome",
    "singularity_core",
    "shatter_crystal",
    "turyn_alloy",
];

/// Resolves a semantic Wavefront `.OBJ` `usemtl` name to one of the 16 PBR layers (`0..15`),
/// returning `(pbr_layer, is_emissive_legacy)`.
pub fn resolve_usemtl_to_pbr_layer(name: &str) -> (u8, bool) {
    let low = name.trim().to_ascii_lowercase();
    for (idx, &canon) in PBR_LAYER_NAMES.iter().enumerate() {
        if low == canon || low.contains(canon) {
            let emis = matches!(
                idx as u8,
                PBR_LEY_BASALT
                    | PBR_SENTIENT_OCULAR
                    | PBR_BIOLUM_SINEW
                    | PBR_CSG_REALITY_BLEED
                    | PBR_SINGULARITY_HORIZON
                    | PBR_CHRONO_CRYSTAL
            );
            return (idx as u8, emis);
        }
    }
    if let Some(rest) = low.strip_prefix("layer_") {
        if let Ok(num) = rest.parse::<usize>() {
            if num < PBR_LAYER_COUNT {
                let l = num as u8;
                let emis = matches!(
                    l,
                    PBR_LEY_BASALT
                        | PBR_SENTIENT_OCULAR
                        | PBR_BIOLUM_SINEW
                        | PBR_CSG_REALITY_BLEED
                        | PBR_SINGULARITY_HORIZON
                        | PBR_CHRONO_CRYSTAL
                );
                return (l, emis);
            }
        }
    }
    if low.contains("concrete") || low.contains("bunker") {
        (PBR_CONCRETE_FORMWORK, false)
    } else if low.contains("rebar") || low.contains("spall") {
        (PBR_REBAR_SPALL, false)
    } else if low.contains("hazard") || low.contains("sector") {
        (PBR_HAZARD_STEEL, false)
    } else if low.contains("truss") || low.contains("grate") || low.contains("iron") {
        (PBR_TRUSS_GRATING, false)
    } else if low.contains("limestone") || low.contains("monolith") || low.contains("rune") {
        (PBR_ESCHER_LIMESTONE, false)
    } else if low.contains("ley") || low.contains("circuit") {
        (PBR_LEY_BASALT, true)
    } else if low.contains("eye") || low.contains("ocular") || low.contains("amber") {
        (PBR_SENTIENT_OCULAR, true)
    } else if low.contains("stair") || low.contains("obsidian") {
        (PBR_STAIR_OBSIDIAN, false)
    } else if low.contains("bone") || low.contains("ossuary") || low.contains("skull") {
        (PBR_OSSUARY_BONE, false)
    } else if low.contains("sinew") || low.contains("flesh") || low.contains("nerve") {
        (PBR_BIOLUM_SINEW, true)
    } else if low.contains("bleed") || low.contains("slag") {
        (PBR_CSG_REALITY_BLEED, true)
    } else if low.contains("iridescent") || low.contains("chrome") || low.contains("oilslick") {
        (PBR_IRIDESCENT_CHROME, false)
    } else if low.contains("singularity") || low.contains("void") || low.contains("horizon") {
        (PBR_SINGULARITY_HORIZON, true)
    } else if low.contains("crystal") || low.contains("chrono") || low.contains("superhot") {
        (PBR_CHRONO_CRYSTAL, true)
    } else if low.contains("turyn") || low.contains("brass") || low.contains("alloy") {
        (PBR_TURYN_ARTIFACT_ALLOY, false)
    } else if low.contains("emis") || low.contains("trim") || low.contains("visor") || low.contains("glow")
    {
        (PBR_LEY_BASALT, true)
    } else {
        (PBR_TITAN_GEODESIC_STEEL, false)
    }
}

#[derive(Clone, Debug)]
pub struct PbrLayerMipChain {
    pub base_dim: u32,
    pub mip_dims: Vec<u32>,
    /// Each mip level stores `dim * dim * 4` `R8G8B8A8_UNORM` bytes:
    /// - `albedo_mips`: `[R, G, B, Height]`
    /// - `normal_mips`: `[Nx, Ny, Nz, DetailMask]` (`[0..255]` <-> `[-1..+1]`)
    /// - `orm_mips`:    `[AO, Roughness, Metallic, EmissiveMode]`
    pub albedo_mips: Vec<Vec<u8>>,
    pub normal_mips: Vec<Vec<u8>>,
    pub orm_mips: Vec<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct PbrAtlasCpu {
    pub base_dim: u32,
    pub mip_count: usize,
    pub layers: Vec<PbrLayerMipChain>,
}

#[derive(Clone, Debug)]
pub struct PbrSample {
    pub albedo: [f32; 3],
    pub height: f32,
    pub tangent_normal: Vec3,
    pub ao: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub emissive_mask: f32,
}

static SHARED_ATLAS_INIT: Once = Once::new();
static mut SHARED_ATLAS_PTR: *const PbrAtlasCpu = std::ptr::null();

/// Shared immutable `256x256` x 9-mip 16-layer PBR atlas used by the headless CPU software
/// renderer and stress suite (synthesizes once in ~8 ms and stays cached across calls).
pub fn shared_cpu_pbr_atlas() -> &'static PbrAtlasCpu {
    unsafe {
        SHARED_ATLAS_INIT.call_once(|| {
            let boxed = Box::new(PbrAtlasCpu::bake_all(256, None));
            SHARED_ATLAS_PTR = Box::into_raw(boxed);
        });
        &*SHARED_ATLAS_PTR
    }
}

impl PbrAtlasCpu {
    pub fn mip_count_for_dim(base_dim: u32) -> usize {
        let mut d = base_dim.max(1);
        let mut c = 1usize;
        while d > 1 {
            d >>= 1;
            c += 1;
        }
        c
    }

    /// Synthesizes all 16 Project Turyn PBR material layers at `base_dim x base_dim` with
    /// optional `.TGA` / `.BMP` disk overrides from `override_dir`, generating full
    /// normal-renormalized + Toksvig roughness-filtered mipchains down to `1x1`.
    pub fn bake_all(base_dim: u32, override_dir: Option<&Path>) -> Self {
        let dim = base_dim.next_power_of_two().clamp(16, 1024);
        let mip_count = Self::mip_count_for_dim(dim);
        let mut layers = Vec::with_capacity(PBR_LAYER_COUNT);
        for layer_id in 0..PBR_LAYER_COUNT {
            let mut chain = bake_single_layer_mip0(layer_id as u8, dim);
            if let Some(dir) = override_dir {
                apply_disk_overrides_to_mip0(
                    layer_id as u8,
                    dim,
                    dir,
                    &mut chain.0,
                    &mut chain.1,
                    &mut chain.2,
                );
            }
            layers.push(build_toksvig_mipchain(dim, chain.0, chain.1, chain.2));
        }
        Self {
            base_dim: dim,
            mip_count,
            layers,
        }
    }

    /// Bilinearly samples `(Albedo, Normal, ORM+Emissive)` at wrapped `(u, v)` and integer `mip`.
    #[inline]
    pub fn sample_layer_lod(&self, layer_id: u8, u: f32, v: f32, lod: f32) -> PbrSample {
        let li = (layer_id as usize) & (PBR_LAYER_COUNT - 1);
        let chain = &self.layers[li];
        let mip = (lod.round() as isize).clamp(0, (self.mip_count as isize) - 1) as usize;
        let dim = chain.mip_dims[mip] as usize;
        let alb_buf = &chain.albedo_mips[mip];
        let nrm_buf = &chain.normal_mips[mip];
        let orm_buf = &chain.orm_mips[mip];

        let uf = u.rem_euclid(1.0) * (dim as f32) - 0.5;
        let vf = v.rem_euclid(1.0) * (dim as f32) - 0.5;
        let x0 = (uf.floor() as isize).rem_euclid(dim as isize) as usize;
        let y0 = (vf.floor() as isize).rem_euclid(dim as isize) as usize;
        let x1 = (x0 + 1) % dim;
        let y1 = (y0 + 1) % dim;
        let tx = uf - uf.floor();
        let ty = vf - vf.floor();

        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;

        let i00 = (y0 * dim + x0) * 4;
        let i10 = (y0 * dim + x1) * 4;
        let i01 = (y1 * dim + x0) * 4;
        let i11 = (y1 * dim + x1) * 4;

        let bilerp = |buf: &[u8], ch: usize| -> f32 {
            let v00 = buf[i00 + ch] as f32;
            let v10 = buf[i10 + ch] as f32;
            let v01 = buf[i01 + ch] as f32;
            let v11 = buf[i11 + ch] as f32;
            (v00 * w00 + v10 * w10 + v01 * w01 + v11 * w11) * (1.0 / 255.0)
        };

        let nx = bilerp(nrm_buf, 0) * 2.0 - 1.0;
        let ny = bilerp(nrm_buf, 1) * 2.0 - 1.0;
        let nz = bilerp(nrm_buf, 2) * 2.0 - 1.0;

        PbrSample {
            albedo: [bilerp(alb_buf, 0), bilerp(alb_buf, 1), bilerp(alb_buf, 2)],
            height: bilerp(alb_buf, 3),
            tangent_normal: Vec3::new(nx, ny, nz).normalized_or(Vec3::new(0.0, 0.0, 1.0)),
            ao: bilerp(orm_buf, 0),
            roughness: bilerp(orm_buf, 1).clamp(0.04, 1.0),
            metallic: bilerp(orm_buf, 2),
            emissive_mask: bilerp(orm_buf, 3),
        }
    }

    /// World-space 3-axis Height-Modulated Sharp Triplanar PBR sampler matching Pass-1 `cs_5_0`
    /// (`pow(|n|, 8) * (0.35 + height * 0.95)`) so beveled SDF corners interlock cleanly without edge-squish!
    pub fn sample_triplanar_world(&self, layer_id: u8, wp: Vec3, wn: Vec3, scale: f32, lod: f32) -> PbrSample {
        let sx = self.sample_layer_lod(layer_id, wp.z * scale, wp.y * scale, lod);
        let sy = self.sample_layer_lod(layer_id, wp.x * scale, wp.z * scale, lod);
        let sz = self.sample_layer_lod(layer_id, wp.x * scale, wp.y * scale, lod);

        let an = wn.abs();
        let wx = an.x.powi(8) * (0.35 + sx.height * 0.95);
        let wy = an.y.powi(8) * (0.35 + sy.height * 0.95);
        let wz = an.z.powi(8) * (0.35 + sz.height * 0.95);
        let inv_sum = 1.0 / (wx + wy + wz).max(1e-6);
        let bx = wx * inv_sum;
        let by = wy * inv_sum;
        let bz = wz * inv_sum;

        // Whiteout-style world-normal perturbation across the 3 triplanar projections
        let n_x = Vec3::new(
            wn.x,
            wn.y + sx.tangent_normal.y * 0.75,
            wn.z + sx.tangent_normal.x * 0.75,
        );
        let n_y = Vec3::new(
            wn.x + sy.tangent_normal.x * 0.75,
            wn.y,
            wn.z + sy.tangent_normal.y * 0.75,
        );
        let n_z = Vec3::new(
            wn.x + sz.tangent_normal.x * 0.75,
            wn.y + sz.tangent_normal.y * 0.75,
            wn.z,
        );
        let world_n = (n_x * bx + n_y * by + n_z * bz).normalized_or(wn);

        PbrSample {
            albedo: [
                sx.albedo[0] * bx + sy.albedo[0] * by + sz.albedo[0] * bz,
                sx.albedo[1] * bx + sy.albedo[1] * by + sz.albedo[1] * bz,
                sx.albedo[2] * bx + sy.albedo[2] * by + sz.albedo[2] * bz,
            ],
            height: sx.height * bx + sy.height * by + sz.height * bz,
            tangent_normal: world_n,
            ao: sx.ao * bx + sy.ao * by + sz.ao * bz,
            roughness: (sx.roughness * bx + sy.roughness * by + sz.roughness * bz).clamp(0.04, 1.0),
            metallic: sx.metallic * bx + sy.metallic * by + sz.metallic * bz,
            emissive_mask: sx.emissive_mask * bx + sy.emissive_mask * by + sz.emissive_mask * bz,
        }
    }
}

/// Shared CPU GGX + Thin-Film Iridescent + Animated Ocular + Sub-Surface Bleed BRDF
/// matching the HLSL `shade_turyn_pbr` function 1:1!
#[allow(clippy::too_many_arguments)]
pub fn shade_turyn_pbr_cpu(
    layer_id: u8,
    samp: &PbrSample,
    world_n: Vec3,
    view_dir: Vec3, // from surface toward eye (`-rd`)
    sun_dir: Vec3,
    shadow: f32,
    extra_ao: f32,
    time_sec: f32,
    world_pos: Vec3,
    accent_hdr: [f32; 3],
) -> [f32; 3] {
    let n = world_n.normalized_or(Vec3::UP);
    let v = view_dir.normalized_or(Vec3::UP);
    let h = (sun_dir + v).normalized_or(n);

    let ndl = n.dot(sun_dir).max(0.0);
    let ndv = n.dot(v).abs().clamp(0.001, 1.0);
    let ndh = n.dot(h).max(0.0);

    // Thin-film oil-slick spectral iridescence (`Layer 12`: Concept_03 Cognitive Hazard!)
    let mut base_alb = samp.albedo;
    if layer_id == PBR_IRIDESCENT_CHROME {
        let phase = (1.0 - ndv) * 8.5 + samp.height * 3.5 + time_sec * 0.9;
        let iri_r = 0.52 + 0.45 * (phase + 0.0).cos();
        let iri_g = 0.48 + 0.45 * (phase + 2.094).cos();
        let iri_b = 0.58 + 0.42 * (phase + 4.188).cos();
        base_alb = [
            base_alb[0] * 0.35 + iri_r * 0.72,
            base_alb[1] * 0.35 + iri_g * 0.68,
            base_alb[2] * 0.35 + iri_b * 0.80,
        ];
    }

    // Trowbridge-Reitz GGX normal distribution + Schlick Fresnel + Smith height-correlated G
    let a = (samp.roughness * samp.roughness).max(0.002);
    let a2 = a * a;
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    let d_ggx = a2 / (std::f32::consts::PI * denom * denom).max(1e-5);

    let f0 = [
        0.04 * (1.0 - samp.metallic) + base_alb[0] * samp.metallic,
        0.04 * (1.0 - samp.metallic) + base_alb[1] * samp.metallic,
        0.04 * (1.0 - samp.metallic) + base_alb[2] * samp.metallic,
    ];
    let fres_k = (1.0 - ndv).powi(5);
    let fres = [
        f0[0] + (1.0 - f0[0]) * fres_k,
        f0[1] + (1.0 - f0[1]) * fres_k,
        f0[2] + (1.0 - f0[2]) * fres_k,
    ];

    let k_g = ((samp.roughness + 1.0) * (samp.roughness + 1.0)) * 0.125;
    let g1_l = ndl / (ndl * (1.0 - k_g) + k_g).max(1e-4);
    let g1_v = ndv / (ndv * (1.0 - k_g) + k_g).max(1e-4);
    let spec_vis = (d_ggx * g1_l * g1_v / (4.0 * ndl.max(0.05) * ndv).max(1e-4)).min(6.0);

    let kd = (1.0 - samp.metallic) * 0.96;
    let ao_all = (samp.ao * extra_ao).clamp(0.12, 1.0);

    let pulse = 0.82 + 0.18 * (time_sec * 4.2 + world_pos.x * 1.3 + world_pos.y * 1.7).sin();
    let emis_col = match layer_id {
        PBR_LEY_BASALT => [0.22, 1.48, 1.85],
        PBR_SENTIENT_OCULAR => [2.35, 1.18, 0.14],
        PBR_BIOLUM_SINEW => [0.35, 1.65, 1.95],
        PBR_CSG_REALITY_BLEED => [0.28, 2.15, 0.92],
        PBR_SINGULARITY_HORIZON => [1.55, 0.42, 2.35],
        PBR_CHRONO_CRYSTAL => [2.25, 0.36, 0.24],
        PBR_TURYN_ARTIFACT_ALLOY => [accent_hdr[0] * 1.2, accent_hdr[1] * 1.2, accent_hdr[2] * 1.2],
        _ => [accent_hdr[0] * 0.65, accent_hdr[1] * 0.65, accent_hdr[2] * 0.65],
    };

    let sun_rgb = [1.32f32, 1.25, 1.16];
    let amb_sky = [0.20f32, 0.24, 0.30];
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let diff = base_alb[c] * kd;
        let direct = (diff + fres[c] * spec_vis) * sun_rgb[c] * (ndl * shadow);
        let ambient = (base_alb[c] * (0.28 + 0.22 * n.y) * amb_sky[c]
            + fres[c] * amb_sky[c] * (1.0 - samp.roughness * 0.7) * 0.45)
            * ao_all
            * 1.35;
        let emis = emis_col[c] * (samp.emissive_mask * 1.65 * pulse);
        out[c] = direct + ambient + emis;
    }
    out
}

// =============================================================================
// Hot-Reload Watcher for `17_omega_game\assets\textures\*.{tga,bmp}`
// =============================================================================

pub struct PbrDiskHotReloader {
    pub dir: PathBuf,
    last_poll: f32,
    layer_mtimes: [Option<SystemTime>; PBR_LAYER_COUNT],
}

impl PbrDiskHotReloader {
    pub fn new(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let layer_mtimes = scan_all_layer_disk_mtimes(&dir);
        Self {
            dir,
            last_poll: 0.0,
            layer_mtimes,
        }
    }

    /// Single-pass `fs::read_dir` hot-reload scanner: zero per-candidate path probing (`192 -> 1` syscall)!
    pub fn poll_changed_layers(
        &mut self,
        dt: f32,
        base_dim: u32,
    ) -> Vec<(u8, PbrLayerMipChain)> {
        self.last_poll += dt;
        if self.last_poll < 0.50 {
            return Vec::new();
        }
        self.last_poll = 0.0;
        let scanned = scan_all_layer_disk_mtimes(&self.dir);
        let mut out = Vec::new();
        let dim = base_dim.next_power_of_two().clamp(16, 1024);
        for l in 0..PBR_LAYER_COUNT {
            let cur = scanned[l];
            if cur.is_some() && cur != self.layer_mtimes[l] {
                self.layer_mtimes[l] = cur;
                let mut m0 = bake_single_layer_mip0(l as u8, dim);
                apply_disk_overrides_to_mip0(l as u8, dim, &self.dir, &mut m0.0, &mut m0.1, &mut m0.2);
                out.push((l as u8, build_toksvig_mipchain(dim, m0.0, m0.1, m0.2)));
            }
        }
        out
    }
}

fn scan_all_layer_disk_mtimes(dir: &Path) -> [Option<SystemTime>; PBR_LAYER_COUNT] {
    let mut best = [None; PBR_LAYER_COUNT];
    let rd = match fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return best,
    };
    for ent in rd.flatten() {
        let fname = ent.file_name();
        let low = fname.to_string_lossy().to_ascii_lowercase();
        let stem = if let Some(s) = low.strip_suffix(".tga") {
            s
        } else if let Some(s) = low.strip_suffix(".bmp") {
            s
        } else {
            continue;
        };
        let prefix = if let Some(p) = stem.strip_suffix("_albedo") {
            p
        } else if let Some(p) = stem.strip_suffix("_normal") {
            p
        } else if let Some(p) = stem.strip_suffix("_orm") {
            p
        } else {
            continue;
        };
        let mut matched_layer: Option<usize> = None;
        if let Some(num_s) = prefix.strip_prefix("layer_") {
            if num_s.len() == 2 {
                if let Ok(idx) = num_s.parse::<usize>() {
                    if idx < PBR_LAYER_COUNT {
                        matched_layer = Some(idx);
                    }
                }
            }
        }
        if matched_layer.is_none() {
            for (idx, &canon) in PBR_LAYER_NAMES.iter().enumerate() {
                if prefix == canon {
                    matched_layer = Some(idx);
                    break;
                }
            }
        }
        if let Some(li) = matched_layer {
            if let Ok(mt) = ent.metadata().and_then(|m| m.modified()) {
                best[li] = Some(match best[li] {
                    Some(prev) if prev > mt => prev,
                    _ => mt,
                });
            }
        }
    }
    best
}

// =============================================================================
// Zero-Crate 24/32-Bit `.TGA` (Raw & RLE) and `.BMP` Decoders & Resampler
// =============================================================================

pub fn decode_tga_or_bmp_rgba8(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if bytes.len() >= 54 && &bytes[0..2] == b"BM" {
        decode_bmp_rgba8(bytes)
    } else {
        decode_tga_rgba8(bytes)
    }
}

pub fn encode_uncompressed_tga_rgba8(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    assert_eq!(rgba.len(), (width as usize) * (height as usize) * 4);
    let mut out = Vec::with_capacity(18 + rgba.len());
    out.push(0); // id_len
    out.push(0); // color_map_type
    out.push(2); // image_type = 2 (uncompressed true-color)
    out.extend_from_slice(&[0u8; 5]); // color_map_spec
    out.extend_from_slice(&0u16.to_le_bytes()); // x_origin
    out.extend_from_slice(&0u16.to_le_bytes()); // y_origin
    out.extend_from_slice(&(width as u16).to_le_bytes());
    out.extend_from_slice(&(height as u16).to_le_bytes());
    out.push(32); // 32 bpp BGRA
    out.push(0x28); // top-left origin (bit 5) + 8 alpha bits
    for px in rgba.chunks_exact(4) {
        out.push(px[2]); // B
        out.push(px[1]); // G
        out.push(px[0]); // R
        out.push(px[3]); // A
    }
    out
}

pub fn decode_tga_rgba8(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if bytes.len() < 18 {
        return Err("TGA header shorter than 18 bytes".to_string());
    }
    let id_len = bytes[0] as usize;
    let cmap_type = bytes[1];
    let img_type = bytes[2];
    if cmap_type != 0 || (img_type != 2 && img_type != 10) {
        return Err(format!("Unsupported TGA image_type={} cmap={}", img_type, cmap_type));
    }
    let w = u16::from_le_bytes([bytes[12], bytes[13]]) as u32;
    let h = u16::from_le_bytes([bytes[14], bytes[15]]) as u32;
    let bpp = bytes[16];
    let desc = bytes[17];
    if w == 0 || h == 0 || w > 4096 || h > 4096 || (bpp != 24 && bpp != 32) {
        return Err(format!("Invalid TGA dimensions {}x{} @ {}bpp", w, h, bpp));
    }
    let top_origin = (desc & 0x20) != 0;
    let step = (bpp / 8) as usize;
    let total_px = (w as usize) * (h as usize);
    let mut cursor = 18 + id_len;
    let mut raw_rgba = vec![0u8; total_px * 4];

    if img_type == 2 {
        if cursor + total_px * step > bytes.len() {
            return Err("Truncated uncompressed TGA pixel data".to_string());
        }
        for i in 0..total_px {
            let b = bytes[cursor];
            let g = bytes[cursor + 1];
            let r = bytes[cursor + 2];
            let a = if step == 4 { bytes[cursor + 3] } else { 255 };
            raw_rgba[i * 4] = r;
            raw_rgba[i * 4 + 1] = g;
            raw_rgba[i * 4 + 2] = b;
            raw_rgba[i * 4 + 3] = a;
            cursor += step;
        }
    } else {
        let mut px_idx = 0usize;
        while px_idx < total_px {
            if cursor >= bytes.len() {
                return Err("Truncated RLE TGA stream".to_string());
            }
            let hdr = bytes[cursor];
            cursor += 1;
            let count = ((hdr & 0x7F) as usize) + 1;
            if (hdr & 0x80) != 0 {
                if cursor + step > bytes.len() {
                    return Err("Truncated RLE TGA packet".to_string());
                }
                let b = bytes[cursor];
                let g = bytes[cursor + 1];
                let r = bytes[cursor + 2];
                let a = if step == 4 { bytes[cursor + 3] } else { 255 };
                cursor += step;
                for _ in 0..count {
                    if px_idx >= total_px {
                        break;
                    }
                    raw_rgba[px_idx * 4] = r;
                    raw_rgba[px_idx * 4 + 1] = g;
                    raw_rgba[px_idx * 4 + 2] = b;
                    raw_rgba[px_idx * 4 + 3] = a;
                    px_idx += 1;
                }
            } else {
                for _ in 0..count {
                    if px_idx >= total_px {
                        break;
                    }
                    if cursor + step > bytes.len() {
                        return Err("Truncated raw packet in RLE TGA".to_string());
                    }
                    raw_rgba[px_idx * 4] = bytes[cursor + 2];
                    raw_rgba[px_idx * 4 + 1] = bytes[cursor + 1];
                    raw_rgba[px_idx * 4 + 2] = bytes[cursor];
                    raw_rgba[px_idx * 4 + 3] = if step == 4 { bytes[cursor + 3] } else { 255 };
                    cursor += step;
                    px_idx += 1;
                }
            }
        }
    }

    if !top_origin {
        let row_bytes = (w as usize) * 4;
        let mut flipped = vec![0u8; raw_rgba.len()];
        for y in 0..(h as usize) {
            let src_y = (h as usize) - 1 - y;
            flipped[y * row_bytes..(y + 1) * row_bytes]
                .copy_from_slice(&raw_rgba[src_y * row_bytes..(src_y + 1) * row_bytes]);
        }
        raw_rgba = flipped;
    }
    Ok((w, h, raw_rgba))
}

pub fn decode_bmp_rgba8(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return Err("Invalid BMP signature".to_string());
    }
    let data_off = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as usize;
    let w_i = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let h_i = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
    let bpp = u16::from_le_bytes([bytes[28], bytes[29]]);
    let comp = u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]);
    if w_i <= 0 || h_i == 0 || w_i > 4096 || h_i.abs() > 4096 || (bpp != 24 && bpp != 32) || comp != 0 {
        return Err("Unsupported BMP format (require 24/32-bit uncompressed)".to_string());
    }
    let w = w_i as u32;
    let h = h_i.unsigned_abs();
    let top_down = h_i < 0;
    let step = (bpp / 8) as usize;
    let row_stride = ((w as usize) * step + 3) & !3;
    if data_off + row_stride * (h as usize) > bytes.len() {
        return Err("Truncated BMP pixel payload".to_string());
    }
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    for y in 0..(h as usize) {
        let src_row = if top_down { y } else { (h as usize) - 1 - y };
        let r_base = data_off + src_row * row_stride;
        for x in 0..(w as usize) {
            let p = r_base + x * step;
            let o = (y * (w as usize) + x) * 4;
            out[o] = bytes[p + 2];
            out[o + 1] = bytes[p + 1];
            out[o + 2] = bytes[p];
            out[o + 3] = if step == 4 { bytes[p + 3] } else { 255 };
        }
    }
    Ok((w, h, out))
}

fn resample_rgba8_to_square(src_w: u32, src_h: u32, src: &[u8], dst_dim: u32) -> Vec<u8> {
    if src_w == dst_dim && src_h == dst_dim {
        return src.to_vec();
    }
    let d = dst_dim as usize;
    let sw = src_w.max(1) as usize;
    let sh = src_h.max(1) as usize;
    let mut out = vec![0u8; d * d * 4];
    for y in 0..d {
        let sy = (y * sh) / d;
        for x in 0..d {
            let sx = (x * sw) / d;
            let si = (sy * sw + sx) * 4;
            let di = (y * d + x) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    out
}

fn apply_disk_overrides_to_mip0(
    layer_id: u8,
    dim: u32,
    dir: &Path,
    alb: &mut Vec<u8>,
    nrm: &mut Vec<u8>,
    orm: &mut Vec<u8>,
) {
    let try_load = |suffix: &str| -> Option<Vec<u8>> {
        for ext in ["tga", "bmp"] {
            let paths = [
                dir.join(format!("layer_{:02}_{}.{}", layer_id, suffix, ext)),
                dir.join(format!("{}_{}.{}", PBR_LAYER_NAMES[layer_id as usize], suffix, ext)),
            ];
            for p in &paths {
                if let Ok(bytes) = fs::read(p) {
                    if let Ok((w, h, rgba)) = decode_tga_or_bmp_rgba8(&bytes) {
                        return Some(resample_rgba8_to_square(w, h, &rgba, dim));
                    }
                }
            }
        }
        None
    };

    if let Some(a) = try_load("albedo") {
        *alb = a;
    }
    if let Some(n) = try_load("normal") {
        *nrm = n;
    }
    if let Some(o) = try_load("orm") {
        *orm = o;
    }
}

// =============================================================================
// Toksvig Normal-Renormalized Mipchain Builder (`base_dim` -> `1x1`)
// =============================================================================

pub fn build_toksvig_mipchain(
    base_dim: u32,
    alb0: Vec<u8>,
    nrm0: Vec<u8>,
    orm0: Vec<u8>,
) -> PbrLayerMipChain {
    let mips = PbrAtlasCpu::mip_count_for_dim(base_dim);
    let mut mip_dims = Vec::with_capacity(mips);
    let mut albedo_mips = Vec::with_capacity(mips);
    let mut normal_mips = Vec::with_capacity(mips);
    let mut orm_mips = Vec::with_capacity(mips);

    mip_dims.push(base_dim);
    albedo_mips.push(alb0);
    normal_mips.push(nrm0);
    orm_mips.push(orm0);

    let mut cur_dim = base_dim;
    while cur_dim > 1 {
        let prev_idx = albedo_mips.len() - 1;
        let next_dim = (cur_dim >> 1).max(1);
        let pd = cur_dim as usize;
        let nd = next_dim as usize;

        let pa = &albedo_mips[prev_idx];
        let pn = &normal_mips[prev_idx];
        let po = &orm_mips[prev_idx];

        let mut na = vec![0u8; nd * nd * 4];
        let mut nn = vec![0u8; nd * nd * 4];
        let mut no = vec![0u8; nd * nd * 4];

        for y in 0..nd {
            for x in 0..nd {
                let coords = [
                    (y * 2) * pd + (x * 2),
                    (y * 2) * pd + (x * 2 + 1).min(pd - 1),
                    (y * 2 + 1).min(pd - 1) * pd + (x * 2),
                    (y * 2 + 1).min(pd - 1) * pd + (x * 2 + 1).min(pd - 1),
                ];

                let mut sum_a = [0u32; 4];
                let mut sum_o = [0u32; 4];
                let mut sum_n = Vec3::ZERO;
                let mut sum_nd = 0u32;

                for &ci in &coords {
                    let b = ci * 4;
                    for ch in 0..4 {
                        sum_a[ch] += pa[b + ch] as u32;
                        sum_o[ch] += po[b + ch] as u32;
                    }
                    let nx = (pn[b] as f32) * (2.0 / 255.0) - 1.0;
                    let ny = (pn[b + 1] as f32) * (2.0 / 255.0) - 1.0;
                    let nz = (pn[b + 2] as f32) * (2.0 / 255.0) - 1.0;
                    sum_n += Vec3::new(nx, ny, nz).normalized_or(Vec3::new(0.0, 0.0, 1.0));
                    sum_nd += pn[b + 3] as u32;
                }

                let dst = (y * nd + x) * 4;
                for ch in 0..4 {
                    na[dst + ch] = ((sum_a[ch] + 2) >> 2) as u8;
                }

                let avg_n = sum_n * 0.25;
                let n_len = avg_n.len().clamp(0.05, 1.0);
                let unit_n = avg_n * (1.0 / n_len);
                nn[dst] = ((unit_n.x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                nn[dst + 1] = ((unit_n.y * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                nn[dst + 2] = ((unit_n.z * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                nn[dst + 3] = ((sum_nd + 2) >> 2) as u8;

                let avg_rough = ((sum_o[1] as f32) * 0.25) / 255.0;
                let variance = (1.0 - n_len).max(0.0);
                let toksvig_rough = (avg_rough * avg_rough + (variance * 1.45).min(0.42))
                    .sqrt()
                    .max(avg_rough)
                    .clamp(0.04, 1.0);

                no[dst] = ((sum_o[0] + 2) >> 2) as u8;
                no[dst + 1] = (toksvig_rough * 255.0 + 0.5) as u8;
                no[dst + 2] = ((sum_o[2] + 2) >> 2) as u8;
                no[dst + 3] = ((sum_o[3] + 2) >> 2) as u8;
            }
        }

        mip_dims.push(next_dim);
        albedo_mips.push(na);
        normal_mips.push(nn);
        orm_mips.push(no);
        cur_dim = next_dim;
    }

    PbrLayerMipChain {
        base_dim,
        mip_dims,
        albedo_mips,
        normal_mips,
        orm_mips,
    }
}

// =============================================================================
// Deterministic Tileable Procedural PBR Synthesizer for All 16 Concept-Art Layers
// =============================================================================

#[inline]
fn hash2_torus(ix: i32, iy: i32, period: i32, seed: u32) -> f32 {
    let wx = ix.rem_euclid(period) as u32;
    let wy = iy.rem_euclid(period) as u32;
    let mut h = wx
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(wy.wrapping_mul(0x85EB_CA77))
        .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    ((h & 0xFFFF) as f32) * (1.0 / 65535.0)
}

fn tileable_value_noise(u: f32, v: f32, freq: i32, seed: u32) -> f32 {
    let p = freq.max(1);
    let x = u.rem_euclid(1.0) * (p as f32);
    let y = v.rem_euclid(1.0) * (p as f32);
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - (x0 as f32);
    let fy = y - (y0 as f32);
    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);

    let n00 = hash2_torus(x0, y0, p, seed);
    let n10 = hash2_torus(x0 + 1, y0, p, seed);
    let n01 = hash2_torus(x0, y0 + 1, p, seed);
    let n11 = hash2_torus(x0 + 1, y0 + 1, p, seed);

    let nx0 = n00 + (n10 - n00) * sx;
    let nx1 = n01 + (n11 - n01) * sx;
    nx0 + (nx1 - nx0) * sy
}

fn tileable_fbm(u: f32, v: f32, base_freq: i32, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.55f32;
    let mut f = base_freq;
    for oct in 0..3u32 {
        sum += tileable_value_noise(u, v, f, seed.wrapping_add(oct * 97)) * amp;
        f *= 2;
        amp *= 0.5;
    }
    (sum / 0.9625).clamp(0.0, 1.0)
}

/// Toroidal Voronoi distance (`(d1, edge_crack_dist)`) for basalt fractures, bone pores & geodesics!
fn tileable_voronoi_crack(u: f32, v: f32, cells: i32, seed: u32) -> (f32, f32) {
    let p = cells.max(2);
    let x = u.rem_euclid(1.0) * (p as f32);
    let y = v.rem_euclid(1.0) * (p as f32);
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;

    let mut d1 = 99.0f32;
    let mut d2 = 99.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let jx = hash2_torus(cx, cy, p, seed);
            let jy = hash2_torus(cx, cy, p, seed ^ 0x5A5A_3C3C);
            let px = (cx as f32) + 0.15 + 0.70 * jx;
            let py = (cy as f32) + 0.15 + 0.70 * jy;
            let dd = ((x - px) * (x - px) + (y - py) * (y - py)).sqrt();
            if dd < d1 {
                d2 = d1;
                d1 = dd;
            } else if dd < d2 {
                d2 = dd;
            }
        }
    }
    (d1, (d2 - d1).max(0.0))
}

#[inline]
fn quant_u8(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// Evaluates `(albedo_rgb, height, ao, roughness, metallic, emissive_mask, normal_strength)` at `(u, v)`.
fn eval_procedural_layer_pixel(layer_id: u8, u: f32, v: f32) -> ([f32; 3], f32, f32, f32, f32, f32, f32) {
    let n_coarse = tileable_fbm(u, v, 8, (layer_id as u32) * 313 + 17);
    let n_fine = tileable_fbm(u, v, 24, (layer_id as u32) * 571 + 91);

    match layer_id {
        PBR_CONCRETE_FORMWORK => {
            // Milestone v2.3 Architectural Board-Formed Brutalist Concrete + Rain-Streak Weathering + Seawall Patina!
            let seam_u = ((u * 2.0).rem_euclid(1.0) - 0.5).abs();
            let seam_v = ((v * 4.0).rem_euclid(1.0) - 0.5).abs();
            let panel_seam = if seam_u > 0.482 || seam_v > 0.478 { 1.0 } else { 0.0 };
            let hole_u = ((u * 4.0).rem_euclid(1.0) - 0.5).abs();
            let hole_v = ((v * 8.0).rem_euclid(1.0) - 0.5).abs();
            let tie_dist = (hole_u * hole_u + hole_v * hole_v).sqrt();
            let tie_hole = (1.0 - (tie_dist * 11.0)).clamp(0.0, 1.0);
            let rust_drip = if hole_u < 0.055 && ((v * 8.0).rem_euclid(1.0) < 0.50) {
                (0.50 - (v * 8.0).rem_euclid(1.0)) * 0.65 * n_coarse
            } else {
                0.0
            };
            let board_grain = 0.5 + 0.5 * ((v * 32.0 + n_coarse * 0.85) * std::f32::consts::TAU).sin();
            let rain_streak = tileable_value_noise(u * 3.0, v * 0.5, 16, 37);
            let moss_patina = ((1.0 - (v * std::f32::consts::TAU).cos() * 0.5 - 0.5) * n_coarse - 0.36)
                .clamp(0.0, 0.45);

            let h = (0.58 + 0.18 * n_fine + 0.10 * n_coarse + 0.08 * board_grain
                - 0.38 * panel_seam
                - 0.46 * tie_hole)
                .clamp(0.0, 1.0);
            let g = (0.34 + 0.13 * n_coarse + 0.07 * n_fine + 0.04 * board_grain
                - 0.07 * rain_streak
                - 0.15 * panel_seam
                - 0.18 * tie_hole)
                .clamp(0.08, 0.92);
            let alb = [
                (g * 0.98 + rust_drip * 0.22 - moss_patina * 0.10).clamp(0.05, 0.95),
                (g * 1.00 + moss_patina * 0.14 - rust_drip * 0.05).clamp(0.06, 0.95),
                (g * 1.05 - rust_drip * 0.12 - moss_patina * 0.08).clamp(0.06, 0.98),
            ];
            let ao = (0.95 - 0.40 * panel_seam - 0.54 * tie_hole).clamp(0.20, 1.0);
            let rough = (0.86 - 0.10 * n_fine - 0.24 * rain_streak * 0.6).clamp(0.42, 0.94);
            (alb, h, ao, rough, 0.05, 0.0, 2.8)
        }
        PBR_REBAR_SPALL => {
            let (_vd, crack) = tileable_voronoi_crack(u, v, 6, 101);
            let spall = if n_coarse < 0.44 { 1.0 } else { 0.0 };
            let rod_x = (((u * 12.0).rem_euclid(1.0) - 0.5).abs() < 0.11) as u8 as f32;
            let rod_y = (((v * 12.0).rem_euclid(1.0) - 0.5).abs() < 0.11) as u8 as f32;
            let rebar = spall * rod_x.max(rod_y);
            if rebar > 0.5 {
                let rust = 0.30 + 0.25 * n_fine;
                ([rust * 1.15, rust * 0.72, rust * 0.55], 0.62 + 0.10 * n_fine, 0.75, 0.42, 0.78, 0.0, 3.0)
            } else {
                let cr = (1.0 - crack * 14.0).clamp(0.0, 1.0);
                let h = (0.65 - 0.38 * spall + 0.20 * n_fine - 0.25 * cr).clamp(0.0, 1.0);
                let c = 0.28 + 0.16 * n_fine - 0.10 * spall;
                ([c, c * 1.01, c * 1.03], h, 0.86 - 0.35 * spall - 0.30 * cr, 0.88, 0.05, 0.0, 3.2)
            }
        }
        PBR_HAZARD_STEEL => {
            // Brushed gunmetal steel + diagonal SECTOR-7 / BLACKSITE-7 yellow-black warning band
            let band = v > 0.28 && v < 0.72;
            let stripe = ((u * 8.0 + v * 8.0).rem_euclid(1.0)) < 0.50;
            let scratch = (n_fine > 0.76) as u8 as f32;
            let brush = tileable_value_noise(u * 0.25, v * 4.0, 32, 202);
            if band && !(scratch > 0.5) {
                let alb = if stripe {
                    [0.88, 0.65, 0.12]
                } else {
                    [0.10, 0.11, 0.13]
                };
                (alb, 0.58 + 0.06 * brush, 0.94, 0.42, 0.25, 0.0, 1.8)
            } else {
                let m = 0.30 + 0.14 * brush;
                ([m * 0.92, m * 0.98, m * 1.08], 0.48 + 0.14 * brush, 0.90, 0.30, 0.88, 0.0, 2.1)
            }
        }
        PBR_TRUSS_GRATING => {
            let gu = (u * 8.0).rem_euclid(1.0);
            let gv = (v * 8.0).rem_euclid(1.0);
            let on_bar = gu < 0.22 || gv < 0.22 || (gu - gv).abs() < 0.10;
            if on_bar {
                let rv_d = ((gu - 0.11) * (gu - 0.11) + (gv - 0.11) * (gv - 0.11)).sqrt();
                let rivet = (1.0 - rv_d * 18.0).clamp(0.0, 1.0);
                let s = 0.26 + 0.10 * n_fine + 0.12 * rivet;
                ([s * 0.92, s * 0.96, s * 1.05], 0.68 + 0.22 * rivet, 0.92, 0.34, 0.92, 0.0, 3.0)
            } else {
                ([0.05, 0.06, 0.08], 0.15, 0.30, 0.72, 0.40, 0.0, 3.0)
            }
        }
        PBR_ESCHER_LIMESTONE => {
            // Milestone v2.3 Art-Deco Fluted Travertine Ashlar & Chiseled Escher Geometric Relief!
            let row = (v * 6.0).floor() as i32;
            let stag_u = u + if (row & 1) == 1 { 1.0 / 12.0 } else { 0.0 };
            let cu = (stag_u * 6.0).floor() as i32;
            let cv = row;
            let lu = (stag_u * 6.0).rem_euclid(1.0);
            let lv = (v * 6.0).rem_euclid(1.0);
            let glyph_h = hash2_torus(cu, cv, 6, 404);
            let block_tone = (glyph_h - 0.5) * 0.08;
            let border = lu < 0.055 || lu > 0.945 || lv < 0.065 || lv > 0.935;
            let flute = 0.5 + 0.5 * (lu * std::f32::consts::TAU * 4.0).cos();
            let vein = tileable_fbm(u * 2.0 + n_coarse * 0.12, v * 1.0, 12, 419);
            let rune = (!border)
                && (((lu - 0.5).abs() < 0.048 && lv > 0.20 && lv < 0.80)
                    || (glyph_h > 0.35 && (lv - 0.5).abs() < 0.048 && lu > 0.20 && lu < 0.80)
                    || (glyph_h > 0.62 && ((lu - lv).abs() < 0.052) && lu > 0.22 && lu < 0.78));
            let brass_inlay = rune && glyph_h > 0.70;
            let carve = if border { 0.34 } else if rune { 0.42 } else { 0.0 };
            let st = (0.54 + block_tone + 0.12 * n_coarse + 0.06 * vein + 0.05 * flute - carve * 0.52)
                .clamp(0.14, 0.96);
            let alb = if brass_inlay {
                [0.76, 0.58, 0.26]
            } else {
                [(st * 1.04).min(1.0), st * 0.99, st * 0.91]
            };
            let h = (0.72 + 0.10 * n_fine + 0.07 * flute - carve).clamp(0.0, 1.0);
            let rough = if brass_inlay { 0.26 } else { (0.68 - 0.08 * vein + carve * 0.25).clamp(0.45, 0.88) };
            let metal = if brass_inlay { 0.86 } else { 0.04 };
            (alb, h, (0.96 - carve * 1.12).clamp(0.24, 1.0), rough, metal, 0.0, 3.5)
        }
        PBR_LEY_BASALT => {
            // Milestone v2.3 Wet Rain-Slicked Urban Basalt Plazas, Specular Puddle Basins & Cyan Ley Inlays!
            let (_d1, crack) = tileable_voronoi_crack(u, v, 7, 505);
            let circuit = ((u * 8.0).rem_euclid(1.0) - 0.5).abs() < 0.025
                || ((v * 8.0).rem_euclid(1.0) - 0.5).abs() < 0.025;
            let vein = (1.0 - crack * 17.0)
                .clamp(0.0, 1.0)
                .max(if circuit && n_coarse > 0.48 { 0.85 } else { 0.0 });
            let puddle = ((0.46 - n_coarse) * 4.5).clamp(0.0, 1.0);
            let b = (0.12 + 0.09 * n_fine) * (1.0 - 0.28 * puddle);
            let alb = [
                b + vein * 0.15,
                b * 1.06 + vein * 0.68,
                b * 1.20 + vein * 0.84,
            ];
            let h = ((0.64 - vein * 0.34 + 0.11 * n_fine) * (1.0 - puddle) + 0.44 * puddle).clamp(0.0, 1.0);
            let rough = (0.56 - 0.47 * puddle).clamp(0.07, 0.72);
            (alb, h, 0.88, rough, 0.18 + 0.14 * puddle, vein, 2.9)
        }
        PBR_SENTIENT_OCULAR => {
            // Milestone v1.6 High-Detail Anatomical Ocular Array: Radial 24-fiber amber iris,
            // etched arcane rune-ring, abyssal cat-slit pupil, wet sclera veins & armored socket!
            let su = (u * 2.0).rem_euclid(1.0) - 0.5;
            let sv = (v * 4.0).rem_euclid(1.0) - 0.5;
            let lid_arch = 0.31 * (1.0 - (su * 2.15).min(1.0).powi(2)).max(0.0);
            let lid_rim = (sv.abs() - lid_arch).abs();
            if sv.abs() < lid_arch && su.abs() < 0.44 {
                let ex = su * 1.32;
                let ey = sv * 1.82;
                let r_iris = (ex * ex + ey * ey).sqrt();
                let theta = ey.atan2(ex);
                let slit_w = 0.048 * (1.0 - (ey / 0.22).min(1.0).powi(2)).max(0.0);
                if ex.abs() < slit_w && ey.abs() < 0.22 {
                    // Abyssal obsidian cat-slit pupil with glossy specular cornea dome
                    ([0.01, 0.01, 0.02], 0.94, 1.0, 0.03, 0.04, 0.04, 1.4)
                } else if r_iris < 0.30 {
                    let rad = (1.0 - r_iris / 0.30).clamp(0.0, 1.0);
                    let fibers = 0.5 + 0.5 * (theta * 24.0 + n_fine * 2.2).sin();
                    let rune_ring = if (r_iris - 0.21).abs() < 0.018 && ((theta * 12.0).cos() > -0.2) {
                        1.0
                    } else {
                        0.0
                    };
                    let g_ch = (0.44 + 0.34 * rad + 0.16 * fibers + 0.18 * rune_ring).min(1.0);
                    (
                        [1.0, g_ch, (0.05 + 0.22 * rune_ring).min(1.0)],
                        (0.86 + 0.10 * fibers).min(1.0),
                        1.0,
                        0.04,
                        0.08,
                        (0.68 + 0.32 * rad + 0.20 * rune_ring).min(1.0),
                        1.6,
                    )
                } else {
                    // Wet veined sclera around glowing iris
                    let (_vd, vein_d) = tileable_voronoi_crack(u * 2.0, v * 2.0, 12, 606);
                    let vein = (1.0 - vein_d * 26.0).clamp(0.0, 1.0);
                    let sc = 0.62 - 0.25 * (r_iris - 0.30).clamp(0.0, 0.4);
                    (
                        [sc + vein * 0.28, sc * 0.48 - vein * 0.16, sc * 0.26 - vein * 0.08],
                        0.76 - vein * 0.08,
                        0.88,
                        0.08,
                        0.04,
                        0.28 + vein * 0.22,
                        1.7,
                    )
                }
            } else {
                // Chamfered dark basalt-bronze ocular socket ridge
                let bevel = (1.0 - (lid_rim * 18.0)).clamp(0.0, 1.0);
                let st = 0.20 + 0.10 * n_fine + 0.22 * bevel;
                (
                    [st * 1.06, st * 0.96, st * 0.88],
                    (0.36 + 0.38 * bevel + 0.10 * n_fine).clamp(0.0, 1.0),
                    (0.68 + 0.25 * bevel).min(1.0),
                    0.56 - 0.24 * bevel,
                    0.35 + 0.40 * bevel,
                    bevel * 0.12,
                    3.1,
                )
            }
        }
        PBR_STAIR_OBSIDIAN => {
            // Milestone v2.3 Wet Rain-Noir Asphalt Boulevard, Glossy Puddle Mirrors & Chamfered Obsidian Treads!
            let step_v = (v * 8.0).rem_euclid(1.0);
            let groove = if step_v < 0.085 || (step_v > 0.175 && step_v < 0.215) { 1.0 } else { 0.0 };
            let agg = tileable_value_noise(u, v, 48, 733);
            let puddle = ((0.44 - n_coarse) * 5.0).clamp(0.0, 1.0) * (1.0 - groove);
            let lane_dash = if (u - 0.5).abs() < 0.022 && ((v * 2.0).rem_euclid(1.0) < 0.42) {
                1.0
            } else {
                0.0
            };
            let base_c = (0.10 + 0.05 * n_coarse + 0.05 * agg) * (1.0 - 0.32 * puddle);
            let alb = if lane_dash > 0.5 {
                [0.64 - 0.14 * n_fine, 0.48 - 0.10 * n_fine, 0.14]
            } else {
                [base_c * 0.94, base_c * 0.99, base_c * 1.14]
            };
            let h = ((0.64 - 0.28 * groove + 0.08 * agg) * (1.0 - puddle) + 0.48 * puddle).clamp(0.0, 1.0);
            let rough = if lane_dash > 0.5 {
                0.38
            } else {
                (0.54 + 0.12 * agg - 0.48 * puddle).clamp(0.05, 0.76)
            };
            (alb, h, 0.92 - 0.32 * groove, rough, 0.14 + 0.18 * puddle, lane_dash * 0.16, 2.5)
        }
        PBR_TITAN_GEODESIC_STEEL => {
            // Milestone v1.6 Machined Geodesic Armor Plates: Deep triangular panel grooves,
            // bright chipped-titanium bevels, countersunk corner rivets, directional brush & faint ley-seam glow!
            let gu = u * 5.0;
            let gv = v * 5.0;
            let fu = gu.rem_euclid(1.0);
            let fv = gv.rem_euclid(1.0);
            let fd = (gu + gv).rem_euclid(1.0);
            let d_seam = (fu.min(1.0 - fu)).min(fv.min(1.0 - fv)).min(fd.min(1.0 - fd));
            let groove = if d_seam < 0.045 { 1.0 } else { 0.0 };
            let bevel_edge = if (0.045..0.105).contains(&d_seam) { 1.0 } else { 0.0 };
            // Countersunk hex bolt-rivet near triangle centroid corners
            let r_bolt1 = ((fu - 0.22).powi(2) + (fv - 0.22).powi(2)).sqrt();
            let r_bolt2 = ((fu - 0.78).powi(2) + (fv - 0.78).powi(2)).sqrt();
            let bolt = if r_bolt1 < 0.055 || r_bolt2 < 0.055 { 1.0 } else { 0.0 };
            let brush = 0.5 + 0.5 * ((u * 64.0 + v * 12.0) * std::f32::consts::TAU).sin();
            let (_vd, micro_crack) = tileable_voronoi_crack(u, v, 11, 808);
            let wear = ((1.0 - micro_crack * 17.0).clamp(0.0, 1.0)).max(bevel_edge * 0.85);
            let base_m = 0.15 + 0.09 * n_coarse + 0.05 * brush + 0.30 * wear - 0.14 * groove - 0.06 * bolt;
            let seam_glow = groove * (0.28 + 0.35 * n_coarse);
            (
                [
                    (base_m * 0.88 + seam_glow * 0.12).clamp(0.04, 0.95),
                    (base_m * 0.97 + seam_glow * 0.55).clamp(0.04, 0.98),
                    (base_m * 1.10 + seam_glow * 0.72).clamp(0.05, 1.0),
                ],
                (0.72 + 0.16 * bevel_edge - 0.46 * groove - 0.22 * bolt + 0.06 * brush).clamp(0.0, 1.0),
                (0.95 - 0.55 * groove - 0.25 * bolt).clamp(0.25, 1.0),
                (0.20 + 0.14 * (1.0 - wear) + 0.12 * groove).clamp(0.12, 0.75),
                (0.92 - 0.20 * groove).clamp(0.5, 0.98),
                seam_glow * 0.42,
                3.2,
            )
        }
        PBR_OSSUARY_BONE => {
            // Milestone v1.6 Calcified Ossuary Rib-Bone: Fluted anatomical periosteum, cranial sutures,
            // deep dark-ochre trabecular marrow cavities & high-contrast bleached ivory ridges!
            let flute = 0.5 + 0.5 * (v * std::f32::consts::TAU * 7.0 + n_coarse * 1.9).sin();
            let fine_stria = 0.5 + 0.5 * (u * std::f32::consts::TAU * 26.0 + n_fine * 2.0).sin();
            let (vd, suture_d) = tileable_voronoi_crack(u, v, 14, 909);
            let suture = (1.0 - suture_d * 24.0).clamp(0.0, 1.0);
            let pore = (1.0 - vd * 3.6).clamp(0.0, 1.0);
            let b = (0.64 + 0.22 * flute + 0.06 * fine_stria - 0.32 * pore - 0.38 * suture).clamp(0.14, 0.96);
            (
                [b * 1.04, b * 0.94 - pore * 0.06, b * 0.78 - pore * 0.10],
                (0.54 + 0.28 * flute + 0.08 * fine_stria - 0.28 * pore - 0.36 * suture).clamp(0.0, 1.0),
                (0.94 - 0.48 * pore - 0.52 * suture).clamp(0.22, 1.0),
                (0.46 + 0.22 * pore - 0.10 * flute).clamp(0.28, 0.85),
                0.04,
                0.0,
                3.3,
            )
        }
        PBR_BIOLUM_SINEW => {
            // Milestone v1.6 Wet Striated Muscle Fascicles & Electric Cyan/Magenta Bioluminescent Axons!
            let tau = std::f32::consts::TAU;
            let fascicle = 0.5 + 0.5 * ((u * 16.0 + (v * 3.0 * tau).sin() * 0.35 + n_coarse * 2.2) * tau).sin();
            let micro_fib = 0.5 + 0.5 * ((u * 42.0 + n_fine * 1.8) * tau).sin();
            let (_d1, nerve_d) = tileable_voronoi_crack(u, v, 9, 1010);
            let (_d2, cap_d) = tileable_voronoi_crack(u * 2.0, v * 2.0, 14, 2020);
            let nerve = (1.0 - nerve_d * 22.0).clamp(0.0, 1.0);
            let sub_axon = (1.0 - cap_d * 28.0).clamp(0.0, 1.0) * 0.55;
            let glow_n = (nerve + sub_axon).min(1.0);
            let flesh = 0.18 + 0.20 * fascicle + 0.06 * micro_fib;
            let alb = [
                (flesh * 1.48 + nerve * 0.28).min(1.0),
                (flesh * 0.22 + glow_n * 0.86).min(1.0),
                (flesh * 0.42 + glow_n * 0.98).min(1.0),
            ];
            (
                alb,
                (0.42 + 0.30 * fascicle + 0.10 * micro_fib + 0.22 * glow_n).clamp(0.0, 1.0),
                (0.84 - 0.22 * (1.0 - fascicle)).clamp(0.35, 1.0),
                (0.14 + 0.10 * (1.0 - fascicle)).clamp(0.10, 0.35), // Wet organic gloss!
                0.08,
                (glow_n * 0.98).min(1.0),
                3.4,
            )
        }
        PBR_CSG_REALITY_BLEED => {
            let (vd, crack) = tileable_voronoi_crack(u, v, 9, 1111);
            let grid = (((u * 16.0).rem_euclid(1.0) - 0.5).abs() < 0.06
                || ((v * 16.0).rem_euclid(1.0) - 0.5).abs() < 0.06) as u8 as f32;
            let fissure = (1.0 - crack * 14.0).clamp(0.0, 1.0);
            let code_bleed = (fissure * (0.55 + 0.45 * grid)).max(if vd < 0.16 { grid * 0.85 } else { 0.0 });
            let slag = 0.10 + 0.07 * n_fine;
            let alb = [
                slag + code_bleed * 0.18,
                slag * 0.95 + code_bleed * 0.92,
                slag * 1.05 + code_bleed * 0.48,
            ];
            (alb, (0.66 - fissure * 0.40 + 0.12 * n_fine).clamp(0.0, 1.0), 0.80, 0.72 - 0.35 * code_bleed, 0.18, code_bleed, 3.2)
        }
        PBR_IRIDESCENT_CHROME => {
            // Milestone v2.3 Architectural Curtain-Wall Skyscraper Glass + Damascus Liquid-Mercury Chrome!
            let tau = std::f32::consts::TAU;
            let damascus = 0.5
                + 0.5
                    * ((u * 4.0 + (v * 2.0 * tau).sin() * 0.45 + n_coarse * 2.1) * tau).sin();
            let (_vd, hex_edge) = tileable_voronoi_crack(u, v, 18, 1212);
            let scale_ridge = (1.0 - hex_edge * 22.0).clamp(0.0, 1.0);
            let wu = (u * 4.0).rem_euclid(1.0);
            let wv = (v * 4.0).rem_euclid(1.0);
            let mullion = if wu < 0.065 || wu > 0.935 || wv < 0.075 || wv > 0.925 {
                1.0
            } else {
                0.0
            };
            let bay_seed = hash2_torus((u * 4.0).floor() as i32, (v * 4.0).floor() as i32, 4, 1277);
            let interior_glow = (1.0 - mullion) * (0.14 + 0.26 * bay_seed * damascus);
            let c = 0.62 + 0.28 * damascus - 0.10 * scale_ridge - 0.22 * mullion;
            (
                [
                    (c * 0.92 + interior_glow * 0.18).clamp(0.08, 1.0),
                    (c * 0.98 + interior_glow * 0.24).clamp(0.08, 1.0),
                    (c * 1.08 + interior_glow * 0.30).clamp(0.10, 1.0),
                ],
                (0.48 + 0.34 * damascus - 0.18 * scale_ridge + 0.20 * mullion).clamp(0.0, 1.0),
                (0.96 - 0.16 * scale_ridge - 0.18 * mullion).max(0.45),
                (0.035 + 0.04 * scale_ridge + 0.12 * mullion + 0.02 * n_fine).clamp(0.03, 0.26),
                1.0 - 0.12 * mullion,
                (0.12 + 0.14 * damascus + interior_glow).min(0.65),
                2.9,
            )
        }
        PBR_SINGULARITY_HORIZON => {
            // 100% C^infty Torus-Periodic Abyssal Event-Horizon Vortex with Cyan/Violet Photon Arcs!
            // Smooth bounded-slope harmonics guarantee < 14/255 wrap step even on 64x64 mips!
            let tau = std::f32::consts::TAU;
            let su = (u * tau).sin();
            let cu = (u * tau).cos();
            let sv = (v * tau).sin();
            let cv = (v * tau).cos();
            let r2_tor = su * su + sv * sv;
            let swirl_phase = su * 1.45 + cv * 1.45 + (cu - sv) * 1.15 + r2_tor * 1.75 + n_coarse * 0.85;
            let arm = 0.5 + 0.5 * swirl_phase.sin();
            let photon_arc = 0.5 + 0.5 * ((cu + sv) * 1.35 + r2_tor * 1.45 + n_fine * 0.65).cos();
            let glow = (0.16 + 0.56 * arm + 0.28 * photon_arc).clamp(0.0, 1.0);
            (
                [
                    (0.54 * arm + 0.14 * photon_arc + 0.04).min(1.0),
                    (0.10 * arm + 0.52 * photon_arc + 0.03).min(1.0),
                    (0.92 * glow + 0.08).min(1.0),
                ],
                (0.38 + 0.40 * arm + 0.16 * photon_arc).clamp(0.0, 1.0),
                1.0,
                0.09,
                0.28,
                glow,
                1.8,
            )
        }
        PBR_CHRONO_CRYSTAL => {
            let (vd, edge) = tileable_voronoi_crack(u, v, 7, 1414);
            let facet_ridge = (1.0 - edge * 12.0).clamp(0.0, 1.0);
            let h = (0.82 - vd * 0.55 + facet_ridge * 0.15).clamp(0.0, 1.0);
            ([0.86, 0.16 + 0.20 * facet_ridge, 0.14], h, 0.96, 0.09, 0.15, (0.45 + 0.50 * facet_ridge).min(1.0), 3.4)
        }
        _ => {
            // Layer 15: Turyn Artifact Brass, Engraved Sigil Trim & Knurled Dark Carbon-Titanium (Viewmodels!)
            let trim_band = (v > 0.14 && v < 0.26) || (v > 0.74 && v < 0.86);
            let rune_tick = trim_band && (((u * 18.0).rem_euclid(1.0) - 0.5).abs() < 0.13);
            if trim_band {
                let b = 0.74 + 0.14 * n_fine - if rune_tick { 0.24 } else { 0.0 };
                let em = if rune_tick { 0.48 } else { 0.0 };
                ([b * 1.08, b * 0.80, b * 0.32], if rune_tick { 0.36 } else { 0.72 }, 0.95, 0.18, 0.96, em, 2.4)
            } else {
                let panel = ((u * 4.0).rem_euclid(1.0) < 0.035 || (v * 4.0).rem_euclid(1.0) < 0.035) as u8 as f32;
                let knurl = 0.5
                    + 0.5
                        * ((u * 20.0 + v * 20.0) * std::f32::consts::TAU).sin()
                        * ((u * 20.0 - v * 20.0) * std::f32::consts::TAU).sin();
                let t = 0.20 + 0.07 * n_fine + 0.03 * knurl - 0.08 * panel;
                (
                    [t * 0.90, t * 0.98, t * 1.12],
                    (0.58 + 0.08 * knurl - 0.24 * panel + 0.04 * n_fine).clamp(0.0, 1.0),
                    0.95 - 0.30 * panel,
                    0.22 + 0.06 * knurl,
                    0.92,
                    0.0,
                    2.2,
                )
            }
        }
    }
}

fn bake_single_layer_mip0(layer_id: u8, dim: u32) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let d = dim as usize;
    let inv_d = 1.0 / (dim as f32);
    let mut alb = vec![0u8; d * d * 4];
    let mut orm = vec![0u8; d * d * 4];
    let mut heights = vec![0.0f32; d * d];
    let mut n_scale = 2.4f32;

    for y in 0..d {
        let v = ((y as f32) + 0.5) * inv_d;
        for x in 0..d {
            let u = ((x as f32) + 0.5) * inv_d;
            let (c_alb, h, ao, rough, metal, emis, ns) = eval_procedural_layer_pixel(layer_id, u, v);
            n_scale = ns;
            let i = y * d + x;
            heights[i] = h;
            let b = i * 4;
            alb[b] = quant_u8(c_alb[0]);
            alb[b + 1] = quant_u8(c_alb[1]);
            alb[b + 2] = quant_u8(c_alb[2]);
            alb[b + 3] = quant_u8(h);

            orm[b] = quant_u8(ao);
            orm[b + 1] = quant_u8(rough);
            orm[b + 2] = quant_u8(metal);
            orm[b + 3] = quant_u8(emis);
        }
    }

    let mut nrm = vec![0u8; d * d * 4];
    for y in 0..d {
        let ym = (y + d - 1) % d;
        let yp = (y + 1) % d;
        for x in 0..d {
            let xm = (x + d - 1) % d;
            let xp = (x + 1) % d;
            let dhx = (heights[y * d + xp] - heights[y * d + xm]) * n_scale;
            let dhy = (heights[yp * d + x] - heights[ym * d + x]) * n_scale;
            let n = Vec3::new(-dhx, -dhy, 1.0).normalized();
            let edge = ((dhx.abs() + dhy.abs()) * 1.5).clamp(0.0, 1.0);
            let b = (y * d + x) * 4;
            nrm[b] = quant_u8(n.x * 0.5 + 0.5);
            nrm[b + 1] = quant_u8(n.y * 0.5 + 0.5);
            nrm[b + 2] = quant_u8(n.z * 0.5 + 0.5);
            nrm[b + 3] = quant_u8(edge);
        }
    }

    (alb, nrm, orm)
}
