// =============================================================================
// d3d11_swapchain.rs - Project Turyn (OmegaGame v1.2.0) 4-Stage Depth-Partitioned
// Hybrid Native Direct3D 11 Hardware Rasterizer + 16-Layer Texture2DArray PBR + Compute
//   - Pass 0A (`vs_5_0` + `ps_5_0`, Viewport `[0.12, 1.00]`): World `.OBJ` Props,
//     Articulated Multi-Material Enemy AI, Projectiles & Pickups (3-Texel `VtxTex`
//     `v/vt/vn+tangent` + 16-Layer `Texture2DArray` GGX & Thin-Film Iridescent PBR)
//   - Pass 0B (`vs_5_0` + `ps_5_0`, Viewport `[0.00, 0.12)`): Foreground Dual-Hand
//     `.OBJ` Weapon + Somatic Spellhand Viewmodels (`MeshGbuf.w = 0.04` -> Zero
//     Wall-Clipping + Skips All 64 SDF Raymarch Steps Behind Hands/Weapons!)
//   - Pass 1 (`cs_5_0`): `groupshared ActiveMask[8]` `firstbitlow` 16x16 Tile-Cone
//     256-CSG Culling + 3-Axis Triplanar `SampleLevel` PBR + Layer-11 CSG Reality-Bleed
//   - Pass 2 (`cs_5_0`): Diegetic `F3` Cognitive Hazard Filter Visor (2x4 TrueColor
//     ISO Braille + Anomaly Weakpoint Core Highlight + Crisp `64x26` `MenuTex` Modal)
// =============================================================================

use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;

use crate::combat_ecs_ai::{CombatArenaState, WeaponSlot};
use crate::gpu_fx_ring::{accumulate_fx_ray_particles_cpu, apply_fx_surface_decals_and_lights_cpu};
use crate::editor_omlvl::EditorGpuOverlay;
use crate::math3d::{fast_exp_neg, sd_capsule, Ray3, Vec3};
use crate::obj_mesh_bvh::{CameraFrustumCull, MeshInstance, MeshWorld, TEXELS_PER_GPU_VERT, VTX_TEX_HEIGHT, VTX_TEX_WIDTH};
use crate::pause_and_campaign::{
    MenuGridBuffer, MENU_CELL_H, MENU_CELL_W, MENU_COLS, MENU_PAD_X, MENU_PAD_Y, MENU_ROWS,
};
use crate::pbr_material_array::{
    shade_turyn_pbr_cpu, shared_cpu_pbr_atlas, PbrAtlasCpu, PbrDiskHotReloader, PbrLayerMipChain,
    PBR_BIOLUM_SINEW, PBR_CHRONO_CRYSTAL, PBR_CONCRETE_FORMWORK, PBR_CSG_REALITY_BLEED, PBR_ESCHER_LIMESTONE,
    PBR_HAZARD_STEEL, PBR_IRIDESCENT_CHROME, PBR_LAYER_COUNT, PBR_LEY_BASALT, PBR_OSSUARY_BONE,
    PBR_REBAR_SPALL, PBR_SENTIENT_OCULAR, PBR_SINGULARITY_HORIZON, PBR_STAIR_OBSIDIAN,
    PBR_TITAN_GEODESIC_STEEL, PBR_TRUSS_GRATING,
};
use crate::physics_boomer::{BoomerMoveConfig, PlayerState};
use crate::sdf_csg_world::{
    eval_phantom_escher_bridge, ArenaBiome, SdfCsgWorld, HLSL_SDF_CSG_WORLD, MAT_CSG_BUILD,
    MAT_CSG_SCORCH, MAT_GRAPPLE_RING, MAT_JUMPPAD, MAT_LAVA_HAZARD, MAT_PHANTOM_BRIDGE,
    MAX_CSG_BRUSHES,
};
use crate::viewmodel_rig::{shared_viewmodel_library, TransformedViewmodelTri, ViewmodelPoseParams};

#[inline]
pub fn glyph_5x7_bits(ch: u8) -> u64 {
    match ch.to_ascii_uppercase() {
        b'A' => 0b01110_10001_10001_11111_10001_10001_10001,
        b'B' => 0b11110_10001_10001_11110_10001_10001_11110,
        b'C' => 0b01111_10000_10000_10000_10000_10000_01111,
        b'D' => 0b11110_10001_10001_10001_10001_10001_11110,
        b'E' => 0b11111_10000_10000_11110_10000_10000_11111,
        b'F' => 0b11111_10000_10000_11110_10000_10000_10000,
        b'G' => 0b01111_10000_10000_10011_10001_10001_01111,
        b'H' => 0b10001_10001_10001_11111_10001_10001_10001,
        b'I' => 0b01110_00100_00100_00100_00100_00100_01110,
        b'J' => 0b00111_00010_00010_00010_10010_10010_01100,
        b'K' => 0b10001_10010_10100_11000_10100_10010_10001,
        b'L' => 0b10000_10000_10000_10000_10000_10000_11111,
        b'M' => 0b10001_11011_10101_10101_10001_10001_10001,
        b'N' => 0b10001_11001_10101_10011_10001_10001_10001,
        b'O' => 0b01110_10001_10001_10001_10001_10001_01110,
        b'P' => 0b11110_10001_10001_11110_10000_10000_10000,
        b'Q' => 0b01110_10001_10001_10001_10101_10010_01101,
        b'R' => 0b11110_10001_10001_11110_10100_10010_10001,
        b'S' => 0b01111_10000_10000_01110_00001_00001_11110,
        b'T' => 0b11111_00100_00100_00100_00100_00100_00100,
        b'U' => 0b10001_10001_10001_10001_10001_10001_01110,
        b'V' => 0b10001_10001_10001_10001_10001_01010_00100,
        b'W' => 0b10001_10001_10001_10101_10101_11011_10001,
        b'X' => 0b10001_10001_01010_00100_01010_10001_10001,
        b'Y' => 0b10001_10001_01010_00100_00100_00100_00100,
        b'Z' => 0b11111_00001_00010_00100_01000_10000_11111,
        b'0' => 0b01110_10001_10011_10101_11001_10001_01110,
        b'1' => 0b00100_01100_00100_00100_00100_00100_01110,
        b'2' => 0b01110_10001_00001_00110_01000_10000_11111,
        b'3' => 0b11110_00001_00001_01110_00001_00001_11110,
        b'4' => 0b00010_00110_01010_10010_11111_00010_00010,
        b'5' => 0b11111_10000_10000_11110_00001_00001_11110,
        b'6' => 0b01110_10000_10000_11110_10001_10001_01110,
        b'7' => 0b11111_00001_00010_00100_01000_01000_01000,
        b'8' => 0b01110_10001_10001_01110_10001_10001_01110,
        b'9' => 0b01110_10001_10001_01111_00001_00001_01110,
        b':' => 0b00000_00100_00100_00000_00100_00100_00000,
        b'.' => 0b00000_00000_00000_00000_00000_00100_00100,
        b'/' => 0b00001_00010_00010_00100_01000_01000_10000,
        b'-' => 0b00000_00000_00000_11111_00000_00000_00000,
        b'+' => 0b00000_00100_00100_11111_00100_00100_00000,
        b'|' => 0b00100_00100_00100_00100_00100_00100_00100,
        b'[' => 0b01110_01000_01000_01000_01000_01000_01110,
        b']' => 0b01110_00010_00010_00010_00010_00010_01110,
        b'(' => 0b00010_00100_01000_01000_01000_00100_00010,
        b')' => 0b01000_00100_00010_00010_00010_00100_01000,
        b'_' => 0b00000_00000_00000_00000_00000_00000_11111,
        b'<' => 0b00010_00100_01000_10000_01000_00100_00010,
        b'>' => 0b01000_00100_00010_00001_00010_00100_01000,
        b'=' => 0b00000_00000_11111_00000_11111_00000_00000,
        b'!' => 0b00100_00100_00100_00100_00100_00000_00100,
        b',' => 0b00000_00000_00000_00000_00100_00100_01000,
        b'&' => 0b01100_10010_10100_01000_10101_10010_01101,
        b'#' => 0b01010_01010_11111_01010_11111_01010_01010,
        b'?' => 0b01110_10001_00010_00100_00100_00000_00100,
        b'%' => 0b11001_11010_00010_00100_01000_01011_10011,
        _ => 0,
    }
}

pub fn build_hlsl_glyph_5x7_fn() -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789:./-+|[]()_<>!=,&#?%";
    let mut out = String::with_capacity(3200);
    out.push_str("uint glyph_row_5x7(uint ch, uint ry) {\n");
    out.push_str("    uint c = (ch >= 97u && ch <= 122u) ? (ch - 32u) : ch;\n");
    out.push_str("    uint p0 = 0u, p1 = 0u;\n");
    for (i, &ch) in CHARS.iter().enumerate() {
        let bits = glyph_5x7_bits(ch);
        let p0 = ((bits >> 15) & 0xFFFFF) as u32;
        let p1 = (bits & 0x7FFF) as u32;
        let kw = if i == 0 { "if" } else { "else if" };
        out.push_str(&format!(
            "    {} (c == {}u) {{ p0 = 0x{:05X}u; p1 = 0x{:04X}u; }}\n",
            kw, ch as u32, p0, p1
        ));
    }
    out.push_str("    if (ry < 4u) return (p0 >> ((3u - ry) * 5u)) & 31u;\n");
    out.push_str("    return (p1 >> ((6u - ry) * 5u)) & 31u;\n");
    out.push_str("}\n");
    out
}

pub const DXGI_SWAP_EFFECT_DISCARD: u32 = 0;
pub const DXGI_SWAP_EFFECT_FLIP_DISCARD: u32 = 4;
pub const DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING: u32 = 0x0000_0800;
pub const DXGI_PRESENT_ALLOW_TEARING: u32 = 0x0000_0200;
pub const D3D11_USAGE_DYNAMIC_TEX: u32 = 2;
pub const D3D11_CPU_ACCESS_WRITE_FLAG: u32 = 0x0001_0000;
pub const D3D11_MAP_WRITE_DISCARD_MODE: u32 = 4;
pub const VTX_DYN_TEX_HEIGHT: usize = 128;

/// Milestone v2.0 3-Mode Hardware G-SYNC / Reflex Frame Pacer (`Key V` / Pause Deck):
/// - `Gsync141` (Default): `Present(0, DXGI_PRESENT_ALLOW_TEARING)` on `DXGI_SWAP_EFFECT_FLIP_DISCARD`
///   with a precision `141.0 FPS` (`7.092 ms`) QPC hybrid sleep+spin cap — keeps 144 Hz G-SYNC panels
///   (like `BOE NJNE156FHM`) inside native Variable Refresh Rate with zero VSync input-lag backpressure!
/// - `Uncapped`: `Present(0, DXGI_PRESENT_ALLOW_TEARING)` uncapped (`450+ FPS` raw throughput).
/// - `Vsync`: `Present(1, 0)` locked to display vertical blank.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FramePaceMode {
    Gsync141 = 0,
    Uncapped = 1,
    Vsync = 2,
}

impl FramePaceMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Gsync141 => Self::Uncapped,
            Self::Uncapped => Self::Vsync,
            Self::Vsync => Self::Gsync141,
        }
    }

    #[inline]
    pub fn is_vsync(self) -> bool {
        self == Self::Vsync
    }

    #[inline]
    pub fn target_frame_sec(self) -> Option<f64> {
        match self {
            Self::Gsync141 => Some(1.0 / 141.0),
            Self::Uncapped | Self::Vsync => None,
        }
    }

    pub fn menu_label(self) -> &'static str {
        match self {
            Self::Gsync141 => "GSYNC-141",
            Self::Uncapped => "UNCAPPED",
            Self::Vsync => "VSYNC-ON",
        }
    }

    pub fn title_badge(self) -> &'static str {
        match self {
            Self::Gsync141 => "GSYNC:141",
            Self::Uncapped => "UNCAP",
            Self::Vsync => "VSYNC",
        }
    }
}


/// Milestone v2.8.0 G-SYNC Reflex Dynamic Resolution Scale Mode (`Ctrl+V` Live Cycle)!
/// Scales internal Pass-1 3D SDF world raymarching (`100%` Native, `75%` Sub-Grid, `50%` Checkerboard)
/// while preserving `100%` native crispness on dual-hand `.OBJ` weapons, crosshairs, and 96x2 5x7 HUD!
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DrsMode {
    AutoReflex,
    Native100,
    Balanced75,
    Turbo50,
}

impl DrsMode {
    pub fn next(self) -> Self {
        match self {
            Self::AutoReflex => Self::Native100,
            Self::Native100 => Self::Balanced75,
            Self::Balanced75 => Self::Turbo50,
            Self::Turbo50 => Self::AutoReflex,
        }
    }

    pub fn short_tag(self, active_tier: u8) -> &'static str {
        match self {
            Self::AutoReflex => match active_tier {
                0 => "DRS:AUTO(100%)",
                1 => "DRS:AUTO(75%)",
                _ => "DRS:AUTO(50%)",
            },
            Self::Native100 => "DRS:100%-NAT",
            Self::Balanced75 => "DRS:75%-BAL",
            Self::Turbo50 => "DRS:50%-TURBO",
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct DrsGovernor {
    pub mode: DrsMode,
    pub active_tier: u8,
    pub hold_timer_sec: f32,
}

impl Default for DrsGovernor {
    fn default() -> Self {
        Self::new()
    }
}

impl DrsGovernor {
    pub const fn new() -> Self {
        Self {
            mode: DrsMode::AutoReflex,
            active_tier: 0,
            hold_timer_sec: 0.0,
        }
    }

    pub fn cycle_mode(&mut self) -> DrsMode {
        self.mode = self.mode.next();
        self.hold_timer_sec = 0.0;
        self.active_tier = match self.mode {
            DrsMode::AutoReflex | DrsMode::Native100 => 0,
            DrsMode::Balanced75 => 1,
            DrsMode::Turbo50 => 2,
        };
        self.mode
    }

    pub fn step(&mut self, smoothed_fps: f32, dt: f32) -> u8 {
        match self.mode {
            DrsMode::Native100 => {
                self.active_tier = 0;
                return 0;
            }
            DrsMode::Balanced75 => {
                self.active_tier = 1;
                return 1;
            }
            DrsMode::Turbo50 => {
                self.active_tier = 2;
                return 2;
            }
            DrsMode::AutoReflex => {}
        }
        self.hold_timer_sec = (self.hold_timer_sec - dt.max(0.0)).max(0.0);
        if self.hold_timer_sec > 0.0 {
            return self.active_tier;
        }
        let prev = self.active_tier;
        let next = match prev {
            0 => {
                if smoothed_fps < 44.0 {
                    2
                } else if smoothed_fps < 58.0 {
                    1
                } else {
                    0
                }
            }
            1 => {
                if smoothed_fps < 43.0 {
                    2
                } else if smoothed_fps > 70.0 {
                    0
                } else {
                    1
                }
            }
            _ => {
                if smoothed_fps > 76.0 {
                    0
                } else if smoothed_fps > 58.0 {
                    1
                } else {
                    2
                }
            }
        };
        if next != prev {
            self.active_tier = next;
            self.hold_timer_sec = 0.40;
        }
        self.active_tier
    }
}
#[derive(Clone, Debug)]
pub struct HudCombatSummary {
    pub weapon: WeaponSlot,
    pub player_hp: f32,
    pub wave: u32,
    pub enemies_alive: usize,
    pub kills: u32,
    pub score: u32,
    pub ai_enabled: bool,
    pub hitmarker: bool,
    pub kill_flash: bool,
    pub hurt_flash: f32,
    pub pad_connected: bool,
    pub editor: EditorGpuOverlay,
    pub menu_open: bool,
    pub tk_holding: bool,
    pub chrono_active: bool,
    pub chrono_center: Vec3,
    pub chrono_radius: f32,
    pub chrono_energy: f32,
    pub gaze_distortion: f32,
    pub synergy_flash: bool,
    pub status_banner: String,
    pub is_hub: bool,
    pub fx_row2: Box<[[f32; 4]; MAX_CSG_BRUSHES]>,
    pub astral_tether: Option<(Vec3, Vec3, f32)>,
    pub recording_active: bool,
    pub recording_sec: f32,
    pub boss_hp_frac: f32,
    pub boss_phase: u8,
    pub style_rank_badge: &'static str,
    pub weather_mode: u8,
    pub drs_tier: u8,
}

impl Default for HudCombatSummary {
    fn default() -> Self {
        Self {
            weapon: WeaponSlot::PlasmaRailgun,
            player_hp: 100.0,
            wave: 1,
            enemies_alive: 0,
            kills: 0,
            score: 0,
            ai_enabled: true,
            hitmarker: false,
            kill_flash: false,
            hurt_flash: 0.0,
            pad_connected: false,
            editor: EditorGpuOverlay::default(),
            menu_open: false,
            tk_holding: false,
            chrono_active: false,
            chrono_center: Vec3::ZERO,
            chrono_radius: 12.5,
            chrono_energy: 1.0,
            gaze_distortion: 0.0,
            synergy_flash: false,
            status_banner: String::new(),
            is_hub: false,
            fx_row2: Box::new([[0.0f32; 4]; MAX_CSG_BRUSHES]),
            astral_tether: None,
            recording_active: false,
            recording_sec: 0.0,
            boss_hp_frac: 0.0,
            boss_phase: 0,
            style_rank_badge: "RNK:C",
            weather_mode: 0,
            drs_tier: 0,
        }
    }
}

impl HudCombatSummary {
    pub fn from_combat(c: &CombatArenaState, pad_connected: bool) -> Self {
        Self::from_combat_and_editor(c, pad_connected, EditorGpuOverlay::default())
    }

    pub fn from_combat_and_editor(
        c: &CombatArenaState,
        pad_connected: bool,
        editor: EditorGpuOverlay,
    ) -> Self {
        Self {
            weapon: c.active_weapon,
            player_hp: c.player_hp,
            wave: c.wave,
            enemies_alive: c.enemies.len(),
            kills: c.kills,
            score: c.score,
            ai_enabled: c.ai_enabled,
            hitmarker: c.hitmarker_timer > 0.0,
            kill_flash: c.kill_flash_timer > 0.0,
            hurt_flash: (c.hurt_flash_timer / 0.28).clamp(0.0, 1.0),
            pad_connected,
            editor,
            menu_open: false,
            tk_holding: c.held_tk_slab.is_some(),
            chrono_active: c.chrono_timer > 0.0,
            chrono_center: c.chrono_center,
            chrono_radius: c.chrono_radius,
            chrono_energy: if c.chrono_timer > 0.0 {
                (c.chrono_timer / 5.0).clamp(0.0, 1.0)
            } else {
                c.chrono_energy.clamp(0.0, 1.0)
            },
            gaze_distortion: c.gaze_distortion.clamp(0.0, 1.0),
            synergy_flash: c.synergy_flash_timer > 0.0,
            status_banner: String::new(),
            is_hub: false,
            fx_row2: {
                let mut bx = Box::new([[0.0f32; 4]; MAX_CSG_BRUSHES]);
                c.pack_fx_row2(&mut bx);
                bx
            },
            astral_tether: c.astral_tether_visual,
            recording_active: false,
            recording_sec: 0.0,
            boss_hp_frac: 0.0,
            boss_phase: 0,
            style_rank_badge: "RNK:C",
            weather_mode: 0,
            drs_tier: 0,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct GpuGameUniforms {
    pub header: [[f32; 4]; 12],
    pub hud_chars: [[u32; 4]; 12],
}

impl GpuGameUniforms {
    pub const BYTE_SIZE: usize = 384;

    #[allow(clippy::too_many_arguments)]
    pub fn build(
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        interp_alpha: f32,
        time_sec: f32,
        fps_display: f32,
        glyph_mode: bool,
        bgm_on: bool,
        cursor_locked: bool,
        width: u32,
        height: u32,
    ) -> Self {
        Self::build_with_combat(
            world,
            meshes,
            player,
            cfg,
            &HudCombatSummary::default(),
            interp_alpha,
            time_sec,
            fps_display,
            glyph_mode,
            bgm_on,
            cursor_locked,
            width,
            height,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn build_with_combat(
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        combat_hud: &HudCombatSummary,
        interp_alpha: f32,
        time_sec: f32,
        fps_display: f32,
        glyph_mode: bool,
        bgm_on: bool,
        cursor_locked: bool,
        width: u32,
        height: u32,
    ) -> Self {
        assert_eq!(std::mem::size_of::<Self>(), Self::BYTE_SIZE);
        let w_f = width.max(64) as f32;
        let h_f = height.max(64) as f32;
        let aspect = w_f / h_f;
        let eye = player.interpolated_eye_pos(cfg, interp_alpha);
        let pitch_vis = (player.pitch + player.weapon_recoil * 0.045).clamp(-1.52, 1.52);
        let (fwd, right, up) = player.camera_basis_with_pitch(pitch_vis);
        let zoom = 1.0 / (0.5 * player.dynamic_fov_deg.to_radians()).tan().max(0.2);

        let (_prim, acc, sky) = world.biome.palette_hdr();
        let brush_cnt = world.brushes.len().min(MAX_CSG_BRUSHES) as u32;

        // Volumetric Grapple Tether fires directly from Turyn's Left-Hand Somatic Focus Crystal!
        let (grap_a, grap_b, grap_on) = if let Some((_, core_pt, t_rem)) = combat_hud.astral_tether {
            if t_rem > 0.01 {
                let start = eye - right * 0.24 - up * 0.13 + fwd * 0.56;
                (start, core_pt, 2.0f32)
            } else {
                (Vec3::ZERO, Vec3::ZERO, 0.0f32)
            }
        } else if let Some(anch) = player.grapple_anchor {
            let start = eye - right * 0.24 - up * 0.14 + fwd * 0.56;
            (start, anch, 1.0f32)
        } else {
            (Vec3::ZERO, Vec3::ZERO, 0.0f32)
        };

        let (rail_a, rail_b, rail_alpha) = if let Some(rb) = player.rail_beam {
            (rb.start, rb.end, (rb.timer / 0.22).clamp(0.0, 1.0))
        } else {
            (Vec3::ZERO, Vec3::ZERO, 0.0f32)
        };

        let ed = &combat_hud.editor;
        let visor_solid = glyph_mode || world.visor_solid_bridges;
        let gaze_u7 = ((combat_hud.gaze_distortion * 100.0 + 0.5) as u32).min(100);
        let wpn_u32 = combat_hud.weapon as u32;
        let biome_wpn_code = ((world.biome as u32) & 7)
            | ((wpn_u32 & 3) << 3)
            | (if ed.active { 32u32 } else { 0u32 })
            | ((ed.ghost_kind & 3) << 6)
            | (if visor_solid { 256u32 } else { 0u32 })
            | ((gaze_u7 & 127) << 9)
            | (((wpn_u32 >> 2) & 3) << 16);
        let boss_pct_u7 = if combat_hud.boss_hp_frac > 0.001 {
            ((combat_hud.boss_hp_frac.clamp(0.0, 1.0) * 100.0 + 0.5) as u32).clamp(1, 100)
        } else {
            0u32
        };
        let boss_ph_u2 = (combat_hud.boss_phase as u32) & 3u32;
        let weather_u2 = (combat_hud.weather_mode as u32) & 3u32;
        let drs_u2 = (combat_hud.drs_tier as u32) & 3u32;
        let cross_flags = (if player.grapple_target_valid { 1u32 } else { 0u32 })
            | (if combat_hud.hitmarker { 2u32 } else { 0u32 })
            | (if combat_hud.kill_flash { 4u32 } else { 0u32 })
            | (if ed.active { 8u32 } else { 0u32 })
            | (if combat_hud.menu_open { 16u32 } else { 0u32 })
            | (if combat_hud.tk_holding { 32u32 } else { 0u32 })
            | (if combat_hud.chrono_active { 64u32 } else { 0u32 })
            | (if combat_hud.synergy_flash { 128u32 } else { 0u32 })
            | (if combat_hud.recording_active { 256u32 } else { 0u32 })
            | ((boss_pct_u7 & 127u32) << 9)
            | (boss_ph_u2 << 16)
            | (weather_u2 << 18)
            | (drs_u2 << 20);
        let glyph_hurt_pack = (if glyph_mode { 1.0f32 } else { 0.0f32 })
            + (combat_hud.hurt_flash * 0.45).clamp(0.0, 0.45);
        let chrono_r = if combat_hud.chrono_active && !ed.active {
            combat_hud.chrono_radius.max(1.0)
        } else {
            0.0
        };

        let mut header = [[0.0f32; 4]; 12];
        header[0] = [w_f, h_f, time_sec, aspect];
        header[1] = [eye.x, eye.y, eye.z, zoom];
        header[2] = [fwd.x, fwd.y, fwd.z, biome_wpn_code as f32];
        header[3] = [right.x, right.y, right.z, brush_cnt as f32];
        header[4] = [up.x, up.y, up.z, player.speed_ups()];
        header[5] = [
            combat_hud.chrono_center.x,
            combat_hud.chrono_center.y,
            combat_hud.chrono_center.z,
            chrono_r,
        ];
        header[6] = [acc[0], acc[1], acc[2], cross_flags as f32];
        header[7] = [sky[0], sky[1], sky[2], player.weapon_recoil];
        if ed.active {
            header[8] = [ed.gizmo_pos.x, ed.gizmo_pos.y, ed.gizmo_pos.z, 1.0];
            header[9] = [ed.gizmo_radius, ed.gizmo_yaw, ed.grid_snap, player.bob_phase];
            header[10] = [ed.spawn_pos.x, ed.spawn_pos.y, ed.spawn_pos.z, 1.0];
            header[11] = [ed.spawn_yaw, 0.0, 0.0, glyph_hurt_pack];
        } else {
            header[8] = [grap_a.x, grap_a.y, grap_a.z, grap_on];
            header[9] = [grap_b.x, grap_b.y, grap_b.z, player.bob_phase];
            header[10] = [rail_a.x, rail_a.y, rail_a.z, rail_alpha];
            header[11] = [rail_b.x, rail_b.y, rail_b.z, glyph_hurt_pack];
        }

        let mode_lbl = if glyph_mode { "VISOR" } else { "PBR" };
        let short_arena = match world.biome {
            ArenaBiome::CyberColosseum => "COLOS(F1)",
            ArenaBiome::MoltenForgeVault => "FORGE(F2)",
            ArenaBiome::InfiniteDysonTrenches => "DYSON(F4)",
            ArenaBiome::NavierFallsCity => "NAVIER(N)",
            ArenaBiome::EventInfinityAbyss => "ABYSS(7)",
        };
        let short_tpl: String = meshes
            .active_template_label()
            .split(|c: char| c == '-' || c == '.')
            .next()
            .unwrap_or("OBJ")
            .chars()
            .take(4)
            .collect();
        let wave_lbl = if combat_hud.ai_enabled {
            format!(
                "WV{:02}[AI:{:02}]",
                combat_hud.wave.min(99),
                combat_hud.enemies_alive.min(99)
            )
        } else {
            "PEACE(P)".to_string()
        };
        let pad_lbl = if combat_hud.pad_connected {
            "PAD:ON"
        } else if !cursor_locked {
            "LOCK"
        } else if bgm_on {
            "BGM"
        } else {
            "MUTE"
        };

        let (top_str, bot_str) = if combat_hud.editor.active {
            (
                combat_hud.editor.top_hud_line.clone(),
                combat_hud.editor.bot_hud_line.clone(),
            )
        } else {
            let arena_or_hub = if combat_hud.is_hub {
                "HUB(F7)"
            } else {
                short_arena
            };
            let grav_tag = player.gravity_hud_badge();
            let rec_tag = if combat_hud.recording_active {
                format!(" [REC {:04.1}S]", combat_hud.recording_sec.clamp(0.0, 999.9))
            } else {
                String::new()
            };
            let t_s = if !combat_hud.status_banner.is_empty() {
                let prefix = if combat_hud.recording_active {
                    format!(
                        "TURYN V2.9{}|{}|{:.0}FPS|{}|>> ",
                        rec_tag,
                        arena_or_hub,
                        fps_display.clamp(0.0, 9999.0),
                        combat_hud.style_rank_badge
                    )
                } else {
                    format!(
                        "TURYN V2.9 | {} | {:.0}FPS | {} | >> ",
                        arena_or_hub,
                        fps_display.clamp(0.0, 9999.0),
                        combat_hud.style_rank_badge
                    )
                };
                let avail = 96usize.saturating_sub(prefix.len());
                let clean_ban = fit_hud_banner_words(&combat_hud.status_banner, avail);
                format!("{}{}", prefix, clean_ban)
            } else {
                let _ = short_tpl;
                format!(
                    "TURYN V2.9{}|{}|{:.0}FPS|{}:F3|{}|{}|{}|K:{:02}|OBJ:{:02}|{}",
                    rec_tag,
                    arena_or_hub,
                    fps_display.clamp(0.0, 9999.0),
                    mode_lbl,
                    grav_tag,
                    combat_hud.style_rank_badge,
                    wave_lbl,
                    combat_hud.kills.min(99),
                    meshes.instances.len().min(99),
                    pad_lbl
                )
            };
            let tk_str = if combat_hud.tk_holding { "SLAB" } else { "RIP" };
            let chr_str = if combat_hud.chrono_active {
                "DOME!"
            } else {
                "TIME"
            };
            let hint_str = if combat_hud.pad_connected {
                format!("LB:{} X:{} DPL:GRV LT:GRP", tk_str, chr_str)
            } else {
                format!("X:{} T:{} Z:GRV F7:HUB", tk_str, chr_str)
            };
            let csg_badge = if world.write_cursor > MAX_CSG_BRUSHES && (brush_cnt as usize) == MAX_CSG_BRUSHES {
                format!("CSG 256+{:03}", (world.write_cursor - MAX_CSG_BRUSHES).min(999))
            } else {
                format!("CSG {:03}/256", brush_cnt)
            };
            let b_s = format!(
                "HP {:03.0} | {} | SPD {:03.0}[PK {:03.0}] | CHR {:03.0}% | {} | {}",
                combat_hud.player_hp.clamp(0.0, 999.0),
                combat_hud.weapon.hud_tag(),
                player.speed_ups().min(999.0),
                player.peak_speed_ups.min(9999.0),
                (combat_hud.chrono_energy * 100.0).clamp(0.0, 100.0),
                csg_badge,
                hint_str
            );
            (t_s, b_s)
        };

        let mut raw_chars = [b' '; 192];
        for (i, b) in top_str.bytes().take(96).enumerate() {
            raw_chars[i] = b;
        }
        for (i, b) in bot_str.bytes().take(96).enumerate() {
            raw_chars[96 + i] = b;
        }

        let mut hud_chars = [[0u32; 4]; 12];
        for blk in 0..12usize {
            for lane in 0..4usize {
                let base = (blk * 4 + lane) * 4;
                hud_chars[blk][lane] = (raw_chars[base] as u32)
                    | ((raw_chars[base + 1] as u32) << 8)
                    | ((raw_chars[base + 2] as u32) << 16)
                    | ((raw_chars[base + 3] as u32) << 24);
            }
        }

        Self { header, hud_chars }
    }

    /// Reconstructs Turyn's exact dual-hand viewmodel pose from the GPU uniform block so
    /// D3D11 Pass-0B and CPU headless Pass-0B are 100% pose-identical.
    pub fn extract_viewmodel_pose(&self) -> Option<ViewmodelPoseParams> {
        let code_bw = (self.header[2][3] + 0.5) as u32;
        if (code_bw & 32) != 0 {
            return None; // Stowed in Tab 3D Forge World Editor!
        }
        let wpn_idx = (((code_bw >> 3) & 3) | (((code_bw >> 16) & 3) << 2)) as usize;
        let cflags = (self.header[6][3] + 0.5) as u32;
        Some(ViewmodelPoseParams {
            weapon: WeaponSlot::from_index(wpn_idx),
            eye_pos: Vec3::new(self.header[1][0], self.header[1][1], self.header[1][2]),
            cam_fwd: Vec3::new(self.header[2][0], self.header[2][1], self.header[2][2]),
            cam_right: Vec3::new(self.header[3][0], self.header[3][1], self.header[3][2]),
            cam_up: Vec3::new(self.header[4][0], self.header[4][1], self.header[4][2]),
            time_sec: self.header[0][2],
            bob_phase: self.header[9][3],
            speed_ups: self.header[4][3],
            weapon_recoil: self.header[7][3],
            grapple_active: self.header[8][3] > 0.5,
            csg_flash: if wpn_idx == 2 {
                self.header[7][3]
            } else {
                0.0
            },
            tk_holding_slab: (cflags & 32) != 0,
            chrono_active: (cflags & 64) != 0,
        })
    }
}

/// Fits a dynamic HUD status callout cleanly within `max_chars` columns on a whole-word boundary
/// (replacing unsupported `@`/`*` glyphs so 96-col top HUD bars never clip mid-word!).
pub fn fit_hud_banner_words(raw: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut cleaned = String::with_capacity(raw.len());
    for ch in raw.chars() {
        let up = ch.to_ascii_uppercase();
        match up {
            '@' => cleaned.push_str("AT"),
            '*' => cleaned.push('+'),
            _ => cleaned.push(up),
        }
    }
    let trimmed = cleaned.trim();
    if trimmed.len() <= max_chars {
        return trimmed.to_string();
    }
    let slice = &trimmed[..max_chars];
    let mut candidate = if let Some(sp) = slice.rfind(|c: char| c == ' ' || c == '|' || c == '/') {
        if sp >= max_chars.saturating_sub(16) && sp > 6 {
            slice[..sp].trim_end_matches(|c: char| c == ' ' || c == '|' || c == '/')
        } else {
            slice.trim_end()
        }
    } else {
        slice.trim_end()
    };
    // Milestone v2.5 HUD Polish (REC #020/#022 fix): strip trailing unclosed '(' or '[' clauses!
    let open_p = candidate.bytes().filter(|&b| b == b'(').count();
    let close_p = candidate.bytes().filter(|&b| b == b')').count();
    if open_p > close_p {
        if let Some(lp) = candidate.rfind('(') {
            if lp > 4 {
                candidate = candidate[..lp].trim_end_matches(|c: char| c == ' ' || c == '|' || c == '/' || c == '-');
            }
        }
    }
    let open_b = candidate.bytes().filter(|&b| b == b'[').count();
    let close_b = candidate.bytes().filter(|&b| b == b']').count();
    if open_b > close_b {
        if let Some(lb) = candidate.rfind('[') {
            if lb > 4 {
                candidate = candidate[..lb].trim_end_matches(|c: char| c == ' ' || c == '|' || c == '/' || c == '-');
            }
        }
    }
    candidate.to_string()
}

// =============================================================================
// Shared HLSL GGX + Thin-Film Iridescent + Animated Ocular BRDF Snippet
// =============================================================================

const HLSL_TURYN_PBR_BRDF: &str = r#"
float3 shade_turyn_pbr(
    uint layer_id,
    float4 alb_h,
    float3 world_n,
    float4 orm_e,
    float3 view_dir,
    float3 sun_dir,
    float shadow,
    float extra_ao,
    float ts,
    float3 world_pos,
    float3 accent_hdr
) {
    float3 n = normalize(world_n);
    float3 v = normalize(view_dir);
    float3 h = normalize(sun_dir + v);

    float ndl = max(dot(n, sun_dir), 0.0);
    float ndv = clamp(abs(dot(n, v)), 0.001, 1.0);
    float ndh = max(dot(n, h), 0.0);

    float3 base_alb = alb_h.rgb;
    float height_v  = alb_h.a;
    float ao        = orm_e.r;
    float rough     = clamp(orm_e.g, 0.04, 1.0);
    float metal     = orm_e.b;
    float emis_mask = orm_e.a;

    // Layer 12: Thin-Film Oil-Slick Spectral Iridescence (Blacksite-7 Cognitive Hazard!)
    if (layer_id == 12u) {
        float phase = (1.0 - ndv) * 8.5 + height_v * 3.5 + ts * 0.9;
        float3 iri = float3(
            0.52 + 0.45 * cos(phase),
            0.48 + 0.45 * cos(phase + 2.094),
            0.58 + 0.42 * cos(phase + 4.188)
        );
        base_alb = base_alb * 0.35 + iri * float3(0.72, 0.68, 0.80);
    }

    float a = max(rough * rough, 0.002);
    float a2 = a * a;
    float denom = ndh * ndh * (a2 - 1.0) + 1.0;
    float d_ggx = a2 / max(3.14159265 * denom * denom, 1e-5);

    float3 f0 = lerp(float3(0.04, 0.04, 0.04), base_alb, metal);
    float fk = pow(1.0 - ndv, 5.0);
    float3 fres = f0 + (1.0 - f0) * fk;

    float k_g = ((rough + 1.0) * (rough + 1.0)) * 0.125;
    float g1_l = ndl / max(ndl * (1.0 - k_g) + k_g, 1e-4);
    float g1_v = ndv / max(ndv * (1.0 - k_g) + k_g, 1e-4);
    float spec_vis = min((d_ggx * g1_l * g1_v) / max(4.0 * max(ndl, 0.05) * ndv, 1e-4), 6.0);

    float kd = (1.0 - metal) * 0.96;
    float ao_all = clamp(ao * extra_ao, 0.12, 1.0);

    float pulse = 0.82 + 0.18 * sin(ts * 4.2 + world_pos.x * 1.3 + world_pos.y * 1.7);
    float3 emis_col = accent_hdr * 0.65;
    if (layer_id == 5u)       emis_col = float3(0.22, 1.48, 1.85);
    else if (layer_id == 6u)  emis_col = float3(2.35, 1.18, 0.14);
    else if (layer_id == 10u) emis_col = float3(0.35, 1.65, 1.95);
    else if (layer_id == 11u) emis_col = float3(0.28, 2.15, 0.92);
    else if (layer_id == 13u) emis_col = float3(1.55, 0.42, 2.35);
    else if (layer_id == 14u) emis_col = float3(2.25, 0.36, 0.24);
    else if (layer_id == 15u) emis_col = accent_hdr * 1.20;

    float3 sun_rgb = float3(1.32, 1.25, 1.16);
    float3 amb_sky = float3(0.20, 0.24, 0.30);
    float3 direct  = (base_alb * kd + fres * spec_vis) * sun_rgb * (ndl * shadow);
    float3 ambient = (base_alb * (0.28 + 0.22 * n.y) * amb_sky
                    + fres * amb_sky * (1.0 - rough * 0.7) * 0.45) * (ao_all * 1.35);
    float3 emis    = emis_col * (emis_mask * 1.65 * pulse);
    return direct + ambient + emis;
}
"#;

pub fn build_game_obj_vs_hlsl() -> String {
    r#"
cbuffer GameCB : register(b0) {
    float4 H[12];
    uint4  HudC[12];
};

cbuffer PassCB : register(b1) {
    uint4 PassP; // x = base_vertex_offset, y = is_viewmodel_pass (0 or 1), z = static_vert_split, w = 0
};

Texture2D<float4> VtxStaticTex : register(t0);
Texture2D<float4> VtxDynTex    : register(t1);

struct VSOut {
    float4 clip_pos  : SV_Position;
    float3 world_pos : TEXCOORD0;
    float3 world_nrm : TEXCOORD1;
    float3 world_tan : TEXCOORD2;
    float4 uv_mat    : TEXCOORD3; // xy = uv, z = packed_mat_raw, w = is_viewmodel (0 or 1)
};

VSOut VSMain(uint vid : SV_VertexID) {
    uint abs_vid = vid + PassP.x;
    uint sbase_u = vid * 3u + PassP.x * 3u;
    float4 t0, t1, t2;
    if (abs_vid < PassP.z) {
        int sbase = (int)sbase_u;
        t0 = VtxStaticTex.Load(int3(sbase & 2047, sbase >> 11, 0));
        t1 = VtxStaticTex.Load(int3((sbase + 1) & 2047, (sbase + 1) >> 11, 0));
        t2 = VtxStaticTex.Load(int3((sbase + 2) & 2047, (sbase + 2) >> 11, 0));
    } else {
        int dbase = (int)((abs_vid - PassP.z) * 3u);
        t0 = VtxDynTex.Load(int3(dbase & 2047, dbase >> 11, 0));
        t1 = VtxDynTex.Load(int3((dbase + 1) & 2047, (dbase + 1) >> 11, 0));
        t2 = VtxDynTex.Load(int3((dbase + 2) & 2047, (dbase + 2) >> 11, 0));
    }

    float raw_m = t0.w;
    float abs_m = max(abs(raw_m) - 1.0, 0.0);
    uint m_code = (uint)floor(abs_m + 1e-4);
    bool is_vm = (PassP.y != 0u) || ((m_code & 32u) != 0u);

    float3 ro = H[1].xyz;
    float zoom = is_vm ? 1.22 : H[1].w;
    float aspect = max(H[0].w, 0.1);
    float3 fwd = H[2].xyz;
    float3 right = H[3].xyz;
    float3 up = H[4].xyz;

    float3 rel = t0.xyz - ro;
    float cx = dot(rel, right);
    float cy = dot(rel, up);
    float cz = dot(rel, fwd);

    float z_near = is_vm ? 0.035 : 0.16;
    float z_far  = is_vm ? 2.45  : 210.0;

    VSOut o;
    o.clip_pos = float4(
        cx * (zoom / aspect),
        cy * zoom,
        (cz - z_near) * (z_far / (z_far - z_near)),
        cz
    );
    o.world_pos = t0.xyz;
    o.world_nrm = t1.xyz;
    o.world_tan = t2.xyz;
    o.uv_mat    = float4(t1.w, t2.w, raw_m, is_vm ? 1.0 : 0.0);
    return o;
}
"#
    .to_string()
}

pub fn build_game_obj_ps_hlsl() -> String {
    let mut s = String::with_capacity(8192);
    s.push_str(
        r#"
cbuffer GameCB : register(b0) {
    float4 H[12];
    uint4  HudC[12];
};

Texture2DArray<float4> PbrAlbedo : register(t0);
Texture2DArray<float4> PbrNormal : register(t1);
Texture2DArray<float4> PbrOrm    : register(t2);
SamplerState           PbrSamp   : register(s0);

struct PSIn {
    float4 clip_pos  : SV_Position;
    float3 world_pos : TEXCOORD0;
    float3 world_nrm : TEXCOORD1;
    float3 world_tan : TEXCOORD2;
    float4 uv_mat    : TEXCOORD3;
};
"#,
    );
    s.push_str(HLSL_TURYN_PBR_BRDF);
    s.push_str(
        r#"
float4 PSMain(PSIn inp) : SV_Target0 {
    float3 ro = H[1].xyz;
    float ts  = H[0].z;
    float3 acc = H[6].xyz;

    float3 to_p = inp.world_pos - ro;
    float mesh_t = length(to_p);
    float3 rd = to_p / max(mesh_t, 1e-4);

    float raw_m = inp.uv_mat.z;
    float tan_sign = (raw_m < 0.0) ? -1.0 : 1.0;
    float abs_m = max(abs(raw_m) - 1.0, 0.0);
    uint m_code = (uint)floor(abs_m + 1e-4);
    uint layer_id = m_code & 15u;
    bool is_vm = (inp.uv_mat.w > 0.5);
    float hue = frac(abs_m);

    float3 raw_n = inp.world_nrm;
    float3 n_geom = (dot(raw_n, raw_n) > 1e-8) ? normalize(raw_n) : float3(0.0, 1.0, 0.0);
    if (!is_vm && dot(n_geom, rd) > 0.0) n_geom = -n_geom;
    float3 t_proj = inp.world_tan - n_geom * dot(n_geom, inp.world_tan);
    float3 fb_ax  = (abs(n_geom.y) < 0.92) ? float3(0.0, 1.0, 0.0) : float3(1.0, 0.0, 0.0);
    float3 t_geom = (dot(t_proj, t_proj) > 1e-8) ? normalize(t_proj) : normalize(cross(fb_ax, n_geom));
    float3 b_geom = cross(n_geom, t_geom) * tan_sign;

    float2 uv = inp.uv_mat.xy;
    // Layer 06 (Sentient Amber Ocular Array): Subtle UV gaze shift so monolith/drone eyes watch Turyn!
    if (layer_id == 6u && !is_vm) {
        float2 gaze = float2(dot(-rd, t_geom), dot(-rd, b_geom)) * 0.065;
        uv += gaze;
    }

    float3 uvw = float3(uv, (float)layer_id);
    float4 alb_h = PbrAlbedo.Sample(PbrSamp, uvw);
    float4 nrm_t = PbrNormal.Sample(PbrSamp, uvw);
    float4 orm_e = PbrOrm.Sample(PbrSamp, uvw);

    float3 raw_tn = nrm_t.xyz * 2.0 - 1.0;
    float3 tn = (dot(raw_tn, raw_tn) > 1e-6) ? normalize(raw_tn) : float3(0.0, 0.0, 1.0);
    float3 nw_raw = t_geom * tn.x + b_geom * tn.y + n_geom * tn.z;
    float3 n_world = (dot(nw_raw, nw_raw) > 1e-6) ? normalize(nw_raw) : n_geom;

    // Subtle enemy hurt-flash tint when hue > 0.88
    if (!is_vm && hue > 0.88) {
        alb_h.rgb = lerp(alb_h.rgb, float3(1.0, 0.30, 0.25), 0.55);
        orm_e.a = max(orm_e.a, 0.45);
    }

    float3 sun_dir = normalize(float3(0.48, 0.76, -0.42));
    float3 hdr = shade_turyn_pbr(
        layer_id,
        alb_h,
        n_world,
        orm_e,
        -rd,
        sun_dir,
        1.0,
        1.0,
        ts,
        inp.world_pos,
        acc
    );
    if (!is_vm) {
        // Milestone v1.6 World .OBJ Enemy Silhouette Rim-Backlight & Bone/Sinew Subsurface Scatter!
        float fres_rim = pow(1.0 - saturate(abs(dot(n_world, -rd))), 2.6);
        float3 rim_tint = (layer_id == 9u)  ? float3(0.55, 0.46, 0.34)
                        : (layer_id == 10u) ? float3(0.28, 0.85, 0.96)
                        : (layer_id == 12u || layer_id == 13u) ? float3(0.68, 0.42, 0.96)
                        : (acc * 0.34 + float3(0.22, 0.30, 0.38));
        hdr += rim_tint * (fres_rim * (1.10 - orm_e.g * 0.45));
        if (layer_id == 9u || layer_id == 10u) {
            float wrap_sss = saturate((dot(n_world, sun_dir) + 0.55) / 1.55);
            float3 sss_col = (layer_id == 9u) ? float3(0.22, 0.16, 0.10) : float3(0.32, 0.08, 0.18);
            hdr += alb_h.rgb * sss_col * (wrap_sss * 0.85);
        }
    }
    if (is_vm) {
        float3 cam_fwd = H[2].xyz;
        float3 cam_r   = H[3].xyz;
        float3 cam_u   = H[4].xyz;
        float3 vm_key  = normalize(-cam_fwd * 0.52 - cam_r * 0.34 + cam_u * 0.78);
        float3 vm_rim  = normalize(cam_fwd * 0.35 + cam_r * 0.65 + cam_u * 0.67);
        float k_ndl    = max(dot(n_world, vm_key), 0.0);
        float r_ndl    = pow(1.0 - saturate(abs(dot(n_world, -rd))), 2.4) * max(dot(n_world, vm_rim), 0.25);
        hdr += alb_h.rgb * (0.34 * k_ndl)
             + (acc * 0.28 + float3(0.18, 0.22, 0.28)) * (r_ndl * (1.15 - orm_e.g * 0.55));
    }

    // Pass-0B Foreground Viewmodels write `w = 0.04` (< 0.08 SDF start) so Pass-1 skips all 64 SDF steps!
    float out_t = is_vm ? 0.04 : mesh_t;
    return float4(hdr, out_t);
}
"#,
    );
    s
}

/// Pass-1 `cs_5_0` HLSL with **`groupshared ActiveMask[8]` `firstbitlow` 16x16 Tile-Cone 256-CSG Culling** +
/// **16-Layer Triplanar `SampleLevel` PBR** + **Layer-11 CSG Reality-Bleed** + Pause Modal!
pub fn build_game_hdr_hlsl() -> String {
    let mut s = String::with_capacity(38_000);
    s.push_str(
        r#"
cbuffer GameCB : register(b0) {
    float4 H[12];
    uint4  HudC[12];
};

Texture2D<float4> MeshGbuf : register(t0);
Texture2D<float4> CsgTex   : register(t1);
Texture2D<float4> MenuTex  : register(t2);
Texture2DArray<float4> PbrAlbedo : register(t3);
Texture2DArray<float4> PbrNormal : register(t4);
Texture2DArray<float4> PbrOrm    : register(t5);
SamplerState           PbrSamp   : register(s0);
RWTexture2D<unorm float4> OutTex : register(u0);

groupshared float4 AllCsg[256];
groupshared uint   BandMask[32];
groupshared uint   BandAnyMask;
groupshared uint   BandHasAdd;
groupshared uint   BandMaxSubR_mm[4];
groupshared uint   TileAddMask[8];
groupshared uint   TileAnyAdd;
groupshared uint   TileAddBoundsU[6];
groupshared uint   TileCsgTotal;
groupshared float4 PortalMeta;
groupshared float4 SharedPortals[72];
groupshared float4 SharedGrav[24];
groupshared float4 SharedFxRow[256];
groupshared uint   ActivePartMask[2];
groupshared float4 DrsHdrTile[256];

float fast_exp_neg(float x) {
    float c = max(x, 0.0);
    float d = 1.0 + c * 0.25 + c * c * 0.03125;
    float d2 = d * d;
    return 1.0 / (d2 * d2);
}

float sd_capsule(float3 p, float3 a, float3 b, float r) {
    float3 pa = p - a, ba = b - a;
    float h = saturate(dot(pa, ba) / max(dot(ba, ba), 1e-6));
    return length(pa - ba * h) - r;
}
"#,
    );
    s.push_str(HLSL_SDF_CSG_WORLD);
    s.push_str(HLSL_TURYN_PBR_BRDF);
    s.push_str(
        r#"
uint csg_depth_band(float rp) {
    return (rp < 16.0) ? 0u : ((rp < 38.0) ? 1u : ((rp < 78.0) ? 2u : 3u));
}

// Milestone v2.7.1 Reidemeister Type II AST-Deduplicated CSG Operators:
// Separates pure CSG brush delta loops from the 5-biome `eval_base_arena` AST so Microsoft FXC
// (`d3dcompiler_47.dll`) and NVIDIA `nvwgf2umx.dll` (`CreateComputeShader`) inline `eval_base_arena`
// only 5 times across `CSMain` instead of 25 times (>60% DXBC/SPIR-V shrink, L1 I-Cache turbo!).
float2 eval_base_dm_with_bridge(float3 p, uint code_bw) {
    uint biome = code_bw & 7u;
    float2 dm = eval_base_arena(p, biome);
    if ((code_bw & 256u) != 0u) {
        float dp_br = eval_phantom_escher_bridge(p, biome);
        if (dp_br < dm.x) {
            dm = float2(dp_br, 8.0);
        }
    }
    return dm;
}

float eval_base_only_x(float3 p, uint code_bw) {
    uint biome = code_bw & 7u;
    float d = eval_base_arena(p, biome).x;
    if ((code_bw & 256u) != 0u) {
        d = min(d, eval_phantom_escher_bridge(p, biome));
    }
    return d;
}

float2 apply_single_csg_dm(float3 p, float4 b, float2 dm) {
    float rad_abs = abs(b.w);
    float3 dp = abs(p - b.xyz);
    float max_c = max(dp.x, max(dp.y, dp.z));
    if (b.w < -0.01) {
        if (max_c - rad_abs <= (-dm.x) + 0.16) {
            float db = length(p - b.xyz) - rad_abs;
            if (dm.x + db < 0.15) {
                float carved = smax_sub(dm.x, db, 0.14);
                if (abs(carved - dm.x) > 0.004 && abs(db) < 0.34) dm.y = 4.0;
                dm.x = carved;
            }
        }
    } else if (b.w > 0.01) {
        if (max_c - rad_abs - 0.06 < dm.x) {
            float db = sd_box3(p - b.xyz, float3(rad_abs, rad_abs, rad_abs)) - 0.05;
            if (db < dm.x) {
                dm.x = smin_poly(dm.x, db, 0.08);
                dm.y = 5.0;
            }
        }
    }
    return dm;
}

float apply_single_csg_x(float3 p, float4 b, float d) {
    float rad_abs = abs(b.w);
    if (b.w < -0.01) {
        float3 dp = abs(p - b.xyz);
        if (max(dp.x, max(dp.y, dp.z)) - rad_abs <= (-d) + 0.16) {
            float db = length(p - b.xyz) - rad_abs;
            if (d + db < 0.15) d = smax_sub(d, db, 0.14);
        }
    } else if (b.w > 0.01) {
        float db = sd_box3(p - b.xyz, float3(rad_abs, rad_abs, rad_abs)) - 0.05;
        if (db < d) d = smin_poly(d, db, 0.08);
    }
    return d;
}

// Milestone v2.9.0/v2.9.1 Zero-Poisoning `TileAddMask[8]` + Quantized `O(1)` `TileAddBoundsU[6]` Guard:
// Tests the tile's conservative quantized `AddBox` union AABB in 6 scalar ALU ops (`0` inner loops, `0` `AllCsg` loads!)
// so `AddBox` plinths never poison `BandHasAdd` and never inline `8x32` bit-scan loops 7x across raymarch/shadow steps!
bool any_tile_add_reaches(float3 p, float d) {
    if (TileAnyAdd == 0u) return false;
    float3 bmin = float3((float)TileAddBoundsU[0], (float)TileAddBoundsU[1], (float)TileAddBoundsU[2]) * 0.001 - 2048.0;
    float3 bmax = float3((float)TileAddBoundsU[3], (float)TileAddBoundsU[4], (float)TileAddBoundsU[5]) * 0.001 - 2048.0;
    float3 dp = max(bmin - p, p - bmax);
    return max(dp.x, max(dp.y, dp.z)) < d;
}

float2 apply_tile_csg_dm(float3 p, float rp, float2 dm, bool march_conservative) {
    uint band = csg_depth_band(rp);
    uint b_bit = 1u << band;
    if ((BandAnyMask & b_bit) == 0u) {
        return dm;
    }
    float skip_thr = march_conservative ? 0.24 : ((float)BandMaxSubR_mm[band] * 0.001 + 0.16);
    if (dm.x > skip_thr) {
        if ((BandHasAdd & b_bit) == 0u) return dm;
        if (!any_tile_add_reaches(p, dm.x)) return dm;
    }
    uint band_base = band << 3u;
    [loop]
    for (uint w_idx = 0u; w_idx < 8u; ++w_idx) {
        uint m = BandMask[band_base + w_idx];
        uint base = w_idx << 5u;
        [loop]
        while (m != 0u) {
            uint bit = firstbitlow(m);
            m &= (m - 1u);
            dm = apply_single_csg_dm(p, AllCsg[base + bit], dm);
        }
    }
    return dm;
}

float apply_tile_csg_x(float3 p, float rp, float d) {
    uint band = csg_depth_band(rp);
    uint b_bit = 1u << band;
    if ((BandAnyMask & b_bit) == 0u) {
        return d;
    }
    float skip_thr_x = (float)BandMaxSubR_mm[band] * 0.001 + 0.16;
    if (d > skip_thr_x && (((BandHasAdd & b_bit) == 0u) || !any_tile_add_reaches(p, d))) {
        return d;
    }
    uint band_base = band << 3u;
    [loop]
    for (uint w_idx = 0u; w_idx < 8u; ++w_idx) {
        uint m = BandMask[band_base + w_idx];
        uint base = w_idx << 5u;
        [loop]
        while (m != 0u) {
            uint bit = firstbitlow(m);
            m &= (m - 1u);
            d = apply_single_csg_x(p, AllCsg[base + bit], d);
        }
    }
    return d;
}

float2 apply_unmasked_csg_dm(float3 p, uint n_csg, float2 dm) {
    [loop]
    for (uint idx = 0u; idx < n_csg; ++idx) {
        dm = apply_single_csg_dm(p, AllCsg[idx], dm);
    }
    return dm;
}

float apply_unmasked_csg_x(float3 p, uint n_csg, float d) {
    [loop]
    for (uint idx = 0u; idx < n_csg; ++idx) {
        d = apply_single_csg_x(p, AllCsg[idx], d);
    }
    return d;
}

float2 apply_pack16_csg_dm(float3 p, uint n_ray, uint4 ray_pack16, float2 dm) {
    [loop]
    for (uint li = 0u; li < n_ray; ++li) {
        uint word = (li < 8u)
            ? ((li < 4u) ? ray_pack16.x : ray_pack16.y)
            : ((li < 12u) ? ray_pack16.z : ray_pack16.w);
        uint b_id = (word >> ((li & 3u) * 8u)) & 0xFFu;
        dm = apply_single_csg_dm(p, AllCsg[b_id], dm);
    }
    return dm;
}

float apply_pack16_csg_x(float3 p, uint n_local, uint4 pack16, float d) {
    [loop]
    for (uint li = 0u; li < n_local; ++li) {
        uint word = (li < 8u)
            ? ((li < 4u) ? pack16.x : pack16.y)
            : ((li < 12u) ? pack16.z : pack16.w);
        uint b_id = (word >> ((li & 3u) * 8u)) & 0xFFu;
        d = apply_single_csg_x(p, AllCsg[b_id], d);
    }
    return d;
}

float2 eval_tile_sdf_at(float3 p, float rp) {
    uint code_bw = (uint)(H[2].w + 0.5);
    float2 dm = eval_base_dm_with_bridge(p, code_bw);
    return apply_tile_csg_dm(p, rp, dm, false);
}

float2 eval_tile_sdf(float3 p) {
    return eval_tile_sdf_at(p, length(p - H[1].xyz));
}

float2 eval_tile_sdf_march(float3 p, float rp) {
    uint band = csg_depth_band(rp);
    uint b_bit = 1u << band;
    uint code_bw = (uint)(H[2].w + 0.5);
    float2 dm = eval_base_dm_with_bridge(p, code_bw);
    if ((BandAnyMask & b_bit) == 0u) {
        return dm;
    }
    if (dm.x > 0.24 && (((BandHasAdd & b_bit) == 0u) || !any_tile_add_reaches(p, dm.x))) {
        return dm;
    }
    return apply_tile_csg_dm(p, rp, dm, true);
}

// Legacy v2.4-v2.6 `uint2` (`pack8`) entrypoints retained outside `CSMain` for suite contract checks:
uint build_ray_csg_pack8(
    float3 ro,
    float3 rd,
    float max_t,
    out uint2 pack8,
    out bool has_add,
    out bool overflowed
) {
    pack8 = uint2(0u, 0u);
    has_add = false;
    overflowed = false;
    if (BandAnyMask == 0u) return 0u;
    uint cnt = 0u;
    [loop]
    for (uint w_idx = 0u; w_idx < 8u; ++w_idx) {
        uint m = BandMask[w_idx] | BandMask[8u + w_idx] | BandMask[16u + w_idx] | BandMask[24u + w_idx];
        uint base = w_idx << 5u;
        [loop]
        while (m != 0u) {
            uint bit = firstbitlow(m);
            m &= (m - 1u);
            uint b_id = base + bit;
            float4 b = AllCsg[b_id];
            float rad_abs = abs(b.w);
            float r_eff = (b.w > 0.01) ? (rad_abs * 1.733 + 0.56) : (rad_abs + 0.54);
            float3 vb = b.xyz - ro;
            float tp = dot(vb, rd);
            if (tp > -r_eff && tp < max_t + r_eff) {
                float3 dvec = vb - rd * clamp(tp, 0.0, max_t);
                if (dot(dvec, dvec) <= r_eff * r_eff) {
                    if (b.w > 0.01) has_add = true;
                    if (cnt < 4u) { pack8.x |= (b_id & 0xFFu) << (cnt * 8u); cnt += 1u; }
                    else if (cnt < 8u) { pack8.y |= (b_id & 0xFFu) << ((cnt - 4u) * 8u); cnt += 1u; }
                    else { overflowed = true; has_add = true; return 8u; }
                }
            }
        }
    }
    return cnt;
}

float2 eval_ray_pack8_sdf_march(
    float3 p, float rp, uint code_bw, uint n_ray, uint2 ray_pack8, bool ray_has_add, bool ray_ovf
) {
    float2 dm = eval_base_dm_with_bridge(p, code_bw);
    if (ray_ovf) return apply_tile_csg_dm(p, rp, dm, true);
    if (n_ray == 0u || (!ray_has_add && dm.x > 0.24)) return dm;
    return apply_pack16_csg_dm(p, n_ray, uint4(ray_pack8.x, ray_pack8.y, 0u, 0u), dm);
}

// Milestone v2.9.0 Zero-Spill Near-First Depth-Band `uint4` (`16`-Brush) Ray-Cylinder CSG Registers:
// Scans `Band 0 [0..16m] -> Band 1 [16..38m] -> Band 2 [38..78m] -> Band 3 [78m+]` via bitwise-complement
// deduplication (`BandMask[8+w] & ~BandMask[w]`, zero local arrays, zero `dcl_indexableTemp` spills!)
// so ring-wrapped 50m..85m plaza craters in low slot IDs never overflow `pack16` ahead of 2.0m near-camera spheres!
uint build_ray_csg_pack16(
    float3 ro,
    float3 rd,
    float max_t,
    out uint4 pack16,
    out bool has_add,
    out bool overflowed,
    out float valid_t_limit
) {
    pack16 = uint4(0u, 0u, 0u, 0u);
    has_add = false;
    overflowed = false;
    valid_t_limit = max_t;
    if (BandAnyMask == 0u) return 0u;
    uint cnt = 0u;
    bool had_extra = false;
    bool fast_single_pass = (TileCsgTotal <= 16u);
    uint max_bands = fast_single_pass ? 1u : 4u;
    [loop]
    for (uint band = 0u; band < max_bands; ++band) {
        float band_min_r = (band == 0u) ? 0.0 : ((band == 1u) ? 16.0 : ((band == 2u) ? 38.0 : 78.0));
        if (band_min_r > valid_t_limit) break;
        if (!fast_single_pass && ((BandAnyMask & (1u << band)) == 0u)) continue;
        [loop]
        for (uint w_idx = 0u; w_idx < 8u; ++w_idx) {
            uint m0 = BandMask[w_idx];
            uint m1 = BandMask[8u + w_idx];
            uint m2 = BandMask[16u + w_idx];
            uint m3 = BandMask[24u + w_idx];
            uint m = fast_single_pass ? (m0 | m1 | m2 | m3)
                   : ((band == 0u) ? m0
                   : ((band == 1u) ? (m1 & ~m0)
                   : ((band == 2u) ? (m2 & ~(m0 | m1))
                                   : (m3 & ~(m0 | m1 | m2)))));
            uint base = w_idx << 5u;
            [loop]
            while (m != 0u) {
                uint bit = firstbitlow(m);
                m &= (m - 1u);
                uint b_id = base + bit;
                float4 b = AllCsg[b_id];
                float rad_abs = abs(b.w);
                float r_eff = (b.w > 0.01) ? (rad_abs * 1.733 + 0.56) : (rad_abs + 0.54);
                float3 vb = b.xyz - ro;
                float tp = dot(vb, rd);
                if (tp > -r_eff && tp < valid_t_limit + r_eff) {
                    float tcl = clamp(tp, 0.0, max_t);
                    float3 dvec = vb - rd * tcl;
                    if (dot(dvec, dvec) <= r_eff * r_eff) {
                        if (cnt < 16u) {
                            if (b.w > 0.01) has_add = true;
                            uint byte_v = (b_id & 0xFFu) << ((cnt & 3u) * 8u);
                            if (cnt < 4u) {
                                pack16.x |= byte_v;
                            } else if (cnt < 8u) {
                                pack16.y |= byte_v;
                            } else if (cnt < 12u) {
                                pack16.z |= byte_v;
                            } else {
                                pack16.w |= byte_v;
                            }
                            cnt += 1u;
                        } else {
                            had_extra = true;
                            float t_enter = max(0.0, tp - r_eff);
                            if (t_enter < valid_t_limit) {
                                valid_t_limit = t_enter;
                                if (valid_t_limit <= 0.08) {
                                    overflowed = true;
                                    has_add = true;
                                    valid_t_limit = 0.0;
                                    return 16u;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    overflowed = (had_extra && valid_t_limit <= 0.08);
    return cnt;
}

float2 apply_ray_pack16_march_dm(
    float3 p,
    float rp,
    uint n_ray,
    uint4 ray_pack16,
    bool ray_has_add,
    bool ray_ovf,
    float valid_t_limit,
    float2 dm
) {
    float2 out_dm = dm;
    if (ray_ovf || rp > valid_t_limit) {
        out_dm = apply_tile_csg_dm(p, rp, dm, true);
    } else if (n_ray != 0u && (ray_has_add || dm.x <= 0.24)) {
        out_dm = apply_pack16_csg_dm(p, n_ray, ray_pack16, dm);
    }
    return out_dm;
}

float2 eval_ray_pack16_sdf_march(
    float3 p,
    float rp,
    uint code_bw,
    uint n_ray,
    uint4 ray_pack16,
    bool ray_has_add,
    bool ray_ovf,
    float valid_t_limit
) {
    float2 dm = eval_base_dm_with_bridge(p, code_bw);
    return apply_ray_pack16_march_dm(p, rp, n_ray, ray_pack16, ray_has_add, ray_ovf, valid_t_limit, dm);
}

float2 eval_full_sdf_unmasked(float3 p, uint n_csg) {
    uint code_bw = (uint)(H[2].w + 0.5);
    float2 dm = eval_base_dm_with_bridge(p, code_bw);
    return apply_unmasked_csg_dm(p, n_csg, dm);
}

float3 estimate_normal_unmasked(float3 p, uint n_csg) {
    uint code_bw = (uint)(H[2].w + 0.5);
    float3 acc = float3(0.0, 0.0, 0.0);
    [loop]
    for (uint k = 0u; k < 4u; ++k) {
        float3 kv = float3(
            ((k == 0u || k == 3u) ? 1.0 : -1.0),
            ((k >= 2u) ? 1.0 : -1.0),
            ((k == 1u || k == 3u) ? 1.0 : -1.0)
        );
        float3 pt = p + kv * 0.008;
        acc += kv * apply_unmasked_csg_x(pt, n_csg, eval_base_only_x(pt, code_bw));
    }
    return normalize(acc);
}

float3 portal_rim_palette(uint cm, float phase) {
    if (cm == 1u) return lerp(float3(0.18, 2.10, 1.35), float3(0.30, 1.45, 2.35), phase);
    if (cm == 2u) return lerp(float3(2.35, 0.85, 0.18), float3(2.20, 0.28, 0.42), phase);
    if (cm == 3u) return lerp(float3(1.85, 0.38, 2.45), float3(2.35, 1.65, 0.35), phase);
    if (cm == 4u) return lerp(float3(0.35, 1.95, 2.35), float3(1.95, 1.75, 0.45), phase);
    return lerp(float3(0.25, 1.85, 2.40), float3(1.65, 0.40, 2.35), phase);
}

float3 estimate_base_normal(float3 p, uint code_bw) {
    float3 acc = float3(0.0, 0.0, 0.0);
    [loop]
    for (uint k = 0u; k < 4u; ++k) {
        float3 kv = float3(
            ((k == 0u || k == 3u) ? 1.0 : -1.0),
            ((k >= 2u) ? 1.0 : -1.0),
            ((k == 1u || k == 3u) ? 1.0 : -1.0)
        );
        acc += kv * eval_base_only_x(p + kv * 0.008, code_bw);
    }
    return normalize(acc);
}

uint build_local_csg_pack8(float3 hp, float rp, out uint2 pack8, out bool overflowed) {
    pack8 = uint2(0u, 0u);
    overflowed = false;
    uint band = csg_depth_band(rp);
    uint b_bit = 1u << band;
    if ((BandAnyMask & b_bit) == 0u) return 0u;
    uint cnt = 0u;
    uint band_base = band << 3u;
    [loop]
    for (uint w_idx = 0u; w_idx < 8u; ++w_idx) {
        uint m = BandMask[band_base + w_idx];
        uint base = w_idx << 5u;
        [loop]
        while (m != 0u) {
            uint bit = firstbitlow(m);
            m &= (m - 1u);
            uint b_id = base + bit;
            float4 b = AllCsg[b_id];
            float rad_abs = abs(b.w);
            float3 dp = abs(hp - b.xyz);
            if (max(dp.x, max(dp.y, dp.z)) - rad_abs <= 0.54) {
                float surf_d = (b.w < -0.01)
                    ? (length(hp - b.xyz) - rad_abs)
                    : (sd_box3(hp - b.xyz, float3(rad_abs, rad_abs, rad_abs)) - 0.05);
                if (surf_d <= 0.52) {
                    if (cnt < 4u) { pack8.x |= (b_id & 0xFFu) << (cnt * 8u); cnt += 1u; }
                    else if (cnt < 8u) { pack8.y |= (b_id & 0xFFu) << ((cnt - 4u) * 8u); cnt += 1u; }
                    else { overflowed = true; return 8u; }
                }
            }
        }
    }
    return cnt;
}

float eval_packed8_sdf_only(float3 p, uint code_bw, uint n_local, uint2 pack8) {
    return apply_pack16_csg_x(p, n_local, uint4(pack8.x, pack8.y, 0u, 0u), eval_base_only_x(p, code_bw));
}

float3 estimate_normal_pack8(float3 p, float rp, uint code_bw, uint n_local, uint2 pack8, bool overflowed) {
    float3 acc = float3(0.0, 0.0, 0.0);
    [loop]
    for (uint k = 0u; k < 4u; ++k) {
        float3 kv = float3(
            ((k == 0u || k == 3u) ? 1.0 : -1.0),
            ((k >= 2u) ? 1.0 : -1.0),
            ((k == 1u || k == 3u) ? 1.0 : -1.0)
        );
        float3 pt = p + kv * 0.008;
        float d_tap = eval_base_only_x(pt, code_bw);
        if (overflowed) d_tap = apply_tile_csg_x(pt, rp, d_tap);
        else if (n_local > 0u) d_tap = apply_pack16_csg_x(pt, n_local, uint4(pack8.x, pack8.y, 0u, 0u), d_tap);
        acc += kv * d_tap;
    }
    return normalize(acc);
}

// Milestone v2.8.0 Triangulated Contact-Hardening `calc_soft_shadow` (Single-AST: 1 `eval_base_arena` call!):
float calc_soft_shadow(float3 ro, float3 rd, int max_steps) {
    uint code_bw = (uint)(H[2].w + 0.5);
    uint biome = code_bw & 7u;
    bool visor_br = ((code_bw & 256u) != 0u);
    float3 cam_ro = H[1].xyz;
    float res = 1.0;
    float t = 0.06;
    float ph = 1e10;
    [loop]
    for (int i = 0; i < max_steps; ++i) {
        float3 sp = ro + rd * t;
        float rp = length(sp - cam_ro);
        uint band = csg_depth_band(rp);
        uint b_bit = 1u << band;
        float h = eval_base_only_x(sp, code_bw);
        if ((BandAnyMask & b_bit) != 0u) {
            bool skip_sub = (h >= max(0.128 * t, 0.045))
                && (((BandHasAdd & b_bit) == 0u) || !any_tile_add_reaches(sp, h));
            if (!skip_sub) {
                h = apply_tile_csg_x(sp, rp, h);
            }
        }
        if (h < 0.0035) return 0.12;
        float y = (i == 0) ? 0.0 : (h * h) / max(2.0 * ph, 1e-4);
        float d_chord = sqrt(max(h * h - y * y, 0.0));
        float k_pen = lerp(22.0, 7.5, saturate(t * 0.25));
        res = min(res, saturate(k_pen * d_chord / max(0.04, t - y)));
        ph = h;
        t += clamp(h, 0.10, 1.55);
        if (t > 12.5) break;
    }
    return max(res, 0.12);
}

// Milestone v2.5 Storm Lightning Pulse Envelope (`weather == 2u`: periodic rolling double-flash!)
float navier_storm_lightning_pulse(float ts) {
    float cyc = frac(ts * 0.21);
    float f1 = exp(-abs(cyc - 0.14) * 58.0);
    float f2 = exp(-abs(cyc - 0.19) * 85.0) * 0.82;
    return saturate(f1 + f2);
}

// Milestone v2.8.0 Zero-SDF-Call Analytic Volumetric Storm Lightning & Abyss Hawking God-Ray Shafts!
float3 eval_volumetric_godrays_cs(
    float3 ro,
    float3 rd,
    float3 sun_dir,
    float scene_t,
    uint biome,
    uint weather,
    float ts,
    uint2 pix
) {
    float max_d = min(scene_t, 54.0);
    if (max_d <= 2.2) return float3(0.0, 0.0, 0.0);
    float bayer = (float)(((pix.x * 3u + pix.y * 5u) & 3u)) * 0.25;
    float step_len = (max_d - 1.2) * 0.25;
    float accum = 0.0;
    [unroll]
    for (int s = 0; s < 4; ++s) {
        float t_s = 1.2 + ((float)s + bayer) * step_len;
        float3 sp = ro + rd * t_s;
        float atten = fast_exp_neg(t_s * 0.032);
        if (biome == 3u) {
            float sl_x = smoothstep(0.15, 0.85, 0.5 + 0.5 * cos(sp.x * 0.21 + sp.y * 0.07));
            float sl_z = smoothstep(0.10, 0.90, 0.5 + 0.5 * cos(sp.z * 0.17 - ts * 0.18));
            float h_gate = saturate((sp.y + 2.0) * 0.055);
            accum += sl_x * sl_z * h_gate * atten;
        } else if (biome == 4u) {
            float r_xz = length(sp.xz);
            float core_col = fast_exp_neg(max(r_xz - 3.2, 0.0) * 0.22);
            float wave = 0.5 + 0.5 * sin(sp.y * 0.42 - ts * 2.4 + atan2(sp.z, sp.x) * 3.0);
            accum += core_col * (0.45 + 0.55 * wave) * atten;
        } else if (biome == 1u || biome == 2u) {
            float vault_slit = smoothstep(0.35, 0.92, 0.5 + 0.5 * cos(sp.x * 0.26 + sp.z * 0.26));
            accum += vault_slit * saturate(sp.y * 0.07) * atten * 0.65;
        }
    }
    accum *= 0.25 * saturate((max_d - 2.2) * 0.06);
    if (biome == 3u) {
        float phase = 0.22 + 0.78 * pow(saturate(dot(rd, sun_dir)), 3.0);
        float lightning = (weather == 2u) ? navier_storm_lightning_pulse(ts) : 0.0;
        float3 base_beam = (weather == 0u)
            ? float3(0.42, 0.34, 0.22)
            : ((weather == 1u) ? float3(0.16, 0.42, 0.58) : float3(0.22, 0.52, 0.86));
        float gain = ((weather == 2u) ? (0.18 + 0.42 * lightning) : 0.15) * phase;
        return base_beam * (accum * gain);
    }
    if (biome == 4u) {
        return float3(0.34, 0.92, 0.74) * (accum * 0.16) + float3(0.58, 0.18, 0.88) * (accum * 0.11);
    }
    float phase_g = 0.25 + 0.75 * pow(saturate(dot(rd, sun_dir)), 2.5);
    return float3(0.32, 0.46, 0.55) * (accum * 0.10 * phase_g);
}

float calc_ao_pack8(float3 p, float3 n, float rp, uint code_bw, uint n_local, uint2 pack8, bool overflowed) {
    float occ = 0.0, sca = 1.0;
    int taps = (rp > 52.0) ? 2 : 4;
    [loop]
    for (int i = 1; i <= taps; ++i) {
        float h = 0.08 * (float)i;
        float3 pt = p + n * h;
        float d = eval_base_only_x(pt, code_bw);
        if (overflowed) d = apply_tile_csg_x(pt, rp, d);
        else if (n_local > 0u) d = apply_pack16_csg_x(pt, n_local, uint4(pack8.x, pack8.y, 0u, 0u), d);
        occ += max(h - d, 0.0) * sca;
        sca *= 0.68;
    }
    return clamp(1.0 - 1.8 * occ, 0.22, 1.0);
}

// Milestone v2.7.1 Zero-Spill `uint4` (`16`-Brush) Post-Hit Local CSG Registers:
// Uses strictly monotone Brian Kernighan `firstbitlow(m)` + `m &= (m - 1u)` bit iteration (zero
// `firstbithigh` / XOR shift loop hazards under FXC `-O0`/`-O1` and NVIDIA SM 8.6 JIT!).
uint build_local_csg_pack16(float3 hp, float rp, out uint4 pack16, out bool overflowed) {
    pack16 = uint4(0u, 0u, 0u, 0u);
    overflowed = false;
    uint band = csg_depth_band(rp);
    uint b_bit = 1u << band;
    if ((BandAnyMask & b_bit) == 0u) return 0u;
    uint cnt = 0u;
    uint band_base = band << 3u;
    [loop]
    for (uint w_idx = 0u; w_idx < 8u; ++w_idx) {
        uint m = BandMask[band_base + w_idx];
        uint base = w_idx << 5u;
        [loop]
        while (m != 0u) {
            uint bit = firstbitlow(m);
            m &= (m - 1u);
            uint b_id = base + bit;
            float4 b = AllCsg[b_id];
            float rad_abs = abs(b.w);
            float3 dp = abs(hp - b.xyz);
            if (max(dp.x, max(dp.y, dp.z)) - rad_abs <= 0.54) {
                float surf_d = (b.w < -0.01)
                    ? (length(hp - b.xyz) - rad_abs)
                    : (sd_box3(hp - b.xyz, float3(rad_abs, rad_abs, rad_abs)) - 0.05);
                if (surf_d <= 0.52) {
                    uint byte_v = (b_id & 0xFFu) << ((cnt & 3u) * 8u);
                    if (cnt < 4u) {
                        pack16.x |= byte_v;
                        cnt += 1u;
                    } else if (cnt < 8u) {
                        pack16.y |= byte_v;
                        cnt += 1u;
                    } else if (cnt < 12u) {
                        pack16.z |= byte_v;
                        cnt += 1u;
                    } else if (cnt < 16u) {
                        pack16.w |= byte_v;
                        cnt += 1u;
                    } else {
                        overflowed = true;
                        return 16u;
                    }
                }
            }
        }
    }
    return cnt;
}

float eval_packed16_sdf_only(float3 p, uint code_bw, uint n_local, uint4 pack16) {
    return apply_pack16_csg_x(p, n_local, pack16, eval_base_only_x(p, code_bw));
}

float3 estimate_normal_pack16(float3 p, float rp, uint code_bw, uint n_local, uint4 pack16, bool overflowed) {
    float3 acc = float3(0.0, 0.0, 0.0);
    [loop]
    for (uint k = 0u; k < 4u; ++k) {
        float3 kv = float3(
            ((k == 0u || k == 3u) ? 1.0 : -1.0),
            ((k >= 2u) ? 1.0 : -1.0),
            ((k == 1u || k == 3u) ? 1.0 : -1.0)
        );
        float3 pt = p + kv * 0.008;
        float d_tap = eval_base_only_x(pt, code_bw);
        if (overflowed) {
            d_tap = apply_tile_csg_x(pt, rp, d_tap);
        } else if (n_local > 0u) {
            d_tap = apply_pack16_csg_x(pt, n_local, pack16, d_tap);
        }
        acc += kv * d_tap;
    }
    return normalize(acc);
}

// Unified single-AST normal estimator for `CSMain`: collapses 8 inlined copies of `eval_base_arena`
// across `ray_warped`, `far_navier_horizon`, `pack16`, and `overflowed` into ONE 4-tap loop!
float3 estimate_surface_normal_unified(
    float3 p,
    float rp,
    uint code_bw,
    bool ray_warped,
    bool far_navier_horizon,
    uint n_csg,
    uint n_local,
    uint4 pack16,
    bool overflowed
) {
    float3 acc = float3(0.0, 0.0, 0.0);
    [loop]
    for (uint k = 0u; k < 4u; ++k) {
        float3 kv = float3(
            ((k == 0u || k == 3u) ? 1.0 : -1.0),
            ((k >= 2u) ? 1.0 : -1.0),
            ((k == 1u || k == 3u) ? 1.0 : -1.0)
        );
        float3 pt = p + kv * 0.008;
        float d_tap = eval_base_only_x(pt, code_bw);
        if (ray_warped) {
            d_tap = apply_unmasked_csg_x(pt, n_csg, d_tap);
        } else if (!far_navier_horizon) {
            if (overflowed) {
                d_tap = apply_tile_csg_x(pt, rp, d_tap);
            } else if (n_local > 0u) {
                d_tap = apply_pack16_csg_x(pt, n_local, pack16, d_tap);
            }
        }
        acc += kv * d_tap;
    }
    return normalize(acc);
}

// Single-AST `calc_ao_pack16`: evaluates `eval_base_only_x` ONCE inside a single `[loop]`!
float calc_ao_pack16(float3 p, float3 n, float rp, uint code_bw, uint n_local, uint4 pack16, bool overflowed, bool deep_cave) {
    float occ = 0.0, sca = 1.0;
    int taps = (rp > 52.0 || deep_cave) ? 2 : 4;
    [loop]
    for (int i = 1; i <= taps; ++i) {
        float h = 0.08 * (float)i;
        float3 pt = p + n * h;
        float d = eval_base_only_x(pt, code_bw);
        if (overflowed) {
            d = apply_tile_csg_x(pt, rp, d);
        } else if (n_local > 0u) {
            d = apply_pack16_csg_x(pt, n_local, pack16, d);
        }
        occ += max(h - d, 0.0) * sca;
        sca *= 0.68;
    }
    return clamp(1.0 - 1.8 * occ, 0.22, 1.0);
}

// Selects one of the 16 Project Turyn PBR layers + tiling scale for SDF/CSG surfaces!
uint select_world_pbr_layer(uint biome, float hit_mat, float3 hp, float3 n, out float tex_scale) {
    tex_scale = 0.28;
    if (hit_mat > 3.5 && hit_mat < 4.5) {
        tex_scale = 0.44;
        return 11u; // Layer 11: Cauterized CSG Reality-Bleed (Charred slag over emerald/violet lattice!)
    }
    if (hit_mat > 4.5 && hit_mat < 5.5) {
        tex_scale = 0.42;
        return 4u;  // Layer 04: Player/Editor Built Rune-Carved Escher Limestone
    }
    if (hit_mat > 2.5 && hit_mat < 3.5) {
        tex_scale = 0.35;
        return 13u; // Layer 13: Event-Horizon Singularity Jump-Pad
    }
    if (hit_mat > 5.5 && hit_mat < 6.5) {
        tex_scale = 0.45;
        return 12u; // Layer 12: Iridescent Oil-Slick Chrome Grapple Ring
    }
    if (hit_mat > 7.5) {
        tex_scale = 0.46;
        return 14u; // Layer 14: Solidified F3 Visor Phantom Escher Sky-Bridge (Chrono-Shear Crystal Lattice!)
    }
    if (hit_mat > 6.5) {
        tex_scale = (biome == 3u) ? 0.38 : 0.32;
        return (biome == 3u) ? 14u : 10u; // Biome 3 Navier Hydro-Falls & Canal Rapids use glowing cyan-teal crystal foam!
    }

    bool is_floor = (abs(n.y) > 0.62);
    if (biome == 0u) {
        // Biome 0: Blacksite-7 Escher Containment Rotunda (Concept_01 + Concept_03!)
        if (is_floor) {
            tex_scale = 0.25;
            return (frac(hp.x * 0.125 + hp.z * 0.125) < 0.25) ? 7u : 0u;
        }
        // Recessed Sentient Amber Ocular gallery band aligned to 4.0m rune-mortar grid!
        if (hp.y > 4.00 && hp.y < 6.6667 && frac(hp.x * 0.25 + hp.z * 0.25) < 0.50) {
            tex_scale = 0.25;
            return 6u;
        }
        if (hp.y < 1.3333) {
            tex_scale = 0.25;
            return 2u; // Hazard Stencil Steel baseboard
        }
        tex_scale = 0.25;
        return 4u; // Rune-Carved Escher Limestone monolith walls
    } else if (biome == 1u) {
        // Biome 1: Sector 7 Polyhedral Ossuary Shaft (Concept_02!)
        if (is_floor) {
            tex_scale = 0.30;
            return (hp.y > 2.5) ? 8u : 9u; // Geodesic Titan Steel platforms & Ossuary Bone ledges
        }
        tex_scale = 0.25;
        return (frac(hp.y * 0.25) < 0.3333) ? 3u : 1u; // Structural Truss & Spalled Rebar Concrete
    } else if (biome == 2u) {
        // Biome 2: Event: Infinity Cognitive Breach Trenches (Concept_03!)
        if (is_floor) {
            tex_scale = 0.30;
            return 5u; // Ley-Fracture Basalt floor
        }
        tex_scale = 0.25;
        return (hp.y > 3.5 && frac(hp.z * 0.125) < 0.35) ? 12u : 0u; // Iridescent Chrome & Brutalist Concrete
    } else if (biome == 3u) {
        // Biome 3: Navier Falls Open-Sky Hydro-Metropolis & Subterranean Monorail Sump Vault!
        if (hp.y < -3.65) {
            tex_scale = 0.30;
            if (is_floor) {
                return (abs(hp.x) < 5.0 && abs(hp.z) < 4.5) ? 5u : 8u; // Relic Vault Ley-Basalt Altar & Geodesic Sump Grating!
            }
            return (frac(hp.z * 0.25 + hp.y * 0.18) < 0.24) ? 11u : 3u; // Emerald Reality-Bleed Veins & Subway Steel Truss Ribs!
        }
        if (is_floor) {
            tex_scale = 0.26;
            if (hp.y > 25.2) {
                // Stratum-3 Upper Spire Citadel Helipads (y=26.8m) & Zenith Crowns (y=31.6m): Hazard-chevron rim + Geodesic landing pad!
                bool heli_rim = (frac(hp.x * 0.25) < 0.18 || frac(hp.z * 0.25) < 0.18);
                return heli_rim ? 2u : 8u;
            }
            if (hp.y > 18.2) {
                // Stratum-2 Penthouse Rooftop Plazas, 43m Cross-Gorge Steel Skybridge & North Dam Waterfall Crest (y=19.6m)!
                return (abs(hp.x) < 18.0 || frac((hp.x + hp.z) * 0.16) < 0.22) ? 5u : 4u;
            }
            if (hp.y > 4.2) {
                return (hp.y > 10.5) ? 4u : 8u; // Stratum-1 Podium Rooftop Avenues (y=11.6m) & Geodesic highway overpass (y=5.2m)
            }
            return (frac(hp.z * 0.10) < 0.16 || abs(hp.x) < 5.4) ? 5u : 7u; // Crosswalk ley-basalt curbs & wet obsidian asphalt
        }
        if (hp.y < 0.35) {
            tex_scale = 0.30;
            return 0u; // Seawall & canal waterline weathered moss/mineral board-formed concrete
        }
        if (hp.y < 1.45) {
            tex_scale = 0.28;
            return 2u; // Hazard stencil steel seawall & sidewalk plinths
        }
        if (hp.y > 4.4 && frac(hp.y * 0.3125) > 0.38 && frac((hp.x + hp.z) * 0.32) > 0.32) {
            tex_scale = 0.30;
            float band_sel = frac(hp.y * 0.15625 + (hp.x - hp.z) * 0.04);
            return (band_sel > 0.64) ? 12u : ((band_sel > 0.28) ? 6u : 5u); // Curtain-wall glass, warm amber offices & cyan neon penthouses!
        }
        tex_scale = 0.25;
        return (hp.y > 11.4 || frac((hp.x + hp.z) * 0.125) < 0.22) ? 4u : 0u; // Fluted Art-Deco travertine pilasters & towers over brutalist colonnades
    } else {
        // Biome 4: Act III Event: Infinity Core (Blacksite-7 Abyss — Concept_03 Emerald Code-Bleed & Iridescent Chrome!)
        if (is_floor) {
            tex_scale = 0.28;
            if (hp.y > 22.0) return 7u; // Inverted 180-deg obsidian Escher ceiling catwalks
            return (frac((hp.x + hp.z) * 0.20) < 0.24) ? 11u : 5u; // Emerald reality-bleed ley seams across fractured basalt decks
        }
        if (frac(hp.y * 0.22 + (hp.x - hp.z) * 0.08) < 0.22) {
            tex_scale = 0.30;
            return 11u; // Layer-11 glowing emerald reality-code veins bleeding through brutalist walls!
        }
        tex_scale = 0.26;
        return (abs(hp.x) < 19.5 && abs(hp.z) < 19.5 && hp.y > 2.2) ? 12u : 0u; // Liquid iridescent chrome monolith arches & concrete vault
    }
}

void sample_pbr_triplanar_cs(
    uint layer_id,
    float3 wp,
    float3 wn,
    float scale,
    float lod,
    float3 view_dir,
    out float4 out_alb_h,
    out float3 out_world_n,
    out float4 out_orm_e
) {
    float3 an = abs(wn);
    float3 an2 = an * an;
    float3 an4 = an2 * an2;
    float3 w_base = an4 * an4;

    float lf = (float)layer_id;
    float2 gaze = (layer_id == 6u) ? (view_dir.xz * 0.05) : float2(0.0, 0.0);

    float3 uvw_x = float3(wp.z * scale + gaze.x, wp.y * scale, lf);
    float3 uvw_y = float3(wp.x * scale, wp.z * scale, lf);
    float3 uvw_z = float3(wp.x * scale + gaze.y, wp.y * scale, lf);

    float4 ax = PbrAlbedo.SampleLevel(PbrSamp, uvw_x, lod);
    float4 ay = PbrAlbedo.SampleLevel(PbrSamp, uvw_y, lod);
    float4 az = PbrAlbedo.SampleLevel(PbrSamp, uvw_z, lod);

    // Height-Modulated Sharp Triplanar: stone/steel relief ridges win cleanly at 45-deg corners!
    float3 w3 = w_base * float3(0.35 + ax.a * 0.95, 0.35 + ay.a * 0.95, 0.35 + az.a * 0.95);
    w3 /= max(w3.x + w3.y + w3.z, 1e-5);
    out_alb_h = ax * w3.x + ay * w3.y + az * w3.z;

    float4 ox = PbrOrm.SampleLevel(PbrSamp, uvw_x, lod);
    float4 oy = PbrOrm.SampleLevel(PbrSamp, uvw_y, lod);
    float4 oz = PbrOrm.SampleLevel(PbrSamp, uvw_z, lod);
    out_orm_e = ox * w3.x + oy * w3.y + oz * w3.z;

    float3 nx = PbrNormal.SampleLevel(PbrSamp, uvw_x, lod).xyz * 2.0 - 1.0;
    float3 ny = PbrNormal.SampleLevel(PbrSamp, uvw_y, lod).xyz * 2.0 - 1.0;
    float3 nz = PbrNormal.SampleLevel(PbrSamp, uvw_z, lod).xyz * 2.0 - 1.0;

    float3 wx_n = float3(wn.x, wn.y + nx.y * 0.75, wn.z + nx.x * 0.75);
    float3 wy_n = float3(wn.x + ny.x * 0.75, wn.y, wn.z + ny.y * 0.75);
    float3 wz_n = float3(wn.x + nz.x * 0.75, wn.y + nz.y * 0.75, wn.z);
    out_world_n = normalize(wx_n * w3.x + wy_n * w3.y + wz_n * w3.z);
}

// Milestone v2.5 Far-Horizon (>72m) 1-Axis Dominant Planar PBR Fetch (3 texture taps instead of 9!):
void sample_pbr_planar1_cs(
    uint layer_id,
    float3 wp,
    float3 wn,
    float scale,
    float lod,
    out float4 out_alb_h,
    out float3 out_world_n,
    out float4 out_orm_e
) {
    float3 an = abs(wn);
    float lf = (float)layer_id;
    float2 uv = (an.y >= an.x && an.y >= an.z)
        ? float2(wp.x * scale, wp.z * scale)
        : ((an.x >= an.z) ? float2(wp.z * scale, wp.y * scale) : float2(wp.x * scale, wp.y * scale));
    float3 uvw = float3(uv, lf);
    out_alb_h = PbrAlbedo.SampleLevel(PbrSamp, uvw, lod);
    out_orm_e = PbrOrm.SampleLevel(PbrSamp, uvw, lod);
    float3 nt = PbrNormal.SampleLevel(PbrSamp, uvw, lod).xyz * 2.0 - 1.0;
    out_world_n = normalize(wn + float3(nt.x, nt.y, nt.x) * 0.35);
}

__OMEGA_HLSL_GLYPH_FN__

float3 menu_fg_palette(uint fg_id) {
    if (fg_id == 1u) return float3(0.32, 0.94, 1.00);
    if (fg_id == 2u) return float3(1.00, 0.86, 0.28);
    if (fg_id == 3u) return float3(0.32, 0.98, 0.64);
    if (fg_id == 4u) return float3(0.55, 0.67, 0.79);
    if (fg_id == 5u) return float3(1.00, 0.42, 0.40);
    return float3(0.94, 0.97, 1.00);
}

float3 apply_pause_menu_modal(float3 base_rgb, uint2 px, uint w, uint h, Texture2D<float4> mtex) {
    float3 srgb = base_rgb * 0.24;
    int box_w = 64 * 12 + 40;
    int box_h = 26 * 18 + 36;
    int bx0 = ((int)w - box_w) >> 1;
    int by0 = ((int)h - box_h) >> 1;
    int ix = (int)px.x - bx0;
    int iy = (int)px.y - by0;
    if (ix >= 0 && ix < box_w && iy >= 0 && iy < box_h) {
        if (ix < 2 || ix >= box_w - 2 || iy < 2 || iy >= box_h - 2) {
            return float3(0.26, 0.90, 1.00);
        }
        if (iy == 3 || iy == box_h - 4) {
            return float3(0.88, 0.70, 0.22);
        }
        srgb = srgb * 0.22 + float3(0.03, 0.06, 0.11);
        int gx = ix - 20;
        int gy = iy - 18;
        if (gx >= 0 && gx < 64 * 12 && gy >= 0 && gy < 26 * 18) {
            uint col = ((uint)gx) / 12u;
            uint row = ((uint)gy) / 18u;
            uint lx = ((uint)gx) % 12u;
            uint ly = ((uint)gy) % 18u;
            float4 cell = mtex.Load(int3((int)col, (int)row, 0));
            uint ch = (uint)(cell.x + 0.5);
            uint fg_id = (uint)(cell.y + 0.5);
            uint bg_id = (uint)(cell.z + 0.5);

            if (bg_id == 1u) {
                srgb = float3(0.05, 0.15, 0.25);
            } else if (bg_id == 2u) {
                srgb = (gx < 4) ? float3(1.00, 0.84, 0.26) : float3(0.13, 0.24, 0.37);
            } else if (bg_id == 3u) {
                srgb = float3(0.06, 0.11, 0.18);
            }

            if (lx >= 1u && lx < 11u && ly >= 2u && ly < 16u && ch > 32u) {
                uint sx = (lx - 1u) / 2u;
                uint sy = (ly - 2u) / 2u;
                uint rb = glyph_row_5x7(ch, sy);
                if (((rb >> (4u - sx)) & 1u) != 0u) {
                    srgb = menu_fg_palette(fg_id);
                }
            }
        }
    }
    return srgb;
}

uint fetch_hud_char(uint idx) {
    uint word_i = idx >> 2u;
    uint byte_i = idx & 3u;
    uint4 blk = HudC[word_i >> 2u];
    uint lane = word_i & 3u;
    uint w = (lane == 0u) ? blk.x : ((lane == 1u) ? blk.y : ((lane == 2u) ? blk.z : blk.w));
    return (w >> (byte_i * 8u)) & 0xFFu;
}

void apply_fx_surface_decals_and_lights(
    float3 hp,
    float3 n_surf,
    float3 alb_tint,
    uint n_decals,
    uint n_lights,
    bool do_decals,
    inout float3 lit
) {
    if (do_decals && n_decals > 0u) {
        [loop]
        for (uint di = 0u; di < n_decals; ++di) {
            uint db = 129u + di * 2u;
            float4 d0 = SharedFxRow[db];
            float3 rel = hp - d0.xyz;
            float rad = max(d0.w, 0.05);
            if (max(abs(rel.x), max(abs(rel.y), abs(rel.z))) >= rad) continue;
            float4 d1 = SharedFxRow[db + 1u];
            if (dot(n_surf, d1.xyz) < 0.32) continue;
            float r_norm = length(rel) / rad;
            if (r_norm < 1.0) {
                uint dkind = (uint)floor(d1.w);
                float alpha = saturate((d1.w - (float)dkind) * 2.08);
                lit *= (1.0 - saturate(1.0 - r_norm) * 0.72 * alpha);
                float ring = fast_exp_neg(abs(r_norm - 0.54) * 8.5) + (1.0 - r_norm) * 0.34;
                float3 dem = (dkind == 0u) ? float3(1.95, 0.65, 2.35)
                           : ((dkind == 1u) ? float3(2.15, 1.25, 0.28)
                           : ((dkind == 2u) ? float3(0.35, 2.25, 1.30) : float3(0.45, 2.15, 2.45)));
                lit += dem * (ring * alpha * 0.78);
            }
        }
    }
    if (n_lights > 0u) {
        [loop]
        for (uint li = 0u; li < n_lights; ++li) {
            uint lb = 193u + li * 2u;
            float4 l0 = SharedFxRow[lb];
            float rng = max(l0.w, 0.5);
            float3 to_l = l0.xyz - hp;
            float d2 = dot(to_l, to_l);
            if (d2 >= rng * rng) continue;
            float4 l1 = SharedFxRow[lb + 1u];
            float dl = sqrt(max(d2, 1e-4));
            float ndl_p = saturate(dot(n_surf, to_l / dl) * 0.75 + 0.25);
            float fall = saturate(1.0 - dl / rng);
            float atten = (fall * fall) / (1.0 + 0.28 * d2);
            lit += (alb_tint * 0.65 + 0.35) * l1.rgb * (atten * l1.w * ndl_p);
        }
    }
}

float3 aces_tonemap_srgb(float3 x) {
    float3 a = x * (2.51 * x + 0.03);
    float3 b = x * (2.43 * x + 0.59) + 0.14;
    float3 lin = saturate(a / max(b, 1e-4));
    return pow(lin, 1.0 / 2.2);
}


// Milestone v2.3/v2.5 Multi-Layer Navier Falls Scenery Skybox, Dynamic Weather & Gerstner Hydro-Water
float3 eval_navier_sky_scenery_cs(float3 dir, float3 sun_dir, float3 sky_z, float3 acc, float ts) {
    uint weather = (((uint)(H[6].w + 0.5)) >> 18u) & 3u;
    float s_dot = max(dot(dir, sun_dir), 0.0);
    float horiz_band = fast_exp_neg(abs(dir.y) * 4.6);
    float sun_atten = (weather == 0u) ? 1.0 : ((weather == 1u) ? 0.28 : 0.10);
    float3 base_sky_z = (weather == 0u)
        ? sky_z
        : ((weather == 1u) ? float3(0.025, 0.065, 0.135) : float3(0.032, 0.035, 0.098));
    float3 sky = base_sky_z
        + acc * ((weather > 0u ? 0.20 : 0.14) * horiz_band)
        + float3(0.32, 0.16, 0.09) * (horiz_band * (0.35 + 0.65 * s_dot) * sun_atten)
        + float3(1.45, 1.12, 0.82) * (pow(s_dot, 24.0) * sun_atten);
    float az = atan2(dir.x, dir.z);
    float mtn_h = 0.055 + 0.075 * saturate(sin(az * 3.0 + 0.7) * 0.55 + 0.45) * (0.65 + 0.35 * cos(az * 7.0));
    float blk_h = 0.055 + 0.125 * saturate(sin(az * 9.0) * 0.5 + 0.5) * saturate(cos(az * 17.0) * 0.5 + 0.55);
    if (dir.y > -0.04 && dir.y < blk_h) {
        float win_x = step(0.56, frac(az * 40.0));
        float win_y = step(0.50, frac(dir.y * 78.0));
        float cyan_bay = step(0.68, frac(az * 13.0 + dir.y * 19.0));
        float3 win_rgb = lerp(float3(1.05, 0.72, 0.24), float3(0.22, 0.92, 1.18), cyan_bay);
        float spire_beacon = step(blk_h - 0.008, dir.y) * step(0.84, frac(az * 9.0)) * (0.55 + 0.45 * sin(ts * 3.8 + az * 5.0));
        float3 sil = float3(0.018, 0.036, 0.074)
            + win_rgb * (win_x * win_y * 0.38)
            + float3(1.45, 0.16, 0.12) * spire_beacon;
        sky = lerp(sky, sil, 0.85);
    } else if (dir.y >= blk_h && dir.y < mtn_h) {
        float snow_ridge = saturate((dir.y - (mtn_h - 0.018)) * 45.0);
        float3 mtn_col = lerp(float3(0.035, 0.075, 0.145), float3(0.18, 0.28, 0.40), snow_ridge);
        sky = lerp(sky, mtn_col, 0.72);
    } else if (dir.y >= max(blk_h, mtn_h)) {
        float c1 = 0.5 + 0.5 * sin(dir.x * 4.4 + dir.z * 3.1 + ts * 0.18);
        float c2 = 0.5 + 0.5 * cos(dir.x * 9.2 - dir.z * 7.6 - ts * 0.27);
        float cloud = saturate(c1 * 0.65 + c2 * 0.35);
        float sun_rim = 0.35 + 0.65 * pow(s_dot, 4.0);
        float3 cloud_col = (weather == 0u)
            ? lerp(float3(0.05, 0.17, 0.29), float3(0.38, 0.26, 0.18), sun_rim * 0.55)
            : ((weather == 1u)
                ? lerp(float3(0.04, 0.11, 0.20), float3(0.10, 0.24, 0.36), cloud)
                : lerp(float3(0.05, 0.05, 0.14), float3(0.24, 0.14, 0.42), cloud));
        sky += cloud_col * (cloud * fast_exp_neg(dir.y * (weather > 0u ? 1.55 : 2.25)) * (weather > 0u ? 1.45 : 1.0));
        if (weather == 2u) {
            float l_pulse = navier_storm_lightning_pulse(ts);
            float bolt_x = dir.x - 0.28 * sin(ts * 0.63) + 0.045 * sin(dir.y * 38.0 + ts * 9.0);
            float bolt_line = exp(-abs(bolt_x) * 62.0) * saturate(1.0 - abs(dir.y - 0.26) * 4.2) * step(0.0, dir.z);
            sky += float3(0.85, 1.35, 2.25) * (l_pulse * (0.42 + 2.45 * bolt_line));
        }
    } else {
        // Distant South Harbor Sea Horizon Shimmer below horizon
        float sea_rip = 0.5 + 0.5 * sin(az * 28.0 + dir.y * 90.0 + ts * 2.4);
        sky = lerp(sky, float3(0.02, 0.12, 0.24) + float3(0.10, 0.24, 0.34) * sea_rip, 0.65);
    }
    return sky;
}

float3 shade_navier_hydro_water_cs(
    float3 hp,
    float3 n_sdf,
    float3 rd,
    float3 sun_dir,
    float3 sky_z,
    float3 acc,
    float shd,
    float ao,
    float ts
) {
    bool is_waterfall = (abs(n_sdf.y) < 0.72) || (hp.z > 37.15 && hp.y > -2.85 && hp.y < 19.65);
    float light_k = (0.58 + 0.42 * shd) * clamp(ao, 0.45, 1.0);
    if (is_waterfall) {
        // 28m North Hydro-Dam Waterfall Spillway Curtains + Plunge-Pool Spray Boil!
        float v_flow = hp.y * 1.95 + ts * 10.5;
        float ribbon1 = 0.5 + 0.5 * sin(hp.x * 2.85 + sin(v_flow * 0.65) * 0.75);
        float ribbon2 = 0.5 + 0.5 * cos(hp.x * 6.40 - v_flow * 1.35);
        float streak = saturate(ribbon1 * 0.58 + ribbon2 * 0.42);
        float lip_crest = saturate((hp.y - 16.6) * 0.38);
        float plunge_boil = saturate((0.8 - hp.y) * 0.42) * (0.65 + 0.35 * sin(hp.x * 4.8 - ts * 8.2));
        float foam_w = saturate(0.36 + pow(streak, 1.35) * 0.56 + lip_crest * 0.48 + plunge_boil * 0.54);
        float3 n_fall = normalize(n_sdf + float3(sin(hp.x * 5.2 + v_flow) * 0.24, 0.16, -0.25));
        float fres_f = 0.12 + 0.80 * pow(1.0 - saturate(dot(n_fall, -rd)), 3.0);
        float3 deep_aqua = float3(0.16, 0.68, 0.96);
        float3 spray_white = float3(0.96, 1.52, 1.78);
        float3 sky_bounce = eval_navier_sky_scenery_cs(reflect(rd, n_fall), sun_dir, sky_z, acc, ts);
        return (lerp(deep_aqua, spray_white, foam_w) + sky_bounce * (fres_f * 0.35)) * light_k;
    }

    // Horizontal Gerstner / Dual-Scroll FBM Canal Rapids, Upper Dam Reservoir & South Harbor Sea!
    uint weather_w = (((uint)(H[6].w + 0.5)) >> 18u) & 3u;
    float chop_k = (weather_w == 0u) ? 1.0 : ((weather_w == 1u) ? 1.28 : 1.62);
    float p1 = hp.x * 0.22 + hp.z * 1.35 + ts * (3.40 * chop_k);
    float p2 = hp.x * 1.18 - hp.z * 0.82 - ts * (4.25 * chop_k);
    float p3 = -hp.x * 2.65 + hp.z * 2.15 + ts * (6.10 * chop_k);
    float plunge_dist = length(float2(hp.x * 0.65, hp.z - 36.8));
    float plunge_ring = exp(-plunge_dist * 0.11) * sin(plunge_dist * 2.3 - ts * 7.5);

    float dh_dx = (0.048 * cos(p1) * 0.22 + 0.036 * cos(p2) * 1.18 - 0.018 * cos(p3) * 2.65) * chop_k;
    float dh_dz = (0.048 * cos(p1) * 1.35 - 0.036 * cos(p2) * 0.82 + 0.018 * cos(p3) * 2.15 + plunge_ring * 0.12) * chop_k;
    float3 n_water = normalize(float3(-dh_dx * 2.35, 1.0, -dh_dz * 2.35));

    float ndv = saturate(dot(n_water, -rd));
    float fres = clamp(0.04 + 0.92 * pow(1.0 - ndv, 4.0), 0.04, 0.96);
    float3 refl_dir = reflect(rd, n_water);
    refl_dir.y = max(refl_dir.y, 0.018);
    refl_dir = normalize(refl_dir);
    float3 refl_col = eval_navier_sky_scenery_cs(refl_dir, sun_dir, sky_z, acc, ts);

    // Local Urban Canyon Building Window Bounce onto Canal Surface (`|x| in 5..14.5m`)
    float canyon_prox = saturate((abs(hp.x) - 4.5) * 0.11) * saturate((38.0 - abs(hp.z)) * 0.05);
    float win_shimmer = 0.5 + 0.5 * sin(hp.z * 2.1 + dh_dz * 14.0 + ts * 1.8);
    refl_col += lerp(float3(0.42, 0.26, 0.08), float3(0.08, 0.36, 0.48), win_shimmer) * (canyon_prox * 0.42);

    // Shoreline, Bridge-Pier, Seawall & Plunge-Pool Whitewater Foam
    float d_gorge_wall = abs(abs(hp.x) - 13.8);
    float d_bridge_pier = min(abs(abs(hp.z) - 14.0), abs(hp.z + 40.5));
    float d_harbor_pier = (hp.z < -41.0) ? abs(abs(hp.x) - 11.2) : 99.0;
    float shore_d = min(min(d_gorge_wall, d_bridge_pier), d_harbor_pier);
    float shore_lap = saturate((2.35 - shore_d) * 0.52) * (0.55 + 0.45 * sin(shore_d * 4.6 - ts * 4.8 + hp.z * 0.9));
    float crest_cap = pow(saturate(0.5 + 0.28 * sin(p1) + 0.24 * sin(p2) + abs(plunge_ring) * 0.45), 4.0);
    float plunge_foam = exp(-plunge_dist * 0.14) * (0.55 + 0.45 * sin(plunge_dist * 3.1 - ts * 8.0));
    float foam = saturate(shore_lap * 0.85 + crest_cap * 0.42 + plunge_foam * 0.82);

    // Beer-Lambert Depth Absorption: Abyssal Sapphire Center -> Luminous Glacier-Emerald Shallows
    float shallow_t = saturate((2.8 - shore_d) * 0.35 + exp(-plunge_dist * 0.09) * 0.55);
    float3 water_body = lerp(float3(0.012, 0.105, 0.235), float3(0.032, 0.395, 0.485), shallow_t);

    float sun_glint = pow(max(dot(refl_dir, sun_dir), 0.0), 96.0) * shd;
    float3 base_water = lerp(water_body * light_k, refl_col * (0.72 + 0.28 * shd), fres);
    float3 foam_rgb = float3(0.84, 1.24, 1.42) * light_k;
    return lerp(base_water, foam_rgb, foam) + float3(2.35, 1.95, 1.42) * sun_glint;
}

[numthreads(16, 16, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID, uint3 gid : SV_GroupID, uint gidx : SV_GroupIndex) {
    uint n_csg = min((uint)(H[3].w + 0.5), 256u);

    // Cooperative 256-Thread 16x16 4-Band Depth-Stratified Tile-Cone CSG Culling + O(1) TileAddBoundsU!
    if (gidx < 32u) { BandMask[gidx] = 0u; }
    if (gidx < 8u)  { TileAddMask[gidx] = 0u; }
    if (gidx < 6u)  { TileAddBoundsU[gidx] = (gidx < 3u) ? 0xFFFFFFFFu : 0u; }
    if (gidx < 4u)  { BandMaxSubR_mm[gidx] = 0u; }
    if (gidx == 0u) {
        BandAnyMask = 0u;
        BandHasAdd = 0u;
        TileAnyAdd = 0u;
        TileCsgTotal = 0u;
        PortalMeta = CsgTex.Load(int3(0, 1, 0));
    }
    if (gidx < 72u) { SharedPortals[gidx] = CsgTex.Load(int3((int)(1u + gidx), 1, 0)); }
    if (gidx < 24u) { SharedGrav[gidx] = CsgTex.Load(int3((int)(80u + gidx), 1, 0)); }
    if (gidx < 2u)  { ActivePartMask[gidx] = 0u; }
    SharedFxRow[gidx] = CsgTex.Load(int3((int)gidx, 2, 0));
    DrsHdrTile[gidx] = float4(H[7].xyz, 184.0);
    float4 my_brush = (gidx < n_csg) ? CsgTex.Load(int3((int)gidx, 0, 0)) : float4(0.0, 0.0, 0.0, 0.0);
    AllCsg[gidx] = my_brush;
    GroupMemoryBarrierWithGroupSync();

    uint n_fx_part = min((uint)(SharedFxRow[0].x + 0.5), 64u);
    if (gidx < n_csg || gidx < n_fx_part) {
        float tcx = min((float)(gid.x * 16u + 8u), H[0].x - 0.5);
        float tcy = min((float)(gid.y * 16u + 8u), H[0].y - 0.5);
        float cu = (2.0 * (tcx / H[0].x) - 1.0) * H[0].w;
        float cv = 1.0 - 2.0 * (tcy / H[0].y);
        float3 rd_c = normalize(H[2].xyz * H[1].w + H[3].xyz * cu + H[4].xyz * cv);

        float ku = (2.0 * ((float)(gid.x * 16u) / H[0].x) - 1.0) * H[0].w;
        float kv = 1.0 - 2.0 * ((float)(gid.y * 16u) / H[0].y);
        float3 rd_k = normalize(H[2].xyz * H[1].w + H[3].xyz * ku + H[4].xyz * kv);
        float cos_h = clamp(dot(rd_c, rd_k), -1.0, 1.0);
        float sin_h = sqrt(max(1.0 - cos_h * cos_h, 0.0)) + 0.025;

        uint biome_tile = ((uint)(H[2].w + 0.5)) & 7u;
        float tile_far_t = (biome_tile == 3u) ? 184.0 : ((biome_tile == 4u) ? 116.0 : 96.0);
        if (gidx < n_csg) {
            float rad_abs = abs(my_brush.w);
            float pad_r = (my_brush.w > 0.01) ? (rad_abs * 1.74 + 0.35) : (rad_abs * 1.45 + 0.65);
            float3 vb = my_brush.xyz - H[1].xyz;
            float t_proj = dot(vb, rd_c);
            if (t_proj > -pad_r && t_proj < tile_far_t + pad_r) {
                float t_cl = max(t_proj, 0.0);
                float d_perp = length(vb - rd_c * t_cl);
                float cone_pad = (my_brush.w > 0.01) ? (pad_r + 2.2) : pad_r;
                if (d_perp <= t_cl * sin_h + cone_pad) {
                    float rb_dist = length(vb);
                    float r_lo = rb_dist - pad_r;
                    float r_hi = rb_dist + pad_r;
                    uint word_i = gidx >> 5u;
                    uint bit_m  = 1u << (gidx & 31u);
                    uint rad_mm = (uint)(rad_abs * 1000.0 + 1.0);
                    uint b_ov = 0u;
                    if (r_lo <= 16.0) b_ov |= 1u;
                    if (r_hi >= 16.0 && r_lo <= 38.0) b_ov |= 2u;
                    if (r_hi >= 38.0 && r_lo <= 78.0) b_ov |= 4u;
                    if (r_hi >= 78.0) b_ov |= 8u;
                    if (b_ov != 0u) {
                        InterlockedOr(BandAnyMask, b_ov);
                        InterlockedAdd(TileCsgTotal, 1u);
                        if (my_brush.w > 0.01) {
                            InterlockedOr(BandHasAdd, b_ov);
                            InterlockedOr(TileAddMask[word_i], bit_m);
                            InterlockedOr(TileAnyAdd, b_ov);
                            float ext_a = rad_abs + 0.065;
                            uint3 q_lo = (uint3)(clamp(my_brush.xyz - ext_a + 2048.0, 0.0, 4096.0) * 1000.0);
                            uint3 q_hi = (uint3)(clamp(my_brush.xyz + ext_a + 2048.0, 0.0, 4096.0) * 1000.0) + uint3(2u, 2u, 2u);
                            InterlockedMin(TileAddBoundsU[0], q_lo.x);
                            InterlockedMin(TileAddBoundsU[1], q_lo.y);
                            InterlockedMin(TileAddBoundsU[2], q_lo.z);
                            InterlockedMax(TileAddBoundsU[3], q_hi.x);
                            InterlockedMax(TileAddBoundsU[4], q_hi.y);
                            InterlockedMax(TileAddBoundsU[5], q_hi.z);
                        }
                        [unroll]
                        for (uint bi = 0u; bi < 4u; ++bi) {
                            if ((b_ov & (1u << bi)) != 0u) {
                                InterlockedOr(BandMask[(bi << 3u) + word_i], bit_m);
                                if (my_brush.w < -0.01) {
                                    InterlockedMax(BandMaxSubR_mm[bi], rad_mm);
                                }
                            }
                        }
                    }
                }
            }
        }
        if (gidx < n_fx_part) {
            float4 p0_fx = SharedFxRow[1u + gidx * 2u];
            float pad_p = p0_fx.w * 3.8 + 0.35;
            float3 vp = p0_fx.xyz - H[1].xyz;
            float tp_c = dot(vp, rd_c);
            if (tp_c > 0.04 && tp_c < 96.0) {
                float dp_p = length(vp - rd_c * tp_c);
                if (dp_p <= tp_c * sin_h + pad_p) {
                    InterlockedOr(ActivePartMask[gidx >> 5u], 1u << (gidx & 31u));
                }
            }
        }
    }
    GroupMemoryBarrierWithGroupSync();

    // Milestone v2.9.1 Z-Morton Warp-Compacted DRS Tile Mapping (`8x8` Coherent Warp Cones + `0` Integer Divides!):
    // - `drs_tier == 2u` (50% Turbo, `4/8` Warps): `gidx = 0..127` (`Warps 0..3`) map 1-to-1 in Z-Morton order
    //   onto all 128 even-parity pixels `((sx ^ sy) & 1) == 0`; `Warps 4..7` retire in 1 clock cycle!
    // - `drs_tier == 1u` (75% Balanced, `6/8` Warps): `gidx = 0..191` (`Warps 0..5`) map 1-to-1 in Z-Morton order
    //   via exact `(gidx * 171u) >> 9u` onto all 192 `3/4` quad pixels; `Warps 6..7` retire in 1 clock cycle!
    uint w = (uint)(H[0].x + 0.5);
    uint h = (uint)(H[0].y + 0.5);
    uint cflags_early = (uint)(H[6].w + 0.5);
    uint code_bw = (uint)(H[2].w + 0.5);
    uint drs_tier = ((code_bw & 32u) != 0u) ? 0u : ((cflags_early >> 20u) & 3u);

    uint sx = gidx & 15u;
    uint sy = gidx >> 4u;
    bool warp_raymarch_active = true;
    if (drs_tier == 2u) {
        warp_raymarch_active = (gidx < 128u);
        uint q = gidx >> 1u;
        uint sub = gidx & 1u;
        uint qx = (q & 1u) | ((q >> 1u) & 2u) | ((q >> 2u) & 4u);
        uint qy = ((q >> 1u) & 1u) | ((q >> 2u) & 2u) | ((q >> 3u) & 4u);
        sy = (qy << 1u) + sub;
        sx = (qx << 1u) + sub;
    } else if (drs_tier == 1u) {
        warp_raymarch_active = (gidx < 192u);
        uint q = (gidx * 171u) >> 9u;
        uint rem = gidx - q * 3u;
        uint qx = (q & 1u) | ((q >> 1u) & 2u) | ((q >> 2u) & 4u);
        uint qy = ((q >> 1u) & 1u) | ((q >> 2u) & 2u) | ((q >> 3u) & 4u);
        sx = (qx << 1u) + ((rem == 1u) ? 1u : 0u);
        sy = (qy << 1u) + ((rem == 2u) ? 1u : 0u);
    }

    uint sxy_packed = sx | (sy << 8u);
    uint2 sample_px = uint2(gid.x * 16u + sx, gid.y * 16u + sy);
    bool sample_in_bounds = (sample_px.x < w && sample_px.y < h);
    bool modal_open_early = false;
    if ((cflags_early & 16u) != 0u && H[11].w < 0.99) {
        modal_open_early = true;
    }
    bool sample_in_modal = (modal_open_early
        && sample_in_bounds
        && (int)sample_px.x >= (((int)w - 808) >> 1) && (int)sample_px.x < ((((int)w - 808) >> 1) + 808)
        && (int)sample_px.y >= (((int)h - 504) >> 1) && (int)sample_px.y < ((((int)h - 504) >> 1) + 504));

    float3 hdr = H[7].xyz;
    float scene_t = 184.0;
    [branch] if (warp_raymarch_active && sample_in_bounds && !sample_in_modal) {
        float su = (2.0 * (((float)sample_px.x + 0.5) / H[0].x) - 1.0) * H[0].w;
        float sv = 1.0 - 2.0 * (((float)sample_px.y + 0.5) / H[0].y);
        float3 rd = normalize(H[2].xyz * H[1].w + H[3].xyz * su + H[4].xyz * sv);

        uint biome = code_bw & 7u;
        float mesh_t = MeshGbuf[sample_px].w;
        float world_far_t = (biome == 3u) ? 184.0 : ((biome == 4u) ? 116.0 : 96.0);
        float max_march_t = min(world_far_t, mesh_t);

        // Bitmask `mflags`:
        // bit 0 = hit, bit 1 = ray_warped, bit 2 = portal_rift_hit, bit 3 = ray_has_add,
        // bit 4 = ray_csg_ovf, bit 5 = far_navier_horizon, bit 6 = deep_carved_cave,
        // bit 7 = sun_backface, bit 8 = mesh_hit, bit 9 = is_vm_pixel
        uint mflags = ((mesh_t < 60000.0) ? 256u : 0u) | ((mesh_t < 0.075) ? 512u : 0u);

        float portal_t = 1.0e6;
        int hit_portal_idx = -1;
        uint n_portals = min((uint)(PortalMeta.x + 0.5), 12u);
        if (((mflags & 512u) == 0u) && n_portals > 0u) {
            [loop]
            for (uint pi = 0u; pi < n_portals; ++pi) {
                uint pb = pi * 6u;
                float4 p0 = SharedPortals[pb + 0u];
                float4 p1 = SharedPortals[pb + 1u];
                float3 s_n = normalize(p1.xyz);
                float denom_p = dot(rd, s_n);
                if (abs(denom_p) < 1e-4) continue;
                float tp = dot(p0.xyz - H[1].xyz, s_n) / denom_p;
                if (tp <= 0.08 || tp >= min(max_march_t, portal_t)) continue;
                float3 s_up = normalize(SharedPortals[pb + 2u].xyz);
                float3 s_rt = normalize(cross(s_up, s_n));
                float3 rel_p = (H[1].xyz + rd * tp) - p0.xyz;
                if (abs(dot(rel_p, s_rt)) <= p0.w && abs(dot(rel_p, s_up)) <= p1.w) {
                    portal_t = tp;
                    hit_portal_idx = (int)pi;
                }
            }
        }

        // Milestone v2.9.1 Unified 4-Phase Scalar-SDF State Machine (`dcl_temps = 54 <= 64`, `0` `X4714`, 2x `sm_86` occupancy!):
        // Phase 0 = Primary Raymarch (+ Non-Euclidean Portal Warp), Phase 1 = 4-Tap Tetrahedral Normal,
        // Phase 2 = 2..4-Tap AO, Phase 3 = 4..8-Step Contact-Hardening Soft Shadow (SDF + World `.OBJ` Mesh!).
        float march_lim0 = min(max_march_t, portal_t);
        uint4 ray_pack16 = uint4(0u, 0u, 0u, 0u);
        bool rh_add = false, rc_ovf = false;
        float rv_lim = march_lim0;
        uint nr_csg = (((mflags & 512u) == 0u) && march_lim0 > 0.08)
            ? build_ray_csg_pack16(H[1].xyz, rd, march_lim0, ray_pack16, rh_add, rc_ovf, rv_lim)
            : 0u;
        if (rh_add) mflags |= 8u;
        if (rc_ovf) mflags |= 16u;

        uint max_steps = (biome == 3u) ? 92u : 112u;
        float4 m_t = float4(0.08, march_lim0, 0.0, rv_lim);
        float4 post_s = float4(0.0, 1.0, 1.0, 0.06);
        float4 aux_s = float4(1.0, 0.0, 1.0e10, portal_t);
        uint4 p_ctrl = uint4(((mflags & 512u) != 0u) ? 4u : 0u, 0u, max_steps, nr_csg);

        float3 march_ro = H[1].xyz;
        float3 march_rd = rd;
        float3 hp = float3(0.0, 0.0, 0.0);
        float3 n_sdf = float3(0.0, 1.0, 0.0);
        float3 portal_rim_add = float3(0.0, 0.0, 0.0);
        const float3 sun_dir = float3(0.4773343, 0.7557794, -0.4176675);

        [loop]
        for (int u_guard = 0; u_guard < 160; ++u_guard) {
            if (p_ctrl.x >= 4u) break;

            if (p_ctrl.x == 0u && (p_ctrl.y >= p_ctrl.z || m_t.x >= m_t.y)) {
                if (m_t.x >= m_t.y && ((mflags & 2u) == 0u) && hit_portal_idx >= 0 && aux_s.w < max_march_t && m_t.x >= aux_s.w - 0.02) {
                    uint pb = (uint)hit_portal_idx * 6u;
                    float4 p0 = SharedPortals[pb + 0u];
                    float4 p1 = SharedPortals[pb + 1u];
                    float4 p2 = SharedPortals[pb + 2u];
                    float4 p3 = SharedPortals[pb + 3u];
                    float3 s_n = normalize(p1.xyz);
                    float3 s_up = normalize(p2.xyz);
                    float3 s_rt = normalize(cross(s_up, s_n));
                    float3 rel_p = (H[1].xyz + rd * aux_s.w) - p0.xyz;
                    float lx = dot(rel_p, s_rt);
                    float ly = dot(rel_p, s_up);
                    float2 portal_uv = float2(lx / max(p0.w, 0.1), ly / max(p1.w, 0.1));
                    float edge_d = max(abs(portal_uv.x), abs(portal_uv.y));
                    float swirl = 0.5 + 0.5 * sin(atan2(portal_uv.y, portal_uv.x) * 5.0 - H[0].z * 4.5 + edge_d * 8.0);
                    float3 p_col = portal_rim_palette((uint)(p2.w + 0.5), swirl);
                    if (p3.w > 0.5 && abs(portal_uv.x) <= 0.92 && abs(portal_uv.y) <= 0.93) {
                        float esign = (dot(rd, s_n) < 0.0) ? 1.0 : -1.0;
                        float3 in_n = -s_n * esign;
                        float3 d_n  = normalize(SharedPortals[pb + 4u].xyz) * esign;
                        float3 d_up = normalize(SharedPortals[pb + 5u].xyz);
                        float3 d_rt = normalize(cross(d_up, d_n));
                        mflags |= 2u;
                        m_t.z = aux_s.w;
                        march_ro = p3.xyz - d_rt * lx + d_up * ly + d_n * 0.14;
                        march_rd = normalize(-d_rt * dot(rd, s_rt) + d_up * dot(rd, s_up) + d_n * dot(rd, in_n));
                        m_t.x = 0.06;
                        m_t.y = max(world_far_t - m_t.z, 16.0);
                        p_ctrl.y = 0u;
                        p_ctrl.z = 112u;
                        float rim_f = saturate((edge_d - 0.74) * 5.2);
                        portal_rim_add = p_col * (rim_f * rim_f * 1.45 + 0.08);
                        continue;
                    } else {
                        mflags |= 4u;
                        float r_rad = length(portal_uv);
                        float vortex = 0.5 + 0.5 * sin(r_rad * 14.0 - H[0].z * 5.5 + atan2(portal_uv.y, portal_uv.x) * 4.0);
                        portal_rim_add = p_col * (0.65 + 1.15 * vortex + saturate((edge_d - 0.78) * 5.0) * 1.3);
                        m_t.z = aux_s.w;
                    }
                }
                if (((mflags & 6u) == 0u) && ((mflags & 256u) != 0u) && ((mflags & 512u) == 0u)) {
                    p_ctrl = uint4(3u, 0u, (mesh_t > 58.0) ? 4u : 6u, p_ctrl.w);
                    hp = H[1].xyz + rd * mesh_t + sun_dir * 0.10;
                    post_s.zw = float2(1.0, 0.06);
                    aux_s.z = 1.0e10;
                    continue;
                }
                break;
            }

            float3 mp = march_ro + march_rd * m_t.x;
            float3 norm_kv = float3(1.0, -1.0, -1.0);
            if (p_ctrl.x == 1u) {
                norm_kv = float3(
                    ((p_ctrl.y == 0u || p_ctrl.y == 3u) ? 1.0 : -1.0),
                    ((p_ctrl.y >= 2u) ? 1.0 : -1.0),
                    ((p_ctrl.y == 1u || p_ctrl.y == 3u) ? 1.0 : -1.0)
                );
                mp = hp + norm_kv * 0.008;
            } else if (p_ctrl.x == 2u) {
                mp = hp + n_sdf * (0.08 * (float)(p_ctrl.y + 1u));
            } else if (p_ctrl.x == 3u) {
                mp = hp + sun_dir * post_s.w;
            }

            if (p_ctrl.x == 0u && ((code_bw & 7u) == 3u) && mp.y > 41.5 && march_rd.y > 0.01) {
                if (((mflags & 256u) != 0u) && ((mflags & 512u) == 0u)) {
                    p_ctrl = uint4(3u, 0u, (mesh_t > 58.0) ? 4u : 6u, p_ctrl.w);
                    hp = H[1].xyz + rd * mesh_t + sun_dir * 0.10;
                    continue;
                }
                break;
            }

            bool base_glow = false;
            float base_d = eval_base_dist_glow(mp, code_bw & 7u, base_glow);
            float base_m = 0.0;
            if ((code_bw & 256u) != 0u) {
                float dp_br = eval_phantom_escher_bridge(mp, code_bw & 7u);
                if (dp_br < base_d) { base_d = dp_br; base_m = 8.0; base_glow = false; }
            }
            float2 base_dm = float2(base_d, base_m);

            if (p_ctrl.x == 0u) {
                bool rw = ((mflags & 2u) != 0u);
                float dist = m_t.x;
                float2 dm = rw
                    ? apply_unmasked_csg_dm(mp, min((uint)(H[3].w + 0.5), 256u), base_dm)
                    : apply_ray_pack16_march_dm(mp, dist, p_ctrl.w, ray_pack16, ((mflags & 8u) != 0u), ((mflags & 16u) != 0u), m_t.w, base_dm);
                if (base_glow && dm.y < 0.5) {
                    aux_s.y = min(aux_s.y + fast_exp_neg(abs(dm.x) * 7.5) * 0.0045, 0.09);
                }
                float hit_eps = (((code_bw & 7u) == 3u) && !rw) ? (0.010 + dist * ((dist > 60.0) ? 0.00058 : 0.00042)) : 0.010;
                if (dm.x < hit_eps) {
                    if (rw || dist < mesh_t) {
                        mflags |= 1u;
                        aux_s.x = (dm.y > 0.5) ? dm.y : (base_glow ? -1.0 : 0.0);
                        hp = mp;
                        if (!rw && ((code_bw & 7u) == 3u) && dist > 72.0) mflags |= 32u;
                        uint n_ray_csg = p_ctrl.w;
                        bool ray_csg_ovf = ((mflags & 16u) != 0u);
                        bool ray_all_cov = ((n_ray_csg == 0u && !ray_csg_ovf) && dist <= m_t.w);
                        bool loc_ovf = false;
                        p_ctrl.w = (rw || ((mflags & 32u) != 0u) || ray_all_cov)
                            ? 0u
                            : build_local_csg_pack16(hp, dist, ray_pack16, loc_ovf);
                        mflags = (mflags & ~16u) | (loc_ovf ? 16u : 0u);
                        bool deep_carved_cave = (!rw && ((mflags & 32u) == 0u) && dm.y > 3.5 && dm.y < 4.5 && p_ctrl.w >= 3u);
                        if (deep_carved_cave) mflags |= 64u;
                        p_ctrl.xyz = uint3(1u, 0u, 4u);
                        n_sdf = float3(0.0, 0.0, 0.0);
                        continue;
                    }
                    if (((mflags & 256u) != 0u) && ((mflags & 512u) == 0u) && !rw) {
                        p_ctrl = uint4(3u, 0u, (mesh_t > 58.0) ? 4u : 6u, p_ctrl.w);
                        hp = H[1].xyz + rd * mesh_t + sun_dir * 0.10;
                        continue;
                    }
                    break;
                }
                m_t.x += dm.x * 0.96;
                p_ctrl.y += 1u;
            } else if (p_ctrl.x == 1u) {
                float d_tap = base_dm.x;
                if ((mflags & 2u) != 0u) {
                    d_tap = apply_unmasked_csg_x(mp, min((uint)(H[3].w + 0.5), 256u), d_tap);
                } else if ((mflags & 32u) == 0u) {
                    if ((mflags & 16u) != 0u) d_tap = apply_tile_csg_x(mp, m_t.x, d_tap);
                    else if (p_ctrl.w > 0u) d_tap = apply_pack16_csg_x(mp, p_ctrl.w, ray_pack16, d_tap);
                }
                n_sdf += norm_kv * d_tap;
                p_ctrl.y += 1u;
                if (p_ctrl.y >= 4u) {
                    n_sdf = normalize(n_sdf);
                    bool sun_backface = (dot(n_sdf, sun_dir) < -0.14) && !(aux_s.x < -0.5);
                    if (sun_backface) mflags |= 128u;
                    float dist = m_t.x;
                    if (((mflags & 2u) != 0u) || dist > 60.0) {
                        post_s.x = -1.0;
                        if ((mflags & (2u | 32u | 128u)) != 0u) break;
                        p_ctrl.xyz = uint3(3u, 0u, (dist > 54.0 || ((mflags & 64u) != 0u)) ? 4u : 8u);
                        hp = hp + n_sdf * 0.03;
                    } else {
                        p_ctrl.xyz = uint3(2u, 0u, (dist > 52.0 || ((mflags & 64u) != 0u)) ? 2u : 4u);
                    }
                }
            } else if (p_ctrl.x == 2u) {
                float h_ao = 0.08 * (float)(p_ctrl.y + 1u);
                float d_ao = base_dm.x;
                if ((mflags & 16u) != 0u) d_ao = apply_tile_csg_x(mp, m_t.x, d_ao);
                else if (p_ctrl.w > 0u) d_ao = apply_pack16_csg_x(mp, p_ctrl.w, ray_pack16, d_ao);
                post_s.x += max(h_ao - d_ao, 0.0) * post_s.y;
                post_s.y *= 0.68;
                p_ctrl.y += 1u;
                if (p_ctrl.y >= p_ctrl.z) {
                    if ((mflags & (2u | 32u | 128u)) != 0u) break;
                    p_ctrl.xyz = uint3(3u, 0u, (m_t.x > 54.0 || ((mflags & 64u) != 0u)) ? 4u : 8u);
                    hp = hp + n_sdf * 0.03;
                }
            } else {
                float rp_s = length(mp - H[1].xyz);
                uint band_s = csg_depth_band(rp_s);
                uint b_bit_s = 1u << band_s;
                float h_s = base_dm.x;
                if ((BandAnyMask & b_bit_s) != 0u) {
                    bool skip_sub = (h_s >= max(0.128 * post_s.w, 0.045))
                        && (((BandHasAdd & b_bit_s) == 0u) || !any_tile_add_reaches(mp, h_s));
                    if (!skip_sub) {
                        h_s = apply_tile_csg_x(mp, rp_s, h_s);
                    }
                }
                if (h_s < 0.0035) {
                    post_s.z = 0.12;
                    break;
                }
                float y_s = (p_ctrl.y == 0u) ? 0.0 : (h_s * h_s) / max(2.0 * aux_s.z, 1e-4);
                float d_chord = sqrt(max(h_s * h_s - y_s * y_s, 0.0));
                float k_pen = lerp(22.0, 7.5, saturate(post_s.w * 0.25));
                post_s.z = min(post_s.z, saturate(k_pen * d_chord / max(0.04, post_s.w - y_s)));
                aux_s.z = h_s;
                post_s.w += clamp(h_s, 0.10, 1.55);
                p_ctrl.y += 1u;
                if (p_ctrl.y >= p_ctrl.z || post_s.w > 12.5) break;
            }
        }
        if ((mflags & 1u) != 0u) {
            hp = march_ro + march_rd * m_t.x;
            if (aux_s.x < 0.5) {
                aux_s.x = eval_base_arena(hp, biome).y;
            }
        }

        float ts = H[0].z;
        float3 acc = H[6].xyz;
        float3 sky_z = H[7].xyz;
        bool hit = ((mflags & 1u) != 0u);
        bool ray_warped = ((mflags & 2u) != 0u);
        bool portal_rift_hit = ((mflags & 4u) != 0u);
        bool far_navier_horizon = ((mflags & 32u) != 0u);
        bool sun_backface = ((mflags & 128u) != 0u);
        bool mesh_hit = ((mflags & 256u) != 0u);
        bool is_vm_pixel = ((mflags & 512u) != 0u);
        float dist = m_t.x;
        float first_leg_t = m_t.z;
        float hit_mat = aux_s.x;
        float glow = aux_s.y;

        float sun_dot = max(dot(march_rd, sun_dir), 0.0);
        float3 sky_col = sky_z + acc * (0.14 * fast_exp_neg(abs(march_rd.y) * 5.0)) + float3(1.4, 1.1, 0.8) * pow(sun_dot, 24.0);
        if (biome == 3u) {
            sky_col = eval_navier_sky_scenery_cs(march_rd, sun_dir, sky_z, acc, ts);
        } else if (biome == 2u && march_rd.y > 0.04) {
            float rib_u = abs(frac(march_rd.x / max(march_rd.y, 0.14) * 1.4) - 0.5);
            float rib_v = abs(frac(march_rd.z / max(march_rd.y, 0.14) * 1.4) - 0.5);
            float rib = step(0.45, max(rib_u, rib_v)) * fast_exp_neg(march_rd.y * 1.6);
            float aurora = (0.5 + 0.5 * sin(march_rd.x * 5.2 - march_rd.z * 3.8 + ts * 0.35)) * fast_exp_neg(march_rd.y * 2.1);
            sky_col += float3(0.05, 0.22, 0.30) * aurora + float3(0.12, 0.34, 0.42) * (rib * 0.45);
        }
        float fog_k = (biome == 1u) ? 0.018 : ((biome == 3u) ? 0.0068 : 0.013);

        hdr = sky_col;
        float total_dist = first_leg_t + dist;
        scene_t = ray_warped ? first_leg_t : world_far_t;

        if (!ray_warped && portal_rift_hit && first_leg_t > 0.05) {
            scene_t = first_leg_t;
            hdr = portal_rim_add;
        } else [branch] if (hit) {
            if (!ray_warped) scene_t = dist;
            float shd = ray_warped
                ? 0.85
                : (far_navier_horizon
                    ? saturate(0.52 + 0.48 * dot(n_sdf, sun_dir))
                    : (sun_backface ? 0.12 : max(post_s.z, 0.12)));
            float ao = (post_s.x < 0.0) ? 0.90 : clamp(1.0 - 1.8 * post_s.x, 0.22, 1.0);

            float tex_scale = 0.28;
            uint pbr_layer = select_world_pbr_layer(biome, hit_mat, hp, n_sdf, tex_scale);
            float px_cone = (2.0 / max(H[0].y * H[1].w, 64.0)) * total_dist;
            float mip_lod = clamp(log2(max(px_cone * tex_scale * 512.0, 1.0)), 0.0, 8.0);

            float4 alb_h, orm_e;
            float3 n_pbr;
            if (far_navier_horizon) {
                sample_pbr_planar1_cs(pbr_layer, hp, n_sdf, tex_scale, mip_lod, alb_h, n_pbr, orm_e);
            } else {
                sample_pbr_triplanar_cs(pbr_layer, hp, n_sdf, tex_scale, mip_lod, -march_rd, alb_h, n_pbr, orm_e);
            }

            uint weather_hit = (((uint)(H[6].w + 0.5)) >> 18u) & 3u;
            if (biome == 3u && weather_hit > 0u && hp.y > -3.5 && n_sdf.y > 0.65) {
                orm_e.g = clamp(orm_e.g * ((weather_hit == 2u) ? 0.34 : 0.46), 0.045, 1.0);
                float2 cell_rc = floor(hp.xz * 1.45);
                float2 loc_rc  = frac(hp.xz * 1.45) - 0.5;
                float r_drop = length(loc_rc) * 14.0 - frac(ts * 2.1 + frac(sin(dot(cell_rc, float2(12.9898, 78.233))) * 43758.5)) * 12.0;
                float rip = exp(-abs(r_drop) * 1.8) * 0.14;
                n_pbr = normalize(n_pbr + float3(loc_rc.x, 0.0, loc_rc.y) * rip);
            }

            uint n_fx_dec = min((uint)(SharedFxRow[0].y + 0.5), 32u);
            uint n_fx_lgt = min((uint)(SharedFxRow[0].z + 0.5), 16u);
            float3 lit = shade_turyn_pbr(pbr_layer, alb_h, n_pbr, orm_e, -march_rd, sun_dir, shd, ao, ts, hp, acc);
            if (biome == 3u && weather_hit > 0u && hp.y > -3.5 && n_sdf.y > 0.68 && (pbr_layer == 7u || pbr_layer == 5u)) {
                float fres_wet = 0.08 + 0.55 * pow(1.0 - saturate(dot(n_pbr, -march_rd)), 4.0);
                float3 wet_refl = eval_navier_sky_scenery_cs(reflect(march_rd, n_pbr), sun_dir, sky_z, acc, ts);
                lit = lerp(lit, wet_refl * 1.15, fres_wet * ((weather_hit == 2u) ? 0.62 : 0.46));
            }
            if (biome == 3u && weather_hit == 2u && hp.y > -3.5) {
                lit += float3(0.32, 0.52, 0.95) * (navier_storm_lightning_pulse(ts) * (0.28 + 0.32 * saturate(n_pbr.y)));
            }
            if (biome == 3u && hit_mat > 6.5 && hit_mat < 7.5) {
                lit = shade_navier_hydro_water_cs(hp, n_sdf, march_rd, sun_dir, sky_z, acc, shd, ao, ts);
            } else if (biome == 4u && hit_mat > 6.5 && hit_mat < 7.5) {
                float r_ab = length(hp.xz);
                float ang_ab = atan2(hp.z, hp.x);
                float swirl = 0.5 + 0.5 * sin(r_ab * 1.85 - ts * 5.2 + ang_ab * 4.0);
                float iri = 0.5 + 0.5 * cos(r_ab * 3.1 + ts * 3.6 - ang_ab * 3.0);
                float3 col_v = lerp(float3(0.32, 0.05, 0.62), float3(0.18, 1.95, 0.92), swirl * swirl);
                lit = (col_v + float3(1.55, 0.25, 1.15) * pow(iri, 3.0)) * (0.72 + 0.28 * shd);
            }
            if (!far_navier_horizon) {
                apply_fx_surface_decals_and_lights(hp, n_pbr, alb_h.rgb, n_fx_dec, n_fx_lgt, true, lit);
            }
            float fog_eff = fog_k * ((biome == 3u && weather_hit > 0u) ? 1.25 : 1.0);
            float fog = fast_exp_neg(total_dist * fog_eff);
            hdr = lerp(sky_col, lit, fog) + portal_rim_add;
        } else if (ray_warped) {
            hdr = sky_col + portal_rim_add;
        } else [branch] if (mesh_hit) {
            scene_t = mesh_t;
            float3 mg_rgb = MeshGbuf[sample_px].rgb;
            if (is_vm_pixel) {
                hdr = mg_rgb * (1.0 + H[7].w * 0.25);
            } else {
                uint n_fx_lgt_m = min((uint)(SharedFxRow[0].z + 0.5), 16u);
                float3 m_hp = H[1].xyz + rd * mesh_t;
                float m_shd = max(post_s.z, 0.12);
                float3 m_lit = mg_rgb * (0.48 + 0.52 * m_shd);
                apply_fx_surface_decals_and_lights(m_hp, normalize(-rd), mg_rgb, 0u, n_fx_lgt_m, false, m_lit);
                float fog = fast_exp_neg(mesh_t * fog_k);
                hdr = lerp(sky_col, m_lit, fog);
            }
        }
        if (!is_vm_pixel) {
            hdr += acc * glow;
            uint weather_ov = (((uint)(H[6].w + 0.5)) >> 18u) & 3u;
            if (biome == 3u && weather_ov > 0u && H[1].y > -3.5) {
                float az_r = atan2(rd.x, rd.z);
                float rain_u = az_r * 46.0 + rd.y * 6.5;
                float rain_col = floor(rain_u);
                float col_hash = frac(sin(rain_col * 91.7 + 17.3) * 43758.5453);
                float drop_v = frac(rd.y * 5.5 + ts * (4.6 + col_hash * 2.4) + col_hash * 11.0);
                float streak_x = smoothstep(0.42, 0.50, 0.5 - abs(frac(rain_u) - 0.5));
                float streak_y = smoothstep(0.0, 0.18, drop_v) * (1.0 - smoothstep(0.18, 0.52, drop_v));
                float vis_depth = saturate((scene_t - 2.2) * 0.08);
                float rain_gain = ((weather_ov == 2u) ? 0.26 : 0.17) * vis_depth;
                hdr += float3(0.38, 0.78, 1.05) * (streak_x * streak_y * rain_gain);
            }
            hdr += eval_volumetric_godrays_cs(H[1].xyz, rd, sun_dir, scene_t, biome, weather_ov, ts, sample_px);
        }

        uint wpn_id = ((code_bw >> 3u) & 3u) | (((code_bw >> 16u) & 3u) << 2u);
        uint ghost_kind = (code_bw >> 6u) & 3u;
        uint n_gravs = min((uint)(PortalMeta.y + 0.5), 8u);
        bool editor_mode = ((code_bw & 32u) != 0u);
        float3 ro = H[1].xyz;

        [branch] if (!editor_mode) {
            if (!is_vm_pixel && H[8].w > 0.5) {
                float3 ga = H[8].xyz, gb = H[9].xyz;
                float3 ba = gb - ga;
                float ba2 = max(dot(ba, ba), 1e-4);
                float3 w0 = ro - ga;
                float b_dot = dot(rd, ba);
                float denom = max(ba2 - b_dot * b_dot, 1e-4);
                float u_seg = saturate((dot(ba, w0) - b_dot * dot(rd, w0)) / denom);
                float s_ray = clamp(dot((ga + ba * u_seg) - ro, rd), 0.12, scene_t);
                float3 pr = ro + rd * s_ray;
                if (H[8].w > 1.5) {
                    float h_frac = saturate(dot(pr - ga, ba) / ba2);
                    float3 ortho = normalize(cross(ba, float3(0.0, 1.0, 0.15)));
                    float3 ortho2 = normalize(cross(ba, ortho));
                    float env = sin(h_frac * 3.14159) * (0.12 + 0.10 * h_frac);
                    float ang_h = h_frac * 18.85 - ts * 16.0;
                    float3 helix = (ortho * sin(ang_h) + ortho2 * cos(ang_h) * 0.55) * env;
                    float d_a1 = sd_capsule(pr + helix, ga, gb, 0.016);
                    float d_a2 = sd_capsule(pr - helix, ga, gb, 0.014);
                    hdr += float3(0.22, 1.95, 2.45) * (fast_exp_neg(max(d_a1, 0.0) * 34.0) * 0.92)
                         + float3(2.35, 1.65, 0.32) * (fast_exp_neg(max(d_a2, 0.0) * 34.0) * 0.88);
                } else {
                    float d_seg = sd_capsule(pr, ga, gb, 0.035);
                    hdr += float3(0.25, 1.55, 1.95) * (fast_exp_neg(max(d_seg, 0.0) * 18.0) * 1.35);
                }
            }
            if (!is_vm_pixel && H[10].w > 0.01) {
                float3 ra = H[10].xyz, rb = H[11].xyz;
                float3 ba = rb - ra;
                float ba2 = max(dot(ba, ba), 1e-4);
                float3 w0 = ro - ra;
                float b_dot = dot(rd, ba);
                float denom = max(ba2 - b_dot * b_dot, 1e-4);
                float u_seg = saturate((dot(ba, w0) - b_dot * dot(rd, w0)) / denom);
                float s_ray = clamp(dot((ra + ba * u_seg) - ro, rd), 0.12, scene_t);
                float3 pr = ro + rd * s_ray;
                float d_seg = sd_capsule(pr, ra, rb, 0.028);
                float beam_i = fast_exp_neg(max(d_seg, 0.0) * 24.0) * H[10].w;
                float3 bcol = (wpn_id == 1u) ? float3(2.2, 1.45, 0.35)
                            : ((wpn_id == 3u) ? float3(2.45, 1.55, 0.18)
                            : ((wpn_id == 4u) ? float3(0.28, 2.25, 2.15)
                            : ((wpn_id == 5u) ? float3(1.85, 2.25, 0.65) : float3(1.95, 0.75, 2.25))));
                hdr += bcol * beam_i * 2.1;
            }
            if (!is_vm_pixel && ((code_bw & 256u) == 0u)) {
                for (int ps = 1; ps <= 6; ++ps) {
                    float pt_s = (float)ps * 4.2;
                    if (pt_s >= scene_t) break;
                    float d_ph = eval_phantom_escher_bridge(ro + rd * pt_s, biome);
                    if (abs(d_ph) < 0.32) {
                        float ph_i = fast_exp_neg(abs(d_ph) * 11.0) * (0.65 + 0.35 * sin(ts * 5.5 + pt_s));
                        hdr += float3(0.22, 1.35, 1.85) * (ph_i * 0.16);
                    }
                }
            }
            if (H[5].w > 0.5) {
                float3 cc = H[5].xyz;
                float  cr = H[5].w;
                float3 oc = ro - cc;
                float  b_c = dot(oc, rd);
                float  c_c = dot(oc, oc) - cr * cr;
                float  disc_c = b_c * b_c - c_c;
                if (disc_c > 0.0) {
                    float sq_c = sqrt(disc_c);
                    float t_near = -b_c - sq_c;
                    float t_far  = -b_c + sq_c;
                    float t_shell = (t_near > 0.08) ? t_near : t_far;
                    if (!is_vm_pixel && t_shell > 0.08 && t_shell < scene_t) {
                        float3 sp_c = ro + rd * t_shell;
                        float3 sn_c = normalize(sp_c - cc);
                        float fres_c = pow(1.0 - saturate(abs(dot(sn_c, rd))), 2.6);
                        float hex_rip = 0.5 + 0.5 * sin(sp_c.x * 3.4 + sp_c.y * 4.1 + sp_c.z * 3.4 - ts * 6.0);
                        hdr += float3(2.15, 0.32, 0.58) * (fres_c * 0.52 + hex_rip * 0.11);
                    }
                    if (c_c < 0.0) {
                        hdr = lerp(hdr, hdr * float3(1.18, 0.88, 1.06) + float3(0.06, 0.01, 0.03), 0.35);
                    }
                }
            }
            if (!is_vm_pixel && n_gravs > 0u) {
                float3 inv_rd = 1.0 / (abs(rd) < 1e-5 ? float3(1e-5, 1e-5, 1e-5) : rd);
                [loop]
                for (uint gi = 0u; gi < n_gravs; ++gi) {
                    uint gb = gi * 3u;
                    float3 gc = SharedGrav[gb + 0u].xyz;
                    float3 gh = SharedGrav[gb + 1u].xyz;
                    float3 gu = SharedGrav[gb + 2u].xyz;
                    float3 t0g = (gc - gh - ro) * inv_rd;
                    float3 t1g = (gc + gh - ro) * inv_rd;
                    float3 tmin_g = min(t0g, t1g);
                    float3 tmax_g = max(t0g, t1g);
                    float t_en = max(max(tmin_g.x, tmin_g.y), max(tmin_g.z, 0.10));
                    float t_ex = min(min(tmax_g.x, tmax_g.y), min(tmax_g.z, scene_t));
                    if (t_ex > t_en) {
                        float3 gp = ro + rd * (0.5 * (t_en + t_ex));
                        float flow = frac(dot(gp, -gu) * 0.45 - ts * 1.35);
                        float band = smoothstep(0.78, 0.96, flow) * (1.0 - smoothstep(0.96, 1.0, flow));
                        float grid_l = fast_exp_neg(abs(frac(gp.x * 0.5) - 0.5) * 14.0)
                                     * fast_exp_neg(abs(frac(gp.z * 0.5) - 0.5) * 14.0);
                        hdr += float3(0.38, 1.45, 2.25) * ((band * 0.24 + grid_l * 0.14) * saturate((t_ex - t_en) * 0.18));
                    }
                }
            }
            if (!is_vm_pixel && ((ActivePartMask[0] | ActivePartMask[1]) != 0u)) {
                [unroll]
                for (uint pw = 0u; pw < 2u; ++pw) {
                    uint pm = ActivePartMask[pw];
                    uint pbase = pw << 5u;
                    [loop]
                    while (pm != 0u) {
                        uint pbit = firstbitlow(pm);
                        pm &= (pm - 1u);
                        uint pidx = pbase + pbit;
                        float4 p0 = SharedFxRow[1u + pidx * 2u];
                        float3 vbp = p0.xyz - ro;
                        float tp = dot(vbp, rd);
                        if (tp > 0.08 && tp < scene_t) {
                            float prad = max(p0.w, 0.025);
                            float perp = length(vbp - rd * tp);
                            if (perp <= prad * 2.8) {
                                float4 p1 = SharedFxRow[2u + pidx * 2u];
                                float core_p = saturate(1.0 - perp / prad);
                                float halo_p = fast_exp_neg(max(perp - prad * 0.25, 0.0) * (3.8 / prad));
                                hdr += p1.rgb * (core_p * core_p * 1.15 + halo_p * 0.28);
                            }
                        }
                    }
                }
            }
        } else {
            float3 gpos = H[8].xyz;
            float grad = max(H[9].x, 0.35);
            float gyaw = H[9].y;
            float axis_len = clamp(grad * 0.95, 1.15, 3.2);
            float cy_g = cos(gyaw), sy_g = sin(gyaw);
            float3 axes_b[3] = {
                gpos + float3(cy_g, 0.0, -sy_g) * axis_len,
                gpos + float3(0.0, axis_len, 0.0),
                gpos + float3(sy_g, 0.0, cy_g) * axis_len
            };
            float3 axes_c[3] = { float3(2.35, 0.28, 0.22), float3(0.25, 2.25, 0.45), float3(0.28, 1.15, 2.40) };
            [unroll]
            for (int ai = 0; ai < 3; ++ai) {
                float3 ba = axes_b[ai] - gpos;
                float ba2 = max(dot(ba, ba), 1e-4);
                float3 w0 = ro - gpos;
                float b_dot = dot(rd, ba);
                float denom = max(ba2 - b_dot * b_dot, 1e-4);
                float s_ray = clamp((b_dot * dot(ba, w0) - ba2 * dot(rd, w0)) / denom, 0.05, 75.0);
                float vis = (s_ray <= scene_t + 0.08) ? 1.0 : 0.25;
                float d_seg = sd_capsule(ro + rd * s_ray, gpos, axes_b[ai], 0.038);
                hdr += axes_c[ai] * (fast_exp_neg(max(d_seg, 0.0) * 24.0) * 1.45 * vis);
            }
            if (ghost_kind == 1u) {
                float3 oc = ro - gpos;
                float b_s = dot(oc, rd);
                float c_s = dot(oc, oc) - grad * grad;
                float disc = b_s * b_s - c_s;
                if (disc > 0.0) {
                    float sq = sqrt(disc);
                    float t_s = (-b_s - sq > 0.05) ? (-b_s - sq) : (-b_s + sq);
                    if (t_s > 0.05 && t_s < scene_t + 0.15) {
                        float3 rel = (ro + rd * t_s) - gpos;
                        float ring = max(fast_exp_neg(abs(rel.x) * 18.0), max(fast_exp_neg(abs(rel.y) * 18.0), fast_exp_neg(abs(rel.z) * 18.0)));
                        float rim = pow(1.0 - saturate(abs(dot(normalize(rel), rd))), 3.0);
                        hdr += float3(2.25, 0.72, 0.16) * (ring * 1.15 + rim * 0.55);
                    }
                }
            } else if (ghost_kind == 2u || ghost_kind == 3u) {
                float3 inv_d = 1.0 / (abs(rd) < 1e-5 ? float3(1e-5, 1e-5, 1e-5) : rd);
                float3 t0s = (gpos - grad - ro) * inv_d;
                float3 t1s = (gpos + grad - ro) * inv_d;
                float3 tmin3 = min(t0s, t1s);
                float3 tmax3 = max(t0s, t1s);
                float tn = max(max(tmin3.x, tmin3.y), max(tmin3.z, 0.05));
                float tf = min(min(tmax3.x, tmax3.y), tmax3.z);
                if (tf >= tn && tn < scene_t + 0.20) {
                    float3 cage_c = (ghost_kind == 3u)
                        ? (float3(2.35, 1.85, 0.28) * (0.85 + 0.15 * sin(ts * 8.0)))
                        : float3(0.25, 1.85, 2.35);
                    float w_edge = max(0.055, grad * 0.045);
                    float3 p_n = abs((ro + rd * tn) - gpos);
                    int e_cnt = ((abs(p_n.x - grad) < w_edge) ? 1 : 0)
                              + ((abs(p_n.y - grad) < w_edge) ? 1 : 0)
                              + ((abs(p_n.z - grad) < w_edge) ? 1 : 0);
                    if (e_cnt >= 2) {
                        hdr += cage_c * 1.35;
                    } else if (tf < scene_t + 0.20) {
                        float3 p_f = abs((ro + rd * tf) - gpos);
                        int ef_cnt = ((abs(p_f.x - grad) < w_edge) ? 1 : 0)
                                   + ((abs(p_f.y - grad) < w_edge) ? 1 : 0)
                                   + ((abs(p_f.z - grad) < w_edge) ? 1 : 0);
                        if (ef_cnt >= 2) hdr += cage_c * 0.55;
                    }
                }
            }
            float3 sp_a = H[10].xyz;
            float3 sp_b = sp_a + float3(0.0, 2.4, 0.0);
            float3 sba = sp_b - sp_a;
            float sba2 = max(dot(sba, sba), 1e-4);
            float3 sw0 = ro - sp_a;
            float sb_dot = dot(rd, sba);
            float s_t = clamp((sb_dot * dot(sba, sw0) - sba2 * dot(rd, sw0)) / max(sba2 - sb_dot * sb_dot, 1e-4), 0.05, scene_t);
            float d_sp = sd_capsule(ro + rd * s_t, sp_a, sp_b, 0.055);
            hdr += float3(0.35, 2.15, 1.15) * (fast_exp_neg(max(d_sp, 0.0) * 16.0) * 0.95);
        }
        [branch] if (drs_tier != 0u) {
            DrsHdrTile[((sxy_packed >> 8u) & 15u) * 16u + (sxy_packed & 15u)] = float4(hdr, scene_t);
        }
    }

    GroupMemoryBarrierWithGroupSync();

    if (dtid.x >= w || dtid.y >= h) return;
    bool editor_mode = ((code_bw & 32u) != 0u);
    uint cflags_out = (uint)(H[6].w + 0.5);
    bool in_modal_card = ((((cflags_out & 16u) != 0u) && H[11].w < 0.99)
        && (int)dtid.x >= (((int)w - 808) >> 1) && (int)dtid.x < ((((int)w - 808) >> 1) + 808)
        && (int)dtid.y >= (((int)h - 504) >> 1) && (int)dtid.y < ((((int)h - 504) >> 1) + 504));
    [branch] if (in_modal_card) {
        float3 m_bg = aces_tonemap_srgb(H[7].xyz * 0.36 + H[6].xyz * 0.05);
        OutTex[dtid.xy] = float4(apply_pause_menu_modal(m_bg, dtid.xy, w, h, MenuTex), 1.0);
        return;
    }
    uint drs_out = editor_mode ? 0u : ((cflags_out >> 20u) & 3u);
    uint2 gtid = uint2(gidx & 15u, gidx >> 4u);
    [branch] if (drs_out != 0u) {
        float4 disp_mg = MeshGbuf[dtid.xy];
        float disp_mesh_t = disp_mg.w;
        bool disp_mesh_hit = (disp_mesh_t < 60000.0);
        bool disp_is_vm = (disp_mesh_t < 0.075);
        bool drs_sub_pixel = (!disp_is_vm && !editor_mode && (
            (drs_out == 1u && ((gtid.x & 1u) == 1u) && ((gtid.y & 1u) == 1u)) ||
            (drs_out == 2u && (((gtid.x ^ gtid.y) & 1u) == 1u))
        ));
        if (disp_is_vm) {
            hdr = disp_mg.rgb * (1.0 + H[7].w * 0.25);
            scene_t = disp_mesh_t;
            if (H[5].w > 0.5) {
                float3 oc_vm = H[1].xyz - H[5].xyz;
                if (dot(oc_vm, oc_vm) < H[5].w * H[5].w) {
                    hdr = lerp(hdr, hdr * float3(1.18, 0.88, 1.06) + float3(0.06, 0.01, 0.03), 0.35);
                }
            }
        } else if (drs_sub_pixel) {
            uint lx_n = (gtid.x > 0u) ? (gtid.x - 1u) : min(gtid.x + 1u, 15u);
            uint rx_n = (gtid.x < 15u && (dtid.x + 1u) < w) ? (gtid.x + 1u) : lx_n;
            uint uy_n = (gtid.y > 0u) ? (gtid.y - 1u) : min(gtid.y + 1u, 15u);
            uint dy_n = (gtid.y < 15u && (dtid.y + 1u) < h) ? (gtid.y + 1u) : uy_n;
            float4 s0 = DrsHdrTile[gtid.y * 16u + lx_n];
            float4 s1 = DrsHdrTile[gtid.y * 16u + rx_n];
            float4 s2 = DrsHdrTile[uy_n * 16u + gtid.x];
            float4 s3 = DrsHdrTile[dy_n * 16u + gtid.x];
            float ref_d = disp_mesh_hit ? disp_mesh_t : (0.25 * (s0.w + s1.w + s2.w + s3.w));
            float w0 = ((s0.w < 0.075) ? 0.001 : 1.0) / (0.20 + abs(s0.w - ref_d));
            float w1 = ((s1.w < 0.075) ? 0.001 : 1.0) / (0.20 + abs(s1.w - ref_d));
            float w2 = ((s2.w < 0.075) ? 0.001 : 1.0) / (0.20 + abs(s2.w - ref_d));
            float w3 = ((s3.w < 0.075) ? 0.001 : 1.0) / (0.20 + abs(s3.w - ref_d));
            float w_sum = max(w0 + w1 + w2 + w3, 1e-4);
            hdr = (s0.rgb * w0 + s1.rgb * w1 + s2.rgb * w2 + s3.rgb * w3) / w_sum;
            scene_t = (s0.w * w0 + s1.w * w1 + s2.w * w2 + s3.w * w3) / w_sum;
        } else {
            float4 own_s = DrsHdrTile[gtid.y * 16u + gtid.x];
            hdr = own_s.rgb;
            scene_t = own_s.w;
        }
    }

    float aspect = H[0].w;
    float ts = H[0].z;
    float u = (2.0 * (((float)dtid.x + 0.5) / H[0].x) - 1.0) * aspect;
    float v = 1.0 - 2.0 * (((float)dtid.y + 0.5) / H[0].y);

    float3 srgb = aces_tonemap_srgb(hdr);

    float hurt_f = frac(H[11].w) * 2.2;
    if (hurt_f > 0.01) {
        float vig = saturate((length(float2(u / max(aspect, 0.5), v)) - 0.55) * 1.4);
        srgb = lerp(srgb, float3(0.95, 0.12, 0.10), vig * hurt_f * 0.65);
    }
    float gaze_f = (float)((code_bw >> 9u) & 127u) * 0.01;
    if (gaze_f > 0.02 && ((code_bw & 256u) == 0u)) {
        float g_vig = saturate((length(float2(u / max(aspect, 0.5), v)) - 0.42) * 1.35);
        float3 iri_g = float3(
            0.55 + 0.45 * sin(ts * 5.0 + u * 4.0),
            0.20 + 0.70 * cos(ts * 4.3 - v * 5.0),
            0.85
        );
        srgb = lerp(srgb, iri_g, g_vig * gaze_f * 0.52);
    }

    // Crisp In-Window GPU HUD & Dynamic Hitmarker Crosshair
    if (H[11].w < 0.99) {
        int cx = (int)dtid.x - (int)(w / 2u);
        int cy = (int)dtid.y - (int)(h / 2u);
        uint cflags = (uint)(H[6].w + 0.5);
        int gap = 4 + (int)clamp(H[4].w * 0.012, 0.0, 10.0);
        bool on_cross = ((abs(cx) >= gap && abs(cx) <= gap + 7 && abs(cy) <= 1) ||
                         (abs(cy) >= gap && abs(cy) <= gap + 7 && abs(cx) <= 1) ||
                         (abs(cx) <= 1 && abs(cy) <= 1));
        if (on_cross) {
            srgb = ((cflags & 1u) != 0u) ? float3(0.25, 1.0, 0.65) : float3(0.95, 0.98, 1.0);
        }
        if ((cflags & 6u) != 0u) {
            int acx = abs(cx), acy = abs(cy);
            if (acx >= 5 && acx <= 13 && abs(acx - acy) <= 1) {
                srgb = ((cflags & 4u) != 0u) ? float3(1.0, 0.28, 0.25) : float3(1.0, 0.88, 0.25);
            }
        }

        if (dtid.y < 24u) {
            srgb *= 0.22;
            if (((cflags & 256u) != 0u) && dtid.x + 18u >= w && dtid.x + 8u <= w && dtid.y >= 7u && dtid.y <= 17u) {
                float2 r_d = float2((float)dtid.x - (float)(w - 13u), (float)dtid.y - 12.0);
                if (dot(r_d, r_d) <= 22.0) {
                    srgb = (sin(ts * 7.5) > -0.25) ? float3(1.0, 0.18, 0.16) : float3(0.55, 0.08, 0.08);
                }
            }
            if (dtid.y >= 5u && dtid.y < 19u && dtid.x >= 12u) {
                uint gx = (dtid.x - 12u) / 12u;
                uint lx = ((dtid.x - 12u) % 12u) / 2u;
                uint ly = (dtid.y - 5u) / 2u;
                if (gx < 96u && lx < 5u && ly < 7u) {
                    uint ch = fetch_hud_char(gx);
                    uint row_b = glyph_row_5x7(ch, ly);
                    if (((row_b >> (4u - lx)) & 1u) != 0u) srgb = editor_mode ? float3(1.0, 0.84, 0.28) : float3(0.48, 0.90, 1.0);
                }
            }
        } else if (((cflags >> 9u) & 127u) > 0u && dtid.y >= 26u && dtid.y < 34u) {
            uint bx0 = (w * 26u) / 100u;
            uint bx1 = (w * 74u) / 100u;
            if (dtid.x >= bx0 && dtid.x <= bx1) {
                uint bw = max(bx1 - bx0, 1u);
                uint bpct = (cflags >> 9u) & 127u;
                uint bph = (cflags >> 16u) & 3u;
                bool border = (dtid.y == 26u || dtid.y == 33u || dtid.x == bx0 || dtid.x == bx1);
                bool notch = ((dtid.x - bx0) == (bw * 30u) / 100u) || ((dtid.x - bx0) == (bw * 65u) / 100u);
                if (border || notch) {
                    srgb = float3(0.95, 0.78, 0.30);
                } else {
                    srgb *= 0.25;
                    if ((dtid.x - bx0) * 100u <= bw * bpct) {
                        float3 bcol = (bph == 1u) ? float3(0.96, 0.68, 0.18)
                                    : ((bph == 2u) ? float3(0.95, 0.22, 0.36) : float3(0.28, 0.92, 1.0));
                        srgb = bcol;
                    }
                }
            }
        } else if (dtid.y >= h - 30u) {
            srgb *= 0.22;
            if (dtid.y >= h - 30u && dtid.y < h - 25u && dtid.x >= 12u && dtid.x < 332u) {
                float fill = saturate(H[4].w / 850.0);
                if ((float)(dtid.x - 12u) < fill * 320.0) {
                    srgb = lerp(float3(0.15, 0.85, 1.0), float3(1.0, 0.35, 0.75), fill);
                }
            }
            if (dtid.y >= h - 20u && dtid.y < h - 6u && dtid.x >= 12u) {
                uint gx = (dtid.x - 12u) / 12u;
                uint lx = ((dtid.x - 12u) % 12u) / 2u;
                uint ly = (dtid.y - (h - 20u)) / 2u;
                if (gx < 96u && lx < 5u && ly < 7u) {
                    uint ch = fetch_hud_char(96u + gx);
                    uint row_b = glyph_row_5x7(ch, ly);
                    if (((row_b >> (4u - lx)) & 1u) != 0u) srgb = float3(0.95, 0.96, 0.98);
                }
            }
        }
        if ((cflags & 16u) != 0u) {
            srgb = apply_pause_menu_modal(srgb, dtid.xy, w, h, MenuTex);
        }
    }

    OutTex[dtid.xy] = float4(srgb, 1.0);
}
"#,
    );
    s.replace("__OMEGA_HLSL_GLYPH_FN__", &build_hlsl_glyph_5x7_fn())
}

pub fn build_game_glyph_hlsl() -> String {
    r#"
cbuffer GameCB : register(b0) {
    float4 H[12];
    uint4  HudC[12];
};

Texture2D<float4> SrcTex  : register(t0);
Texture2D<float4> MenuTex : register(t1);
RWTexture2D<unorm float4> OutGlyph : register(u0);

__OMEGA_HLSL_GLYPH_FN__

float3 menu_fg_palette(uint fg_id) {
    if (fg_id == 1u) return float3(0.32, 0.94, 1.00);
    if (fg_id == 2u) return float3(1.00, 0.86, 0.28);
    if (fg_id == 3u) return float3(0.32, 0.98, 0.64);
    if (fg_id == 4u) return float3(0.55, 0.67, 0.79);
    if (fg_id == 5u) return float3(1.00, 0.42, 0.40);
    return float3(0.94, 0.97, 1.00);
}

float3 apply_pause_menu_modal(float3 base_rgb, uint2 px, uint w, uint h, Texture2D<float4> mtex) {
    float3 srgb = base_rgb * 0.24;
    int box_w = 64 * 12 + 40;
    int box_h = 26 * 18 + 36;
    int bx0 = ((int)w - box_w) >> 1;
    int by0 = ((int)h - box_h) >> 1;
    int ix = (int)px.x - bx0;
    int iy = (int)px.y - by0;
    if (ix >= 0 && ix < box_w && iy >= 0 && iy < box_h) {
        if (ix < 2 || ix >= box_w - 2 || iy < 2 || iy >= box_h - 2) {
            return float3(0.26, 0.90, 1.00);
        }
        if (iy == 3 || iy == box_h - 4) {
            return float3(0.88, 0.70, 0.22);
        }
        srgb = srgb * 0.22 + float3(0.03, 0.06, 0.11);
        int gx = ix - 20;
        int gy = iy - 18;
        if (gx >= 0 && gx < 64 * 12 && gy >= 0 && gy < 26 * 18) {
            uint col = ((uint)gx) / 12u;
            uint row = ((uint)gy) / 18u;
            uint lx = ((uint)gx) % 12u;
            uint ly = ((uint)gy) % 18u;
            float4 cell = mtex.Load(int3((int)col, (int)row, 0));
            uint ch = (uint)(cell.x + 0.5);
            uint fg_id = (uint)(cell.y + 0.5);
            uint bg_id = (uint)(cell.z + 0.5);

            if (bg_id == 1u) {
                srgb = float3(0.05, 0.15, 0.25);
            } else if (bg_id == 2u) {
                srgb = (gx < 4) ? float3(1.00, 0.84, 0.26) : float3(0.13, 0.24, 0.37);
            } else if (bg_id == 3u) {
                srgb = float3(0.06, 0.11, 0.18);
            }

            if (lx >= 1u && lx < 11u && ly >= 2u && ly < 16u && ch > 32u) {
                uint sx = (lx - 1u) / 2u;
                uint sy = (ly - 2u) / 2u;
                uint rb = glyph_row_5x7(ch, sy);
                if (((rb >> (4u - sx)) & 1u) != 0u) {
                    srgb = menu_fg_palette(fg_id);
                }
            }
        }
    }
    return srgb;
}

uint fetch_hud_char(uint idx) {
    uint word_i = idx >> 2u;
    uint byte_i = idx & 3u;
    uint4 blk = HudC[word_i >> 2u];
    uint lane = word_i & 3u;
    uint w = (lane == 0u) ? blk.x : ((lane == 1u) ? blk.y : ((lane == 2u) ? blk.z : blk.w));
    return (w >> (byte_i * 8u)) & 0xFFu;
}

[numthreads(16, 16, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID) {
    uint w = (uint)(H[0].x + 0.5);
    uint h = (uint)(H[0].y + 0.5);
    if (dtid.x >= w || dtid.y >= h) return;

    uint cx0 = (dtid.x / 8u) * 8u;
    uint cy0 = (dtid.y / 16u) * 16u;
    uint lx = dtid.x - cx0;
    uint ly = dtid.y - cy0;

    float l_sum = 0.0;
    [unroll]
    for (uint sy = 0u; sy < 4u; ++sy) {
        [unroll]
        for (uint sx = 0u; sx < 2u; ++sx) {
            uint2 sp = uint2(min(cx0 + sx * 4u + 2u, w - 1u), min(cy0 + sy * 4u + 2u, h - 1u));
            float3 c = SrcTex[sp].rgb;
            l_sum += dot(c, float3(0.299, 0.587, 0.114));
        }
    }
    float thresh = l_sum * 0.125;

    uint2 dp = uint2(min(cx0 + (lx / 4u) * 4u + 2u, w - 1u), min(cy0 + (ly / 4u) * 4u + 2u, h - 1u));
    float3 dc = SrcTex[dp].rgb;
    float dl = dot(dc, float3(0.299, 0.587, 0.114));

    uint sub_x = lx % 4u;
    uint sub_y = ly % 4u;
    bool inside_dot = (sub_x >= 1u && sub_x <= 2u && sub_y >= 1u && sub_y <= 2u);
    bool dot_on = (dl >= thresh * 0.92 && dl > 0.045);

    // Diegetic F3 Cognitive Hazard Visor boost: amplifies anomaly cyan/amber/magenta emissive cores!
    float chroma = max(dc.r, max(dc.g, dc.b)) - min(dc.r, min(dc.g, dc.b));
    float visor_gain = 1.28 + chroma * 0.35;
    float3 srgb = (dot_on && inside_dot) ? saturate(dc * visor_gain) : (dc * 0.14);

    uint code_bw = (uint)(H[2].w + 0.5);
    bool editor_mode = ((code_bw & 32u) != 0u);
    uint cflags = (uint)(H[6].w + 0.5);
    int cx = (int)dtid.x - (int)(w / 2u);
    int cy = (int)dtid.y - (int)(h / 2u);
    int gap = 4 + (int)clamp(H[4].w * 0.012, 0.0, 10.0);
    if ((abs(cx) >= gap && abs(cx) <= gap + 7 && abs(cy) <= 1) ||
        (abs(cy) >= gap && abs(cy) <= gap + 7 && abs(cx) <= 1) ||
        (abs(cx) <= 1 && abs(cy) <= 1)) {
        srgb = ((cflags & 1u) != 0u) ? float3(0.25, 1.0, 0.65) : float3(0.95, 0.98, 1.0);
    }
    if ((cflags & 6u) != 0u) {
        int acx = abs(cx), acy = abs(cy);
        if (acx >= 5 && acx <= 13 && abs(acx - acy) <= 1) {
            srgb = ((cflags & 4u) != 0u) ? float3(1.0, 0.28, 0.25) : float3(1.0, 0.88, 0.25);
        }
    }

    if (dtid.y < 24u) {
        srgb *= 0.22;
        if (((cflags & 256u) != 0u) && dtid.x + 18u >= w && dtid.x + 8u <= w && dtid.y >= 7u && dtid.y <= 17u) {
            float2 r_d = float2((float)dtid.x - (float)(w - 13u), (float)dtid.y - 12.0);
            if (dot(r_d, r_d) <= 22.0) {
                srgb = float3(1.0, 0.22, 0.20);
            }
        }
        if (dtid.y >= 5u && dtid.y < 19u && dtid.x >= 12u) {
            uint gx = (dtid.x - 12u) / 12u;
            uint clx = ((dtid.x - 12u) % 12u) / 2u;
            uint cly = (dtid.y - 5u) / 2u;
            if (gx < 96u && clx < 5u && cly < 7u) {
                uint ch = fetch_hud_char(gx);
                uint row_b = glyph_row_5x7(ch, cly);
                if (((row_b >> (4u - clx)) & 1u) != 0u) srgb = editor_mode ? float3(1.0, 0.84, 0.28) : float3(0.45, 0.95, 0.78);
            }
        }
    } else if (dtid.y >= h - 30u) {
        srgb *= 0.22;
        if (dtid.y >= h - 30u && dtid.y < h - 25u && dtid.x >= 12u && dtid.x < 332u) {
            float fill = saturate(H[4].w / 850.0);
            if ((float)(dtid.x - 12u) < fill * 320.0) {
                srgb = lerp(float3(0.20, 0.95, 0.75), float3(1.0, 0.45, 0.85), fill);
            }
        }
        if (dtid.y >= h - 20u && dtid.y < h - 6u && dtid.x >= 12u) {
            uint gx = (dtid.x - 12u) / 12u;
            uint clx = ((dtid.x - 12u) % 12u) / 2u;
            uint cly = (dtid.y - (h - 20u)) / 2u;
            if (gx < 96u && clx < 5u && cly < 7u) {
                uint ch = fetch_hud_char(96u + gx);
                uint row_b = glyph_row_5x7(ch, cly);
                if (((row_b >> (4u - clx)) & 1u) != 0u) srgb = float3(0.95, 0.98, 1.0);
            }
        }
    }

    if ((cflags & 16u) != 0u) {
        srgb = apply_pause_menu_modal(srgb, dtid.xy, w, h, MenuTex);
    }
    OutGlyph[dtid.xy] = float4(srgb, 1.0);
}
"#
    .replace("__OMEGA_HLSL_GLYPH_FN__", &build_hlsl_glyph_5x7_fn())
}


/// Milestone v2.1 5th SM5.0 Shader: GPU `cs_5_0` 2x2 Box-Filter Half-Resolution Recorder Downsampler!
/// Downsamples `1280x720 -> 640x360` directly on the GPU in `< 0.03 ms` (`40x23` groups), shrinking
/// PCIe `D3D11_USAGE_STAGING` readback traffic 4.0x (`3.68 MB -> 0.92 MB/frame`) and eliminating
/// `921,600` uncached CPU Write-Combined byte reads per recorded `.AVI` frame!
pub fn build_game_rec_downsample_hlsl() -> String {
    r#"
Texture2D<float4> SrcFull : register(t0);
RWTexture2D<unorm float4> DstHalf : register(u0);

[numthreads(16, 16, 1)]
void CSMain(uint3 dtid : SV_DispatchThreadID) {
    uint sw = 0u;
    uint sh = 0u;
    SrcFull.GetDimensions(sw, sh);
    uint dw = max(sw >> 1u, 64u);
    uint dh = max(sh >> 1u, 48u);
    if (dtid.x >= dw || dtid.y >= dh) {
        return;
    }

    uint max_x = (sw > 0u) ? (sw - 1u) : 0u;
    uint max_y = (sh > 0u) ? (sh - 1u) : 0u;
    uint sx0 = min((dtid.x * sw) / dw, max_x);
    uint sx1 = min(sx0 + 1u, max_x);
    uint sy0 = min((dtid.y * sh) / dh, max_y);
    uint sy1 = min(sy0 + 1u, max_y);

    float4 c00 = SrcFull.Load(int3((int)sx0, (int)sy0, 0));
    float4 c10 = SrcFull.Load(int3((int)sx1, (int)sy0, 0));
    float4 c01 = SrcFull.Load(int3((int)sx0, (int)sy1, 0));
    float4 c11 = SrcFull.Load(int3((int)sx1, (int)sy1, 0));
    DstHalf[dtid.xy] = (c00 + c10 + c01 + c11) * 0.25;
}
"#
    .to_string()
}

// =============================================================================
// DirectX 11 + DXGI SwapChain Hybrid Raster + Texture2DArray PBR + Compute FFI
// =============================================================================
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

const IID_IDXGIFACTORY1: Guid = Guid {
    data1: 0x770aae78,
    data2: 0xf26f,
    data3: 0x4dba,
    data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
};

const IID_ID3D11TEXTURE2D: Guid = Guid {
    data1: 0x6f15aaf2,
    data2: 0xd208,
    data3: 0x4e89,
    data4: [0x9a, 0xb4, 0x48, 0x95, 0x35, 0xd3, 0x4f, 0x9c],
};

const IID_IDXGIADAPTER3: Guid = Guid {
    data1: 0x645967a4,
    data2: 0x1392,
    data3: 0x4310,
    data4: [0xa7, 0x98, 0x80, 0x53, 0xce, 0x3e, 0x93, 0xfd],
};

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct DxgiQueryVideoMemoryInfo {
    pub budget: u64,
    pub current_usage: u64,
    pub available_for_reservation: u64,
    pub current_reservation: u64,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11MappedSubresource {
    pub p_data: *mut c_void,
    pub row_pitch: u32,
    pub depth_pitch: u32,
}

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
pub struct DxgiSwapChainDesc {
    pub width: u32,
    pub height: u32,
    pub refresh_num: u32,
    pub refresh_den: u32,
    pub format: u32,
    pub scanline_ordering: u32,
    pub scaling: u32,
    pub sample_count: u32,
    pub sample_quality: u32,
    pub buffer_usage: u32,
    pub buffer_count: u32,
    pub output_window: *mut c_void,
    pub windowed: i32,
    pub swap_effect: u32,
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
pub struct D3d11Texture2dDesc {
    pub width: u32,
    pub height: u32,
    pub mip_levels: u32,
    pub array_size: u32,
    pub format: u32,
    pub sample_count: u32,
    pub sample_quality: u32,
    pub usage: u32,
    pub bind_flags: u32,
    pub cpu_access_flags: u32,
    pub misc_flags: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11SubresourceData {
    pub p_sys_mem: *const c_void,
    pub sys_mem_pitch: u32,
    pub sys_mem_slice_pitch: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11Tex2dArraySrv {
    pub most_detailed_mip: u32,
    pub mip_levels: u32,
    pub first_array_slice: u32,
    pub array_size: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11ShaderResourceViewDesc {
    pub format: u32,
    pub view_dimension: u32,
    pub tex2d_array: D3d11Tex2dArraySrv,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11SamplerDesc {
    pub filter: u32,
    pub address_u: u32,
    pub address_v: u32,
    pub address_w: u32,
    pub mip_lod_bias: f32,
    pub max_anisotropy: u32,
    pub comparison_func: u32,
    pub border_color: [f32; 4],
    pub min_lod: f32,
    pub max_lod: f32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11Box {
    pub left: u32,
    pub top: u32,
    pub front: u32,
    pub right: u32,
    pub bottom: u32,
    pub back: u32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11Viewport {
    pub top_left_x: f32,
    pub top_left_y: f32,
    pub width: f32,
    pub height: f32,
    pub min_depth: f32,
    pub max_depth: f32,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct D3d11RasterizerDesc {
    pub fill_mode: u32,
    pub cull_mode: u32,
    pub front_counter_clockwise: i32,
    pub depth_bias: i32,
    pub depth_bias_clamp: f32,
    pub slope_scaled_depth_bias: f32,
    pub depth_clip_enable: i32,
    pub scissor_enable: i32,
    pub multisample_enable: i32,
    pub antialiased_line_enable: i32,
}

const DXGI_FORMAT_R32G32B32A32_FLOAT: u32 = 2;
const DXGI_FORMAT_R8G8B8A8_UNORM: u32 = 28;
const DXGI_FORMAT_D32_FLOAT: u32 = 40;
const DXGI_USAGE_RENDER_TARGET_OUTPUT: u32 = 0x20;
const DXGI_ADAPTER_FLAG_SOFTWARE: u32 = 2;
const D3D_DRIVER_TYPE_UNKNOWN: u32 = 0;
const D3D_DRIVER_TYPE_HARDWARE: u32 = 1;
const D3D11_SDK_VERSION: u32 = 7;
const D3D11_BIND_CONSTANT_BUFFER: u32 = 0x04;
const D3D11_BIND_SHADER_RESOURCE: u32 = 0x08;
const D3D11_BIND_RENDER_TARGET: u32 = 0x20;
const D3D11_BIND_DEPTH_STENCIL: u32 = 0x40;
const D3D11_BIND_UNORDERED_ACCESS: u32 = 0x80;
const D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST: u32 = 4;
const D3D11_CLEAR_DEPTH: u32 = 1;
const D3D_SRV_DIMENSION_TEXTURE2DARRAY: u32 = 5;
const D3D11_FILTER_ANISOTROPIC: u32 = 0x55;
const D3D11_TEXTURE_ADDRESS_WRAP: u32 = 1;
const D3D11_COMPARISON_NEVER: u32 = 1;
const D3DCOMPILE_OPTIMIZATION_LEVEL0: u32 = 0x4000;
const D3DCOMPILE_OPTIMIZATION_LEVEL1: u32 = 0x0000;
const D3D11_USAGE_STAGING: u32 = 3;
const D3D11_CPU_ACCESS_READ: u32 = 0x20000;
const D3D11_MAP_READ: u32 = 1;
const GPU_PBR_ATLAS_DIM: u32 = 512;

type CreateDxgiFactory1Fn = unsafe extern "system" fn(*const Guid, *mut *mut c_void) -> i32;
type D3d11CreateDeviceAndSwapChainFn = unsafe extern "system" fn(
    *mut c_void,
    u32,
    *mut c_void,
    u32,
    *const u32,
    u32,
    u32,
    *const DxgiSwapChainDesc,
    *mut *mut c_void,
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

type ComQueryInterfaceFn =
    unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
type ComReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
type Adapter3QueryVideoMemFn =
    unsafe extern "system" fn(*mut c_void, u32, u32, *mut DxgiQueryVideoMemoryInfo) -> i32;
type CtxMapFn = unsafe extern "system" fn(
    *mut c_void,
    *mut c_void,
    u32,
    u32,
    u32,
    *mut D3d11MappedSubresource,
) -> i32;
type CtxUnmapFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32);
type BlobGetPtrFn = unsafe extern "system" fn(*mut c_void) -> *const u8;
type BlobGetSizeFn = unsafe extern "system" fn(*mut c_void) -> usize;
type FactoryEnumAdapters1Fn = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type AdapterGetDesc1Fn = unsafe extern "system" fn(*mut c_void, *mut DxgiAdapterDesc1) -> i32;

type SwapPresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
type SwapGetBufferFn =
    unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
type SwapResizeBuffersFn =
    unsafe extern "system" fn(*mut c_void, u32, u32, u32, u32, u32) -> i32;

type DevCreateBufferFn =
    unsafe extern "system" fn(*mut c_void, *const D3d11BufferDesc, *const c_void, *mut *mut c_void) -> i32;
type DevCreateTex2dFn = unsafe extern "system" fn(
    *mut c_void,
    *const D3d11Texture2dDesc,
    *const c_void,
    *mut *mut c_void,
) -> i32;
type DevCreateViewNullFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *const c_void, *mut *mut c_void) -> i32;
type DevCreateShaderFn =
    unsafe extern "system" fn(*mut c_void, *const u8, usize, *mut c_void, *mut *mut c_void) -> i32;
type DevCreateRasterStateFn =
    unsafe extern "system" fn(*mut c_void, *const D3d11RasterizerDesc, *mut *mut c_void) -> i32;
type DevCreateSamplerStateFn =
    unsafe extern "system" fn(*mut c_void, *const D3d11SamplerDesc, *mut *mut c_void) -> i32;

type CtxSetCbFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
type CtxSetShaderFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, *const *mut c_void, u32);
type CtxDrawFn = unsafe extern "system" fn(*mut c_void, u32, u32);
type CtxIaSetInputLayoutFn = unsafe extern "system" fn(*mut c_void, *mut c_void);
type CtxIaSetTopoFn = unsafe extern "system" fn(*mut c_void, u32);
type CtxSetSrvsFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
type CtxSetSamplersFn = unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void);
type CtxOmSetRtsFn =
    unsafe extern "system" fn(*mut c_void, u32, *const *mut c_void, *mut c_void);
type CtxDispatchFn = unsafe extern "system" fn(*mut c_void, u32, u32, u32);
type CtxRsSetStateFn = unsafe extern "system" fn(*mut c_void, *mut c_void);
type CtxRsSetViewportsFn = unsafe extern "system" fn(*mut c_void, u32, *const D3d11Viewport);
type CtxCopyResourceFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void);
type CtxUpdateSubresourceFn =
    unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const c_void, *const c_void, u32, u32);
type CtxClearRtvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, *const f32);
type CtxClearDsvFn = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, f32, u8);
type CtxCsSetUavsFn =
    unsafe extern "system" fn(*mut c_void, u32, u32, *const *mut c_void, *const u32);

#[derive(Copy, Clone)]
struct D3d11DllFns {
    create_factory1: Option<CreateDxgiFactory1Fn>,
    create_dev_swap: D3d11CreateDeviceAndSwapChainFn,
    d3d_compile: Option<D3dCompileFn>,
}

#[cfg(windows)]
fn load_d3d11_dll_fns() -> Result<D3d11DllFns, String> {
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *mut c_void;
    }
    unsafe {
        let hd3d = LoadLibraryA(b"d3d11.dll\0".as_ptr());
        if hd3d.is_null() {
            return Err("d3d11.dll not found".to_string());
        }
        let p_cds = GetProcAddress(hd3d, b"D3D11CreateDeviceAndSwapChain\0".as_ptr());
        if p_cds.is_null() {
            return Err("D3D11CreateDeviceAndSwapChain missing".to_string());
        }
        let hdxgi = LoadLibraryA(b"dxgi.dll\0".as_ptr());
        let create_factory1 = if !hdxgi.is_null() {
            let pf = GetProcAddress(hdxgi, b"CreateDXGIFactory1\0".as_ptr());
            if pf.is_null() {
                None
            } else {
                Some(std::mem::transmute(pf))
            }
        } else {
            None
        };
        let mut d3d_compile = None;
        for &dll in &[
            b"d3dcompiler_47.dll\0" as &[u8],
            b"d3dcompiler_43.dll\0" as &[u8],
        ] {
            let hc = LoadLibraryA(dll.as_ptr());
            if !hc.is_null() {
                let pc = GetProcAddress(hc, b"D3DCompile\0".as_ptr());
                if !pc.is_null() {
                    d3d_compile = Some(std::mem::transmute(pc));
                    break;
                }
            }
        }
        Ok(D3d11DllFns {
            create_factory1,
            create_dev_swap: std::mem::transmute(p_cds),
            d3d_compile,
        })
    }
}

#[cfg(not(windows))]
fn load_d3d11_dll_fns() -> Result<D3d11DllFns, String> {
    Err("D3D11 SwapChain requires Windows host".to_string())
}

#[inline]
unsafe fn vtable_slot(obj: *mut c_void, idx: usize) -> *const c_void {
    let vtbl = *(obj as *const *const *const c_void);
    *vtbl.add(idx)
}

#[inline]
unsafe fn com_release(obj: &mut *mut c_void) {
    if !(*obj).is_null() {
        let rel: ComReleaseFn = std::mem::transmute(vtable_slot(*obj, 2));
        let _ = rel(*obj);
        *obj = ptr::null_mut();
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01B3);
    }
    h
}

pub fn is_valid_dxbc(bytes: &[u8]) -> bool {
    if bytes.len() < 36 || bytes.len() > 4 * 1024 * 1024 || &bytes[0..4] != b"DXBC" {
        return false;
    }
    let total_sz = u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]) as usize;
    let chunk_cnt = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);
    total_sz == bytes.len() && (1..=64).contains(&chunk_cnt)
}

fn resolve_exe_subdir(sub: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(sub)))
        .unwrap_or_else(|| PathBuf::from(sub))
}

fn shader_cache_path(tag: &str, hash: u64) -> PathBuf {
    let dir = resolve_exe_subdir("shader_cache");
    let _ = fs::create_dir_all(&dir);
    dir.join(format!("ogame291_{}_{:016x}.dxbc", tag, hash))
}

pub const REC_GPU_STAGING_SLOTS: usize = 8;

pub struct D3d11GameRenderer {
    pub adapter_name: String,
    pub vram_mb: usize,
    device: *mut c_void,
    context: *mut c_void,
    swapchain: *mut c_void,
    backbuffer: *mut c_void,
    mesh_gbuf_tex: *mut c_void,
    mesh_gbuf_rtv: *mut c_void,
    mesh_gbuf_srv: *mut c_void,
    mesh_depth_tex: *mut c_void,
    mesh_depth_dsv: *mut c_void,
    vtx_tex: *mut c_void,
    vtx_srv: *mut c_void,
    vtx_dyn_tex: *mut c_void,
    vtx_dyn_srv: *mut c_void,
    static_uploaded_once: bool,
    vtx_staging: Vec<[f32; 4]>,
    csg_tex: *mut c_void,
    csg_srv: *mut c_void,
    menu_tex: *mut c_void,
    menu_srv: *mut c_void,
    pbr_albedo_tex: *mut c_void,
    pbr_albedo_srv: *mut c_void,
    pbr_normal_tex: *mut c_void,
    pbr_normal_srv: *mut c_void,
    pbr_orm_tex: *mut c_void,
    pbr_orm_srv: *mut c_void,
    pbr_sampler: *mut c_void,
    pbr_mip_count: u32,
    pbr_reloader: PbrDiskHotReloader,
    rs_no_cull: *mut c_void,
    hdr_tex: *mut c_void,
    hdr_uav: *mut c_void,
    hdr_srv: *mut c_void,
    glyph_tex: *mut c_void,
    glyph_uav: *mut c_void,
    glyph_srv: *mut c_void,
    cbuffer: *mut c_void,
    pass_cb: *mut c_void,
    vs_obj: *mut c_void,
    ps_obj: *mut c_void,
    cs_hdr: *mut c_void,
    cs_glyph: *mut c_void,
    cs_rec_downsample: *mut c_void,
    pub active_obj_verts: u32,
    pub active_vm_verts: u32,
    pub cached_static_verts: u32,
    pub cached_static_sig: u64,
    pub static_vtx_valid: bool,
    pub last_culled_dyn_instances: u32,
    pub width: u32,
    pub height: u32,
    pub flip_model: bool,
    pub tearing_supported: bool,
    pub swap_flags: u32,
    adapter3: *mut c_void,
    rec_half_tex: *mut c_void,
    rec_half_uav: *mut c_void,
    rec_half_w: u32,
    rec_half_h: u32,
    rec_staging_tex: [*mut c_void; REC_GPU_STAGING_SLOTS],
    rec_staging_meta: [Option<(&'static str, crate::telemetry_recorder::HardwareResourceSnapshot)>; REC_GPU_STAGING_SLOTS],
    rec_staging_slot: usize,
    rec_staging_filled: u32,
    pub last_capture_enqueued_on_gpu: bool,
    pub last_vertex_pack_workers: usize,
    pub last_present_hr: i32,
    pub device_recoveries: u32,
    rec_spare_rgb: Option<Vec<u8>>,
    vm_tris_scratch: Vec<TransformedViewmodelTri>,
    paused_scene_uploaded: bool,
    pbr_poll_accum: f32,
}

unsafe fn create_pbr_tex2d_array(
    dev: *mut c_void,
    create_tex2d: DevCreateTex2dFn,
    create_srv: DevCreateViewNullFn,
    atlas: &PbrAtlasCpu,
    which: usize, // 0 = albedo, 1 = normal, 2 = orm
) -> Result<(*mut c_void, *mut c_void), String> {
    let mip_cnt = atlas.mip_count as u32;
    let mut subres = Vec::with_capacity(PBR_LAYER_COUNT * atlas.mip_count);
    for layer in &atlas.layers {
        let mips_vec = match which {
            0 => &layer.albedo_mips,
            1 => &layer.normal_mips,
            _ => &layer.orm_mips,
        };
        for (mi, bytes) in mips_vec.iter().enumerate() {
            let d = layer.mip_dims[mi];
            subres.push(D3d11SubresourceData {
                p_sys_mem: bytes.as_ptr() as *const c_void,
                sys_mem_pitch: d * 4,
                sys_mem_slice_pitch: d * d * 4,
            });
        }
    }

    let td = D3d11Texture2dDesc {
        width: atlas.base_dim,
        height: atlas.base_dim,
        mip_levels: mip_cnt,
        array_size: PBR_LAYER_COUNT as u32,
        format: DXGI_FORMAT_R8G8B8A8_UNORM,
        sample_count: 1,
        sample_quality: 0,
        usage: 0, // D3D11_USAGE_DEFAULT so 0.5s `.TGA`/`.BMP` hot-reload works via UpdateSubresource!
        bind_flags: D3D11_BIND_SHADER_RESOURCE,
        cpu_access_flags: 0,
        misc_flags: 0,
    };

    let srv_desc = D3d11ShaderResourceViewDesc {
        format: DXGI_FORMAT_R8G8B8A8_UNORM,
        view_dimension: D3D_SRV_DIMENSION_TEXTURE2DARRAY,
        tex2d_array: D3d11Tex2dArraySrv {
            most_detailed_mip: 0,
            mip_levels: mip_cnt,
            first_array_slice: 0,
            array_size: PBR_LAYER_COUNT as u32,
        },
    };

    let mut tex: *mut c_void = ptr::null_mut();
    let mut srv: *mut c_void = ptr::null_mut();
    if create_tex2d(dev, &td, subres.as_ptr() as *const c_void, &mut tex) < 0
        || tex.is_null()
        || create_srv(dev, tex, &srv_desc as *const _ as *const c_void, &mut srv) < 0
        || srv.is_null()
    {
        com_release(&mut srv);
        com_release(&mut tex);
        return Err(format!("CreateTexture2D/SRV(PBR Texture2DArray #{}) failed", which));
    }
    Ok((tex, srv))
}

impl D3d11GameRenderer {
    pub fn initialize(hwnd: *mut c_void, width: u32, height: u32) -> Result<Self, String> {
        Self::initialize_with_progress(hwnd, width, height, |_stage| {})
    }

    pub fn initialize_with_progress<F: FnMut(&str)>(
        hwnd: *mut c_void,
        width: u32,
        height: u32,
        mut on_stage: F,
    ) -> Result<Self, String> {
        on_stage("[BOOT 1/6] Loading D3D11/DXGI & Negotiating G-SYNC Flip SwapChain...");
        let fns = load_d3d11_dll_fns()?;
        unsafe {
            let mut best_adapter: *mut c_void = ptr::null_mut();
            let mut adapter3_ptr: *mut c_void = ptr::null_mut();
            let mut adapter_name = "Hardware D3D11 GPU".to_string();
            let mut best_vram: usize = 0;

            if let Some(create_fac) = fns.create_factory1 {
                let mut fac: *mut c_void = ptr::null_mut();
                if create_fac(&IID_IDXGIFACTORY1, &mut fac) >= 0 && !fac.is_null() {
                    let enum_ad: FactoryEnumAdapters1Fn =
                        std::mem::transmute(vtable_slot(fac, 12));
                    let mut idx = 0u32;
                    loop {
                        let mut ad: *mut c_void = ptr::null_mut();
                        if enum_ad(fac, idx, &mut ad) < 0 || ad.is_null() {
                            break;
                        }
                        let get_desc: AdapterGetDesc1Fn =
                            std::mem::transmute(vtable_slot(ad, 10));
                        let mut desc: DxgiAdapterDesc1 = std::mem::zeroed();
                        if get_desc(ad, &mut desc) >= 0
                            && (desc.flags & DXGI_ADAPTER_FLAG_SOFTWARE) == 0
                            && desc.dedicated_video_memory >= best_vram
                        {
                            com_release(&mut best_adapter);
                            best_adapter = ad;
                            best_vram = desc.dedicated_video_memory;
                            let end = desc
                                .description
                                .iter()
                                .position(|&c| c == 0)
                                .unwrap_or(desc.description.len());
                            adapter_name = String::from_utf16_lossy(&desc.description[..end])
                                .trim()
                                .to_string();
                        } else {
                            let mut tmp = ad;
                            com_release(&mut tmp);
                        }
                        idx += 1;
                    }
                    com_release(&mut fac);
                }
            }
            if !best_adapter.is_null() {
                let qi: ComQueryInterfaceFn = std::mem::transmute(vtable_slot(best_adapter, 0));
                let _ = qi(best_adapter, &IID_IDXGIADAPTER3, &mut adapter3_ptr);
            }

            let w = width.max(64);
            let h = height.max(64);
            // Milestone v2.0 Hardware G-SYNC Independent-Flip SwapChain Negotiation Cascade:
            //   1. Modern Flip-Model + Variable Refresh Tearing (`FLIP_DISCARD | ALLOW_TEARING`)
            //      -> Enables native Windowed & Borderless G-SYNC Independent Flip on Win10/11!
            //   2. Modern Flip-Model (`FLIP_DISCARD`)
            //   3. Legacy BitBlt (`DISCARD = 0`) fallback for older OS / software drivers.
            let candidates = [
                (DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING, true, true),
                (DXGI_SWAP_EFFECT_FLIP_DISCARD, 0u32, true, false),
                (DXGI_SWAP_EFFECT_DISCARD, 0u32, false, false),
            ];
            let fls = [0xb000u32, 0xa100u32, 0xa000u32];
            let mut swap: *mut c_void = ptr::null_mut();
            let mut dev: *mut c_void = ptr::null_mut();
            let mut ctx: *mut c_void = ptr::null_mut();
            let mut chosen = 0u32;
            let mut hr: i32 = -1;
            let mut flip_model = false;
            let mut tearing_supported = false;
            let mut swap_flags = 0u32;

            for &(eff, flg, is_flip, is_tear) in &candidates {
                let sd = DxgiSwapChainDesc {
                    width: w,
                    height: h,
                    refresh_num: 0,
                    refresh_den: 1,
                    format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    scanline_ordering: 0,
                    scaling: 0,
                    sample_count: 1,
                    sample_quality: 0,
                    buffer_usage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    buffer_count: 2,
                    output_window: hwnd,
                    windowed: 1,
                    swap_effect: eff,
                    flags: flg,
                };
                hr = if !best_adapter.is_null() {
                    (fns.create_dev_swap)(
                        best_adapter,
                        D3D_DRIVER_TYPE_UNKNOWN,
                        ptr::null_mut(),
                        0x20,
                        fls.as_ptr(),
                        fls.len() as u32,
                        D3D11_SDK_VERSION,
                        &sd,
                        &mut swap,
                        &mut dev,
                        &mut chosen,
                        &mut ctx,
                    )
                } else {
                    (fns.create_dev_swap)(
                        ptr::null_mut(),
                        D3D_DRIVER_TYPE_HARDWARE,
                        ptr::null_mut(),
                        0x20,
                        fls.as_ptr(),
                        fls.len() as u32,
                        D3D11_SDK_VERSION,
                        &sd,
                        &mut swap,
                        &mut dev,
                        &mut chosen,
                        &mut ctx,
                    )
                };
                if hr >= 0 && !swap.is_null() && !dev.is_null() && !ctx.is_null() {
                    flip_model = is_flip;
                    tearing_supported = is_tear;
                    swap_flags = flg;
                    break;
                }
                com_release(&mut ctx);
                com_release(&mut dev);
                com_release(&mut swap);
            }
            com_release(&mut best_adapter);
            if hr < 0 || swap.is_null() || dev.is_null() || ctx.is_null() {
                return Err(format!(
                    "D3D11CreateDeviceAndSwapChain failed: 0x{:08X}",
                    hr as u32
                ));
            }

            let create_buf: DevCreateBufferFn = std::mem::transmute(vtable_slot(dev, 3));
            let create_tex2d: DevCreateTex2dFn = std::mem::transmute(vtable_slot(dev, 5));
            let create_srv: DevCreateViewNullFn = std::mem::transmute(vtable_slot(dev, 7));
            let create_rs: DevCreateRasterStateFn = std::mem::transmute(vtable_slot(dev, 22));
            let create_sampler: DevCreateSamplerStateFn = std::mem::transmute(vtable_slot(dev, 23));

            // Milestone v2.6.0 Zero-UpdateSubresource Dynamic Constant Buffers (`MAP_WRITE_DISCARD`):
            // Eliminates all 3 per-frame constant-buffer `UpdateSubresource` driver staging allocations!
            let cbd = D3d11BufferDesc {
                byte_width: GpuGameUniforms::BYTE_SIZE as u32,
                usage: D3D11_USAGE_DYNAMIC_TEX,
                bind_flags: D3D11_BIND_CONSTANT_BUFFER,
                cpu_access_flags: D3D11_CPU_ACCESS_WRITE_FLAG,
                misc_flags: 0,
                structure_byte_stride: 0,
            };
            let mut cbuffer: *mut c_void = ptr::null_mut();
            if create_buf(dev, &cbd, ptr::null(), &mut cbuffer) < 0 || cbuffer.is_null() {
                return Err("CreateBuffer(GameCB 384B DYNAMIC) failed".to_string());
            }

            let pass_cbd = D3d11BufferDesc {
                byte_width: 16,
                usage: D3D11_USAGE_DYNAMIC_TEX,
                bind_flags: D3D11_BIND_CONSTANT_BUFFER,
                cpu_access_flags: D3D11_CPU_ACCESS_WRITE_FLAG,
                misc_flags: 0,
                structure_byte_stride: 0,
            };
            let mut pass_cb: *mut c_void = ptr::null_mut();
            if create_buf(dev, &pass_cbd, ptr::null(), &mut pass_cb) < 0 || pass_cb.is_null() {
                return Err("CreateBuffer(PassCB 16B DYNAMIC) failed".to_string());
            }

            let vtx_td = D3d11Texture2dDesc {
                width: VTX_TEX_WIDTH as u32,
                height: VTX_TEX_HEIGHT as u32,
                mip_levels: 1,
                array_size: 1,
                format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                sample_count: 1,
                sample_quality: 0,
                usage: 0,
                bind_flags: D3D11_BIND_SHADER_RESOURCE,
                cpu_access_flags: 0,
                misc_flags: 0,
            };
            let mut vtx_tex: *mut c_void = ptr::null_mut();
            let mut vtx_srv: *mut c_void = ptr::null_mut();
            if create_tex2d(dev, &vtx_td, ptr::null(), &mut vtx_tex) < 0
                || vtx_tex.is_null()
                || create_srv(dev, vtx_tex, ptr::null(), &mut vtx_srv) < 0
            {
                return Err("CreateTexture2D/SRV(vtx_tex static) failed".to_string());
            }

            let vtx_dyn_td = D3d11Texture2dDesc {
                width: VTX_TEX_WIDTH as u32,
                height: VTX_DYN_TEX_HEIGHT as u32,
                mip_levels: 1,
                array_size: 1,
                format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                sample_count: 1,
                sample_quality: 0,
                usage: D3D11_USAGE_DYNAMIC_TEX,
                bind_flags: D3D11_BIND_SHADER_RESOURCE,
                cpu_access_flags: D3D11_CPU_ACCESS_WRITE_FLAG,
                misc_flags: 0,
            };
            let mut vtx_dyn_tex: *mut c_void = ptr::null_mut();
            let mut vtx_dyn_srv: *mut c_void = ptr::null_mut();
            if create_tex2d(dev, &vtx_dyn_td, ptr::null(), &mut vtx_dyn_tex) < 0
                || vtx_dyn_tex.is_null()
                || create_srv(dev, vtx_dyn_tex, ptr::null(), &mut vtx_dyn_srv) < 0
            {
                return Err("CreateTexture2D/SRV(vtx_dyn_tex DYNAMIC 2048x128) failed".to_string());
            }

            // Milestone v2.6.0 Zero-UpdateSubresource Dynamic `CsgTex` (`256x3`) & `MenuTex` (`64x26`):
            // Streamed directly via row-pitch-aware `D3D11_MAP_WRITE_DISCARD` (`0` UpdateSubresource/frame)!
            let csg_td = D3d11Texture2dDesc {
                width: MAX_CSG_BRUSHES as u32,
                height: 3,
                ..vtx_dyn_td
            };
            let mut csg_tex: *mut c_void = ptr::null_mut();
            let mut csg_srv: *mut c_void = ptr::null_mut();
            if create_tex2d(dev, &csg_td, ptr::null(), &mut csg_tex) < 0
                || csg_tex.is_null()
                || create_srv(dev, csg_tex, ptr::null(), &mut csg_srv) < 0
            {
                return Err("CreateTexture2D/SRV(csg_tex DYNAMIC 256x3) failed".to_string());
            }

            let menu_td = D3d11Texture2dDesc {
                width: MENU_COLS as u32,
                height: MENU_ROWS as u32,
                ..vtx_dyn_td
            };
            let mut menu_tex: *mut c_void = ptr::null_mut();
            let mut menu_srv: *mut c_void = ptr::null_mut();
            if create_tex2d(dev, &menu_td, ptr::null(), &mut menu_tex) < 0
                || menu_tex.is_null()
                || create_srv(dev, menu_tex, ptr::null(), &mut menu_srv) < 0
            {
                return Err("CreateTexture2D/SRV(menu_tex 64x26) failed".to_string());
            }

            on_stage("[BOOT 2/6] Baking 16-Layer 512x512x10-Mip Toksvig PBR Texture2DArray...");
            // Bake & upload 16-layer `512x512` x 10-mip Toksvig PBR Texture2DArray (`16.77 MB` VRAM)
            let tex_dir = resolve_exe_subdir("assets").join("textures");
            let pbr_reloader = PbrDiskHotReloader::new(tex_dir.clone());
            let pbr_atlas = PbrAtlasCpu::bake_all(GPU_PBR_ATLAS_DIM, Some(&tex_dir));
            let pbr_mip_count = pbr_atlas.mip_count as u32;
            let (pbr_albedo_tex, pbr_albedo_srv) =
                create_pbr_tex2d_array(dev, create_tex2d, create_srv, &pbr_atlas, 0)?;
            let (pbr_normal_tex, pbr_normal_srv) =
                create_pbr_tex2d_array(dev, create_tex2d, create_srv, &pbr_atlas, 1)?;
            let (pbr_orm_tex, pbr_orm_srv) =
                create_pbr_tex2d_array(dev, create_tex2d, create_srv, &pbr_atlas, 2)?;
            drop(pbr_atlas); // Free CPU bake staging immediately so RAM stays < 35 MB!

            let samp_desc = D3d11SamplerDesc {
                filter: D3D11_FILTER_ANISOTROPIC,
                address_u: D3D11_TEXTURE_ADDRESS_WRAP,
                address_v: D3D11_TEXTURE_ADDRESS_WRAP,
                address_w: D3D11_TEXTURE_ADDRESS_WRAP,
                mip_lod_bias: 0.0,
                max_anisotropy: 16,
                comparison_func: D3D11_COMPARISON_NEVER,
                border_color: [0.0; 4],
                min_lod: 0.0,
                max_lod: 16.0,
            };
            let mut pbr_sampler: *mut c_void = ptr::null_mut();
            if create_sampler(dev, &samp_desc, &mut pbr_sampler) < 0 || pbr_sampler.is_null() {
                return Err("CreateSamplerState(16x Anisotropic Wrap) failed".to_string());
            }

            // Export first-person `.OBJ` weapon & spellhand assets to `assets/viewmodels/`!
            shared_viewmodel_library().export_disk_viewmodels(&resolve_exe_subdir("assets"));

            let rs_desc = D3d11RasterizerDesc {
                fill_mode: 3,
                cull_mode: 1,
                front_counter_clockwise: 0,
                depth_bias: 0,
                depth_bias_clamp: 0.0,
                slope_scaled_depth_bias: 0.0,
                depth_clip_enable: 1,
                scissor_enable: 0,
                multisample_enable: 0,
                antialiased_line_enable: 0,
            };
            let mut rs_no_cull: *mut c_void = ptr::null_mut();
            if create_rs(dev, &rs_desc, &mut rs_no_cull) < 0 || rs_no_cull.is_null() {
                return Err("CreateRasterizerState(CULL_NONE) failed".to_string());
            }

            on_stage("[BOOT 3/6] Compiling/Loading SM5.0 Pass-0 .OBJ Shaders (vs_5_0 + ps_5_0)...");
            let vs_obj = compile_or_load_shader(
                dev,
                fns.d3d_compile,
                "obj_vs",
                &build_game_obj_vs_hlsl(),
                b"VSMain\0",
                b"vs_5_0\0",
                12,
            )?;
            let ps_obj = compile_or_load_shader(
                dev,
                fns.d3d_compile,
                "obj_ps",
                &build_game_obj_ps_hlsl(),
                b"PSMain\0",
                b"ps_5_0\0",
                15,
            )?;
            on_stage("[BOOT 4/6] Compiling/Loading SM5.0 Pass-1 Raymarch/PBR Shader (hdr_world cs_5_0)...");
            let cs_hdr = compile_or_load_shader(
                dev,
                fns.d3d_compile,
                "hdr_world",
                &build_game_hdr_hlsl(),
                b"CSMain\0",
                b"cs_5_0\0",
                18,
            )?;
            on_stage("[BOOT 5/6] Compiling/Loading SM5.0 Visor & Recorder Downsample Shaders (cs_5_0)...");
            let cs_glyph = compile_or_load_shader(
                dev,
                fns.d3d_compile,
                "glyph_vision",
                &build_game_glyph_hlsl(),
                b"CSMain\0",
                b"cs_5_0\0",
                18,
            )?;
            let cs_rec_downsample = compile_or_load_shader(
                dev,
                fns.d3d_compile,
                "rec_downsample",
                &build_game_rec_downsample_hlsl(),
                b"CSMain\0",
                b"cs_5_0\0",
                18,
            )?;
            on_stage("[BOOT 6/6] Allocating RenderTargets, UAVs & Trimming Working Set...");

            let mut renderer = Self {
                adapter_name,
                vram_mb: best_vram / (1024 * 1024),
                device: dev,
                context: ctx,
                swapchain: swap,
                backbuffer: ptr::null_mut(),
                mesh_gbuf_tex: ptr::null_mut(),
                mesh_gbuf_rtv: ptr::null_mut(),
                mesh_gbuf_srv: ptr::null_mut(),
                mesh_depth_tex: ptr::null_mut(),
                mesh_depth_dsv: ptr::null_mut(),
                vtx_tex,
                vtx_srv,
                vtx_dyn_tex,
                vtx_dyn_srv,
                static_uploaded_once: false,
                vtx_staging: vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT],
                csg_tex,
                csg_srv,
                menu_tex,
                menu_srv,
                pbr_albedo_tex,
                pbr_albedo_srv,
                pbr_normal_tex,
                pbr_normal_srv,
                pbr_orm_tex,
                pbr_orm_srv,
                pbr_sampler,
                pbr_mip_count,
                pbr_reloader,
                rs_no_cull,
                hdr_tex: ptr::null_mut(),
                hdr_uav: ptr::null_mut(),
                hdr_srv: ptr::null_mut(),
                glyph_tex: ptr::null_mut(),
                glyph_uav: ptr::null_mut(),
                glyph_srv: ptr::null_mut(),
                cbuffer,
                pass_cb,
                vs_obj,
                ps_obj,
                cs_hdr,
                cs_glyph,
                cs_rec_downsample,
                active_obj_verts: 0,
                active_vm_verts: 0,
                cached_static_verts: 0,
                cached_static_sig: 0,
                static_vtx_valid: false,
                last_culled_dyn_instances: 0,
                width: 0,
                height: 0,
                flip_model,
                tearing_supported,
                swap_flags,
                adapter3: adapter3_ptr,
                rec_half_tex: ptr::null_mut(),
                rec_half_uav: ptr::null_mut(),
                rec_half_w: 0,
                rec_half_h: 0,
                rec_staging_tex: [ptr::null_mut(); REC_GPU_STAGING_SLOTS],
                rec_staging_meta: [None; REC_GPU_STAGING_SLOTS],
                rec_staging_slot: 0,
                rec_staging_filled: 0,
                last_capture_enqueued_on_gpu: false,
                last_vertex_pack_workers: 1,
                last_present_hr: 0,
                device_recoveries: 0,
                rec_spare_rgb: None,
                vm_tris_scratch: Vec::with_capacity(1152),
                paused_scene_uploaded: false,
                pbr_poll_accum: 0.0,
            };
            renderer.resize(w, h)?;
            // Reclaim ~120-160 MB of temporary WDDM / D3DCompile / 50.3 MB PBR bake pages immediately!
            crate::telemetry_recorder::trim_process_working_set();
            Ok(renderer)
        }
    }

    /// Hot-reloads any modified `assets/textures/*.{tga,bmp}` PBR layer into VRAM every `0.5s`!
    pub fn poll_pbr_hot_reload(&mut self, dt: f32) {
        let changed = self.pbr_reloader.poll_changed_layers(dt, GPU_PBR_ATLAS_DIM);
        for (layer_id, chain) in changed {
            self.upload_pbr_layer_mips(layer_id, &chain);
        }
    }

    fn upload_pbr_layer_mips(&mut self, layer_id: u8, chain: &PbrLayerMipChain) {
        unsafe {
            let upd: CtxUpdateSubresourceFn = std::mem::transmute(vtable_slot(self.context, 48));
            let slice_base = (layer_id as u32) * self.pbr_mip_count;
            for (mi, &dim) in chain.mip_dims.iter().enumerate() {
                if (mi as u32) >= self.pbr_mip_count {
                    break;
                }
                let sub = slice_base + (mi as u32);
                let pitch = dim * 4;
                let depth_pitch = dim * dim * 4;
                upd(
                    self.context,
                    self.pbr_albedo_tex,
                    sub,
                    ptr::null(),
                    chain.albedo_mips[mi].as_ptr() as *const c_void,
                    pitch,
                    depth_pitch,
                );
                upd(
                    self.context,
                    self.pbr_normal_tex,
                    sub,
                    ptr::null(),
                    chain.normal_mips[mi].as_ptr() as *const c_void,
                    pitch,
                    depth_pitch,
                );
                upd(
                    self.context,
                    self.pbr_orm_tex,
                    sub,
                    ptr::null(),
                    chain.orm_mips[mi].as_ptr() as *const c_void,
                    pitch,
                    depth_pitch,
                );
            }
        }
    }

    pub fn resize(&mut self, new_w: u32, new_h: u32) -> Result<(), String> {
        let w = new_w.max(64);
        let h = new_h.max(64);
        if w == self.width && h == self.height && !self.backbuffer.is_null() {
            return Ok(());
        }
        unsafe {
            com_release(&mut self.backbuffer);
            com_release(&mut self.mesh_gbuf_rtv);
            com_release(&mut self.mesh_gbuf_srv);
            com_release(&mut self.mesh_gbuf_tex);
            com_release(&mut self.mesh_depth_dsv);
            com_release(&mut self.mesh_depth_tex);
            com_release(&mut self.hdr_uav);
            com_release(&mut self.hdr_srv);
            com_release(&mut self.hdr_tex);
            com_release(&mut self.glyph_srv);
            com_release(&mut self.glyph_uav);
            com_release(&mut self.glyph_tex);
            com_release(&mut self.rec_half_uav);
            com_release(&mut self.rec_half_tex);
            for slot in 0..REC_GPU_STAGING_SLOTS {
                com_release(&mut self.rec_staging_tex[slot]);
                self.rec_staging_meta[slot] = None;
            }
            self.rec_half_w = 0;
            self.rec_half_h = 0;
            self.rec_staging_slot = 0;
            self.rec_staging_filled = 0;

            if self.width != 0 {
                let resize_fn: SwapResizeBuffersFn =
                    std::mem::transmute(vtable_slot(self.swapchain, 13));
                let hr = resize_fn(self.swapchain, 2, w, h, DXGI_FORMAT_R8G8B8A8_UNORM, self.swap_flags);
                if hr < 0 {
                    return Err(format!(
                        "IDXGISwapChain::ResizeBuffers failed: 0x{:08X}",
                        hr as u32
                    ));
                }
            }

            let get_buf: SwapGetBufferFn = std::mem::transmute(vtable_slot(self.swapchain, 9));
            if get_buf(self.swapchain, 0, &IID_ID3D11TEXTURE2D, &mut self.backbuffer) < 0
                || self.backbuffer.is_null()
            {
                return Err("IDXGISwapChain::GetBuffer(0) failed".to_string());
            }

            let create_tex2d: DevCreateTex2dFn = std::mem::transmute(vtable_slot(self.device, 5));
            let create_srv: DevCreateViewNullFn = std::mem::transmute(vtable_slot(self.device, 7));
            let create_uav: DevCreateViewNullFn = std::mem::transmute(vtable_slot(self.device, 8));
            let create_rtv: DevCreateViewNullFn = std::mem::transmute(vtable_slot(self.device, 9));
            let create_dsv: DevCreateViewNullFn = std::mem::transmute(vtable_slot(self.device, 10));

            let gbuf_td = D3d11Texture2dDesc {
                width: w,
                height: h,
                mip_levels: 1,
                array_size: 1,
                format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                sample_count: 1,
                sample_quality: 0,
                usage: 0,
                bind_flags: D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE,
                cpu_access_flags: 0,
                misc_flags: 0,
            };
            if create_tex2d(self.device, &gbuf_td, ptr::null(), &mut self.mesh_gbuf_tex) < 0
                || self.mesh_gbuf_tex.is_null()
                || create_rtv(self.device, self.mesh_gbuf_tex, ptr::null(), &mut self.mesh_gbuf_rtv) < 0
                || create_srv(self.device, self.mesh_gbuf_tex, ptr::null(), &mut self.mesh_gbuf_srv) < 0
            {
                return Err("CreateTexture2D/RTV/SRV(mesh_gbuf_tex) failed".to_string());
            }

            let depth_td = D3d11Texture2dDesc {
                format: DXGI_FORMAT_D32_FLOAT,
                bind_flags: D3D11_BIND_DEPTH_STENCIL,
                ..gbuf_td
            };
            if create_tex2d(self.device, &depth_td, ptr::null(), &mut self.mesh_depth_tex) < 0
                || self.mesh_depth_tex.is_null()
                || create_dsv(self.device, self.mesh_depth_tex, ptr::null(), &mut self.mesh_depth_dsv) < 0
            {
                return Err("CreateTexture2D/DSV(mesh_depth_tex D32_FLOAT) failed".to_string());
            }

            let td = D3d11Texture2dDesc {
                format: DXGI_FORMAT_R8G8B8A8_UNORM,
                bind_flags: D3D11_BIND_UNORDERED_ACCESS | D3D11_BIND_SHADER_RESOURCE,
                ..gbuf_td
            };
            if create_tex2d(self.device, &td, ptr::null(), &mut self.hdr_tex) < 0
                || self.hdr_tex.is_null()
                || create_uav(self.device, self.hdr_tex, ptr::null(), &mut self.hdr_uav) < 0
                || create_srv(self.device, self.hdr_tex, ptr::null(), &mut self.hdr_srv) < 0
            {
                return Err("CreateTexture2D/UAV/SRV(hdr_tex) failed".to_string());
            }

            if create_tex2d(self.device, &td, ptr::null(), &mut self.glyph_tex) < 0
                || self.glyph_tex.is_null()
                || create_uav(self.device, self.glyph_tex, ptr::null(), &mut self.glyph_uav) < 0
                || create_srv(self.device, self.glyph_tex, ptr::null(), &mut self.glyph_srv) < 0
            {
                return Err("CreateTexture2D/UAV/SRV(glyph_tex) failed".to_string());
            }

            self.width = w;
            self.height = h;
            Ok(())
        }
    }

    pub fn sync_obj_and_viewmodels(
        &mut self,
        meshes: &mut MeshWorld,
        dynamic_instances: &[MeshInstance],
        cb_data: &GpuGameUniforms,
    ) {
        let sig = meshes.compute_static_signature();
        let rebuild_static =
            !self.static_vtx_valid || meshes.gpu_dirty || sig != self.cached_static_sig;
        if rebuild_static {
            self.cached_static_verts = meshes.pack_static_vertex_texels_into(&mut self.vtx_staging);
            self.cached_static_sig = sig;
            self.static_vtx_valid = true;
        }

        let ro = Vec3::new(
            cb_data.header[1][0],
            cb_data.header[1][1],
            cb_data.header[1][2],
        );
        let zoom = cb_data.header[1][3].max(0.2);
        let aspect = cb_data.header[0][3].max(0.2);
        let fwd = Vec3::new(
            cb_data.header[2][0],
            cb_data.header[2][1],
            cb_data.header[2][2],
        )
        .normalized_or(Vec3::new(0.0, 0.0, 1.0));
        let right = Vec3::new(
            cb_data.header[3][0],
            cb_data.header[3][1],
            cb_data.header[3][2],
        )
        .normalized_or(Vec3::new(1.0, 0.0, 0.0));
        let up = Vec3::new(
            cb_data.header[4][0],
            cb_data.header[4][1],
            cb_data.header[4][2],
        )
        .normalized_or(Vec3::UP);
        let frustum = CameraFrustumCull::new(ro, fwd, right, up, zoom, aspect, 0.12, 194.0);

        if rebuild_static {
            meshes.rebuild_static_tlas();
        }
        let (world_verts, culled_dyn, pack_workers) = meshes.pack_dynamic_vertex_texels_parallel_into(
            dynamic_instances,
            self.cached_static_verts,
            Some(&frustum),
            &mut self.vtx_staging,
            6_144,
        );
        self.last_culled_dyn_instances = culled_dyn;
        self.last_vertex_pack_workers = pack_workers;

        let vm_verts = if let Some(vm_pose) = cb_data.extract_viewmodel_pose() {
            shared_viewmodel_library().pack_pass0b_vertices_scratch(
                &vm_pose,
                world_verts,
                &mut self.vm_tris_scratch,
                &mut self.vtx_staging,
            )
        } else {
            0
        };
        self.active_obj_verts = world_verts;
        self.active_vm_verts = vm_verts;
        meshes.gpu_dirty = false;

        // Milestone v2.5 Zero-Upload-Heap-Sawtooth Split Static (`DEFAULT`) + Dynamic (`MAP_WRITE_DISCARD`) Streaming:
        // 1. Upload `VtxStaticTex` (`t0`) ONLY when static world `.OBJ` geometry actually changed (`0` calls/frame in play)!
        let static_verts_usize = self.cached_static_verts as usize;
        let static_texels = (static_verts_usize * TEXELS_PER_GPU_VERT).min(VTX_TEX_WIDTH * VTX_TEX_HEIGHT);
        if (rebuild_static || !self.static_uploaded_once) && static_texels > 0 {
            let static_rows = ((static_texels + VTX_TEX_WIDTH - 1) / VTX_TEX_WIDTH)
                .clamp(1, VTX_TEX_HEIGHT) as u32;
            let dst_box = D3d11Box {
                left: 0,
                top: 0,
                front: 0,
                right: VTX_TEX_WIDTH as u32,
                bottom: static_rows,
                back: 1,
            };
            unsafe {
                let upd: CtxUpdateSubresourceFn =
                    std::mem::transmute(vtable_slot(self.context, 48));
                let row_pitch = (VTX_TEX_WIDTH * 16) as u32;
                let depth_pitch = row_pitch * static_rows;
                upd(
                    self.context,
                    self.vtx_tex,
                    0,
                    &dst_box as *const D3d11Box as *const c_void,
                    self.vtx_staging.as_ptr() as *const c_void,
                    row_pitch,
                    depth_pitch,
                );
            }
            self.static_uploaded_once = true;
        }

        // 2. Stream dynamic enemies/projectiles/debris + Pass-0B dual-hand viewmodels directly into
        //    write-combined PCIe memory on `VtxDynTex` (`t1`) via `D3D11_MAP_WRITE_DISCARD` (0 WDDM staging bloat)!
        let total_verts = (world_verts + vm_verts) as usize;
        let total_texels = (total_verts * TEXELS_PER_GPU_VERT).min(VTX_TEX_WIDTH * VTX_TEX_HEIGHT);
        if total_texels > static_texels && !self.vtx_dyn_tex.is_null() {
            let dyn_texels = (total_texels - static_texels).min(VTX_TEX_WIDTH * VTX_DYN_TEX_HEIGHT);
            let dyn_rows = (dyn_texels + VTX_TEX_WIDTH - 1) / VTX_TEX_WIDTH;
            unsafe {
                let map_fn: CtxMapFn = std::mem::transmute(vtable_slot(self.context, 14));
                let unmap_fn: CtxUnmapFn = std::mem::transmute(vtable_slot(self.context, 15));
                let mut mapped = D3d11MappedSubresource {
                    p_data: ptr::null_mut(),
                    row_pitch: 0,
                    depth_pitch: 0,
                };
                if map_fn(
                    self.context,
                    self.vtx_dyn_tex,
                    0,
                    D3D11_MAP_WRITE_DISCARD_MODE,
                    0,
                    &mut mapped,
                ) >= 0
                    && !mapped.p_data.is_null()
                {
                    let src_slice = &self.vtx_staging[static_texels..static_texels + dyn_texels];
                    let dst_base = mapped.p_data as *mut u8;
                    let pitch = (mapped.row_pitch as usize).max(VTX_TEX_WIDTH * 16);
                    for r in 0..dyn_rows {
                        let s_off = r * VTX_TEX_WIDTH;
                        let n_tex = (dyn_texels - s_off).min(VTX_TEX_WIDTH);
                        ptr::copy_nonoverlapping(
                            src_slice.as_ptr().add(s_off) as *const u8,
                            dst_base.add(r * pitch),
                            n_tex * 16,
                        );
                    }
                    unmap_fn(self.context, self.vtx_dyn_tex, 0);
                }
            }
        }
    }

    #[inline]
    unsafe fn map_discard_buffer_bytes(
        ctx: *mut c_void,
        resource: *mut c_void,
        src_bytes: *const u8,
        byte_len: usize,
    ) {
        if ctx.is_null() || resource.is_null() || src_bytes.is_null() || byte_len == 0 {
            return;
        }
        let map_fn: CtxMapFn = std::mem::transmute(vtable_slot(ctx, 14));
        let unmap_fn: CtxUnmapFn = std::mem::transmute(vtable_slot(ctx, 15));
        let mut mapped = D3d11MappedSubresource {
            p_data: ptr::null_mut(),
            row_pitch: 0,
            depth_pitch: 0,
        };
        if map_fn(ctx, resource, 0, D3D11_MAP_WRITE_DISCARD_MODE, 0, &mut mapped) >= 0
            && !mapped.p_data.is_null()
        {
            ptr::copy_nonoverlapping(src_bytes, mapped.p_data as *mut u8, byte_len);
            unmap_fn(ctx, resource, 0);
        }
    }

    #[inline]
    unsafe fn map_discard_tex2d_rows(
        ctx: *mut c_void,
        tex: *mut c_void,
        src_bytes: *const u8,
        row_bytes: usize,
        num_rows: usize,
    ) {
        if ctx.is_null() || tex.is_null() || src_bytes.is_null() || row_bytes == 0 || num_rows == 0 {
            return;
        }
        let map_fn: CtxMapFn = std::mem::transmute(vtable_slot(ctx, 14));
        let unmap_fn: CtxUnmapFn = std::mem::transmute(vtable_slot(ctx, 15));
        let mut mapped = D3d11MappedSubresource {
            p_data: ptr::null_mut(),
            row_pitch: 0,
            depth_pitch: 0,
        };
        if map_fn(ctx, tex, 0, D3D11_MAP_WRITE_DISCARD_MODE, 0, &mut mapped) >= 0
            && !mapped.p_data.is_null()
        {
            let dst_base = mapped.p_data as *mut u8;
            let dst_pitch = (mapped.row_pitch as usize).max(row_bytes);
            for r in 0..num_rows {
                ptr::copy_nonoverlapping(
                    src_bytes.add(r * row_bytes),
                    dst_base.add(r * dst_pitch),
                    row_bytes,
                );
            }
            unmap_fn(ctx, tex, 0);
        }
    }

    pub fn upload_menu_grid(&mut self, grid: &MenuGridBuffer) {
        if grid.texels.len() < MENU_COLS * MENU_ROWS {
            return;
        }
        unsafe {
            Self::map_discard_tex2d_rows(
                self.context,
                self.menu_tex,
                grid.texels.as_ptr() as *const u8,
                MENU_COLS * 16,
                MENU_ROWS,
            );
        }
    }

    /// Queries live per-process GPU VRAM usage & budget (MB) via `IDXGIAdapter3::QueryVideoMemoryInfo`.
    pub fn query_live_vram_mb(&self) -> Option<(f32, f32)> {
        if self.adapter3.is_null() {
            return if self.vram_mb > 0 {
                Some((0.0, self.vram_mb as f32))
            } else {
                None
            };
        }
        unsafe {
            let qvmi: Adapter3QueryVideoMemFn = std::mem::transmute(vtable_slot(self.adapter3, 14));
            let mut info = DxgiQueryVideoMemoryInfo::default();
            if qvmi(self.adapter3, 0, 0, &mut info) >= 0 && info.budget > 0 {
                let used = (info.current_usage as f64 / (1024.0 * 1024.0)) as f32;
                let bud = (info.budget as f64 / (1024.0 * 1024.0)) as f32;
                let tot = if self.vram_mb > 0 {
                    (self.vram_mb as f32).max(bud)
                } else {
                    bud
                };
                Some((used, tot))
            } else if self.vram_mb > 0 {
                Some((0.0, self.vram_mb as f32))
            } else {
                None
            }
        }
    }

    pub fn reset_recording_staging(&mut self) {
        self.rec_staging_slot = 0;
        self.rec_staging_filled = 0;
    }

    #[inline]
    pub fn has_spare_rec_buffer(&self) -> bool {
        self.rec_spare_rgb.is_some()
    }

    unsafe fn ensure_recording_staging_textures(&mut self) -> bool {
        let hw = (self.width / 2).max(64);
        let hh = (self.height / 2).max(48);
        if !self.rec_half_tex.is_null()
            && !self.rec_half_uav.is_null()
            && self.rec_half_w == hw
            && self.rec_half_h == hh
            && self.rec_staging_tex.iter().all(|p| !p.is_null())
        {
            return true;
        }
        com_release(&mut self.rec_half_uav);
        com_release(&mut self.rec_half_tex);
        for slot in 0..REC_GPU_STAGING_SLOTS {
            com_release(&mut self.rec_staging_tex[slot]);
            self.rec_staging_meta[slot] = None;
        }
        let create_tex2d: DevCreateTex2dFn = std::mem::transmute(vtable_slot(self.device, 5));
        let create_uav: DevCreateViewNullFn = std::mem::transmute(vtable_slot(self.device, 8));

        let half_desc = D3d11Texture2dDesc {
            width: hw,
            height: hh,
            mip_levels: 1,
            array_size: 1,
            format: DXGI_FORMAT_R8G8B8A8_UNORM,
            sample_count: 1,
            sample_quality: 0,
            usage: 0,
            bind_flags: D3D11_BIND_UNORDERED_ACCESS,
            cpu_access_flags: 0,
            misc_flags: 0,
        };
        if create_tex2d(self.device, &half_desc, ptr::null(), &mut self.rec_half_tex) < 0
            || self.rec_half_tex.is_null()
            || create_uav(self.device, self.rec_half_tex, ptr::null(), &mut self.rec_half_uav) < 0
            || self.rec_half_uav.is_null()
        {
            return false;
        }

        let st_desc = D3d11Texture2dDesc {
            usage: D3D11_USAGE_STAGING,
            bind_flags: 0,
            cpu_access_flags: D3D11_CPU_ACCESS_READ,
            ..half_desc
        };
        for i in 0..REC_GPU_STAGING_SLOTS {
            if create_tex2d(self.device, &st_desc, ptr::null(), &mut self.rec_staging_tex[i]) < 0
                || self.rec_staging_tex[i].is_null()
            {
                return false;
            }
        }
        self.rec_half_w = hw;
        self.rec_half_h = hh;
        self.rec_staging_slot = 0;
        self.rec_staging_filled = 0;
        true
    }

    pub fn render_and_present(
        &mut self,
        cb_data: &GpuGameUniforms,
        world: &SdfCsgWorld,
        meshes: &mut MeshWorld,
        dynamic_instances: &[MeshInstance],
        glyph_mode: bool,
        vsync: bool,
    ) {
        let empty_fx = [[0.0f32; 4]; MAX_CSG_BRUSHES];
        let _ = self.render_and_present_with_fx_and_capture(
            cb_data,
            world,
            &empty_fx,
            meshes,
            dynamic_instances,
            glyph_mode,
            vsync,
            false,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_and_present_with_fx_and_capture(
        &mut self,
        cb_data: &GpuGameUniforms,
        world: &SdfCsgWorld,
        fx_row2: &[[f32; 4]; MAX_CSG_BRUSHES],
        meshes: &mut MeshWorld,
        dynamic_instances: &[MeshInstance],
        glyph_mode: bool,
        vsync: bool,
        capture_half_res_frame: bool,
    ) -> Option<(usize, usize, Vec<u8>)> {
        self.render_and_present_with_fx_and_capture_pooled(
            cb_data,
            world,
            fx_row2,
            meshes,
            dynamic_instances,
            glyph_mode,
            vsync,
            capture_half_res_frame,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_and_present_with_fx_and_capture_pooled(
        &mut self,
        cb_data: &GpuGameUniforms,
        world: &SdfCsgWorld,
        fx_row2: &[[f32; 4]; MAX_CSG_BRUSHES],
        meshes: &mut MeshWorld,
        dynamic_instances: &[MeshInstance],
        glyph_mode: bool,
        vsync: bool,
        capture_half_res_frame: bool,
        recycle_rgb: Option<Vec<u8>>,
    ) -> Option<(usize, usize, Vec<u8>)> {
        self.render_and_present_with_fx_and_capture_v27(
            cb_data,
            world,
            fx_row2,
            meshes,
            dynamic_instances,
            glyph_mode,
            vsync,
            capture_half_res_frame,
            recycle_rgb,
            (world.biome.name(), crate::telemetry_recorder::HardwareResourceSnapshot::default()),
        )
        .map(|(w, h, rgb, _b, _s)| (w, h, rgb))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_and_present_with_fx_and_capture_v27(
        &mut self,
        cb_data: &GpuGameUniforms,
        world: &SdfCsgWorld,
        fx_row2: &[[f32; 4]; MAX_CSG_BRUSHES],
        meshes: &mut MeshWorld,
        dynamic_instances: &[MeshInstance],
        glyph_mode: bool,
        vsync: bool,
        capture_half_res_frame: bool,
        recycle_rgb: Option<Vec<u8>>,
        capture_meta: (&'static str, crate::telemetry_recorder::HardwareResourceSnapshot),
    ) -> Option<(usize, usize, Vec<u8>, &'static str, crate::telemetry_recorder::HardwareResourceSnapshot)> {
        let menu_open = (((cb_data.header[6][3] + 0.5) as u32) & 16) != 0;
        let need_scene_sync = !menu_open || meshes.gpu_dirty || !self.paused_scene_uploaded;
        if !menu_open {
            self.paused_scene_uploaded = false;
            self.pbr_poll_accum += 1.0 / 120.0;
            if self.pbr_poll_accum >= 2.50 {
                let dt_p = self.pbr_poll_accum;
                self.pbr_poll_accum = 0.0;
                self.poll_pbr_hot_reload(dt_p);
            }
        }
        let maybe_csg = if need_scene_sync {
            self.sync_obj_and_viewmodels(meshes, dynamic_instances, cb_data);
            if menu_open {
                self.paused_scene_uploaded = true;
            }
            Some(world.pack_gpu_csg_portals_and_fx(fx_row2).0)
        } else {
            None
        };

        unsafe {
            let vs_set_cb: CtxSetCbFn = std::mem::transmute(vtable_slot(self.context, 7));
            let ps_set_srv: CtxSetSrvsFn = std::mem::transmute(vtable_slot(self.context, 8));
            let ps_set_sh: CtxSetShaderFn = std::mem::transmute(vtable_slot(self.context, 9));
            let ps_set_samp: CtxSetSamplersFn = std::mem::transmute(vtable_slot(self.context, 10));
            let vs_set_sh: CtxSetShaderFn = std::mem::transmute(vtable_slot(self.context, 11));
            let draw_fn: CtxDrawFn = std::mem::transmute(vtable_slot(self.context, 13));
            let ps_set_cb: CtxSetCbFn = std::mem::transmute(vtable_slot(self.context, 16));
            let ia_set_il: CtxIaSetInputLayoutFn =
                std::mem::transmute(vtable_slot(self.context, 17));
            let ia_set_topo: CtxIaSetTopoFn = std::mem::transmute(vtable_slot(self.context, 24));
            let vs_set_srv: CtxSetSrvsFn = std::mem::transmute(vtable_slot(self.context, 25));
            let om_set_rts: CtxOmSetRtsFn = std::mem::transmute(vtable_slot(self.context, 33));
            let dispatch: CtxDispatchFn = std::mem::transmute(vtable_slot(self.context, 41));
            let rs_set_st: CtxRsSetStateFn = std::mem::transmute(vtable_slot(self.context, 43));
            let rs_set_vp: CtxRsSetViewportsFn = std::mem::transmute(vtable_slot(self.context, 44));
            let copy_res: CtxCopyResourceFn = std::mem::transmute(vtable_slot(self.context, 47));
            let clear_rtv: CtxClearRtvFn = std::mem::transmute(vtable_slot(self.context, 50));
            let clear_dsv: CtxClearDsvFn = std::mem::transmute(vtable_slot(self.context, 53));
            let cs_set_srv: CtxSetSrvsFn = std::mem::transmute(vtable_slot(self.context, 67));
            let cs_set_uav: CtxCsSetUavsFn = std::mem::transmute(vtable_slot(self.context, 68));
            let cs_set_sh: CtxSetShaderFn = std::mem::transmute(vtable_slot(self.context, 69));
            let cs_set_samp: CtxSetSamplersFn = std::mem::transmute(vtable_slot(self.context, 70));
            let cs_set_cb: CtxSetCbFn = std::mem::transmute(vtable_slot(self.context, 71));
            let present: SwapPresentFn = std::mem::transmute(vtable_slot(self.swapchain, 8));

            let null_srvs6 = [ptr::null_mut(); 6];
            let null_uav1 = [ptr::null_mut()];
            cs_set_srv(self.context, 0, 6, null_srvs6.as_ptr());
            cs_set_uav(self.context, 0, 1, null_uav1.as_ptr(), ptr::null());

            Self::map_discard_buffer_bytes(
                self.context,
                self.cbuffer,
                cb_data as *const GpuGameUniforms as *const u8,
                GpuGameUniforms::BYTE_SIZE,
            );
            if let Some(ref csg_portals_fx) = maybe_csg {
                Self::map_discard_tex2d_rows(
                    self.context,
                    self.csg_tex,
                    csg_portals_fx.as_ptr() as *const u8,
                    MAX_CSG_BRUSHES * 16,
                    3,
                );
            }

            let cbs = [self.cbuffer];
            let samps = [self.pbr_sampler];

            // Pass 0A + Pass 0B: Depth-Partitioned Hardware `.OBJ` PBR Rasterizer
            let clear_col = [0.0f32, 0.0, 0.0, 1.0e6];
            clear_rtv(self.context, self.mesh_gbuf_rtv, clear_col.as_ptr());
            clear_dsv(self.context, self.mesh_depth_dsv, D3D11_CLEAR_DEPTH, 1.0, 0);

            if self.active_obj_verts >= 3 || self.active_vm_verts >= 3 {
                let rtvs = [self.mesh_gbuf_rtv];
                om_set_rts(self.context, 1, rtvs.as_ptr(), self.mesh_depth_dsv);
                rs_set_st(self.context, self.rs_no_cull);
                ia_set_il(self.context, ptr::null_mut());
                ia_set_topo(self.context, D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

                vs_set_sh(self.context, self.vs_obj, ptr::null(), 0);
                let vs_cbs = [self.cbuffer, self.pass_cb];
                vs_set_cb(self.context, 0, 2, vs_cbs.as_ptr());
                let vs_srvs = [self.vtx_srv, self.vtx_dyn_srv];
                vs_set_srv(self.context, 0, 2, vs_srvs.as_ptr());

                ps_set_sh(self.context, self.ps_obj, ptr::null(), 0);
                ps_set_cb(self.context, 0, 1, cbs.as_ptr());
                let ps_srvs = [self.pbr_albedo_srv, self.pbr_normal_srv, self.pbr_orm_srv];
                ps_set_srv(self.context, 0, 3, ps_srvs.as_ptr());
                ps_set_samp(self.context, 0, 1, samps.as_ptr());

                // Pass 0A: World `.OBJ` Props, Enemy AI, Projectiles & Pickups (`PassP.x = 0, PassP.z = cached_static_verts`)
                if self.active_obj_verts >= 3 {
                    let pass0a_u = [0u32, 0u32, self.cached_static_verts, 0u32];
                    Self::map_discard_buffer_bytes(
                        self.context,
                        self.pass_cb,
                        pass0a_u.as_ptr() as *const u8,
                        16,
                    );
                    let vp_world = D3d11Viewport {
                        top_left_x: 0.0,
                        top_left_y: 0.0,
                        width: self.width as f32,
                        height: self.height as f32,
                        min_depth: 0.15,
                        max_depth: 1.00,
                    };
                    rs_set_vp(self.context, 1, &vp_world);
                    draw_fn(self.context, self.active_obj_verts, 0);
                }

                // Pass 0B: Foreground Dual-Hand `.OBJ` Weapon + Somatic Spellhand (`PassP.x = active_obj_verts`, `depth in [0.00, 0.14]`)
                // Without an IA InputLayout, D3D11 Draw() starts SV_VertexID at 0, so PassCB (b1) explicitly offsets VtxTex!
                if self.active_vm_verts >= 3 {
                    let pass0b_u = [self.active_obj_verts, 1u32, self.cached_static_verts, 0u32];
                    Self::map_discard_buffer_bytes(
                        self.context,
                        self.pass_cb,
                        pass0b_u.as_ptr() as *const u8,
                        16,
                    );
                    let vp_vm = D3d11Viewport {
                        top_left_x: 0.0,
                        top_left_y: 0.0,
                        width: self.width as f32,
                        height: self.height as f32,
                        min_depth: 0.00,
                        max_depth: 0.14,
                    };
                    rs_set_vp(self.context, 1, &vp_vm);
                    draw_fn(self.context, self.active_vm_verts, 0);
                }

                ps_set_srv(self.context, 0, 3, null_srvs6.as_ptr());
                om_set_rts(self.context, 0, ptr::null(), ptr::null_mut());
            }

            // Pass 1: Hybrid `cs_5_0` 3D SDF + Tile-Culled 256-CSG + Triplanar PBR + Depth-Merge
            let gx = (self.width + 15) / 16;
            let gy = (self.height + 15) / 16;

            cs_set_cb(self.context, 0, 1, cbs.as_ptr());
            let cs_srvs = [
                self.mesh_gbuf_srv,
                self.csg_srv,
                self.menu_srv,
                self.pbr_albedo_srv,
                self.pbr_normal_srv,
                self.pbr_orm_srv,
            ];
            cs_set_srv(self.context, 0, 6, cs_srvs.as_ptr());
            cs_set_samp(self.context, 0, 1, samps.as_ptr());
            let uav1 = [self.hdr_uav];
            cs_set_uav(self.context, 0, 1, uav1.as_ptr(), ptr::null());
            cs_set_sh(self.context, self.cs_hdr, ptr::null(), 0);
            dispatch(self.context, gx, gy, 1);

            cs_set_uav(self.context, 0, 1, null_uav1.as_ptr(), ptr::null());
            cs_set_srv(self.context, 0, 6, null_srvs6.as_ptr());

            // Pass 2 (`F3` Toggle): Diegetic Cognitive Hazard Visor (+ Crisp Pause Menu Overlay!)
            let final_tex = if glyph_mode {
                let srv2 = [self.hdr_srv, self.menu_srv];
                let uav2 = [self.glyph_uav];
                cs_set_srv(self.context, 0, 2, srv2.as_ptr());
                cs_set_uav(self.context, 0, 1, uav2.as_ptr(), ptr::null());
                cs_set_sh(self.context, self.cs_glyph, ptr::null(), 0);
                dispatch(self.context, gx, gy, 1);
                cs_set_uav(self.context, 0, 1, null_uav1.as_ptr(), ptr::null());
                cs_set_srv(self.context, 0, 2, null_srvs6.as_ptr());
                self.glyph_tex
            } else {
                self.hdr_tex
            };

            if let Some(buf) = recycle_rgb {
                self.rec_spare_rgb = Some(buf);
            }
            self.last_capture_enqueued_on_gpu = false;
            let mut captured_rgb: Option<(
                usize,
                usize,
                Vec<u8>,
                &'static str,
                crate::telemetry_recorder::HardwareResourceSnapshot,
            )> = None;
            if capture_half_res_frame && self.ensure_recording_staging_textures() {
                // Milestone v2.1: GPU `cs_5_0` 2x2 Box-Filter Downsample (`1280x720 -> 640x360`, 4x PCIe cut!)
                let final_srv = if glyph_mode {
                    self.glyph_srv
                } else {
                    self.hdr_srv
                };
                let ds_srv = [final_srv];
                let ds_uav = [self.rec_half_uav];
                let hgx = (self.rec_half_w + 15) / 16;
                let hgy = (self.rec_half_h + 15) / 16;
                cs_set_srv(self.context, 0, 1, ds_srv.as_ptr());
                cs_set_uav(self.context, 0, 1, ds_uav.as_ptr(), ptr::null());
                cs_set_sh(self.context, self.cs_rec_downsample, ptr::null(), 0);
                dispatch(self.context, hgx, hgy, 1);
                cs_set_uav(self.context, 0, 1, null_uav1.as_ptr(), ptr::null());
                cs_set_srv(self.context, 0, 1, null_srvs6.as_ptr());

                // Milestone v2.7.0 Symmetric 8-Slot (`N-8`, `266.7 ms` WDDM DMA headroom) Non-Overwriting
                // `DO_NOT_WAIT` GPU Staging Ring with 1:1 Frame-to-Telemetry Metadata Pairing!
                let slot = self.rec_staging_slot % REC_GPU_STAGING_SLOTS;
                if (self.rec_staging_filled as usize) < REC_GPU_STAGING_SLOTS {
                    copy_res(self.context, self.rec_staging_tex[slot], self.rec_half_tex);
                    self.rec_staging_meta[slot] = Some(capture_meta);
                    self.rec_staging_filled += 1;
                    self.rec_staging_slot = (slot + 1) % REC_GPU_STAGING_SLOTS;
                    self.last_capture_enqueued_on_gpu = true;
                } else {
                    let map_target = self.rec_staging_tex[slot];
                    let map_fn: CtxMapFn = std::mem::transmute(vtable_slot(self.context, 14));
                    let unmap_fn: CtxUnmapFn = std::mem::transmute(vtable_slot(self.context, 15));
                    let mut mapped = D3d11MappedSubresource {
                        p_data: ptr::null_mut(),
                        row_pitch: 0,
                        depth_pitch: 0,
                    };
                    let hr_m = map_fn(
                        self.context,
                        map_target,
                        0,
                        D3D11_MAP_READ,
                        0x100000,
                        &mut mapped,
                    );
                    if hr_m >= 0 && !mapped.p_data.is_null() {
                        let out_w = self.rec_half_w as usize;
                        let out_h = self.rec_half_h as usize;
                        let pitch = mapped.row_pitch as usize;
                        let base_ptr = mapped.p_data as *const u8;
                        let need_len = out_w * out_h * 3;
                        let mut rgb = self
                            .rec_spare_rgb
                            .take()
                            .unwrap_or_else(|| Vec::with_capacity(need_len));
                        rgb.resize(need_len, 0u8);
                        for oy in 0..out_h {
                            let row = std::slice::from_raw_parts(base_ptr.add(oy * pitch), out_w * 4);
                            let dst_row = oy * out_w * 3;
                            for ox in 0..out_w {
                                let s = ox * 4;
                                let d_idx = dst_row + ox * 3;
                                rgb[d_idx] = row[s];
                                rgb[d_idx + 1] = row[s + 1];
                                rgb[d_idx + 2] = row[s + 2];
                            }
                        }
                        unmap_fn(self.context, map_target, 0);
                        let (paired_biome, paired_snap) =
                            self.rec_staging_meta[slot].unwrap_or(capture_meta);
                        copy_res(self.context, self.rec_staging_tex[slot], self.rec_half_tex);
                        self.rec_staging_meta[slot] = Some(capture_meta);
                        self.rec_staging_slot = (slot + 1) % REC_GPU_STAGING_SLOTS;
                        self.last_capture_enqueued_on_gpu = true;
                        captured_rgb = Some((out_w, out_h, rgb, paired_biome, paired_snap));
                    }
                }
            }

            copy_res(self.context, self.backbuffer, final_tex);
            let sync_interval = if vsync { 1u32 } else { 0u32 };
            let present_flags = if !vsync && self.tearing_supported {
                DXGI_PRESENT_ALLOW_TEARING
            } else {
                0u32
            };
            self.last_present_hr = present(self.swapchain, sync_interval, present_flags);
            captured_rgb
        }
    }

    /// Milestone v2.8.0 D3D11 Device-Removed / TDR Classifier (`DXGI_ERROR_DEVICE_REMOVED`,
    /// `DEVICE_HUNG`, `DEVICE_RESET`, `DRIVER_INTERNAL_ERROR`).
    #[inline]
    pub const fn is_device_lost_hr(hr: i32) -> bool {
        matches!(
            hr as u32,
            0x887A_0005 | 0x887A_0006 | 0x887A_0007 | 0x887A_0020
        )
    }

    pub fn query_device_removed_reason(&self) -> u32 {
        if self.device.is_null() {
            return 0;
        }
        type DevGetRemovedReasonFn = unsafe extern "system" fn(*mut c_void) -> i32;
        unsafe {
            let get_reason: DevGetRemovedReasonFn = std::mem::transmute(vtable_slot(self.device, 39));
            get_reason(self.device) as u32
        }
    }

    /// Automatically tears down and rebuilds the D3D11 Device, Flip SwapChain, 16-layer PBR atlas,
    /// and cached SM5.0 DXBC shaders in-place if a GPU driver reset / TDR ever occurs mid-session!
    pub fn recover_if_device_lost(&mut self, hwnd: *mut c_void) -> Result<Option<u32>, String> {
        if !Self::is_device_lost_hr(self.last_present_hr) {
            return Ok(None);
        }
        let reason = self.query_device_removed_reason();
        let prev_rec = self.device_recoveries.saturating_add(1);
        let w = self.width.max(64);
        let h = self.height.max(64);
        let mut rebuilt = Self::initialize(hwnd, w, h)?;
        rebuilt.device_recoveries = prev_rec;
        *self = rebuilt;
        Ok(Some(reason))
    }
}

impl Drop for D3d11GameRenderer {
    fn drop(&mut self) {
        unsafe {
            com_release(&mut self.cs_rec_downsample);
            com_release(&mut self.cs_glyph);
            com_release(&mut self.cs_hdr);
            com_release(&mut self.ps_obj);
            com_release(&mut self.vs_obj);
            com_release(&mut self.pass_cb);
            com_release(&mut self.cbuffer);
            com_release(&mut self.rs_no_cull);
            com_release(&mut self.pbr_sampler);
            com_release(&mut self.pbr_orm_srv);
            com_release(&mut self.pbr_orm_tex);
            com_release(&mut self.pbr_normal_srv);
            com_release(&mut self.pbr_normal_tex);
            com_release(&mut self.pbr_albedo_srv);
            com_release(&mut self.pbr_albedo_tex);
            com_release(&mut self.menu_srv);
            com_release(&mut self.menu_tex);
            com_release(&mut self.csg_srv);
            com_release(&mut self.csg_tex);
            com_release(&mut self.vtx_dyn_srv);
            com_release(&mut self.vtx_dyn_tex);
            com_release(&mut self.vtx_srv);
            com_release(&mut self.vtx_tex);
            com_release(&mut self.mesh_depth_dsv);
            com_release(&mut self.mesh_depth_tex);
            com_release(&mut self.mesh_gbuf_srv);
            com_release(&mut self.mesh_gbuf_rtv);
            com_release(&mut self.mesh_gbuf_tex);
            com_release(&mut self.glyph_srv);
            com_release(&mut self.glyph_uav);
            com_release(&mut self.glyph_tex);
            com_release(&mut self.hdr_srv);
            com_release(&mut self.hdr_uav);
            com_release(&mut self.hdr_tex);
            com_release(&mut self.rec_half_uav);
            com_release(&mut self.rec_half_tex);
            for slot in 0..REC_GPU_STAGING_SLOTS {
                com_release(&mut self.rec_staging_tex[slot]);
            }
            com_release(&mut self.adapter3);
            com_release(&mut self.backbuffer);
            com_release(&mut self.swapchain);
            com_release(&mut self.context);
            com_release(&mut self.device);
        }
    }
}

unsafe fn compile_or_load_shader(
    device: *mut c_void,
    d3d_compile_opt: Option<D3dCompileFn>,
    tag: &str,
    hlsl: &str,
    entry_nul: &[u8],
    target_nul: &[u8],
    create_vtable_idx: usize,
) -> Result<*mut c_void, String> {
    let hash = fnv1a_64(hlsl.as_bytes());
    let cache_p = shader_cache_path(tag, hash);
    let create_sh: DevCreateShaderFn = std::mem::transmute(vtable_slot(device, create_vtable_idx));

    if let Ok(cached) = fs::read(&cache_p) {
        if is_valid_dxbc(&cached) {
            let mut sh: *mut c_void = ptr::null_mut();
            if create_sh(device, cached.as_ptr(), cached.len(), ptr::null_mut(), &mut sh) >= 0
                && !sh.is_null()
            {
                return Ok(sh);
            }
        }
    }

    let d3d_compile = d3d_compile_opt
        .ok_or_else(|| "d3dcompiler_47.dll unavailable and no cached DXBC found".to_string())?;
    let mut code_blob: *mut c_void = ptr::null_mut();
    let mut err_blob: *mut c_void = ptr::null_mut();
    // Milestone v2.7.1: Primary compile uses `D3DCOMPILE_OPTIMIZATION_LEVEL1` (`0`) so FXC executes
    // fast linear-time SSA dead-code elimination & constant propagation before NVIDIA's `nvwgf2umx.dll`
    // `CreateComputeShader` JIT (shrinking DXBC size 3x-4x vs `-O0` without `-O3` loop-unroll blowup!).
    let mut hr = d3d_compile(
        hlsl.as_ptr(),
        hlsl.len(),
        b"omega_game_v291.hlsl\0".as_ptr(),
        ptr::null(),
        ptr::null_mut(),
        entry_nul.as_ptr(),
        target_nul.as_ptr(),
        D3DCOMPILE_OPTIMIZATION_LEVEL1,
        0,
        &mut code_blob,
        &mut err_blob,
    );
    if hr < 0 || code_blob.is_null() {
        com_release(&mut code_blob);
        com_release(&mut err_blob);
        hr = d3d_compile(
            hlsl.as_ptr(),
            hlsl.len(),
            b"omega_game_v291.hlsl\0".as_ptr(),
            ptr::null(),
            ptr::null_mut(),
            entry_nul.as_ptr(),
            target_nul.as_ptr(),
            D3DCOMPILE_OPTIMIZATION_LEVEL0,
            0,
            &mut code_blob,
            &mut err_blob,
        );
    }
    if hr < 0 || code_blob.is_null() {
        let msg = if !err_blob.is_null() {
            let gp: BlobGetPtrFn = std::mem::transmute(vtable_slot(err_blob, 3));
            let gs: BlobGetSizeFn = std::mem::transmute(vtable_slot(err_blob, 4));
            let s = std::slice::from_raw_parts(gp(err_blob), gs(err_blob));
            let txt = String::from_utf8_lossy(s).trim().to_string();
            com_release(&mut err_blob);
            txt
        } else {
            format!("HRESULT 0x{:08X}", hr as u32)
        };
        return Err(format!("D3DCompile({}) failed: {}", tag, msg));
    }
    com_release(&mut err_blob);

    let gp: BlobGetPtrFn = std::mem::transmute(vtable_slot(code_blob, 3));
    let gs: BlobGetSizeFn = std::mem::transmute(vtable_slot(code_blob, 4));
    let dxbc = std::slice::from_raw_parts(gp(code_blob), gs(code_blob)).to_vec();
    com_release(&mut code_blob);

    if is_valid_dxbc(&dxbc) {
        let tmp_p = cache_p.with_extension("dxbc.tmp");
        if fs::write(&tmp_p, &dxbc).is_ok() && fs::rename(&tmp_p, &cache_p).is_err() {
            let _ = fs::remove_file(&cache_p);
            let _ = fs::rename(&tmp_p, &cache_p);
        }
    }
    let mut sh: *mut c_void = ptr::null_mut();
    let hr_sh = create_sh(device, dxbc.as_ptr(), dxbc.len(), ptr::null_mut(), &mut sh);
    if hr_sh < 0 || sh.is_null() {
        return Err(format!(
            "CreateShader({}) failed: 0x{:08X}",
            tag, hr_sh as u32
        ));
    }
    Ok(sh)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sm50DxbcOccupancyAudit {
    pub dxbc_bytes: usize,
    pub dcl_temps: u32,
    pub has_indexable_temp: bool,
    pub has_x4714_warning: bool,
    pub instruction_slots: u32,
    pub prewarmed_shaders: usize,
}

/// Pre-warms all 5 `ogame291_*.dxbc` SM5.0 shader caches on disk (both beside the active executable
/// and in `17_omega_game/shader_cache`) and disassembles Pass-1 `hdr_world` (`cs_5_0`) via
/// `d3dcompiler_47.dll` (`D3DDisassemble`) to certify `dcl_temps <= 64` (`0` `X4714`, `2x` `sm_86`
/// ThreadGroup occupancy) and `0` `dcl_indexableTemp` stack spills!
pub fn prewarm_and_audit_sm50_dxbc_occupancy() -> Result<Sm50DxbcOccupancyAudit, String> {
    #[cfg(windows)]
    unsafe {
        #[link(name = "kernel32")]
        extern "system" {
            fn LoadLibraryA(name: *const u8) -> *mut c_void;
            fn GetProcAddress(module: *mut c_void, proc_name: *const u8) -> *mut c_void;
        }
        type D3dDisassembleFn = unsafe extern "system" fn(
            *const u8,
            usize,
            u32,
            *const u8,
            *mut *mut c_void,
        ) -> i32;

        let hc = LoadLibraryA(b"d3dcompiler_47.dll\0".as_ptr());
        if hc.is_null() {
            return Err("d3dcompiler_47.dll unavailable on Windows host".to_string());
        }
        let p_comp = GetProcAddress(hc, b"D3DCompile\0".as_ptr());
        let p_dis = GetProcAddress(hc, b"D3DDisassemble\0".as_ptr());
        if p_comp.is_null() || p_dis.is_null() {
            return Err("D3DCompile / D3DDisassemble missing from d3dcompiler_47.dll".to_string());
        }
        let d3d_compile: D3dCompileFn = std::mem::transmute(p_comp);
        let d3d_disassemble: D3dDisassembleFn = std::mem::transmute(p_dis);

        let manifest_cache_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("shader_cache");
        let _ = fs::create_dir_all(&manifest_cache_dir);

        let shaders: [(&str, String, &[u8], &[u8]); 5] = [
            ("obj_vs", build_game_obj_vs_hlsl(), b"VSMain\0", b"vs_5_0\0"),
            ("obj_ps", build_game_obj_ps_hlsl(), b"PSMain\0", b"ps_5_0\0"),
            ("hdr_world", build_game_hdr_hlsl(), b"CSMain\0", b"cs_5_0\0"),
            ("glyph_vision", build_game_glyph_hlsl(), b"CSMain\0", b"cs_5_0\0"),
            (
                "rec_downsample",
                build_game_rec_downsample_hlsl(),
                b"CSMain\0",
                b"cs_5_0\0",
            ),
        ];

        let mut hdr_dxbc = Vec::new();
        let mut hdr_x4714 = false;
        let mut prewarmed = 0usize;

        for (tag, hlsl, entry_nul, target_nul) in &shaders {
            let hash = fnv1a_64(hlsl.as_bytes());
            let exe_cache_p = shader_cache_path(tag, hash);
            let man_cache_p = manifest_cache_dir.join(format!("ogame291_{}_{:016x}.dxbc", tag, hash));

            let cached_opt = fs::read(&man_cache_p)
                .ok()
                .filter(|b| is_valid_dxbc(b))
                .or_else(|| fs::read(&exe_cache_p).ok().filter(|b| is_valid_dxbc(b)));

            let dxbc = if let Some(bytes) = cached_opt {
                if !man_cache_p.exists() {
                    let _ = fs::write(&man_cache_p, &bytes);
                }
                if exe_cache_p != man_cache_p && !exe_cache_p.exists() {
                    let _ = fs::write(&exe_cache_p, &bytes);
                }
                prewarmed += 1;
                bytes
            } else {
                let mut code_blob: *mut c_void = ptr::null_mut();
                let mut err_blob: *mut c_void = ptr::null_mut();
                let hr = d3d_compile(
                    hlsl.as_ptr(),
                    hlsl.len(),
                    b"omega_game_v291.hlsl\0".as_ptr(),
                    ptr::null(),
                    ptr::null_mut(),
                    entry_nul.as_ptr(),
                    target_nul.as_ptr(),
                    D3DCOMPILE_OPTIMIZATION_LEVEL1,
                    0,
                    &mut code_blob,
                    &mut err_blob,
                );
                let mut err_txt = String::new();
                if !err_blob.is_null() {
                    let gp: BlobGetPtrFn = std::mem::transmute(vtable_slot(err_blob, 3));
                    let gs: BlobGetSizeFn = std::mem::transmute(vtable_slot(err_blob, 4));
                    let s = std::slice::from_raw_parts(gp(err_blob), gs(err_blob));
                    err_txt = String::from_utf8_lossy(s).trim().to_string();
                    com_release(&mut err_blob);
                }
                if hr < 0 || code_blob.is_null() {
                    com_release(&mut code_blob);
                    return Err(format!("D3DCompile({}) failed (0x{:08X}): {}", tag, hr as u32, err_txt));
                }
                if *tag == "hdr_world" && err_txt.contains("X4714") {
                    hdr_x4714 = true;
                }
                let gp: BlobGetPtrFn = std::mem::transmute(vtable_slot(code_blob, 3));
                let gs: BlobGetSizeFn = std::mem::transmute(vtable_slot(code_blob, 4));
                let bytes = std::slice::from_raw_parts(gp(code_blob), gs(code_blob)).to_vec();
                com_release(&mut code_blob);
                if is_valid_dxbc(&bytes) {
                    let _ = fs::write(&man_cache_p, &bytes);
                    if exe_cache_p != man_cache_p {
                        let _ = fs::write(&exe_cache_p, &bytes);
                    }
                    prewarmed += 1;
                }
                bytes
            };

            if *tag == "hdr_world" {
                hdr_dxbc = dxbc;
            }
        }

        let mut dis_blob: *mut c_void = ptr::null_mut();
        let hr_d = d3d_disassemble(hdr_dxbc.as_ptr(), hdr_dxbc.len(), 0, ptr::null(), &mut dis_blob);
        if hr_d < 0 || dis_blob.is_null() {
            com_release(&mut dis_blob);
            return Err(format!("D3DDisassemble(hdr_world) failed: 0x{:08X}", hr_d as u32));
        }
        let gp: BlobGetPtrFn = std::mem::transmute(vtable_slot(dis_blob, 3));
        let gs: BlobGetSizeFn = std::mem::transmute(vtable_slot(dis_blob, 4));
        let asm = String::from_utf8_lossy(std::slice::from_raw_parts(gp(dis_blob), gs(dis_blob))).to_string();
        com_release(&mut dis_blob);

        let mut dcl_temps = 0u32;
        let mut has_idx_temp = false;
        let mut inst_slots = 0u32;
        for line in asm.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("dcl_temps ") {
                dcl_temps = rest.trim().parse::<u32>().unwrap_or(0);
            } else if t.starts_with("dcl_indexableTemp") {
                has_idx_temp = true;
            } else if let Some(rest) = t.strip_prefix("// Approximately ") {
                if let Some(num_s) = rest.split_whitespace().next() {
                    inst_slots = num_s.parse::<u32>().unwrap_or(0);
                }
            }
        }
        if dcl_temps * 256 > 16_384 {
            hdr_x4714 = true;
        }
        Ok(Sm50DxbcOccupancyAudit {
            dxbc_bytes: hdr_dxbc.len(),
            dcl_temps,
            has_indexable_temp: has_idx_temp,
            has_x4714_warning: hdr_x4714,
            instruction_slots: inst_slots,
            prewarmed_shaders: prewarmed,
        })
    }
    #[cfg(not(windows))]
    {
        Err("SM5.0 DXBC occupancy audit requires Windows d3dcompiler_47.dll".to_string())
    }
}

// =============================================================================
// 1:1 CPU Software Pass-0A/0B `.OBJ` PBR Rasterizer + Pass-1 Triplanar PBR SDF
// =============================================================================



pub fn eval_volumetric_godrays_cpu(
    ro: Vec3,
    rd: Vec3,
    sun_dir: Vec3,
    scene_t: f32,
    biome: ArenaBiome,
    weather: u8,
    ts: f32,
    px: usize,
    py: usize,
) -> [f32; 3] {
    let max_d = scene_t.min(54.0);
    if max_d <= 2.2 {
        return [0.0; 3];
    }
    let bayer = (((px * 3 + py * 5) & 3) as f32) * 0.25;
    let step_len = (max_d - 1.2) * 0.25;
    let mut accum = 0.0f32;
    for s in 0..4 {
        let t_s = 1.2 + ((s as f32) + bayer) * step_len;
        let sp = ro + rd * t_s;
        let atten = fast_exp_neg(t_s * 0.032);
        match biome {
            ArenaBiome::NavierFallsCity => {
                let ux = ((0.5 + 0.5 * (sp.x * 0.21 + sp.y * 0.07).cos() - 0.15) / 0.70).clamp(0.0, 1.0);
                let sl_x = ux * ux * (3.0 - 2.0 * ux);
                let uz = ((0.5 + 0.5 * (sp.z * 0.17 - ts * 0.18).cos() - 0.10) / 0.80).clamp(0.0, 1.0);
                let sl_z = uz * uz * (3.0 - 2.0 * uz);
                let h_gate = ((sp.y + 2.0) * 0.055).clamp(0.0, 1.0);
                accum += sl_x * sl_z * h_gate * atten;
            }
            ArenaBiome::EventInfinityAbyss => {
                let r_xz = sp.x.hypot(sp.z);
                let core_col = fast_exp_neg((r_xz - 3.2).max(0.0) * 0.22);
                let wave = 0.5 + 0.5 * (sp.y * 0.42 - ts * 2.4 + sp.z.atan2(sp.x) * 3.0).sin();
                accum += core_col * (0.45 + 0.55 * wave) * atten;
            }
            ArenaBiome::MoltenForgeVault | ArenaBiome::InfiniteDysonTrenches => {
                let uv = ((0.5 + 0.5 * (sp.x * 0.26 + sp.z * 0.26).cos() - 0.35) / 0.57).clamp(0.0, 1.0);
                let slit = uv * uv * (3.0 - 2.0 * uv);
                accum += slit * (sp.y * 0.07).clamp(0.0, 1.0) * atten * 0.65;
            }
            ArenaBiome::CyberColosseum => {}
        }
    }
    accum *= 0.25 * ((max_d - 2.2) * 0.06).clamp(0.0, 1.0);
    match biome {
        ArenaBiome::NavierFallsCity => {
            let phase = 0.22 + 0.78 * rd.dot(sun_dir).clamp(0.0, 1.0).powi(3);
            let lightning = if weather == 2 { navier_storm_lightning_pulse_cpu(ts) } else { 0.0 };
            let base = match weather {
                0 => [0.42, 0.34, 0.22],
                1 => [0.16, 0.42, 0.58],
                _ => [0.22, 0.52, 0.86],
            };
            let gain = (if weather == 2 { 0.18 + 0.42 * lightning } else { 0.15 }) * phase * accum;
            [base[0] * gain, base[1] * gain, base[2] * gain]
        }
        ArenaBiome::EventInfinityAbyss => [
            (0.34 * 0.16 + 0.58 * 0.11) * accum,
            (0.92 * 0.16 + 0.18 * 0.11) * accum,
            (0.74 * 0.16 + 0.88 * 0.11) * accum,
        ],
        _ => {
            let phase_g = 0.25 + 0.75 * rd.dot(sun_dir).clamp(0.0, 1.0).powf(2.5);
            let g = accum * 0.10 * phase_g;
            [0.32 * g, 0.46 * g, 0.55 * g]
        }
    }
}

fn navier_storm_lightning_pulse_cpu(ts: f32) -> f32 {
    let cyc = (ts * 0.21).rem_euclid(1.0);
    let f1 = (-(cyc - 0.14).abs() * 58.0).exp();
    let f2 = (-(cyc - 0.19).abs() * 85.0).exp() * 0.82;
    (f1 + f2).clamp(0.0, 1.0)
}

fn eval_navier_sky_scenery_weather_cpu(
    dir: Vec3,
    sun_dir: Vec3,
    sky_z: [f32; 3],
    acc: [f32; 3],
    ts: f32,
    weather: u8,
) -> [f32; 3] {
    let s_dot = dir.dot(sun_dir).max(0.0);
    let sun_p = s_dot.powi(24);
    let horiz_band = fast_exp_neg(dir.y.abs() * 4.6);
    let sun_atten = match weather {
        0 => 1.0,
        1 => 0.28,
        _ => 0.10,
    };
    let base_sky_z = match weather {
        0 => sky_z,
        1 => [0.025, 0.065, 0.135],
        _ => [0.032, 0.035, 0.098],
    };
    let acc_k = if weather > 0 { 0.20 } else { 0.14 } * horiz_band;
    let warm_h = horiz_band * (0.35 + 0.65 * s_dot) * sun_atten;
    let mut sky = [
        base_sky_z[0] + acc[0] * acc_k + 0.32 * warm_h + 1.45 * sun_p * sun_atten,
        base_sky_z[1] + acc[1] * acc_k + 0.16 * warm_h + 1.12 * sun_p * sun_atten,
        base_sky_z[2] + acc[2] * acc_k + 0.09 * warm_h + 0.82 * sun_p * sun_atten,
    ];
    let az = dir.x.atan2(dir.z);
    let mtn_h = 0.055
        + 0.075
            * ((az * 3.0 + 0.7).sin() * 0.55 + 0.45).clamp(0.0, 1.0)
            * (0.65 + 0.35 * (az * 7.0).cos());
    let blk_h = 0.055
        + 0.125
            * ((az * 9.0).sin() * 0.5 + 0.5).clamp(0.0, 1.0)
            * ((az * 17.0).cos() * 0.5 + 0.55).clamp(0.0, 1.0);
    if dir.y > -0.04 && dir.y < blk_h {
        let win_x = if (az * 40.0).rem_euclid(1.0) >= 0.56 { 1.0 } else { 0.0 };
        let win_y = if (dir.y * 78.0).rem_euclid(1.0) >= 0.50 { 1.0 } else { 0.0 };
        let cyan_bay = if (az * 13.0 + dir.y * 19.0).rem_euclid(1.0) >= 0.68 {
            1.0
        } else {
            0.0
        };
        let win_rgb = [
            1.05 * (1.0 - cyan_bay) + 0.22 * cyan_bay,
            0.72 * (1.0 - cyan_bay) + 0.92 * cyan_bay,
            0.24 * (1.0 - cyan_bay) + 1.18 * cyan_bay,
        ];
        let spire_beacon = if dir.y >= blk_h - 0.008 && (az * 9.0).rem_euclid(1.0) >= 0.84 {
            0.55 + 0.45 * (ts * 3.8 + az * 5.0).sin()
        } else {
            0.0
        };
        let wk = win_x * win_y * 0.38;
        let sil = [
            0.018 + win_rgb[0] * wk + 1.45 * spire_beacon,
            0.036 + win_rgb[1] * wk + 0.16 * spire_beacon,
            0.074 + win_rgb[2] * wk + 0.12 * spire_beacon,
        ];
        sky = [
            sky[0] * 0.15 + sil[0] * 0.85,
            sky[1] * 0.15 + sil[1] * 0.85,
            sky[2] * 0.15 + sil[2] * 0.85,
        ];
    } else if dir.y >= blk_h && dir.y < mtn_h {
        let snow = ((dir.y - (mtn_h - 0.018)) * 45.0).clamp(0.0, 1.0);
        let mtn = [
            0.035 + (0.18 - 0.035) * snow,
            0.075 + (0.28 - 0.075) * snow,
            0.145 + (0.40 - 0.145) * snow,
        ];
        sky = [
            sky[0] * 0.28 + mtn[0] * 0.72,
            sky[1] * 0.28 + mtn[1] * 0.72,
            sky[2] * 0.28 + mtn[2] * 0.72,
        ];
    } else if dir.y >= blk_h.max(mtn_h) {
        let c1 = 0.5 + 0.5 * (dir.x * 4.4 + dir.z * 3.1 + ts * 0.18).sin();
        let c2 = 0.5 + 0.5 * (dir.x * 9.2 - dir.z * 7.6 - ts * 0.27).cos();
        let cloud = (c1 * 0.65 + c2 * 0.35).clamp(0.0, 1.0);
        let sun_rim = (0.35 + 0.65 * s_dot.powi(4)) * 0.55;
        let ck = cloud
            * fast_exp_neg(dir.y * if weather > 0 { 1.55 } else { 2.25 })
            * if weather > 0 { 1.45 } else { 1.0 };
        let c_rgb = match weather {
            0 => [
                0.05 * (1.0 - sun_rim) + 0.38 * sun_rim,
                0.17 * (1.0 - sun_rim) + 0.26 * sun_rim,
                0.29 * (1.0 - sun_rim) + 0.18 * sun_rim,
            ],
            1 => [
                0.04 * (1.0 - cloud) + 0.10 * cloud,
                0.11 * (1.0 - cloud) + 0.24 * cloud,
                0.20 * (1.0 - cloud) + 0.36 * cloud,
            ],
            _ => [
                0.05 * (1.0 - cloud) + 0.24 * cloud,
                0.05 * (1.0 - cloud) + 0.14 * cloud,
                0.14 * (1.0 - cloud) + 0.42 * cloud,
            ],
        };
        sky[0] += c_rgb[0] * ck;
        sky[1] += c_rgb[1] * ck;
        sky[2] += c_rgb[2] * ck;
        if weather == 2 {
            let l_pulse = navier_storm_lightning_pulse_cpu(ts);
            let bolt_x = dir.x - 0.28 * (ts * 0.63).sin() + 0.045 * (dir.y * 38.0 + ts * 9.0).sin();
            let bolt_line = if dir.z >= 0.0 {
                (-bolt_x.abs() * 62.0).exp() * (1.0 - (dir.y - 0.26).abs() * 4.2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let lk = l_pulse * (0.42 + 2.45 * bolt_line);
            sky[0] += 0.85 * lk;
            sky[1] += 1.35 * lk;
            sky[2] += 2.25 * lk;
        }
    } else {
        let sea_rip = 0.5 + 0.5 * (az * 28.0 + dir.y * 90.0 + ts * 2.4).sin();
        let sea = [0.02 + 0.10 * sea_rip, 0.12 + 0.24 * sea_rip, 0.24 + 0.34 * sea_rip];
        sky = [
            sky[0] * 0.35 + sea[0] * 0.65,
            sky[1] * 0.35 + sea[1] * 0.65,
            sky[2] * 0.35 + sea[2] * 0.65,
        ];
    }
    sky
}

#[allow(dead_code)]
fn eval_navier_sky_scenery_cpu(
    dir: Vec3,
    sun_dir: Vec3,
    sky_z: [f32; 3],
    acc: [f32; 3],
    ts: f32,
) -> [f32; 3] {
    eval_navier_sky_scenery_weather_cpu(dir, sun_dir, sky_z, acc, ts, 0)
}

#[allow(clippy::too_many_arguments)]
pub fn shade_navier_hydro_water_cpu(
    hp: Vec3,
    n_sdf: Vec3,
    rd: Vec3,
    sun_dir: Vec3,
    sky_z: [f32; 3],
    acc: [f32; 3],
    shd: f32,
    ao: f32,
    ts: f32,
) -> [f32; 3] {
    let reflect_v = |i: Vec3, n: Vec3| -> Vec3 { i - n * (2.0 * i.dot(n)) };
    let is_waterfall = n_sdf.y.abs() < 0.72 || (hp.z > 37.15 && hp.y > -2.85 && hp.y < 19.65);
    let light_k = (0.58 + 0.42 * shd) * ao.clamp(0.45, 1.0);
    if is_waterfall {
        let v_flow = hp.y * 1.95 + ts * 10.5;
        let ribbon1 = 0.5 + 0.5 * (hp.x * 2.85 + (v_flow * 0.65).sin() * 0.75).sin();
        let ribbon2 = 0.5 + 0.5 * (hp.x * 6.40 - v_flow * 1.35).cos();
        let streak = (ribbon1 * 0.58 + ribbon2 * 0.42).clamp(0.0, 1.0);
        let lip_crest = ((hp.y - 16.6) * 0.38).clamp(0.0, 1.0);
        let plunge_boil =
            ((0.8 - hp.y) * 0.42).clamp(0.0, 1.0) * (0.65 + 0.35 * (hp.x * 4.8 - ts * 8.2).sin());
        let foam_w = (0.36 + streak.powf(1.35) * 0.56 + lip_crest * 0.48 + plunge_boil * 0.54).clamp(0.0, 1.0);
        let n_fall = (n_sdf + Vec3::new((hp.x * 5.2 + v_flow).sin() * 0.24, 0.16, -0.25))
            .normalized_or(Vec3::UP);
        let fres_f = 0.12 + 0.80 * (1.0 - n_fall.dot(-rd).clamp(0.0, 1.0)).powi(3);
        let sky_bounce = eval_navier_sky_scenery_cpu(reflect_v(rd, n_fall), sun_dir, sky_z, acc, ts);
        return [
            ((0.16 + (0.96 - 0.16) * foam_w) + sky_bounce[0] * fres_f * 0.35) * light_k,
            ((0.68 + (1.52 - 0.68) * foam_w) + sky_bounce[1] * fres_f * 0.35) * light_k,
            ((0.96 + (1.78 - 0.96) * foam_w) + sky_bounce[2] * fres_f * 0.35) * light_k,
        ];
    }

    let p1 = hp.x * 0.22 + hp.z * 1.35 + ts * 3.40;
    let p2 = hp.x * 1.18 - hp.z * 0.82 - ts * 4.25;
    let p3 = -hp.x * 2.65 + hp.z * 2.15 + ts * 6.10;
    let plunge_dist = (hp.x * 0.65).hypot(hp.z - 36.8);
    let plunge_ring = (-plunge_dist * 0.11).exp() * (plunge_dist * 2.3 - ts * 7.5).sin();

    let dh_dx = 0.048 * p1.cos() * 0.22 + 0.036 * p2.cos() * 1.18 - 0.018 * p3.cos() * 2.65;
    let dh_dz = 0.048 * p1.cos() * 1.35 - 0.036 * p2.cos() * 0.82 + 0.018 * p3.cos() * 2.15
        + plunge_ring * 0.12;
    let n_water = Vec3::new(-dh_dx * 2.35, 1.0, -dh_dz * 2.35).normalized_or(Vec3::UP);

    let ndv = n_water.dot(-rd).clamp(0.0, 1.0);
    let fres = (0.04 + 0.92 * (1.0 - ndv).powi(4)).clamp(0.04, 0.96);
    let mut refl_dir = reflect_v(rd, n_water);
    refl_dir.y = refl_dir.y.max(0.018);
    refl_dir = refl_dir.normalized_or(Vec3::UP);
    let mut refl_col = eval_navier_sky_scenery_cpu(refl_dir, sun_dir, sky_z, acc, ts);

    let canyon_prox =
        ((hp.x.abs() - 4.5) * 0.11).clamp(0.0, 1.0) * ((38.0 - hp.z.abs()) * 0.05).clamp(0.0, 1.0);
    let win_shimmer = 0.5 + 0.5 * (hp.z * 2.1 + dh_dz * 14.0 + ts * 1.8).sin();
    let cp_k = canyon_prox * 0.42;
    refl_col[0] += (0.42 * (1.0 - win_shimmer) + 0.08 * win_shimmer) * cp_k;
    refl_col[1] += (0.26 * (1.0 - win_shimmer) + 0.36 * win_shimmer) * cp_k;
    refl_col[2] += (0.08 * (1.0 - win_shimmer) + 0.48 * win_shimmer) * cp_k;

    let d_gorge_wall = (hp.x.abs() - 13.8).abs();
    let d_bridge_pier = (hp.z.abs() - 14.0).abs().min((hp.z + 40.5).abs());
    let d_harbor_pier = if hp.z < -41.0 {
        (hp.x.abs() - 11.2).abs()
    } else {
        99.0
    };
    let shore_d = d_gorge_wall.min(d_bridge_pier).min(d_harbor_pier);
    let shore_lap = ((2.35 - shore_d) * 0.52).clamp(0.0, 1.0)
        * (0.55 + 0.45 * (shore_d * 4.6 - ts * 4.8 + hp.z * 0.9).sin());
    let crest_cap = (0.5 + 0.28 * p1.sin() + 0.24 * p2.sin() + plunge_ring.abs() * 0.45)
        .clamp(0.0, 1.0)
        .powi(4);
    let plunge_foam = (-plunge_dist * 0.14).exp() * (0.55 + 0.45 * (plunge_dist * 3.1 - ts * 8.0).sin());
    let foam = (shore_lap * 0.85 + crest_cap * 0.42 + plunge_foam * 0.82).clamp(0.0, 1.0);

    let shallow_t = ((2.8 - shore_d) * 0.35 + (-plunge_dist * 0.09).exp() * 0.55).clamp(0.0, 1.0);
    let water_body = [
        0.012 + (0.032 - 0.012) * shallow_t,
        0.105 + (0.395 - 0.105) * shallow_t,
        0.235 + (0.485 - 0.235) * shallow_t,
    ];
    let sun_glint = refl_dir.dot(sun_dir).max(0.0).powi(96) * shd;
    let refl_k = 0.72 + 0.28 * shd;
    let mut out = [0.0f32; 3];
    let foam_base = [0.84 * light_k, 1.24 * light_k, 1.42 * light_k];
    let glint_rgb = [2.35 * sun_glint, 1.95 * sun_glint, 1.42 * sun_glint];
    for c in 0..3 {
        let bw = (water_body[c] * light_k) * (1.0 - fres) + (refl_col[c] * refl_k) * fres;
        out[c] = bw * (1.0 - foam) + foam_base[c] * foam + glint_rgb[c];
    }
    out
}

fn select_world_pbr_layer_cpu(biome: ArenaBiome, hit_mat: u16, hp: Vec3, n: Vec3) -> (u8, f32) {
    if hit_mat == MAT_CSG_SCORCH {
        return (PBR_CSG_REALITY_BLEED, 0.44);
    }
    if hit_mat == MAT_CSG_BUILD {
        return (PBR_ESCHER_LIMESTONE, 0.42);
    }
    if hit_mat == MAT_JUMPPAD {
        return (PBR_SINGULARITY_HORIZON, 0.35);
    }
    if hit_mat == MAT_GRAPPLE_RING {
        return (PBR_IRIDESCENT_CHROME, 0.45);
    }
    if hit_mat == MAT_PHANTOM_BRIDGE {
        return (PBR_CHRONO_CRYSTAL, 0.46);
    }
    if hit_mat == MAT_LAVA_HAZARD {
        if biome == ArenaBiome::NavierFallsCity {
            return (PBR_CHRONO_CRYSTAL, 0.38);
        }
        if biome == ArenaBiome::EventInfinityAbyss {
            return (PBR_SINGULARITY_HORIZON, 0.34);
        }
        return (PBR_BIOLUM_SINEW, 0.32);
    }

    let is_floor = n.y.abs() > 0.62;
    match biome {
        ArenaBiome::CyberColosseum => {
            if is_floor {
                let l = if (hp.x * 0.125 + hp.z * 0.125).rem_euclid(1.0) < 0.25 {
                    PBR_STAIR_OBSIDIAN
                } else {
                    PBR_CONCRETE_FORMWORK
                };
                (l, 0.25)
            } else if hp.y > 4.00 && hp.y < 6.6667 && (hp.x * 0.25 + hp.z * 0.25).rem_euclid(1.0) < 0.50 {
                (PBR_SENTIENT_OCULAR, 0.25)
            } else if hp.y < 1.3333 {
                (PBR_HAZARD_STEEL, 0.25)
            } else {
                (PBR_ESCHER_LIMESTONE, 0.25)
            }
        }
        ArenaBiome::MoltenForgeVault => {
            if is_floor {
                let l = if hp.y > 2.5 {
                    PBR_TITAN_GEODESIC_STEEL
                } else {
                    PBR_OSSUARY_BONE
                };
                (l, 0.30)
            } else if (hp.y * 0.25).rem_euclid(1.0) < 0.3333 {
                (PBR_TRUSS_GRATING, 0.25)
            } else {
                (PBR_REBAR_SPALL, 0.25)
            }
        }
        ArenaBiome::InfiniteDysonTrenches => {
            if is_floor {
                (PBR_LEY_BASALT, 0.30)
            } else if hp.y > 3.5 && (hp.z * 0.125).rem_euclid(1.0) < 0.35 {
                (PBR_IRIDESCENT_CHROME, 0.25)
            } else {
                (PBR_CONCRETE_FORMWORK, 0.25)
            }
        }
        ArenaBiome::NavierFallsCity => {
            if hp.y < -3.65 {
                if is_floor {
                    return if hp.x.abs() < 5.0 && hp.z.abs() < 4.5 {
                        (5, 0.30)
                    } else {
                        (8, 0.30)
                    };
                }
                let fz = (hp.z * 0.25 + hp.y * 0.18).rem_euclid(1.0);
                return if fz < 0.24 { (11, 0.30) } else { (3, 0.30) };
            }
            if is_floor {
                if hp.y > 25.2 {
                    let heli_rim = (hp.x * 0.25).rem_euclid(1.0) < 0.18
                        || (hp.z * 0.25).rem_euclid(1.0) < 0.18;
                    (if heli_rim { PBR_HAZARD_STEEL } else { PBR_TITAN_GEODESIC_STEEL }, 0.26)
                } else if hp.y > 18.2 {
                    let ley = hp.x.abs() < 18.0 || ((hp.x + hp.z) * 0.16).rem_euclid(1.0) < 0.22;
                    (if ley { PBR_LEY_BASALT } else { PBR_ESCHER_LIMESTONE }, 0.26)
                } else if hp.y > 4.2 {
                    let l = if hp.y > 10.5 {
                        PBR_ESCHER_LIMESTONE
                    } else {
                        PBR_TITAN_GEODESIC_STEEL
                    };
                    (l, 0.26)
                } else if (hp.z * 0.10).rem_euclid(1.0) < 0.16 || hp.x.abs() < 5.4 {
                    (PBR_LEY_BASALT, 0.26)
                } else {
                    (PBR_STAIR_OBSIDIAN, 0.26)
                }
            } else if hp.y < 0.35 {
                (PBR_CONCRETE_FORMWORK, 0.30)
            } else if hp.y < 1.45 {
                (PBR_HAZARD_STEEL, 0.28)
            } else if hp.y > 4.4
                && (hp.y * 0.3125).rem_euclid(1.0) > 0.38
                && ((hp.x + hp.z) * 0.32).rem_euclid(1.0) > 0.32
            {
                let band_sel = (hp.y * 0.15625 + (hp.x - hp.z) * 0.04).rem_euclid(1.0);
                let l = if band_sel > 0.64 {
                    PBR_IRIDESCENT_CHROME
                } else if band_sel > 0.28 {
                    PBR_SENTIENT_OCULAR
                } else {
                    PBR_LEY_BASALT
                };
                (l, 0.30)
            } else if hp.y > 11.4 || ((hp.x + hp.z) * 0.125).rem_euclid(1.0) < 0.22 {
                (PBR_ESCHER_LIMESTONE, 0.25)
            } else {
                (PBR_CONCRETE_FORMWORK, 0.25)
            }
        }
        ArenaBiome::EventInfinityAbyss => {
            if is_floor {
                if hp.y > 22.0 {
                    (PBR_STAIR_OBSIDIAN, 0.28)
                } else if ((hp.x + hp.z) * 0.20).rem_euclid(1.0) < 0.24 {
                    (PBR_CSG_REALITY_BLEED, 0.28)
                } else {
                    (PBR_LEY_BASALT, 0.28)
                }
            } else if (hp.y * 0.22 + (hp.x - hp.z) * 0.08).rem_euclid(1.0) < 0.22 {
                (PBR_CSG_REALITY_BLEED, 0.30)
            } else if hp.x.abs() < 19.5 && hp.z.abs() < 19.5 && hp.y > 2.2 {
                (PBR_IRIDESCENT_CHROME, 0.26)
            } else {
                (PBR_CONCRETE_FORMWORK, 0.26)
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_pbr_triangle_cpu(
    wp: [Vec3; 3],
    wn: [Vec3; 3],
    wt: [Vec3; 3],
    uv: [[f32; 2]; 3],
    tan_sign: f32,
    pbr_layer: u8,
    tint_hue: f32,
    is_vm: bool,
    eye: Vec3,
    fwd: Vec3,
    right: Vec3,
    up: Vec3,
    eff_zoom: f32,
    aspect: f32,
    z_near: f32,
    z_far: f32,
    sun_dir: Vec3,
    time_sec: f32,
    acc: [f32; 3],
    atlas: &PbrAtlasCpu,
    width: usize,
    height: usize,
    zbuf: &mut [f32],
    mesh_gbuf: &mut [[f32; 4]],
) {
    let w_f = width as f32;
    let h_f = height as f32;
    let mut cz = [0.0f32; 3];
    let mut sx = [0.0f32; 3];
    let mut sy = [0.0f32; 3];
    for k in 0..3 {
        let rel = wp[k] - eye;
        cz[k] = rel.dot(fwd);
        if cz[k] <= z_near || cz[k] > z_far {
            return;
        }
        let ndc_x = (rel.dot(right) / cz[k]) * (eff_zoom / aspect);
        let ndc_y = (rel.dot(up) / cz[k]) * eff_zoom;
        sx[k] = (ndc_x * 0.5 + 0.5) * w_f;
        sy[k] = (-ndc_y * 0.5 + 0.5) * h_f;
    }

    let min_x = sx[0].min(sx[1]).min(sx[2]).floor().max(0.0) as i32;
    let max_x = sx[0].max(sx[1]).max(sx[2]).ceil().min(w_f - 1.0) as i32;
    let min_y = sy[0].min(sy[1]).min(sy[2]).floor().max(0.0) as i32;
    let max_y = sy[0].max(sy[1]).max(sy[2]).ceil().min(h_f - 1.0) as i32;
    if min_x > max_x || min_y > max_y {
        return;
    }

    let area = (sx[1] - sx[0]) * (sy[2] - sy[0]) - (sy[1] - sy[0]) * (sx[2] - sx[0]);
    if area.abs() < 1e-4 {
        return;
    }
    let inv_area = 1.0 / area;
    let inv_cz = [1.0 / cz[0], 1.0 / cz[1], 1.0 / cz[2]];

    for py in min_y..=max_y {
        let fy = (py as f32) + 0.5;
        for px in min_x..=max_x {
            let fx = (px as f32) + 0.5;
            let w0 = ((sx[1] - fx) * (sy[2] - fy) - (sy[1] - fy) * (sx[2] - fx)) * inv_area;
            let w1 = ((sx[2] - fx) * (sy[0] - fy) - (sy[2] - fy) * (sx[0] - fx)) * inv_area;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                continue;
            }
            let inv_z = w0 * inv_cz[0] + w1 * inv_cz[1] + w2 * inv_cz[2];
            let pix_cz = 1.0 / inv_z.max(1e-6);
            let pidx = (py as usize) * width + (px as usize);
            if pix_cz >= zbuf[pidx] {
                continue;
            }
            zbuf[pidx] = pix_cz;

            let b0 = w0 * inv_cz[0] * pix_cz;
            let b1 = w1 * inv_cz[1] * pix_cz;
            let b2 = w2 * inv_cz[2] * pix_cz;

            let world_pos = wp[0] * b0 + wp[1] * b1 + wp[2] * b2;
            let mut n_geom = (wn[0] * b0 + wn[1] * b1 + wn[2] * b2).normalized();
            let t_raw = wt[0] * b0 + wt[1] * b1 + wt[2] * b2;

            let to_p = world_pos - eye;
            let mesh_t = to_p.len();
            let rd = to_p * (1.0 / mesh_t.max(1e-4));
            if !is_vm && n_geom.dot(rd) > 0.0 {
                n_geom = -n_geom;
            }
            let t_geom = (t_raw - n_geom * n_geom.dot(t_raw)).normalized_or(right);
            let b_geom = n_geom.cross(t_geom) * tan_sign;

            let mut u_tex = uv[0][0] * b0 + uv[1][0] * b1 + uv[2][0] * b2;
            let mut v_tex = uv[0][1] * b0 + uv[1][1] * b1 + uv[2][1] * b2;
            if pbr_layer == PBR_SENTIENT_OCULAR && !is_vm {
                u_tex += (-rd).dot(t_geom) * 0.065;
                v_tex += (-rd).dot(b_geom) * 0.065;
            }

            let lod = if is_vm {
                0.0
            } else {
                ((mesh_t * 0.14).log2()).clamp(0.0, 5.0)
            };
            let mut samp = atlas.sample_layer_lod(pbr_layer, u_tex, v_tex, lod);
            if !is_vm && tint_hue > 0.88 {
                samp.albedo = [
                    samp.albedo[0] * 0.45 + 0.55,
                    samp.albedo[1] * 0.45 + 0.16,
                    samp.albedo[2] * 0.45 + 0.14,
                ];
                samp.emissive_mask = samp.emissive_mask.max(0.45);
            }

            let n_world = (t_geom * samp.tangent_normal.x
                + b_geom * samp.tangent_normal.y
                + n_geom * samp.tangent_normal.z)
                .normalized_or(n_geom);

            let mut hdr_m = shade_turyn_pbr_cpu(
                pbr_layer,
                &samp,
                n_world,
                -rd,
                sun_dir,
                1.0,
                1.0,
                time_sec,
                world_pos,
                acc,
            );
            if !is_vm {
                let fres_rim = (1.0 - n_world.dot(-rd).abs().clamp(0.0, 1.0)).powf(2.6);
                let rim_tint = if pbr_layer == PBR_OSSUARY_BONE {
                    [0.55f32, 0.46, 0.34]
                } else if pbr_layer == PBR_BIOLUM_SINEW {
                    [0.28f32, 0.85, 0.96]
                } else if pbr_layer == PBR_IRIDESCENT_CHROME || pbr_layer == PBR_SINGULARITY_HORIZON {
                    [0.68f32, 0.42, 0.96]
                } else {
                    [acc[0] * 0.34 + 0.22, acc[1] * 0.34 + 0.30, acc[2] * 0.34 + 0.38]
                };
                let rg = fres_rim * (1.10 - samp.roughness * 0.45);
                hdr_m[0] += rim_tint[0] * rg;
                hdr_m[1] += rim_tint[1] * rg;
                hdr_m[2] += rim_tint[2] * rg;
                if pbr_layer == PBR_OSSUARY_BONE || pbr_layer == PBR_BIOLUM_SINEW {
                    let wrap_sss = ((n_world.dot(sun_dir) + 0.55) / 1.55).clamp(0.0, 1.0);
                    let sss_col = if pbr_layer == PBR_OSSUARY_BONE {
                        [0.22f32, 0.16, 0.10]
                    } else {
                        [0.32f32, 0.08, 0.18]
                    };
                    hdr_m[0] += samp.albedo[0] * sss_col[0] * (wrap_sss * 0.85);
                    hdr_m[1] += samp.albedo[1] * sss_col[1] * (wrap_sss * 0.85);
                    hdr_m[2] += samp.albedo[2] * sss_col[2] * (wrap_sss * 0.85);
                }
            }
            if is_vm {
                let vm_key = (-fwd * 0.52 - right * 0.34 + up * 0.78).normalized();
                let vm_rim = (fwd * 0.35 + right * 0.65 + up * 0.67).normalized();
                let k_ndl = n_world.dot(vm_key).max(0.0);
                let r_ndl = (1.0 - n_world.dot(-rd).abs().clamp(0.0, 1.0)).powf(2.4)
                    * n_world.dot(vm_rim).max(0.25);
                let r_gain = r_ndl * (1.15 - samp.roughness * 0.55);
                hdr_m[0] += samp.albedo[0] * (0.34 * k_ndl) + (acc[0] * 0.28 + 0.18) * r_gain;
                hdr_m[1] += samp.albedo[1] * (0.34 * k_ndl) + (acc[1] * 0.28 + 0.22) * r_gain;
                hdr_m[2] += samp.albedo[2] * (0.34 * k_ndl) + (acc[2] * 0.28 + 0.28) * r_gain;
            }
            mesh_gbuf[pidx] = [hdr_m[0], hdr_m[1], hdr_m[2], if is_vm { 0.04 } else { mesh_t }];
        }
    }
}

pub fn render_game_frame_cpu_rgb(
    world: &SdfCsgWorld,
    player: &PlayerState,
    cfg: &BoomerMoveConfig,
    time_sec: f32,
    glyph_mode: bool,
    width: usize,
    height: usize,
) -> Vec<u8> {
    let meshes = MeshWorld::new_for_biome(world.biome);
    render_game_frame_hybrid_cpu_rgb(
        world, &meshes, player, cfg, time_sec, glyph_mode, width, height,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_game_frame_hybrid_cpu_rgb(
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    player: &PlayerState,
    cfg: &BoomerMoveConfig,
    time_sec: f32,
    glyph_mode: bool,
    width: usize,
    height: usize,
) -> Vec<u8> {
    render_game_frame_combat_cpu_rgb(
        world,
        meshes,
        &[],
        &HudCombatSummary::default(),
        player,
        cfg,
        time_sec,
        glyph_mode,
        width,
        height,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_game_frame_combat_cpu_rgb(
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    dynamic_instances: &[MeshInstance],
    combat_hud: &HudCombatSummary,
    player: &PlayerState,
    cfg: &BoomerMoveConfig,
    time_sec: f32,
    glyph_mode: bool,
    width: usize,
    height: usize,
) -> Vec<u8> {
    render_game_frame_combat_cpu_rgb_with_menu(
        world,
        meshes,
        dynamic_instances,
        combat_hud,
        None,
        player,
        cfg,
        time_sec,
        glyph_mode,
        width,
        height,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_game_frame_combat_cpu_rgb_with_menu(
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    dynamic_instances: &[MeshInstance],
    combat_hud: &HudCombatSummary,
    menu_grid: Option<&MenuGridBuffer>,
    player: &PlayerState,
    cfg: &BoomerMoveConfig,
    time_sec: f32,
    glyph_mode: bool,
    width: usize,
    height: usize,
) -> Vec<u8> {
    let cb = GpuGameUniforms::build_with_combat(
        world,
        meshes,
        player,
        cfg,
        combat_hud,
        1.0,
        time_sec,
        144.0,
        glyph_mode,
        true,
        true,
        width as u32,
        height as u32,
    );
    let atlas = shared_cpu_pbr_atlas();
    let w_f = width as f32;
    let h_f = height as f32;
    let aspect = (w_f / h_f).max(0.1);
    let eye = Vec3::new(cb.header[1][0], cb.header[1][1], cb.header[1][2]);
    let zoom = cb.header[1][3];
    let fwd = Vec3::new(cb.header[2][0], cb.header[2][1], cb.header[2][2]);
    let right = Vec3::new(cb.header[3][0], cb.header[3][1], cb.header[3][2]);
    let up = Vec3::new(cb.header[4][0], cb.header[4][1], cb.header[4][2]);
    let (_prim, acc, sky_z) = world.biome.palette_hdr();
    let sun_dir = Vec3::new(0.48, 0.76, -0.42).normalized();
    let wpn_id = combat_hud.weapon as u8;

    let mut mesh_gbuf = vec![[0.0f32, 0.0, 0.0, 1.0e6]; width * height];
    let mut zbuf_world = vec![f32::MAX; width * height];

    // Software Pass 0A: World `.OBJ` Props + Articulated Enemy AI, Projectiles & Pickups
    for inst in meshes.instances.iter().chain(meshes.interactive_colliders.iter()).chain(dynamic_instances.iter()) {
        let mesh = match meshes.templates.get(inst.mesh_idx) {
            Some(m) => m,
            None => continue,
        };
        let uv_s = inst.scale.sqrt().clamp(0.6, 2.5);
        for tri in &mesh.tris {
            let wp = [
                inst.local_to_world_point(tri.p0),
                inst.local_to_world_point(tri.p1),
                inst.local_to_world_point(tri.p2),
            ];
            let wn = [
                inst.local_to_world_dir(tri.n0),
                inst.local_to_world_dir(tri.n1),
                inst.local_to_world_dir(tri.n2),
            ];
            let wt = [
                inst.local_to_world_dir(tri.t0),
                inst.local_to_world_dir(tri.t1),
                inst.local_to_world_dir(tri.t2),
            ];
            let uvs = [
                [tri.uv0[0] * uv_s, tri.uv0[1] * uv_s],
                [tri.uv1[0] * uv_s, tri.uv1[1] * uv_s],
                [tri.uv2[0] * uv_s, tri.uv2[1] * uv_s],
            ];
            rasterize_pbr_triangle_cpu(
                wp,
                wn,
                wt,
                uvs,
                tri.tan_sign,
                tri.pbr_layer,
                inst.tint_hue,
                false,
                eye,
                fwd,
                right,
                up,
                zoom,
                aspect,
                0.16,
                210.0,
                sun_dir,
                time_sec,
                acc,
                atlas,
                width,
                height,
                &mut zbuf_world,
                &mut mesh_gbuf,
            );
        }
    }

    // Software Pass 0B: Foreground Dual-Hand `.OBJ` Weapon + Somatic Spellhand Viewmodels!
    if let Some(vm_pose) = cb.extract_viewmodel_pose() {
        let mut zbuf_vm = vec![f32::MAX; width * height];
        let mut vm_tris: Vec<TransformedViewmodelTri> = Vec::with_capacity(640);
        shared_viewmodel_library().collect_posed_triangles(&vm_pose, &mut vm_tris);
        for vt in &vm_tris {
            rasterize_pbr_triangle_cpu(
                vt.wp,
                vt.wn,
                vt.wt,
                vt.uv,
                vt.tan_sign,
                vt.pbr_layer,
                vt.tint_hue,
                true,
                eye,
                fwd,
                right,
                up,
                1.22,
                aspect,
                0.035,
                2.45,
                sun_dir,
                time_sec,
                acc,
                atlas,
                width,
                height,
                &mut zbuf_vm,
                &mut mesh_gbuf,
            );
        }
    }

    // Software Pass 1: Hybrid 3D SDF + 256-CSG + Triplanar 16-Layer PBR + Depth-Merge
    let mut hdr_srgb = vec![[0.0f32; 3]; width * height];
    for y in 0..height {
        let v = 1.0 - 2.0 * (((y as f32) + 0.5) / h_f);
        for x in 0..width {
            let pidx = y * width + x;
            let u = (2.0 * (((x as f32) + 0.5) / w_f) - 1.0) * aspect;
            let rd = (fwd * zoom + right * u + up * v).normalized();

            let mg = mesh_gbuf[pidx];
            let mesh_t = mg[3];
            let mesh_hit = mesh_t < 60000.0;
            let is_vm_pixel = mesh_t < 0.075;
            let world_far_t = match world.biome {
                ArenaBiome::NavierFallsCity => 184.0f32,
                ArenaBiome::EventInfinityAbyss => 116.0f32,
                _ => 96.0f32,
            };
            let max_march_t = world_far_t.min(mesh_t);

            let portal_hit = if !is_vm_pixel && !world.active_portals.is_empty() {
                world.intersect_portal_aperture(Ray3::new(eye, rd), max_march_t)
            } else {
                None
            };
            let portal_t = portal_hit.map(|h| h.0).unwrap_or(1.0e6);

            let mut dist = 0.08f32;
            let mut hit = false;
            let mut ray_warped = false;
            let mut march_ro = eye;
            let mut march_rd = rd;
            let mut first_leg_t = 0.0f32;
            let mut march_limit = max_march_t.min(portal_t);
            let mut hit_mat = 1u16;
            let mut glow = 0.0f32;
            let mut portal_rim_add = [0.0f32; 3];
            let mut rift_only = false;
            let cpu_ray_pack = if !is_vm_pixel && march_limit > 0.08 {
                world.build_ray_csg_pack16(eye, rd, march_limit)
            } else {
                crate::sdf_csg_world::RayCsgPack16::default()
            };

            for _ in 0..112 {
                if dist >= march_limit {
                    if !ray_warped && portal_t < max_march_t && dist >= portal_t - 0.02 {
                        if let Some((tp, nx, ny, maybe_w, cm)) = portal_hit {
                            let edge_d = nx.abs().max(ny.abs());
                            let swirl =
                                0.5 + 0.5 * (ny.atan2(nx) * 5.0 - time_sec * 4.5 + edge_d * 8.0).sin();
                            let p_col = cpu_portal_palette(cm, swirl);
                            if let Some(w_ray) = maybe_w {
                                ray_warped = true;
                                first_leg_t = tp;
                                march_ro = w_ray.origin;
                                march_rd = w_ray.dir;
                                dist = 0.06;
                                march_limit = (world_far_t - first_leg_t).max(16.0);
                                let rim_f = ((edge_d - 0.74) * 5.2).clamp(0.0, 1.0);
                                let k = rim_f * rim_f * 1.45 + 0.08;
                                portal_rim_add = [p_col[0] * k, p_col[1] * k, p_col[2] * k];
                                continue;
                            } else {
                                rift_only = true;
                                first_leg_t = tp;
                                let r_rad = nx.hypot(ny);
                                let vortex = 0.5
                                    + 0.5
                                        * (r_rad * 14.0 - time_sec * 5.5 + ny.atan2(nx) * 4.0).sin();
                                let k =
                                    0.65 + 1.15 * vortex + ((edge_d - 0.78) * 5.0).clamp(0.0, 1.0) * 1.3;
                                portal_rim_add = [p_col[0] * k, p_col[1] * k, p_col[2] * k];
                            }
                        }
                    }
                    break;
                }
                let mp = march_ro + march_rd * dist;
                if world.biome == ArenaBiome::NavierFallsCity && mp.y > 41.5 && march_rd.y > 0.01 {
                    break;
                }
                let (d, mat) = if ray_warped {
                    world.eval_sdf_with_mat(mp)
                } else {
                    world.eval_sdf_with_mat_ray_pack16(mp, dist, &cpu_ray_pack)
                };
                if mat == MAT_JUMPPAD || mat == MAT_LAVA_HAZARD {
                    glow = (glow + fast_exp_neg(d.abs() * 7.5) * 0.0045).min(0.09);
                }
                if d < 0.010 {
                    if ray_warped || dist < mesh_t {
                        hit = true;
                        hit_mat = mat;
                    }
                    break;
                }
                dist += d * 0.96;
            }

            let sun_dot = march_rd.dot(sun_dir).max(0.0);
            let sun_p = sun_dot.powi(24);
            let mut sky_col = [
                sky_z[0] + acc[0] * 0.14 * fast_exp_neg(march_rd.y.abs() * 5.0) + 1.4 * sun_p,
                sky_z[1] + acc[1] * 0.14 * fast_exp_neg(march_rd.y.abs() * 5.0) + 1.1 * sun_p,
                sky_z[2] + acc[2] * 0.14 * fast_exp_neg(march_rd.y.abs() * 5.0) + 0.8 * sun_p,
            ];
            let cpu_weather = combat_hud.weather_mode & 3;
            if world.biome == ArenaBiome::NavierFallsCity {
                sky_col = eval_navier_sky_scenery_weather_cpu(
                    march_rd, sun_dir, sky_z, acc, time_sec, cpu_weather,
                );
            } else if world.biome == ArenaBiome::InfiniteDysonTrenches && march_rd.y > 0.04 {
                let denom = march_rd.y.max(0.14);
                let rib_u = ((march_rd.x / denom * 1.4).rem_euclid(1.0) - 0.5).abs();
                let rib_v = ((march_rd.z / denom * 1.4).rem_euclid(1.0) - 0.5).abs();
                let rib = if rib_u.max(rib_v) >= 0.45 {
                    fast_exp_neg(march_rd.y * 1.6)
                } else {
                    0.0
                };
                let aurora = (0.5 + 0.5 * (march_rd.x * 5.2 - march_rd.z * 3.8 + time_sec * 0.35).sin())
                    * fast_exp_neg(march_rd.y * 2.1);
                sky_col[0] += 0.05 * aurora + 0.12 * rib * 0.45;
                sky_col[1] += 0.22 * aurora + 0.34 * rib * 0.45;
                sky_col[2] += 0.30 * aurora + 0.42 * rib * 0.45;
            }

            let mut hdr = sky_col;
            let total_dist = first_leg_t + dist;
            let mut scene_t = if ray_warped { first_leg_t } else { world_far_t };
            let fog_k = if world.biome == ArenaBiome::MoltenForgeVault {
                0.018
            } else if world.biome == ArenaBiome::NavierFallsCity {
                0.0068
            } else {
                0.013
            };

            if !ray_warped && rift_only && first_leg_t > 0.05 {
                scene_t = first_leg_t;
                hdr = portal_rim_add;
            } else if hit {
                if !ray_warped {
                    scene_t = dist;
                }
                let hp = march_ro + march_rd * dist;
                let n_sdf = world.estimate_normal(hp);
                let sun_backface = n_sdf.dot(sun_dir) < -0.14 && hit_mat != MAT_LAVA_HAZARD;
                let mut shd = if sun_backface { 0.12f32 } else { 1.0f32 };
                if !sun_backface {
                    let mut st = 0.06f32;
                    let mut ph = 1.0e10f32;
                    for step_i in 0..8 {
                        let h_s = world.eval_sdf(hp + n_sdf * 0.03 + sun_dir * st);
                        if h_s < 0.0035 {
                            shd = 0.12;
                            break;
                        }
                        let y_c = if step_i == 0 { 0.0 } else { (h_s * h_s) / (2.0 * ph).max(1e-4) };
                        let d_chord = (h_s * h_s - y_c * y_c).max(0.0).sqrt();
                        let t_norm = (st * 0.25).clamp(0.0, 1.0);
                        let k_pen = 22.0 + (7.5 - 22.0) * t_norm;
                        shd = shd.min((k_pen * d_chord / (st - y_c).max(0.04)).clamp(0.12, 1.0));
                        ph = h_s;
                        st += h_s.clamp(0.10, 1.55);
                        if st > 12.5 {
                            break;
                        }
                    }
                }

                let mut occ = 0.0f32;
                let mut sca = 1.0f32;
                for ai in 1..=4 {
                    let ah = 0.08 * (ai as f32);
                    let ad = world.eval_sdf(hp + n_sdf * ah);
                    occ += (ah - ad).max(0.0) * sca;
                    sca *= 0.68;
                }
                let ao = (1.0 - 1.8 * occ).clamp(0.22, 1.0);

                let (pbr_layer, tex_scale) =
                    select_world_pbr_layer_cpu(world.biome, hit_mat, hp, n_sdf);
                let px_cone = (2.0 / (h_f * zoom).max(64.0)) * dist;
                let lod = ((px_cone * tex_scale * 256.0).max(1.0).log2()).clamp(0.0, 7.0);
                let tri_s = atlas.sample_triplanar_world(pbr_layer, hp, n_sdf, tex_scale, lod);
                let n_pbr = tri_s.tangent_normal;
                let mut lit = shade_turyn_pbr_cpu(
                    pbr_layer, &tri_s, n_pbr, -march_rd, sun_dir, shd, ao, time_sec, hp, acc,
                );
                if world.biome == ArenaBiome::NavierFallsCity && hit_mat == MAT_LAVA_HAZARD {
                    lit = shade_navier_hydro_water_cpu(
                        hp, n_sdf, march_rd, sun_dir, sky_z, acc, shd, ao, time_sec,
                    );
                } else if world.biome == ArenaBiome::EventInfinityAbyss && hit_mat == MAT_LAVA_HAZARD {
                    let r_ab = hp.x.hypot(hp.z);
                    let ang_ab = hp.z.atan2(hp.x);
                    let swirl = 0.5 + 0.5 * (r_ab * 1.85 - time_sec * 5.2 + ang_ab * 4.0).sin();
                    let iri = 0.5 + 0.5 * (r_ab * 3.1 + time_sec * 3.6 - ang_ab * 3.0).cos();
                    let sw2 = swirl * swirl;
                    let iri3 = iri * iri * iri;
                    let sk = 0.72 + 0.28 * shd;
                    lit = [
                        (0.32 + (0.18 - 0.32) * sw2 + 1.55 * iri3) * sk,
                        (0.05 + (1.95 - 0.05) * sw2 + 0.25 * iri3) * sk,
                        (0.62 + (0.92 - 0.62) * sw2 + 1.15 * iri3) * sk,
                    ];
                }
                apply_fx_surface_decals_and_lights_cpu(
                    hp,
                    n_pbr,
                    tri_s.albedo,
                    &combat_hud.fx_row2,
                    true,
                    &mut lit,
                );

                if world.biome == ArenaBiome::NavierFallsCity && cpu_weather > 0 && hp.y > -3.5 {
                    if n_sdf.y > 0.68 && (pbr_layer == 7 || pbr_layer == 5) {
                        let refl_d = march_rd - n_pbr * (2.0 * march_rd.dot(n_pbr));
                        let wet_refl = eval_navier_sky_scenery_weather_cpu(
                            refl_d, sun_dir, sky_z, acc, time_sec, cpu_weather,
                        );
                        let fres_w = (0.08 + 0.55 * (1.0 - n_pbr.dot(-march_rd).clamp(0.0, 1.0)).powi(4))
                            * if cpu_weather == 2 { 0.62 } else { 0.46 };
                        for c in 0..3 {
                            lit[c] = lit[c] * (1.0 - fres_w) + wet_refl[c] * 1.15 * fres_w;
                        }
                    }
                    if cpu_weather == 2 {
                        let lp = navier_storm_lightning_pulse_cpu(time_sec)
                            * (0.28 + 0.32 * n_pbr.y.clamp(0.0, 1.0));
                        lit[0] += 0.32 * lp;
                        lit[1] += 0.52 * lp;
                        lit[2] += 0.95 * lp;
                    }
                }
                let fog_eff = fog_k
                    * if world.biome == ArenaBiome::NavierFallsCity && cpu_weather > 0 {
                        1.25
                    } else {
                        1.0
                    };
                let fog = fast_exp_neg(total_dist * fog_eff);
                for c in 0..3 {
                    hdr[c] = sky_col[c] * (1.0 - fog) + lit[c] * fog + portal_rim_add[c];
                }
                if world.biome == ArenaBiome::NavierFallsCity && cpu_weather > 0 && eye.y > -3.5 {
                    let az_r = rd.x.atan2(rd.z);
                    let rain_u = az_r * 46.0 + rd.y * 6.5;
                    let rain_col = rain_u.floor();
                    let col_hash = ((rain_col * 91.7 + 17.3).sin() * 43758.5453).rem_euclid(1.0);
                    let drop_v = (rd.y * 5.5 + time_sec * (4.6 + col_hash * 2.4) + col_hash * 11.0).rem_euclid(1.0);
                    let u_f = 0.5 - (rain_u.rem_euclid(1.0) - 0.5).abs();
                    let sx = ((u_f - 0.42) / 0.08).clamp(0.0, 1.0);
                    let sy = (drop_v / 0.18).clamp(0.0, 1.0) * (1.0 - ((drop_v - 0.18) / 0.34).clamp(0.0, 1.0));
                    let vis_d = ((scene_t - 2.2) * 0.08).clamp(0.0, 1.0);
                    let rg = sx * sy * vis_d * if cpu_weather == 2 { 0.26 } else { 0.17 };
                    hdr[0] += 0.38 * rg;
                    hdr[1] += 0.78 * rg;
                    hdr[2] += 1.05 * rg;
                }
            } else if ray_warped {
                hdr = [
                    sky_col[0] + portal_rim_add[0],
                    sky_col[1] + portal_rim_add[1],
                    sky_col[2] + portal_rim_add[2],
                ];
            } else if mesh_hit {
                scene_t = mesh_t;
                if is_vm_pixel {
                    let r_boost = 1.0 + player.weapon_recoil * 0.25;
                    hdr = [mg[0] * r_boost, mg[1] * r_boost, mg[2] * r_boost];
                } else {
                    let m_hp = eye + rd * mesh_t;
                    let mut m_shd = 1.0f32;
                    let mut st = 0.10f32;
                    for _ in 0..6 {
                        let h_s = world.eval_sdf(m_hp + sun_dir * st);
                        if h_s < 0.005 {
                            m_shd = 0.16;
                            break;
                        }
                        m_shd = m_shd.min((8.0 * h_s / st).clamp(0.16, 1.0));
                        st += h_s.clamp(0.10, 1.4);
                        if st > 12.0 {
                            break;
                        }
                    }
                    let fog = fast_exp_neg(mesh_t * fog_k);
                    let mut m_lit = [
                        mg[0] * (0.48 + 0.52 * m_shd),
                        mg[1] * (0.48 + 0.52 * m_shd),
                        mg[2] * (0.48 + 0.52 * m_shd),
                    ];
                    apply_fx_surface_decals_and_lights_cpu(
                        m_hp,
                        -rd,
                        [mg[0], mg[1], mg[2]],
                        &combat_hud.fx_row2,
                        false,
                        &mut m_lit,
                    );
                    for c in 0..3 {
                        hdr[c] = sky_col[c] * (1.0 - fog) + m_lit[c] * fog;
                    }
                }
            }

            if !is_vm_pixel {
                let gr = eval_volumetric_godrays_cpu(
                    eye, rd, sun_dir, scene_t, world.biome, cpu_weather, time_sec, x, y,
                );
                hdr[0] += acc[0] * glow + gr[0];
                hdr[1] += acc[1] * glow + gr[1];
                hdr[2] += acc[2] * glow + gr[2];
            }

            let editor_mode = combat_hud.editor.active;
            if !editor_mode {
                if !is_vm_pixel && cb.header[8][3] > 0.5 {
                    let ga = Vec3::new(cb.header[8][0], cb.header[8][1], cb.header[8][2]);
                    let gb = Vec3::new(cb.header[9][0], cb.header[9][1], cb.header[9][2]);
                    if cb.header[8][3] > 1.5 {
                        let ba = gb - ga;
                        let ortho = ba.cross(Vec3::new(0.0, 1.0, 0.15)).normalized_or(Vec3::UP);
                        let ortho2 = ba.cross(ortho).normalized_or(Vec3::new(1.0, 0.0, 0.0));
                        let mut b1 = 0.0f32;
                        let mut b2 = 0.0f32;
                        let mut prev1 = ga;
                        let mut prev2 = ga;
                        for seg in 1..=6 {
                            let hf = (seg as f32) / 6.0;
                            let env = (hf * std::f32::consts::PI).sin() * (0.14 + 0.08 * hf);
                            let ang = hf * 15.7 - time_sec * 14.0;
                            let hel = (ortho * ang.sin() + ortho2 * (ang.cos() * 0.55)) * env;
                            let base = ga + ba * hf;
                            let cur1 = base + hel;
                            let cur2 = base - hel;
                            b1 = b1.max(ray_segment_glow(eye, rd, scene_t, prev1, cur1, 0.016, 36.0));
                            b2 = b2.max(ray_segment_glow(eye, rd, scene_t, prev2, cur2, 0.014, 36.0));
                            prev1 = cur1;
                            prev2 = cur2;
                        }
                        hdr[0] += 0.22 * b1 * 0.92 + 2.35 * b2 * 0.88;
                        hdr[1] += 1.95 * b1 * 0.92 + 1.65 * b2 * 0.88;
                        hdr[2] += 2.45 * b1 * 0.92 + 0.32 * b2 * 0.88;
                    } else {
                        let bi = ray_segment_glow(eye, rd, scene_t, ga, gb, 0.035, 18.0);
                        hdr[0] += 0.25 * bi * 1.35;
                        hdr[1] += 1.55 * bi * 1.35;
                        hdr[2] += 1.95 * bi * 1.35;
                    }
                }
                if !is_vm_pixel && cb.header[10][3] > 0.01 {
                    let ra = Vec3::new(cb.header[10][0], cb.header[10][1], cb.header[10][2]);
                    let rb = Vec3::new(cb.header[11][0], cb.header[11][1], cb.header[11][2]);
                    let bi =
                        ray_segment_glow(eye, rd, scene_t, ra, rb, 0.028, 24.0) * cb.header[10][3];
                    let bcol = if wpn_id == 1 {
                        [2.2, 1.45, 0.35]
                    } else if wpn_id == 3 {
                        [2.45, 1.55, 0.18]
                    } else if wpn_id == 4 {
                        [0.28, 2.25, 2.15]
                    } else {
                        [1.95, 0.75, 2.25]
                    };
                    hdr[0] += bcol[0] * bi * 2.1;
                    hdr[1] += bcol[1] * bi * 2.1;
                    hdr[2] += bcol[2] * bi * 2.1;
                }
                // Software Parity for Milestone v1.4/v1.7 Volumetric GPU Sparks & Chain-Lightning Arc Nodes!
                let n_fx_p = ((combat_hud.fx_row2[0][0] + 0.5) as usize).min(64);
                if !is_vm_pixel && n_fx_p > 0 {
                    for pi in 0..n_fx_p {
                        let p0 = combat_hud.fx_row2[1 + pi * 2];
                        let p1 = combat_hud.fx_row2[2 + pi * 2];
                        let p_pos = Vec3::new(p0[0], p0[1], p0[2]);
                        let vbp = p_pos - eye;
                        let tp = vbp.dot(rd);
                        if tp > 0.12 && tp < scene_t {
                            let dp = (vbp - rd * tp).len();
                            let pr = p0[3].max(0.03);
                            if dp < pr * 3.2 {
                                let glow_p = fast_exp_neg((dp / pr) * 1.65) * p1[3].clamp(0.0, 1.5);
                                hdr[0] += p1[0] * glow_p * 0.85;
                                hdr[1] += p1[1] * glow_p * 0.85;
                                hdr[2] += p1[2] * glow_p * 0.85;
                            }
                        }
                    }
                }
                // Phase-Shifted Phantom Escher Sky-Bridge Shimmer when F3 Visor is OFF!
                if !is_vm_pixel && !glyph_mode && !world.visor_solid_bridges {
                    for ps in 1..=6 {
                        let pt_s = (ps as f32) * 4.2;
                        if pt_s >= scene_t {
                            break;
                        }
                        let d_ph = eval_phantom_escher_bridge(world.biome, eye + rd * pt_s);
                        if d_ph.abs() < 0.32 {
                            let ph_i = fast_exp_neg(d_ph.abs() * 11.0)
                                * (0.65 + 0.35 * (time_sec * 5.5 + pt_s).sin());
                            hdr[0] += 0.22 * ph_i * 0.16;
                            hdr[1] += 1.35 * ph_i * 0.16;
                            hdr[2] += 1.85 * ph_i * 0.16;
                        }
                    }
                }
                // Volumetric SUPERHOT Chrono-Shear 12.5m Time-Dilation Dome!
                if cb.header[5][3] > 0.5 {
                    let cc = Vec3::new(cb.header[5][0], cb.header[5][1], cb.header[5][2]);
                    let cr = cb.header[5][3];
                    let oc = eye - cc;
                    let b_c = oc.dot(rd);
                    let c_c = oc.len_sq() - cr * cr;
                    let disc_c = b_c * b_c - c_c;
                    if disc_c > 0.0 {
                        let sq_c = disc_c.sqrt();
                        let t_near = -b_c - sq_c;
                        let t_far = -b_c + sq_c;
                        let t_shell = if t_near > 0.08 { t_near } else { t_far };
                        if !is_vm_pixel && t_shell > 0.08 && t_shell < scene_t {
                            let sp_c = eye + rd * t_shell;
                            let sn_c = (sp_c - cc).normalized();
                            let fres_c = (1.0 - sn_c.dot(rd).abs().clamp(0.0, 1.0)).powf(2.6);
                            let hex_rip = 0.5
                                + 0.5
                                    * (sp_c.x * 3.4 + sp_c.y * 4.1 + sp_c.z * 3.4 - time_sec * 6.0)
                                        .sin();
                            let shell_k = fres_c * 0.52 + hex_rip * 0.11;
                            hdr[0] += 2.15 * shell_k;
                            hdr[1] += 0.32 * shell_k;
                            hdr[2] += 0.58 * shell_k;
                        }
                        if c_c < 0.0 {
                            hdr[0] = hdr[0] * 1.06 + 0.02;
                            hdr[1] *= 0.94;
                            hdr[2] = hdr[2] * 1.02 + 0.01;
                        }
                    }
                }
                if !is_vm_pixel && !world.active_grav_zones.is_empty() {
                    let inv_x = 1.0 / if rd.x.abs() < 1e-5 { 1e-5 } else { rd.x };
                    let inv_y = 1.0 / if rd.y.abs() < 1e-5 { 1e-5 } else { rd.y };
                    let inv_z = 1.0 / if rd.z.abs() < 1e-5 { 1e-5 } else { rd.z };
                    for gz in &world.active_grav_zones {
                        let t0x = (gz.center.x - gz.half_ext.x - eye.x) * inv_x;
                        let t1x = (gz.center.x + gz.half_ext.x - eye.x) * inv_x;
                        let t0y = (gz.center.y - gz.half_ext.y - eye.y) * inv_y;
                        let t1y = (gz.center.y + gz.half_ext.y - eye.y) * inv_y;
                        let t0z = (gz.center.z - gz.half_ext.z - eye.z) * inv_z;
                        let t1z = (gz.center.z + gz.half_ext.z - eye.z) * inv_z;
                        let t_en = t0x.min(t1x).max(t0y.min(t1y)).max(t0z.min(t1z)).max(0.10);
                        let t_ex = t0x.max(t1x).min(t0y.max(t1y)).min(t0z.max(t1z)).min(scene_t);
                        if t_ex > t_en {
                            let gp = eye + rd * (0.5 * (t_en + t_ex));
                            let flow = (gp.dot(-gz.up_dir) * 0.45 - time_sec * 1.35).rem_euclid(1.0);
                            let band = if (0.78..0.98).contains(&flow) { 1.0 } else { 0.0 };
                            let gk = (band * 0.22 + 0.06) * ((t_ex - t_en) * 0.16).clamp(0.0, 1.0);
                            hdr[0] += 0.38 * gk;
                            hdr[1] += 1.45 * gk;
                            hdr[2] += 2.25 * gk;
                        }
                    }
                }
                if !is_vm_pixel {
                    accumulate_fx_ray_particles_cpu(eye, rd, scene_t, &combat_hud.fx_row2, &mut hdr);
                }
            } else {
                let gpos = combat_hud.editor.gizmo_pos;
                let grad = combat_hud.editor.gizmo_radius.max(0.35);
                let gyaw = combat_hud.editor.gizmo_yaw;
                let axis_len = (grad * 0.95).clamp(1.15, 3.2);
                let (sy_g, cy_g) = gyaw.sin_cos();
                let axes = [
                    (
                        gpos + Vec3::new(cy_g, 0.0, -sy_g) * axis_len,
                        [2.35f32, 0.28, 0.22],
                    ),
                    (gpos + Vec3::new(0.0, axis_len, 0.0), [0.25f32, 2.25, 0.45]),
                    (
                        gpos + Vec3::new(sy_g, 0.0, cy_g) * axis_len,
                        [0.28f32, 1.15, 2.40],
                    ),
                ];
                for &(ab, col_a) in &axes {
                    let bi = ray_segment_glow(eye, rd, 75.0, gpos, ab, 0.038, 24.0);
                    if bi > 1e-4 {
                        let vis = if (gpos - eye).dot(rd) <= scene_t + 0.4 {
                            1.0
                        } else {
                            0.25
                        };
                        hdr[0] += col_a[0] * bi * 1.45 * vis;
                        hdr[1] += col_a[1] * bi * 1.45 * vis;
                        hdr[2] += col_a[2] * bi * 1.45 * vis;
                    }
                }

                let gk = combat_hud.editor.ghost_kind & 3;
                if gk == 1 {
                    let oc = eye - gpos;
                    let b_s = oc.dot(rd);
                    let c_s = oc.len_sq() - grad * grad;
                    let disc = b_s * b_s - c_s;
                    if disc > 0.0 {
                        let sq = disc.sqrt();
                        let t_s = if -b_s - sq > 0.05 { -b_s - sq } else { -b_s + sq };
                        if t_s > 0.05 && t_s < scene_t + 0.15 {
                            let rel = (eye + rd * t_s) - gpos;
                            let ring = fast_exp_neg(rel.x.abs() * 18.0)
                                .max(fast_exp_neg(rel.y.abs() * 18.0))
                                .max(fast_exp_neg(rel.z.abs() * 18.0));
                            let rim =
                                (1.0 - rel.normalized().dot(rd).abs().clamp(0.0, 1.0)).powi(3);
                            let k = ring * 1.15 + rim * 0.55;
                            hdr[0] += 2.25 * k;
                            hdr[1] += 0.72 * k;
                            hdr[2] += 0.16 * k;
                        }
                    }
                } else if gk == 2 || gk == 3 {
                    let inv_x = 1.0 / if rd.x.abs() < 1e-5 { 1e-5 } else { rd.x };
                    let inv_y = 1.0 / if rd.y.abs() < 1e-5 { 1e-5 } else { rd.y };
                    let inv_z = 1.0 / if rd.z.abs() < 1e-5 { 1e-5 } else { rd.z };
                    let t0x = (gpos.x - grad - eye.x) * inv_x;
                    let t1x = (gpos.x + grad - eye.x) * inv_x;
                    let t0y = (gpos.y - grad - eye.y) * inv_y;
                    let t1y = (gpos.y + grad - eye.y) * inv_y;
                    let t0z = (gpos.z - grad - eye.z) * inv_z;
                    let t1z = (gpos.z + grad - eye.z) * inv_z;
                    let tn = t0x.min(t1x).max(t0y.min(t1y)).max(t0z.min(t1z)).max(0.05);
                    let tf = t0x.max(t1x).min(t0y.max(t1y)).min(t0z.max(t1z));
                    if tf >= tn && tn < scene_t + 0.20 {
                        let cage_c = if gk == 3 {
                            [2.35f32, 1.85, 0.28]
                        } else {
                            [0.25f32, 1.85, 2.35]
                        };
                        let w_edge = (grad * 0.045).max(0.055);
                        let p_n = ((eye + rd * tn) - gpos).abs();
                        let e_cnt = ((p_n.x - grad).abs() < w_edge) as u8
                            + ((p_n.y - grad).abs() < w_edge) as u8
                            + ((p_n.z - grad).abs() < w_edge) as u8;
                        if e_cnt >= 2 {
                            hdr[0] += cage_c[0] * 1.35;
                            hdr[1] += cage_c[1] * 1.35;
                            hdr[2] += cage_c[2] * 1.35;
                        } else if tf < scene_t + 0.20 {
                            let p_f = ((eye + rd * tf) - gpos).abs();
                            let ef_cnt = ((p_f.x - grad).abs() < w_edge) as u8
                                + ((p_f.y - grad).abs() < w_edge) as u8
                                + ((p_f.z - grad).abs() < w_edge) as u8;
                            if ef_cnt >= 2 {
                                hdr[0] += cage_c[0] * 0.55;
                                hdr[1] += cage_c[1] * 0.55;
                                hdr[2] += cage_c[2] * 0.55;
                            }
                        }
                    }
                }

                let sp_a = combat_hud.editor.spawn_pos;
                let sp_b = sp_a + Vec3::new(0.0, 2.4, 0.0);
                let sbi = ray_segment_glow(eye, rd, scene_t, sp_a, sp_b, 0.055, 16.0);
                hdr[0] += 0.35 * sbi * 0.95;
                hdr[1] += 2.15 * sbi * 0.95;
                hdr[2] += 1.15 * sbi * 0.95;
            }

            hdr_srgb[pidx] = [
                aces_srgb_ch(hdr[0]),
                aces_srgb_ch(hdr[1]),
                aces_srgb_ch(hdr[2]),
            ];
        }
    }

    let mut out = vec![0u8; width * height * 3];
    for y in 0..height {
        for x in 0..width {
            let mut rgb = if !glyph_mode {
                hdr_srgb[y * width + x]
            } else {
                let cx0 = (x / 8) * 8;
                let cy0 = (y / 16) * 16;
                let lx = x - cx0;
                let ly = y - cy0;
                let mut l_sum = 0.0f32;
                for sy in 0..4 {
                    for sx in 0..2 {
                        let c = hdr_srgb[(cy0 + sy * 4 + 2).min(height - 1) * width
                            + (cx0 + sx * 4 + 2).min(width - 1)];
                        l_sum += 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                    }
                }
                let thresh = l_sum * 0.125;
                let dc = hdr_srgb[(cy0 + (ly / 4) * 4 + 2).min(height - 1) * width
                    + (cx0 + (lx / 4) * 4 + 2).min(width - 1)];
                let dl = 0.299 * dc[0] + 0.587 * dc[1] + 0.114 * dc[2];
                let inside = (1..=2).contains(&(lx % 4)) && (1..=2).contains(&(ly % 4));
                let chroma =
                    dc[0].max(dc[1].max(dc[2])) - dc[0].min(dc[1].min(dc[2]));
                let gain = 1.28 + chroma * 0.35;
                if dl >= thresh * 0.92 && dl > 0.045 && inside {
                    [
                        (dc[0] * gain).min(1.0),
                        (dc[1] * gain).min(1.0),
                        (dc[2] * gain).min(1.0),
                    ]
                } else {
                    [dc[0] * 0.14, dc[1] * 0.14, dc[2] * 0.14]
                }
            };

            let dx = (x as i32) - ((width / 2) as i32);
            let dy = (y as i32) - ((height / 2) as i32);
            let gap = 4 + (player.speed_ups() * 0.012).clamp(0.0, 10.0) as i32;
            if (dx.abs() >= gap && dx.abs() <= gap + 7 && dy.abs() <= 1)
                || (dy.abs() >= gap && dy.abs() <= gap + 7 && dx.abs() <= 1)
                || (dx.abs() <= 1 && dy.abs() <= 1)
            {
                rgb = if player.grapple_target_valid {
                    [0.25, 1.0, 0.65]
                } else {
                    [0.95, 0.98, 1.0]
                };
            }
            if combat_hud.hitmarker || combat_hud.kill_flash {
                let adx = dx.abs();
                let ady = dy.abs();
                if (5..=13).contains(&adx) && (adx - ady).abs() <= 1 {
                    rgb = if combat_hud.kill_flash {
                        [1.0, 0.28, 0.25]
                    } else {
                        [1.0, 0.88, 0.25]
                    };
                }
            }

            if y < 24 {
                rgb = [rgb[0] * 0.22, rgb[1] * 0.22, rgb[2] * 0.22];
                if (5..19).contains(&y) && x >= 12 {
                    let gx = (x - 12) / 12;
                    let lx = ((x - 12) % 12) / 2;
                    let ly = (y - 5) / 2;
                    if gx < 96 && lx < 5 && ly < 7 {
                        let ch = unpack_hud_byte(&cb.hud_chars, gx);
                        let bits = glyph_5x7_bits(ch);
                        let bit_idx = (6 - ly) * 5 + (4 - lx);
                        if ((bits >> bit_idx) & 1) != 0 {
                            rgb = if combat_hud.editor.active {
                                [1.0, 0.84, 0.28]
                            } else {
                                [0.48, 0.90, 1.0]
                            };
                        }
                    }
                }
            } else if combat_hud.boss_hp_frac > 0.001 && (26..34).contains(&y) {
                let bx0 = (width * 26) / 100;
                let bx1 = (width * 74) / 100;
                if x >= bx0 && x <= bx1 {
                    let bw = (bx1 - bx0).max(1);
                    let border = y == 26 || y == 33 || x == bx0 || x == bx1;
                    let notch = (x - bx0) == (bw * 30) / 100 || (x - bx0) == (bw * 65) / 100;
                    if border || notch {
                        rgb = [0.95, 0.78, 0.30];
                    } else {
                        rgb = [rgb[0] * 0.25, rgb[1] * 0.25, rgb[2] * 0.25];
                        if ((x - bx0) as f32) <= (bw as f32) * combat_hud.boss_hp_frac.clamp(0.0, 1.0) {
                            rgb = match combat_hud.boss_phase {
                                1 => [0.96, 0.68, 0.18],
                                2 => [0.95, 0.22, 0.36],
                                _ => [0.28, 0.92, 1.0],
                            };
                        }
                    }
                }
            } else if y >= height - 30 {
                rgb = [rgb[0] * 0.22, rgb[1] * 0.22, rgb[2] * 0.22];
                if y < height - 25 && (12..332).contains(&x) {
                    let fill = (player.speed_ups() / 850.0).clamp(0.0, 1.0);
                    if ((x - 12) as f32) < fill * 320.0 {
                        rgb = [0.15 + 0.85 * fill, 0.85 - 0.50 * fill, 1.0 - 0.25 * fill];
                    }
                }
                if (height - 20..height - 6).contains(&y) && x >= 12 {
                    let gx = (x - 12) / 12;
                    let lx = ((x - 12) % 12) / 2;
                    let ly = (y - (height - 20)) / 2;
                    if gx < 96 && lx < 5 && ly < 7 {
                        let ch = unpack_hud_byte(&cb.hud_chars, 96 + gx);
                        let bits = glyph_5x7_bits(ch);
                        let bit_idx = (6 - ly) * 5 + (4 - lx);
                        if ((bits >> bit_idx) & 1) != 0 {
                            rgb = [0.95, 0.96, 0.98];
                        }
                    }
                }
            }

            if combat_hud.menu_open {
                if let Some(mgrid) = menu_grid {
                    rgb = [rgb[0] * 0.24, rgb[1] * 0.24, rgb[2] * 0.24];
                    let box_w = (MENU_COLS as i32) * MENU_CELL_W + MENU_PAD_X * 2;
                    let box_h = (MENU_ROWS as i32) * MENU_CELL_H + MENU_PAD_Y * 2;
                    let bx0 = ((width as i32) - box_w) / 2;
                    let by0 = ((height as i32) - box_h) / 2;
                    let ix = (x as i32) - bx0;
                    let iy = (y as i32) - by0;
                    if ix >= 0 && ix < box_w && iy >= 0 && iy < box_h {
                        if ix < 2 || ix >= box_w - 2 || iy < 2 || iy >= box_h - 2 {
                            rgb = [0.26, 0.90, 1.00];
                        } else if iy == 3 || iy == box_h - 4 {
                            rgb = [0.88, 0.70, 0.22];
                        } else {
                            rgb = [
                                rgb[0] * 0.22 + 0.03,
                                rgb[1] * 0.22 + 0.06,
                                rgb[2] * 0.22 + 0.11,
                            ];
                            let gx = ix - MENU_PAD_X;
                            let gy = iy - MENU_PAD_Y;
                            if gx >= 0
                                && gx < (MENU_COLS as i32) * MENU_CELL_W
                                && gy >= 0
                                && gy < (MENU_ROWS as i32) * MENU_CELL_H
                            {
                                let col = (gx / MENU_CELL_W) as usize;
                                let row = (gy / MENU_CELL_H) as usize;
                                let lx = (gx % MENU_CELL_W) as usize;
                                let ly = (gy % MENU_CELL_H) as usize;
                                let cell = mgrid.texels[row * MENU_COLS + col];
                                let ch = (cell[0] + 0.5) as u8;
                                let fg_id = (cell[1] + 0.5) as u32;
                                let bg_id = (cell[2] + 0.5) as u32;

                                if bg_id == 1 {
                                    rgb = [0.05, 0.15, 0.25];
                                } else if bg_id == 2 {
                                    rgb = if gx < 4 {
                                        [1.00, 0.84, 0.26]
                                    } else {
                                        [0.13, 0.24, 0.37]
                                    };
                                } else if bg_id == 3 {
                                    rgb = [0.06, 0.11, 0.18];
                                }

                                if (1..11).contains(&lx) && (2..16).contains(&ly) && ch > 32 {
                                    let sx = (lx - 1) / 2;
                                    let sy = (ly - 2) / 2;
                                    let bits = glyph_5x7_bits(ch);
                                    let bit_idx = (6 - sy) * 5 + (4 - sx);
                                    if ((bits >> bit_idx) & 1) != 0 {
                                        rgb = match fg_id {
                                            1 => [0.32, 0.94, 1.00],
                                            2 => [1.00, 0.86, 0.28],
                                            3 => [0.32, 0.98, 0.64],
                                            4 => [0.55, 0.67, 0.79],
                                            5 => [1.00, 0.42, 0.40],
                                            _ => [0.94, 0.97, 1.00],
                                        };
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let o = (y * width + x) * 3;
            out[o] = (rgb[0].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            out[o + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            out[o + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    out
}

#[inline]
fn unpack_hud_byte(hud_chars: &[[u32; 4]; 12], idx: usize) -> u8 {
    let w_i = idx >> 2;
    let b_i = idx & 3;
    let word = hud_chars[w_i >> 2][w_i & 3];
    ((word >> (b_i * 8)) & 0xFF) as u8
}

#[inline]
fn ray_segment_glow(
    ro: Vec3,
    rd: Vec3,
    max_t: f32,
    a: Vec3,
    b: Vec3,
    rad: f32,
    sharp: f32,
) -> f32 {
    let ba = b - a;
    let ba2 = ba.len_sq().max(1e-4);
    let w0 = ro - a;
    let b_dot = rd.dot(ba);
    let denom = (ba2 - b_dot * b_dot).max(1e-4);
    let u_seg = ((ba.dot(w0) - b_dot * rd.dot(w0)) / denom).clamp(0.0, 1.0);
    let s_ray = ((a + ba * u_seg) - ro).dot(rd).clamp(0.12, max_t);
    let pr = ro + rd * s_ray;
    let d = sd_capsule(pr, a, b, rad);
    fast_exp_neg(d.max(0.0) * sharp)
}

#[inline]
fn aces_srgb_ch(x: f32) -> f32 {
    let v = x.max(0.0);
    let lin = ((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14)).clamp(0.0, 1.0);
    lin.powf(1.0 / 2.2)
}

pub fn write_rgb_png(path: &Path, width: usize, height: usize, rgb: &[u8]) -> Result<(), String> {
    assert_eq!(rgb.len(), width * height * 3);
    let mut raw = Vec::with_capacity(height * (1 + width * 3));
    for y in 0..height {
        raw.push(0u8);
        raw.extend_from_slice(&rgb[y * width * 3..(y + 1) * width * 3]);
    }

    let mut zlib = Vec::with_capacity(raw.len() + (raw.len() / 65535 + 2) * 5 + 6);
    zlib.extend_from_slice(&[0x78, 0x01]);
    let mut pos = 0usize;
    while pos < raw.len() {
        let rem = raw.len() - pos;
        let blk = rem.min(65535);
        let last = if pos + blk == raw.len() { 1u8 } else { 0u8 };
        zlib.push(last);
        let l = blk as u16;
        zlib.extend_from_slice(&l.to_le_bytes());
        zlib.extend_from_slice(&(!l).to_le_bytes());
        zlib.extend_from_slice(&raw[pos..pos + blk]);
        pos += blk;
    }
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in &raw {
        s1 = (s1 + (b as u32)) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    zlib.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(width as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(height as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 2;
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &zlib);
    write_png_chunk(&mut png, b"IEND", &[]);
    fs::write(path, &png).map_err(|e| e.to_string())
}

fn write_png_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc = 0xFFFF_FFFFu32;
    for &b in tag.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
}

#[inline]
fn cpu_portal_palette(cm: u8, t: f32) -> [f32; 3] {
    let lerp3 = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] {
        [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ]
    };
    match cm {
        1 => lerp3([0.18, 2.10, 1.35], [0.30, 1.45, 2.35]),
        2 => lerp3([2.35, 0.85, 0.18], [2.20, 0.28, 0.42]),
        3 => lerp3([1.85, 0.38, 2.45], [2.35, 1.65, 0.35]),
        4 => lerp3([0.35, 1.95, 2.35], [1.95, 1.75, 0.45]),
        _ => lerp3([0.25, 1.85, 2.40], [1.65, 0.40, 2.35]),
    }
}
