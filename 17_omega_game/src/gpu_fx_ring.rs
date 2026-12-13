// =============================================================================
// gpu_fx_ring.rs - Project Turyn (OmegaGame v1.4.0) Zero-Allocation Fixed-Capacity
// GPU Particle, Surface Scorch-Decal & Dynamic Point-Light Ring Buffer
//   - Zero heap allocations during 120 Hz gameplay & 60-144 FPS D3D11 packing!
//   - Packed into Row 2 (`y = 2`, 256 x RGBA32F) of `CsgTex` (`256 x 3`):
//       Texel [0]       : `[n_particles, n_decals, n_lights, 0.0]`
//       Texels [1..129] : 64 Particles x 2 float4 (`pos.xyz, radius`, `hdr_rgb, kind`)
//       Texels [129..193]: 32 Scorch Decals x 2 float4 (`pos.xyz, radius`, `norm.xyz, kind_alpha`)
//       Texels [193..225]: 16 Dynamic Point Lights x 2 float4 (`pos.xyz, range`, `hdr_rgb, intensity`)
// =============================================================================

use crate::math3d::{fast_exp_neg, Vec3};
use crate::sdf_csg_world::{SdfCsgWorld, MAX_CSG_BRUSHES};

pub const MAX_GPU_PARTICLES: usize = 64;
pub const MAX_GPU_DECALS: usize = 32;
pub const MAX_GPU_LIGHTS: usize = 16;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DecalKind {
    RailPlasmaBurn = 0,
    TungstenScorch = 1,
    CsgRealityBleed = 2,
    AstralCoreSigil = 3,
}

#[derive(Copy, Clone, Debug)]
pub struct GpuParticleSlot {
    pub active: bool,
    pub pos: Vec3,
    pub vel: Vec3,
    pub color_hdr: [f32; 3],
    pub base_radius: f32,
    pub age: f32,
    pub max_age: f32,
    pub gravity: f32,
    pub bounces_left: u8,
    pub kind_code: u8,
}

impl Default for GpuParticleSlot {
    fn default() -> Self {
        Self {
            active: false,
            pos: Vec3::ZERO,
            vel: Vec3::ZERO,
            color_hdr: [0.0; 3],
            base_radius: 0.1,
            age: 0.0,
            max_age: 1.0,
            gravity: 0.0,
            bounces_left: 0,
            kind_code: 0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct GpuScorchDecalSlot {
    pub active: bool,
    pub pos: Vec3,
    pub normal: Vec3,
    pub radius: f32,
    pub kind: DecalKind,
    pub age: f32,
    pub max_age: f32,
}

impl Default for GpuScorchDecalSlot {
    fn default() -> Self {
        Self {
            active: false,
            pos: Vec3::ZERO,
            normal: Vec3::UP,
            radius: 0.5,
            kind: DecalKind::RailPlasmaBurn,
            age: 0.0,
            max_age: 12.0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct GpuDynamicLightSlot {
    pub active: bool,
    pub pos: Vec3,
    pub range: f32,
    pub color_hdr: [f32; 3],
    pub base_intensity: f32,
    pub age: f32,
    pub max_age: f32,
}

impl Default for GpuDynamicLightSlot {
    fn default() -> Self {
        Self {
            active: false,
            pos: Vec3::ZERO,
            range: 6.0,
            color_hdr: [1.0, 1.0, 1.0],
            base_intensity: 1.0,
            age: 0.0,
            max_age: 0.35,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GpuFxRingBuffer {
    pub particles: [GpuParticleSlot; MAX_GPU_PARTICLES],
    pub decals: [GpuScorchDecalSlot; MAX_GPU_DECALS],
    pub lights: [GpuDynamicLightSlot; MAX_GPU_LIGHTS],
    pub part_cursor: usize,
    pub decal_cursor: usize,
    pub light_cursor: usize,
    pub total_particles_spawned: u64,
    pub total_decals_stamped: u64,
    pub total_lights_flashed: u64,
    rng_state: u32,
}

impl Default for GpuFxRingBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuFxRingBuffer {
    pub fn new() -> Self {
        Self {
            particles: [GpuParticleSlot::default(); MAX_GPU_PARTICLES],
            decals: [GpuScorchDecalSlot::default(); MAX_GPU_DECALS],
            lights: [GpuDynamicLightSlot::default(); MAX_GPU_LIGHTS],
            part_cursor: 0,
            decal_cursor: 0,
            light_cursor: 0,
            total_particles_spawned: 0,
            total_decals_stamped: 0,
            total_lights_flashed: 0,
            rng_state: 0x6D2B_79F5,
        }
    }

    pub fn clear(&mut self) {
        self.particles = [GpuParticleSlot::default(); MAX_GPU_PARTICLES];
        self.decals = [GpuScorchDecalSlot::default(); MAX_GPU_DECALS];
        self.lights = [GpuDynamicLightSlot::default(); MAX_GPU_LIGHTS];
        self.part_cursor = 0;
        self.decal_cursor = 0;
        self.light_cursor = 0;
    }

    #[inline]
    fn next_rand_signed(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        (((self.rng_state >> 8) as f32) / 8_388_608.0) - 1.0
    }

    #[inline]
    fn next_rand01(&mut self) -> f32 {
        (self.next_rand_signed() + 1.0) * 0.5
    }

    pub fn active_counts(&self) -> (usize, usize, usize) {
        let np = self.particles.iter().filter(|p| p.active).count();
        let nd = self.decals.iter().filter(|d| d.active).count();
        let nl = self.lights.iter().filter(|l| l.active).count();
        (np, nd, nl)
    }

    #[inline]
    pub fn push_particle(
        &mut self,
        pos: Vec3,
        vel: Vec3,
        color_hdr: [f32; 3],
        radius: f32,
        ttl: f32,
        gravity: f32,
        bounces: u8,
        kind_code: u8,
    ) {
        let idx = self.part_cursor % MAX_GPU_PARTICLES;
        self.particles[idx] = GpuParticleSlot {
            active: true,
            pos,
            vel,
            color_hdr,
            base_radius: radius.clamp(0.03, 0.85),
            age: 0.0,
            max_age: ttl.max(0.05),
            gravity,
            bounces_left: bounces,
            kind_code,
        };
        self.part_cursor = self.part_cursor.wrapping_add(1);
        self.total_particles_spawned = self.total_particles_spawned.wrapping_add(1);
    }

    #[inline]
    pub fn stamp_scorch_decal(
        &mut self,
        pos: Vec3,
        normal: Vec3,
        radius: f32,
        kind: DecalKind,
        ttl: f32,
    ) {
        let idx = self.decal_cursor % MAX_GPU_DECALS;
        self.decals[idx] = GpuScorchDecalSlot {
            active: true,
            pos,
            normal: normal.normalized_or(Vec3::UP),
            radius: radius.clamp(0.18, 3.60),
            kind,
            age: 0.0,
            max_age: ttl.max(0.5),
        };
        self.decal_cursor = self.decal_cursor.wrapping_add(1);
        self.total_decals_stamped = self.total_decals_stamped.wrapping_add(1);
    }

    #[inline]
    pub fn push_flash_light(
        &mut self,
        pos: Vec3,
        range: f32,
        color_hdr: [f32; 3],
        intensity: f32,
        ttl: f32,
    ) {
        let idx = self.light_cursor % MAX_GPU_LIGHTS;
        self.lights[idx] = GpuDynamicLightSlot {
            active: true,
            pos,
            range: range.clamp(1.2, 24.0),
            color_hdr,
            base_intensity: intensity.clamp(0.1, 6.0),
            age: 0.0,
            max_age: ttl.max(0.04),
        };
        self.light_cursor = self.light_cursor.wrapping_add(1);
        self.total_lights_flashed = self.total_lights_flashed.wrapping_add(1);
    }

    /// Emits directional impact sparks + optional dynamic point-light flash with zero allocations.
    pub fn emit_spark_burst(
        &mut self,
        origin: Vec3,
        normal: Vec3,
        count: usize,
        speed: f32,
        radius: f32,
        color_hdr: [f32; 3],
        ttl: f32,
    ) {
        let n = normal.normalized_or(Vec3::UP);
        for _ in 0..count.min(20) {
            let jitter = Vec3::new(
                self.next_rand_signed(),
                self.next_rand_signed() * 0.8 + 0.35,
                self.next_rand_signed(),
            )
            .normalized_or(Vec3::UP);
            let dir = (n * 0.65 + jitter * 0.85).normalized_or(n);
            let spd = speed * (0.55 + 0.65 * self.next_rand01());
            let life = ttl * (0.70 + 0.50 * self.next_rand01());
            self.push_particle(
                origin + n * 0.08,
                dir * spd,
                color_hdr,
                radius,
                life,
                14.5,
                1,
                0,
            );
        }
    }

    /// Emits a dramatic polyhedral cage-shatter burst (metallic sparks + SUPERHOT crimson crystals + HDR flash)!
    pub fn emit_armor_shatter_burst(&mut self, center: Vec3, hit_radius: f32) {
        let count = 16usize;
        for k in 0..count {
            let ang = (k as f32) * std::f32::consts::TAU / (count as f32) + self.next_rand_signed() * 0.2;
            let (s, c) = ang.sin_cos();
            let elev = 0.25 + 0.75 * self.next_rand01();
            let dir = Vec3::new(c, elev, s).normalized();
            let col = if (k & 1) == 0 {
                [2.45, 0.42, 0.72] // Bioluminescent sinew / SUPERHOT shatter crimson
            } else {
                [0.55, 1.95, 2.55] // Geodesic ley-fracture cyan spark
            };
            let spd = 9.5 + 8.5 * self.next_rand01();
            self.push_particle(
                center + dir * (hit_radius * 0.45),
                dir * spd,
                col,
                0.20,
                0.78,
                13.0,
                1,
                1,
            );
        }
        self.push_flash_light(center, 11.5, [2.25, 0.65, 1.45], 2.45, 0.38);
    }

    /// Emits *Ghostwire*-inspired Astral Core Tether Extraction spectral motes & sigil decal!
    pub fn emit_astral_extraction_burst(&mut self, core_pos: Vec3, hand_pos: Vec3) {
        let span = hand_pos - core_pos;
        let dir = span.normalized_or(Vec3::new(0.0, 0.0, -1.0));
        let side = dir.cross(Vec3::UP).normalized_or(Vec3::new(1.0, 0.0, 0.0));
        let up_ax = side.cross(dir).normalized_or(Vec3::UP);
        for k in 0..14 {
            let t = 0.04 + ((k as f32) / 14.0) * 0.58;
            let ang = (k as f32) * 1.15;
            let r_hel = 0.32 + 0.36 * (1.0 - t);
            let hel_off = side * (ang.cos() * r_hel) + up_ax * (ang.sin() * r_hel);
            let base_p = core_pos + span * t + hel_off;
            let pull_vel = dir * (10.5 + 6.0 * (1.0 - t)) - hel_off * 1.8;
            let col = if (k % 3) == 0 {
                [1.85, 1.45, 0.35] // Astral artifact gold
            } else {
                [0.25, 1.65, 1.95] // Spectral tether cyan
            };
            self.push_particle(base_p, pull_vel, col, 0.095, 0.62, 0.0, 0, 2);
        }
        self.stamp_scorch_decal(
            Vec3::new(core_pos.x, (core_pos.y - 0.55).max(0.02), core_pos.z),
            Vec3::UP,
            1.65,
            DecalKind::AstralCoreSigil,
            16.0,
        );
        self.push_flash_light(core_pos, 13.5, [0.40, 2.30, 2.50], 2.85, 0.44);
    }

    /// Seeds a glowing Gauss Breacher plasma ribbon trail + muzzle & impact point-light flashes!
    pub fn emit_rail_plasma_ribbon(
        &mut self,
        muzzle: Vec3,
        impact: Vec3,
        impact_normal: Option<Vec3>,
        visor_or_portal: bool,
    ) {
        let seg = impact - muzzle;
        let len = seg.len();
        if len > 0.4 {
            let dir = seg * (1.0 / len);
            let steps = ((len / 3.2) as usize).clamp(4, 12);
            let col = if visor_or_portal {
                [0.45, 2.25, 2.60]
            } else {
                [2.15, 0.75, 2.45]
            };
            for s in 1..=steps {
                let f = (s as f32) / ((steps + 1) as f32);
                let pt = muzzle + dir * (len * f);
                let drift = Vec3::new(
                    self.next_rand_signed() * 0.45,
                    0.35 + self.next_rand01() * 0.45,
                    self.next_rand_signed() * 0.45,
                );
                self.push_particle(pt, drift, col, 0.14, 0.36, 0.0, 0, 3);
            }
        }
        self.push_flash_light(muzzle, 5.5, [1.85, 0.85, 2.35], 1.55, 0.14);
        if let Some(n) = impact_normal {
            self.stamp_scorch_decal(impact, n, 0.68, DecalKind::RailPlasmaBurn, 18.0);
            self.emit_spark_burst(impact, n, 8, 9.5, 0.13, [2.10, 0.95, 2.50], 0.45);
            self.push_flash_light(impact + n * 0.25, 7.5, [2.05, 0.80, 2.45], 2.10, 0.26);
        }
    }

    /// Emits a CSG crater blast shockwave of reality-bleed sparks, decal ring, and dynamic explosion flash!
    pub fn emit_csg_explosion_fx(&mut self, blast_pt: Vec3, crater_radius: f32) {
        self.emit_spark_burst(
            blast_pt,
            Vec3::UP,
            14,
            13.5,
            0.22,
            [0.45, 2.45, 1.35],
            0.72,
        );
        self.stamp_scorch_decal(
            blast_pt,
            Vec3::UP,
            (crater_radius * 1.18).clamp(0.8, 3.5),
            DecalKind::CsgRealityBleed,
            22.0,
        );
        self.push_flash_light(blast_pt, (crater_radius * 5.2).clamp(7.0, 18.0), [0.55, 2.35, 1.45], 2.75, 0.36);
    }

    /// Advances all active particles, scorch decals, and dynamic point-light flashes at 120 Hz with zero heap allocs.
    pub fn step_fx_120hz(&mut self, dt: f32, world: &SdfCsgWorld) {
        for p in &mut self.particles {
            if !p.active {
                continue;
            }
            p.age += dt;
            if p.age >= p.max_age {
                p.active = false;
                continue;
            }
            p.vel.y -= p.gravity * dt;
            let next_p = p.pos + p.vel * dt;
            if p.bounces_left > 0 && world.eval_sdf(next_p) < 0.06 {
                let n = world.estimate_normal(next_p);
                let vn = p.vel.dot(n);
                if vn < 0.0 {
                    p.vel -= n * (1.55 * vn);
                    p.vel = p.vel * 0.65;
                }
                p.bounces_left -= 1;
                p.pos += n * 0.07;
            } else {
                p.pos = next_p;
            }
        }

        for d in &mut self.decals {
            if !d.active {
                continue;
            }
            d.age += dt;
            if d.age >= d.max_age {
                d.active = false;
            }
        }

        for l in &mut self.lights {
            if !l.active {
                continue;
            }
            l.age += dt;
            if l.age >= l.max_age {
                l.active = false;
            }
        }
    }

    /// Packs active particles, decals, and dynamic lights (+ optional live projectile glow lights)
    /// into the 256-texel Row 2 (`y = 2`) of `CsgTex` with zero heap allocations!
    pub fn pack_gpu_row2_into(
        &self,
        extra_proj_lights: &[(Vec3, [f32; 3], f32)],
        row2_out: &mut [[f32; 4]; MAX_CSG_BRUSHES],
    ) {
        *row2_out = [[0.0f32; 4]; MAX_CSG_BRUSHES];

        let mut np = 0usize;
        for p in &self.particles {
            if !p.active || np >= MAX_GPU_PARTICLES {
                continue;
            }
            let life_rem = (1.0 - (p.age / p.max_age)).clamp(0.0, 1.0);
            let fade = life_rem.sqrt();
            let rad_eff = (p.base_radius * (0.45 + 0.55 * fade)).max(0.025);
            let base = 1 + np * 2;
            row2_out[base] = [p.pos.x, p.pos.y, p.pos.z, rad_eff];
            row2_out[base + 1] = [
                p.color_hdr[0] * fade,
                p.color_hdr[1] * fade,
                p.color_hdr[2] * fade,
                p.kind_code as f32,
            ];
            np += 1;
        }

        let mut nd = 0usize;
        for d in &self.decals {
            if !d.active || nd >= MAX_GPU_DECALS {
                continue;
            }
            let rem = ((d.max_age - d.age) / 2.5).clamp(0.0, 1.0);
            let kind_alpha = (d.kind as u8 as f32) + (rem * 0.48).clamp(0.02, 0.48);
            let base = 129 + nd * 2;
            row2_out[base] = [d.pos.x, d.pos.y, d.pos.z, d.radius];
            row2_out[base + 1] = [d.normal.x, d.normal.y, d.normal.z, kind_alpha];
            nd += 1;
        }

        let mut nl = 0usize;
        for l in &self.lights {
            if !l.active || nl >= MAX_GPU_LIGHTS {
                continue;
            }
            let fade = (1.0 - (l.age / l.max_age)).clamp(0.0, 1.0);
            let base = 193 + nl * 2;
            row2_out[base] = [l.pos.x, l.pos.y, l.pos.z, l.range];
            row2_out[base + 1] = [
                l.color_hdr[0],
                l.color_hdr[1],
                l.color_hdr[2],
                l.base_intensity * fade * fade,
            ];
            nl += 1;
        }

        for &(lp, lcol, lrange) in extra_proj_lights {
            if nl >= MAX_GPU_LIGHTS {
                break;
            }
            let base = 193 + nl * 2;
            row2_out[base] = [lp.x, lp.y, lp.z, lrange];
            row2_out[base + 1] = [lcol[0], lcol[1], lcol[2], 1.15];
            nl += 1;
        }

        row2_out[0] = [np as f32, nd as f32, nl as f32, 0.0];
    }
}

/// CPU 1:1 surface Scorch Decal + Dynamic Point-Light evaluator (matches `cs_5_0` Pass 1!).
#[inline]
pub fn apply_fx_surface_decals_and_lights_cpu(
    hp: Vec3,
    n_surf: Vec3,
    albedo_tint: [f32; 3],
    fx_row2: &[[f32; 4]; MAX_CSG_BRUSHES],
    apply_decals: bool,
    lit: &mut [f32; 3],
) {
    let nd = (fx_row2[0][1] as usize).min(MAX_GPU_DECALS);
    let nl = (fx_row2[0][2] as usize).min(MAX_GPU_LIGHTS);

    if apply_decals {
        for di in 0..nd {
            let b = 129 + di * 2;
            let d0 = fx_row2[b];
            let d1 = fx_row2[b + 1];
            let rad = d0[3].max(0.05);
            let rel = Vec3::new(hp.x - d0[0], hp.y - d0[1], hp.z - d0[2]);
            if rel.x.abs().max(rel.y.abs().max(rel.z.abs())) >= rad {
                continue;
            }
            let dn = Vec3::new(d1[0], d1[1], d1[2]);
            if n_surf.dot(dn) < 0.32 {
                continue;
            }
            let r_norm = rel.len() / rad;
            if r_norm < 1.0 {
                let kind = d1[3].floor() as u32;
                let alpha = ((d1[3] - (kind as f32)) * 2.08).clamp(0.0, 1.0);
                let char_dark = 1.0 - (1.0 - r_norm).clamp(0.0, 1.0) * 0.72 * alpha;
                lit[0] *= char_dark;
                lit[1] *= char_dark;
                lit[2] *= char_dark;
                let ring = fast_exp_neg((r_norm - 0.54).abs() * 8.5) + (1.0 - r_norm) * 0.34;
                let em = match kind {
                    0 => [1.95, 0.65, 2.35],
                    1 => [2.15, 1.25, 0.28],
                    2 => [0.35, 2.25, 1.30],
                    _ => [0.45, 2.15, 2.45],
                };
                let k = ring * alpha * 0.78;
                lit[0] += em[0] * k;
                lit[1] += em[1] * k;
                lit[2] += em[2] * k;
            }
        }
    }

    for li in 0..nl {
        let b = 193 + li * 2;
        let l0 = fx_row2[b];
        let l1 = fx_row2[b + 1];
        let range = l0[3].max(0.5);
        let to_l = Vec3::new(l0[0] - hp.x, l0[1] - hp.y, l0[2] - hp.z);
        let d2 = to_l.len_sq();
        if d2 >= range * range {
            continue;
        }
        let dist = d2.max(1e-4).sqrt();
        let ldir = to_l * (1.0 / dist);
        let ndotl = (n_surf.dot(ldir) * 0.75 + 0.25).clamp(0.0, 1.0);
        let fall = (1.0 - dist / range).clamp(0.0, 1.0);
        let atten = (fall * fall) / (1.0 + 0.28 * d2);
        let k = atten * l1[3] * ndotl;
        lit[0] += (albedo_tint[0] * 0.65 + 0.35) * l1[0] * k;
        lit[1] += (albedo_tint[1] * 0.65 + 0.35) * l1[1] * k;
        lit[2] += (albedo_tint[2] * 0.65 + 0.35) * l1[2] * k;
    }
}

/// CPU 1:1 Volumetric Ray-Particle Evaluator (depth-occluded by `scene_t`, matches `cs_5_0` Pass 1!).
#[inline]
pub fn accumulate_fx_ray_particles_cpu(
    ro: Vec3,
    rd: Vec3,
    scene_t: f32,
    fx_row2: &[[f32; 4]; MAX_CSG_BRUSHES],
    hdr: &mut [f32; 3],
) {
    let np = (fx_row2[0][0] as usize).min(MAX_GPU_PARTICLES);
    for pi in 0..np {
        let b = 1 + pi * 2;
        let p0 = fx_row2[b];
        let p1 = fx_row2[b + 1];
        let vb = Vec3::new(p0[0] - ro.x, p0[1] - ro.y, p0[2] - ro.z);
        let tp = vb.dot(rd);
        if tp <= 0.08 || tp >= scene_t {
            continue;
        }
        let rad = p0[3].max(0.025);
        let perp = (vb - rd * tp).len();
        if perp > rad * 2.8 {
            continue;
        }
        let core = (1.0 - perp / rad).clamp(0.0, 1.0);
        let halo = fast_exp_neg((perp - rad * 0.25).max(0.0) * (3.8 / rad));
        let k = core * core * 1.15 + halo * 0.28;
        hdr[0] += p1[0] * k;
        hdr[1] += p1[1] * k;
        hdr[2] += p1[2] * k;
    }
}
