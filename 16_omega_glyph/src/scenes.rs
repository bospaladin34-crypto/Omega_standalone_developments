// =============================================================================
// scenes.rs - 6 Built-In Procedural 3D SDF & Mathematical Scene Generators
// + Live Windows 512-Byte Local\OmegaTriEngineUniforms (OTRI) Bridge
// =============================================================================

use std::f32::consts::PI;
use std::thread;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SceneKind {
    PenroseMonolith,
    HopfTorus,
    E8VoronoiPortal,
    PoincareHoneycomb,
    DarkAstralOrrery,
    LiveOtriBridge,
}

impl SceneKind {
    pub fn parse(s: &str) -> Self {
        let low = s.trim().to_ascii_lowercase();
        match low.as_str() {
            "penrose" | "monolith" | "penrose-monolith" => SceneKind::PenroseMonolith,
            "hopf" | "torus" | "hopf-torus" => SceneKind::HopfTorus,
            "e8" | "voronoi" | "e8-voronoi" => SceneKind::E8VoronoiPortal,
            "poincare" | "hyperbolic" | "poincare-portal" => SceneKind::PoincareHoneycomb,
            "astral" | "orrery" | "dark-astral" | "vedic" => SceneKind::DarkAstralOrrery,
            "otri" | "skyrim" | "live" | "otri-live" => SceneKind::LiveOtriBridge,
            _ => SceneKind::PenroseMonolith,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SceneKind::PenroseMonolith => "penrose-monolith",
            SceneKind::HopfTorus => "hopf-torus",
            SceneKind::E8VoronoiPortal => "e8-voronoi",
            SceneKind::PoincareHoneycomb => "poincare-portal",
            SceneKind::DarkAstralOrrery => "dark-astral",
            SceneKind::LiveOtriBridge => "otri-live",
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct OtriBridgeState {
    pub connected: bool,
    pub time_sec: f32,
    pub persona: u8,
    pub symmetry: u8,
    pub shockwave_amp: f32,
    pub shockwave_rad: f32,
    pub aurora_gain: f32,
}

impl Default for OtriBridgeState {
    fn default() -> Self {
        Self {
            connected: false,
            time_sec: 0.0,
            persona: 1,
            symmetry: 1,
            shockwave_amp: 0.0,
            shockwave_rad: 0.0,
            aurora_gain: 1.0,
        }
    }
}

#[cfg(target_os = "windows")]
pub fn poll_windows_otri_bus() -> OtriBridgeState {
    use std::ffi::c_void;
    const FILE_MAP_READ: u32 = 0x0004;
    const MAGIC_OTRI: u32 = 0x4F54_5249;

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> *mut c_void;
        fn MapViewOfFile(h: *mut c_void, access: u32, hi: u32, lo: u32, len: usize) -> *const u8;
        fn UnmapViewOfFile(addr: *const c_void) -> i32;
        fn CloseHandle(h: *mut c_void) -> i32;
    }

    static NAME_UTF16: [u16; 29] = [
        b'L' as u16, b'o' as u16, b'c' as u16, b'a' as u16, b'l' as u16, b'\\' as u16,
        b'O' as u16, b'm' as u16, b'e' as u16, b'g' as u16, b'a' as u16,
        b'T' as u16, b'r' as u16, b'i' as u16, b'E' as u16, b'n' as u16, b'g' as u16, b'i' as u16, b'n' as u16, b'e' as u16,
        b'U' as u16, b'n' as u16, b'i' as u16, b'f' as u16, b'o' as u16, b'r' as u16, b'm' as u16, b's' as u16,
        0,
    ];

    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ, 0, NAME_UTF16.as_ptr());
        if h.is_null() {
            return OtriBridgeState::default();
        }
        let view = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
        if view.is_null() {
            CloseHandle(h);
            return OtriBridgeState::default();
        }
        let mut st = OtriBridgeState::default();
        let magic = std::ptr::read_volatile(view.add(320) as *const u32);
        let ver = std::ptr::read_volatile(view.add(324) as *const u32);
        if magic == MAGIC_OTRI {
            let fptr = view as *const f32;
            st.connected = true;
            st.time_sec = std::ptr::read_volatile(fptr.add(2));
            st.symmetry = (std::ptr::read_volatile(fptr.add(36)).round() as i32).clamp(0, 7) as u8;
            st.shockwave_amp = std::ptr::read_volatile(fptr.add(56)).clamp(0.0, 3.0);
            st.shockwave_rad = std::ptr::read_volatile(fptr.add(57)).clamp(0.0, 120.0);
            st.aurora_gain = std::ptr::read_volatile(fptr.add(59)).clamp(0.1, 3.0);
            if ver >= 0x0001_0800 {
                let per = std::ptr::read_volatile(view.add(384) as *const f32);
                st.persona = (per.round() as i32).clamp(0, 3) as u8;
                let sym_ov = std::ptr::read_volatile(view.add(384 + 96) as *const f32);
                if sym_ov >= -0.25 {
                    st.symmetry = (sym_ov.round() as i32).clamp(0, 7) as u8;
                }
            }
        }
        UnmapViewOfFile(view as *const c_void);
        CloseHandle(h);
        st
    }
}

#[cfg(not(target_os = "windows"))]
pub fn poll_windows_otri_bus() -> OtriBridgeState {
    OtriBridgeState::default()
}

pub fn synthesize_scene_rgb(
    kind: SceneKind,
    time_sec: f32,
    width: usize,
    height: usize,
    out_rgb: &mut [u8],
    worker_threads: usize,
) {
    assert!(width >= 4 && height >= 4);
    assert!(out_rgb.len() >= width * height * 3);

    let otri = if kind == SceneKind::LiveOtriBridge {
        let mut live = poll_windows_otri_bus();
        if !live.connected {
            live.time_sec = time_sec;
            live.persona = ((time_sec * 0.25) as usize & 3) as u8;
            live.shockwave_amp = (1.25 * (-((time_sec % 3.0) * 0.8)).exp()).clamp(0.0, 1.5);
            live.shockwave_rad = 0.5 + (time_sec % 3.0) * 6.0;
        }
        live
    } else {
        OtriBridgeState::default()
    };

    let workers = if worker_threads > 0 {
        worker_threads
    } else {
        thread::available_parallelism().map(|n| n.get()).unwrap_or(4)
    }
    .clamp(1, 16)
    .min(height);

    let rows_per = (height + workers - 1) / workers;
    let slice = &mut out_rgb[..width * height * 3];

    thread::scope(|scope| {
        let mut rem = slice;
        let mut y0 = 0usize;
        while y0 < height && !rem.is_empty() {
            let cnt = (height - y0).min(rows_per);
            let (band, rest) = rem.split_at_mut(cnt * width * 3);
            rem = rest;
            let start_y = y0;
            scope.spawn(move || {
                let aspect = (width as f32) / (height as f32);
                let inv_w = 1.0 / (width as f32);
                let inv_h = 1.0 / (height as f32);

                let mut ly = 0usize;
                while ly < cnt {
                    let py = start_y + ly;
                    let v = 1.0 - 2.0 * (((py as f32) + 0.5) * inv_h);
                    let row_out = &mut band[ly * width * 3..(ly + 1) * width * 3];

                    let mut px = 0usize;
                    while px < width {
                        let u = (2.0 * (((px as f32) + 0.5) * inv_w) - 1.0) * aspect;
                        let rgb = shade_scene_pixel(kind, u, v, time_sec, &otri);
                        let i = px * 3;
                        row_out[i] = rgb[0];
                        row_out[i + 1] = rgb[1];
                        row_out[i + 2] = rgb[2];
                        px += 1;
                    }
                    ly += 1;
                }
            });
            y0 += cnt;
        }
    });
}

#[inline]
fn shade_scene_pixel(
    kind: SceneKind,
    u: f32,
    v: f32,
    t: f32,
    otri: &OtriBridgeState,
) -> [u8; 3] {
    let hdr = match kind {
        SceneKind::PenroseMonolith => eval_penrose_monolith(u, v, t, 0, 0.0, 0.0),
        SceneKind::HopfTorus => eval_hopf_torus(u, v, t),
        SceneKind::E8VoronoiPortal => eval_e8_voronoi_portal(u, v, t),
        SceneKind::PoincareHoneycomb => eval_poincare_honeycomb(u, v, t),
        SceneKind::DarkAstralOrrery => eval_dark_astral_orrery(u, v, t),
        SceneKind::LiveOtriBridge => eval_penrose_monolith(
            u,
            v,
            if otri.connected { otri.time_sec } else { t },
            otri.persona,
            otri.shockwave_amp,
            otri.shockwave_rad,
        ),
    };
    aces_tonemap_srgb(hdr)
}

#[inline]
fn eval_penrose_monolith(
    u: f32,
    v: f32,
    t: f32,
    persona: u8,
    shock_amp: f32,
    shock_rad: f32,
) -> [f32; 3] {
    // Orbiting camera looking at 6D Icosahedral-Gyroid monolith over 5D Penrose floor
    let ang = t * 0.42;
    let ro = [ang.sin() * 4.8, 1.55 + 0.25 * (t * 0.7).sin(), -ang.cos() * 4.8];
    let target = [0.0f32, 0.55, 0.0];
    let fwd = norm3(sub3(target, ro));
    let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
    let up = cross3(fwd, right);
    let rd = norm3([
        fwd[0] * 1.35 + right[0] * u + up[0] * v,
        fwd[1] * 1.35 + right[1] * u + up[1] * v,
        fwd[2] * 1.35 + right[2] * u + up[2] * v,
    ]);

    // Raymarch crystal monolith
    let mut dist = 0.0f32;
    let mut hit_monolith = false;
    let mut steps = 0usize;
    while steps < 42 {
        let p = [ro[0] + rd[0] * dist, ro[1] + rd[1] * dist, ro[2] + rd[2] * dist];
        let d = sdf_monolith_gyroid(p, t);
        if d < 0.004 {
            hit_monolith = true;
            break;
        }
        dist += d * 0.85;
        if dist > 14.0 {
            break;
        }
        steps += 1;
    }

    let light_dir = norm3([0.52, 0.76, -0.38]);
    let mut col = if hit_monolith {
        let p = [ro[0] + rd[0] * dist, ro[1] + rd[1] * dist, ro[2] + rd[2] * dist];
        let n = estimate_monolith_normal(p, t);
        let ndl = dot3(n, light_dir).max(0.0);
        let view_d = [-rd[0], -rd[1], -rd[2]];
        let fres = (1.0 - dot3(n, view_d).max(0.0)).powi(3);
        let half_v = norm3(add3(light_dir, view_d));
        let spec = dot3(n, half_v).max(0.0).powi(24);
        let gyroid_glow = (0.5 + 0.5 * (p[0] * 4.5 + t * 1.4).sin() * (p[1] * 4.5).cos()).clamp(0.0, 1.0);

        let base = if persona == 1 {
            [0.24, 0.04, 0.09] // Obsidian Dark Fantasy crimson-gold
        } else if persona == 2 {
            [0.14, 0.22, 0.42] // Liminal Dreamcore
        } else if persona == 3 {
            [0.18, 0.20, 0.23] // Stark Nihilist
        } else {
            [0.06, 0.24, 0.34] // Classic Sovngarde
        };
        let rim = if persona == 1 {
            [1.65, 0.72, 0.22]
        } else {
            [0.32, 1.35, 1.55]
        };
        [
            base[0] * (0.25 + 1.15 * ndl) + rim[0] * (fres * 1.25 + gyroid_glow * 0.28) + spec * 1.4,
            base[1] * (0.25 + 1.15 * ndl) + rim[1] * (fres * 1.25 + gyroid_glow * 0.28) + spec * 1.3,
            base[2] * (0.25 + 1.15 * ndl) + rim[2] * (fres * 1.25 + gyroid_glow * 0.28) + spec * 1.5,
        ]
    } else if rd[1] < -0.02 {
        // Intersect horizontal Penrose P3 quasicrystal plane at y = -0.65
        let tp = (-0.65 - ro[1]) / rd[1];
        if tp > 0.0 && tp < 26.0 {
            let wx = ro[0] + rd[0] * tp;
            let wz = ro[2] + rd[2] * tp;
            let seam = penrose_5d_seam(wx * 1.15, wz * 1.15, t * 0.18);
            let line = (-seam * 18.0).exp();
            let fog = (-tp * 0.09).exp();
            let r_w = (wx * wx + wz * wz).sqrt();
            let shock = if shock_amp > 0.01 {
                (-(r_w - shock_rad).abs() * 2.2).exp() * shock_amp
            } else {
                0.0
            };
            let line_col = if persona == 1 {
                [1.45, 0.42, 0.18]
            } else {
                [0.18, 1.15, 1.38]
            };
            [
                (0.02 + line_col[0] * line * 0.95 + shock * 1.3) * fog,
                (0.03 + line_col[1] * line * 0.95 + shock * 0.9) * fog,
                (0.05 + line_col[2] * line * 0.95 + shock * 1.5) * fog,
            ]
        } else {
            [0.01, 0.015, 0.03]
        }
    } else {
        // Sovngarde 5-fold sky aurora curtain
        let sky_q = (u * 3.1 + t * 0.35).sin() + (v * 4.2 - t * 0.28).cos() + ((u - v) * 2.7 + t * 0.2).sin();
        let curtain = (-sky_q.abs() * 1.35).exp() * rd[1].clamp(0.0, 1.0);
        let a_col = if persona == 1 {
            [1.15, 0.25, 0.36]
        } else {
            [0.12, 1.18, 0.82]
        };
        [
            0.012 + a_col[0] * curtain * 0.85,
            0.018 + a_col[1] * curtain * 0.85,
            0.038 + a_col[2] * curtain * 0.95,
        ]
    };

    // Subtle dark-fantasy vignette
    let vig = (1.0 - 0.18 * (u * u * 0.55 + v * v)).clamp(0.35, 1.0);
    col[0] *= vig;
    col[1] *= vig;
    col[2] *= vig;
    col
}

#[inline]
fn eval_hopf_torus(u: f32, v: f32, t: f32) -> [f32; 3] {
    let ang = t * 0.55;
    let ro = [ang.sin() * 4.2, 1.65 * (t * 0.35).sin() + 0.6, -ang.cos() * 4.2];
    let fwd = norm3([-ro[0], -ro[1], -ro[2]]);
    let right = norm3(cross3([0.0, 1.0, 0.0], fwd));
    let up = cross3(fwd, right);
    let rd = norm3([
        fwd[0] * 1.4 + right[0] * u + up[0] * v,
        fwd[1] * 1.4 + right[1] * u + up[1] * v,
        fwd[2] * 1.4 + right[2] * u + up[2] * v,
    ]);

    let mut dist = 0.0f32;
    let mut hit_fiber = -1i32;
    let mut steps = 0usize;
    while steps < 48 {
        let p = [ro[0] + rd[0] * dist, ro[1] + rd[1] * dist, ro[2] + rd[2] * dist];
        let (d, fid) = sdf_hopf_villarceau_bundle(p, t);
        if d < 0.004 {
            hit_fiber = fid;
            break;
        }
        dist += d * 0.8;
        if dist > 12.0 {
            break;
        }
        steps += 1;
    }

    if hit_fiber >= 0 {
        let p = [ro[0] + rd[0] * dist, ro[1] + rd[1] * dist, ro[2] + rd[2] * dist];
        let eps = 0.005;
        let (dx, _) = sdf_hopf_villarceau_bundle([p[0] + eps, p[1], p[2]], t);
        let (dy, _) = sdf_hopf_villarceau_bundle([p[0], p[1] + eps, p[2]], t);
        let (dz, _) = sdf_hopf_villarceau_bundle([p[0], p[1], p[2] + eps], t);
        let (d0, _) = sdf_hopf_villarceau_bundle(p, t);
        let n = norm3([dx - d0, dy - d0, dz - d0]);
        let ldir = norm3([0.6, 0.7, -0.4]);
        let ndl = dot3(n, ldir).max(0.0);
        let fres = (1.0 - dot3(n, [-rd[0], -rd[1], -rd[2]]).max(0.0)).powi(3);
        let hue = ((hit_fiber as f32) / 6.0 + t * 0.06) % 1.0;
        let rgb = hsv_to_rgb(hue, 0.78, 1.0);
        [
            rgb[0] * (0.22 + 1.15 * ndl) + fres * 0.95,
            rgb[1] * (0.22 + 1.15 * ndl) + fres * 1.05,
            rgb[2] * (0.22 + 1.15 * ndl) + fres * 1.25,
        ]
    } else {
        let r2 = u * u + v * v;
        let glow = (-r2 * 1.6).exp() * 0.14;
        [0.01 + glow * 0.6, 0.015 + glow * 0.9, 0.03 + glow * 1.4]
    }
}

#[inline]
fn eval_e8_voronoi_portal(u: f32, v: f32, t: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt();
    let theta = v.atan2(u);
    let zoom = 2.6 + 0.35 * (t * 0.5).sin();
    let wx = u * zoom + (t * 0.22).cos() * 0.6;
    let wy = v * zoom + (t * 0.19).sin() * 0.6;

    // 8D Conway-Sloane E8 = D8 U (D8 + 0.5) F2-F1 Voronoi facet seam
    let x8 = [
        wx * 0.85,
        wy * 0.85,
        (wx + wy) * 0.60,
        (wx - wy) * 0.60,
        wx * 0.42 - wy * 0.71,
        wy * 0.42 + wx * 0.71,
        t * 0.32,
        (r * 2.1 - t * 0.6).sin() * 0.5,
    ];
    let (f1_a, f2_a) = d8_nearest_two(&x8, 0.0);
    let (f1_b, f2_b) = d8_nearest_two(&x8, 0.5);
    let f1 = f1_a.min(f1_b);
    let f2 = f1_a.max(f1_b).min(f2_a.min(f2_b));
    let seam = ((f2 - f1) * 1.1).clamp(0.0, 1.0);

    let ridge = (-seam * 14.0).exp();
    let portal_ring = (-(r - 0.82).abs() * 14.0).exp();
    let shock_r = (t * 0.85) % 1.65;
    let shock = (-(r - shock_r).abs() * 18.0).exp() * (1.0 - shock_r / 1.65);

    let spiral = 0.5 + 0.5 * (theta * 8.0 - r * 9.0 + t * 2.2).cos();
    let c_ridge = hsv_to_rgb((0.56 + 0.18 * spiral + t * 0.04) % 1.0, 0.75, 1.35);
    [
        0.015 + c_ridge[0] * ridge + portal_ring * 1.55 + shock * 0.55,
        0.020 + c_ridge[1] * ridge + portal_ring * 0.88 + shock * 1.25,
        0.035 + c_ridge[2] * ridge + portal_ring * 0.32 + shock * 1.50,
    ]
}

#[inline]
fn eval_poincare_honeycomb(u: f32, v: f32, t: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt();
    if r >= 0.96 {
        let rim = (-(r - 0.96).abs() * 28.0).exp();
        return [0.02 + rim * 1.2, 0.02 + rim * 0.55, 0.04 + rim * 0.25];
    }
    // Poincare disk conformal hyperbolic metric + iterative Kleinian circle inversions
    let mut zx = u * 0.98;
    let mut zy = v * 0.98;
    let rot = t * 0.24;
    let (sr, cr) = rot.sin_cos();
    let rx = zx * cr - zy * sr;
    let ry = zx * sr + zy * cr;
    zx = rx;
    zy = ry;

    let mut inversions = 0u32;
    let n_sides = 5usize;
    let inv_rad = 0.54f32;
    let inv_dist = 1.14f32;
    let mut iter = 0usize;
    while iter < 12 {
        let mut folded = false;
        let mut k = 0usize;
        while k < n_sides {
            let a = (k as f32) * (2.0 * PI / (n_sides as f32));
            let cx = a.cos() * inv_dist;
            let cy = a.sin() * inv_dist;
            let dx = zx - cx;
            let dy = zy - cy;
            let d2 = dx * dx + dy * dy;
            if d2 < inv_rad * inv_rad {
                let scale = (inv_rad * inv_rad) / d2.max(1e-5);
                zx = cx + dx * scale;
                zy = cy + dy * scale;
                inversions += 1;
                folded = true;
            }
            k += 1;
        }
        if !folded {
            break;
        }
        iter += 1;
    }

    let fr = (zx * zx + zy * zy).sqrt();
    let geodesic = (-(fr - 0.36).abs() * 16.0).exp();
    let parity = (inversions & 1) as f32;
    let depth_fade = (1.0 - r * r).powf(0.35);
    [
        (0.06 + 1.35 * geodesic + 0.22 * parity) * depth_fade,
        (0.04 + 0.55 * geodesic + 0.10 * (1.0 - parity)) * depth_fade,
        (0.10 + 1.15 * geodesic + 0.35 * (1.0 - parity)) * depth_fade,
    ]
}

#[inline]
fn eval_dark_astral_orrery(u: f32, v: f32, t: f32) -> [f32; 3] {
    let r = (u * u + v * v).sqrt();
    let ang = v.atan2(u);

    // Lahiri sidereal zodiac ring (12 Rashis) + 27 Nakshatra ticks + Rahu/Ketu nodal eclipse
    let ring_outer = (-(r - 0.82).abs() * 42.0).exp();
    let ring_inner = (-(r - 0.62).abs() * 42.0).exp();
    let ring_nak = (-(r - 0.90).abs() * 52.0).exp();

    let rashi_spoke = if r >= 0.62 && r <= 0.82 {
        let s12 = ((ang + t * 0.08) * 6.0).sin().abs();
        (-s12 * 28.0).exp()
    } else {
        0.0
    };
    let nak_tick = 0.45 * ring_nak + if r >= 0.83 && r <= 0.90 {
        let s27 = ((ang - t * 0.05) * 13.5).sin().abs();
        (-s27 * 24.0).exp()
    } else {
        0.0
    };

    // Central eclipsed solar/lunar corona (Rahu crossing)
    let moon_off_x = 0.14 * (t * 0.45).cos();
    let moon_off_y = 0.06 * (t * 0.45).sin();
    let d_sun = r;
    let d_moon = ((u - moon_off_x).powi(2) + (v - moon_off_y).powi(2)).sqrt();
    let corona = if d_moon < 0.24 {
        let rim = (-(0.24 - d_moon) * 36.0).exp();
        rim * 0.8
    } else {
        (-(d_sun - 0.245).max(0.0) * 9.5).exp() * 1.45
    };

    // Deterministic background starfield
    let gx = ((u + 4.0) * 28.0).floor();
    let gy = ((v + 4.0) * 28.0).floor();
    let h = ((gx * 127.1 + gy * 311.7).sin() * 43758.5453).fract().abs();
    let star = if h > 0.986 && d_moon > 0.26 {
        (h - 0.986) * 65.0
    } else {
        0.0
    };

    let brass = [1.38, 0.96, 0.38];
    let crimson = [1.45, 0.32, 0.24];
    let cyan = [0.35, 1.15, 1.38];
    let ring_sum = ring_outer + ring_inner + rashi_spoke * 0.85;
    [
        0.012 + brass[0] * ring_sum + cyan[0] * nak_tick * 0.7 + crimson[0] * corona + star,
        0.014 + brass[1] * ring_sum + cyan[1] * nak_tick * 0.7 + crimson[1] * corona * 0.72 + star,
        0.024 + brass[2] * ring_sum + cyan[2] * nak_tick * 0.7 + crimson[2] * corona * 0.45 + star * 1.2,
    ]
}

#[inline]
fn sdf_monolith_gyroid(p: [f32; 3], t: f32) -> f32 {
    let qy = p[1] - 0.62 - 0.12 * (t * 1.3).sin();
    let a = t * 0.5;
    let (sa, ca) = a.sin_cos();
    let qx = p[0] * ca - p[2] * sa;
    let qz = p[0] * sa + p[2] * ca;

    // Octahedral + vertical obelisk prism intersected with cos/sin gyroid lattice
    let oct = (qx.abs() + (qy * 0.62).abs() + qz.abs() - 1.08) * 0.57735;
    let box_d = qx.abs().max(qz.abs()) - 0.68;
    let base = oct.max(box_d).max(qy.abs() - 1.25);
    let gyr = ((qx * 5.2).sin() * (qy * 5.2).cos()
        + (qy * 5.2).sin() * (qz * 5.2).cos()
        + (qz * 5.2).sin() * (qx * 5.2).cos())
    .abs()
        - 0.22;
    base.max(-gyr * 0.14)
}

#[inline]
fn estimate_monolith_normal(p: [f32; 3], t: f32) -> [f32; 3] {
    let e = 0.004;
    let d0 = sdf_monolith_gyroid(p, t);
    norm3([
        sdf_monolith_gyroid([p[0] + e, p[1], p[2]], t) - d0,
        sdf_monolith_gyroid([p[0], p[1] + e, p[2]], t) - d0,
        sdf_monolith_gyroid([p[0], p[1], p[2] + e], t) - d0,
    ])
}

#[inline]
fn sdf_hopf_villarceau_bundle(p: [f32; 3], t: f32) -> (f32, i32) {
    // Inverse stereographic R^3 -> S^3 -> Hopf map S^3 -> S^2 distance to 6 Villarceau fibers
    let s = 0.55f32;
    let x = p[0] * s;
    let y = p[1] * s;
    let z = p[2] * s;
    let r2 = x * x + y * y + z * z;
    let inv = 1.0 / (1.0 + r2);
    let mut z4 = [2.0 * x * inv, 2.0 * y * inv, 2.0 * z * inv, (r2 - 1.0) * inv];

    // 4D isoclinic Clifford rotation in S^3
    let a = t * 0.45;
    let (sa, ca) = a.sin_cos();
    z4 = [
        z4[0] * ca - z4[1] * sa,
        z4[0] * sa + z4[1] * ca,
        z4[2] * ca + z4[3] * sa,
        -z4[2] * sa + z4[3] * ca,
    ];

    let bx = 2.0 * (z4[0] * z4[2] + z4[1] * z4[3]);
    let by = 2.0 * (z4[1] * z4[2] - z4[0] * z4[3]);
    let bz = z4[0] * z4[0] + z4[1] * z4[1] - z4[2] * z4[2] - z4[3] * z4[3];

    // 6 linked fibers arranged around the equator of base S^2
    let mut min_d = 1.0e9f32;
    let mut best_k = 0i32;
    let conformal = (1.0 + r2) * 0.85;
    let mut k = 0i32;
    while k < 6 {
        let phi = (k as f32) * (PI / 3.0);
        let tx = phi.cos() * 0.866;
        let ty = phi.sin() * 0.866;
        let tz = if (k & 1) == 0 { 0.5 } else { -0.5 };
        let chord = ((bx - tx).powi(2) + (by - ty).powi(2) + (bz - tz).powi(2)).sqrt();
        let d_r3 = chord * conformal * 0.48 - 0.14;
        if d_r3 < min_d {
            min_d = d_r3;
            best_k = k;
        }
        k += 1;
    }
    // Bound outer sphere so distant rays step rapidly
    let bound = (r2.sqrt() / s) - 3.6;
    if bound > 0.25 {
        (bound, -1)
    } else {
        (min_d, best_k)
    }
}

#[inline]
fn penrose_5d_seam(x: f32, z: f32, shift: f32) -> f32 {
    // Exact zero-sum 5D pentagrid shifts (sum gamma_k == 0 -> true Penrose P3!)
    let mut m = 1.0f32;
    let mut k = 0usize;
    while k < 5 {
        let a = (k as f32) * (2.0 * PI / 5.0);
        let g = if k < 4 { shift * 0.25 } else { -shift };
        let u = x * a.cos() + z * a.sin() + g;
        let dist = (u - (u + 0.5).floor()).abs();
        if dist < m {
            m = dist;
        }
        k += 1;
    }
    m
}

#[inline]
fn d8_nearest_two(x: &[f32; 8], shift: f32) -> (f32, f32) {
    let mut sum_i = 0i32;
    let mut d2_base = 0.0f32;
    let mut max_abs = 0.0f32;
    let mut min_abs = 1.0f32;
    let mut i = 0usize;
    while i < 8 {
        let u = x[i] - shift;
        let fl = (u + 0.5).floor();
        sum_i += fl as i32;
        let f = u - fl;
        let af = f.abs();
        d2_base += f * f;
        if af > max_abs {
            max_abs = af;
        }
        if af < min_abs {
            min_abs = af;
        }
        i += 1;
    }
    let min_delta = 1.0 - 2.0 * max_abs;
    let max_delta = 2.0 * min_abs - 1.0;
    if (sum_i & 1) == 0 {
        (d2_base, d2_base + min_delta.max(0.02))
    } else {
        (
            d2_base + min_delta,
            d2_base + (min_delta + 0.04).max(1.0 + max_delta),
        )
    }
}

#[inline]
fn aces_tonemap_srgb(hdr: [f32; 3]) -> [u8; 3] {
    let mut out = [0u8; 3];
    let mut c = 0usize;
    while c < 3 {
        let x = hdr[c].max(0.0);
        let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
        let srgb = mapped.clamp(0.0, 1.0).powf(1.0 / 2.2);
        out[c] = (srgb * 255.0 + 0.5) as u8;
        c += 1;
    }
    out
}

#[inline]
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let hh = (h.fract() + 1.0).fract() * 6.0;
    let p0 = ((hh - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    let p1 = (2.0 - (hh - 2.0).abs()).clamp(0.0, 1.0);
    let p2 = (2.0 - (hh - 4.0).abs()).clamp(0.0, 1.0);
    [
        v * (1.0 - s + s * p0),
        v * (1.0 - s + s * p1),
        v * (1.0 - s + s * p2),
    ]
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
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
