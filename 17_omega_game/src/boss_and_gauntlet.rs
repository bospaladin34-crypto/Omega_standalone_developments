// =============================================================================
// boss_and_gauntlet.rs - Project Turyn (OmegaGame v1.6.0) Vertical-Slice Act I
// Boss ("Sector 7 Polyhedral Ossuary Colossus"), 6-Probe SDF Load-Bearing CSG
// Structural Pillar Collapse (Teardown x 3D SDF), High-Replay Containment Breach
// Sabotage Gauntlets, C-to-S-OMEGA Kinetic Breach Style Director, 64x26 MenuTex
// Victory/Rank Debrief Modal & Persistent Trophy Ledger (`saves/turyn_profile.cfg`)!
// Zero External Crates | Zero HTTP Ports | Full Mouse, Keyboard & Xbox Ready
// =============================================================================

use std::path::Path;

use crate::audio_winmm::{SfxEvent, SfxKind};
use crate::combat_ecs_ai::{
    ArmorDebrisShard, CombatArenaState, EnemyAgent, EnemyKind, Projectile, ProjectileKind,
    WeaponSlot,
};
use crate::gpu_fx_ring::DecalKind;
use crate::math3d::{Ray3, Vec3};
use crate::obj_mesh_bvh::{
    push_obj_box_mtl, push_obj_octa_jewel_mtl, push_obj_prism_y_mtl, push_obj_ring_torus_mtl, push_obj_tube_ab_mtl, MeshInstance, MeshWorld, ObjMesh,
};
use crate::pause_and_campaign::{
    MenuGridBuffer, BG_HEADER, BG_SELECTED, BG_SUBPILL, FG_CRIMSON, FG_CYAN, FG_EMERALD, FG_GOLD,
    FG_SLATE, FG_WHITE,
};
use crate::pbr_material_array::{
    PBR_BIOLUM_SINEW, PBR_CHRONO_CRYSTAL, PBR_CONCRETE_FORMWORK, PBR_ESCHER_LIMESTONE,
    PBR_HAZARD_STEEL, PBR_IRIDESCENT_CHROME, PBR_OSSUARY_BONE, PBR_REBAR_SPALL,
    PBR_SENTIENT_OCULAR, PBR_SINGULARITY_HORIZON, PBR_TITAN_GEODESIC_STEEL, PBR_TRUSS_GRATING,
    PBR_TURYN_ARTIFACT_ALLOY,
};
use crate::physics_boomer::{BoomerMoveConfig, PlayerState, RailBeamVisual};
use crate::sdf_csg_world::SdfCsgWorld;
use crate::telemetry_recorder::{EngineLogRing, LogCategory};
use crate::world_interactives::GravityAxis;

pub const COLOSSUS_MAX_HP: f32 = 2400.0;
pub const AEGIS_NODE_MAX_HP: f32 = 180.0;
pub const MONOLITH_MAX_HP: f32 = 2800.0;
pub const OCULAR_NODE_MAX_HP: f32 = 150.0;
pub const SINGULARITY_MAX_HP: f32 = 3400.0;
pub const PRISM_SHARD_MAX_HP: f32 = 190.0;
pub const HARBOR_LEVIATHAN_MAX_HP: f32 = 1650.0;
pub const HARBOR_RELAY_SHARD_HP: f32 = 140.0;
pub const REALITY_ANCHOR_MAX_HP: f32 = 220.0;
pub const PILLAR_CRUSH_DAMAGE: f32 = 650.0;
pub const ZIPLINE_BASE_SPEED_MPS: f32 = 44.5;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StyleRank {
    C = 0,
    B = 1,
    A = 2,
    S = 3,
    SS = 4,
    SOmega = 5,
}

impl StyleRank {
    pub fn from_points(pts: f32) -> Self {
        if pts >= 900.0 {
            Self::SOmega
        } else if pts >= 660.0 {
            Self::SS
        } else if pts >= 450.0 {
            Self::S
        } else if pts >= 270.0 {
            Self::A
        } else if pts >= 120.0 {
            Self::B
        } else {
            Self::C
        }
    }

    pub fn from_code(code: u8) -> Self {
        match code {
            1 => Self::B,
            2 => Self::A,
            3 => Self::S,
            4 => Self::SS,
            5 => Self::SOmega,
            _ => Self::C,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::B => "B",
            Self::A => "A",
            Self::S => "S",
            Self::SS => "SS",
            Self::SOmega => "S-OMEGA",
        }
    }

    pub fn hud_badge(self) -> &'static str {
        match self {
            Self::C => "RNK:C",
            Self::B => "RNK:B",
            Self::A => "RNK:A",
            Self::S => "RNK:S",
            Self::SS => "RNK:SS",
            Self::SOmega => "RNK:S-OMG",
        }
    }

    pub fn score_multiplier(self) -> f32 {
        match self {
            Self::C => 1.00,
            Self::B => 1.20,
            Self::A => 1.45,
            Self::S => 1.75,
            Self::SS => 2.10,
            Self::SOmega => 2.50,
        }
    }

    /// Normalized `[0.0, 1.0]` intensity fed into `48 kHz` adaptive astral brass/choir audio!
    pub fn audio_intensity(self) -> f32 {
        match self {
            Self::C => 0.0,
            Self::B => 0.18,
            Self::A => 0.38,
            Self::S => 0.65,
            Self::SS => 0.85,
            Self::SOmega => 1.00,
        }
    }

    pub fn fg_color(self) -> f32 {
        match self {
            Self::C => FG_SLATE,
            Self::B => FG_WHITE,
            Self::A => FG_CYAN,
            Self::S => FG_EMERALD,
            Self::SS => FG_GOLD,
            Self::SOmega => FG_CRIMSON,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BreachStyleDirector {
    pub points: f32,
    pub peak_points: f32,
    pub current_rank: StyleRank,
    pub peak_rank: StyleRank,
    pub hold_timer: f32,
    pub last_feat_banner: String,
    pub csg_breaches: u32,
    pub pillar_collapses: u32,
    pub airborne_kills: u32,
}

impl Default for BreachStyleDirector {
    fn default() -> Self {
        Self::new()
    }
}

impl BreachStyleDirector {
    pub fn new() -> Self {
        Self {
            points: 0.0,
            peak_points: 0.0,
            current_rank: StyleRank::C,
            peak_rank: StyleRank::C,
            hold_timer: 0.0,
            last_feat_banner: String::new(),
            csg_breaches: 0,
            pillar_collapses: 0,
            airborne_kills: 0,
        }
    }

    pub fn reset_mission(&mut self) {
        self.points = 0.0;
        self.peak_points = 0.0;
        self.current_rank = StyleRank::C;
        self.peak_rank = StyleRank::C;
        self.hold_timer = 0.0;
        self.last_feat_banner.clear();
        self.csg_breaches = 0;
        self.pillar_collapses = 0;
        self.airborne_kills = 0;
    }

    pub fn award(
        &mut self,
        delta_pts: f32,
        feat_label: &str,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> StyleRank {
        let prev = self.current_rank;
        self.points = (self.points + delta_pts).clamp(0.0, 1400.0);
        if self.points > self.peak_points {
            self.peak_points = self.points;
        }
        self.hold_timer = 2.6;
        if !feat_label.is_empty() {
            self.last_feat_banner = feat_label.to_string();
        }
        self.current_rank = StyleRank::from_points(self.points);
        if self.current_rank > self.peak_rank {
            self.peak_rank = self.current_rank;
        }
        if self.current_rank > prev && self.current_rank >= StyleRank::S {
            sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));
            logs.log(
                time_sec,
                LogCategory::Combat,
                &format!(
                    "STYLE RANK UP -> {} ({})",
                    self.current_rank.tag(),
                    feat_label
                ),
            );
        }
        self.current_rank
    }

    pub fn step_decay(&mut self, dt: f32, chrono_active: bool) {
        if chrono_active {
            return;
        }
        if self.hold_timer > 0.0 {
            self.hold_timer = (self.hold_timer - dt).max(0.0);
        } else if self.points > 0.0 {
            let decay_rate = match self.current_rank {
                StyleRank::SOmega => 46.0,
                StyleRank::SS => 36.0,
                StyleRank::S => 28.0,
                _ => 20.0,
            };
            self.points = (self.points - decay_rate * dt).max(0.0);
            self.current_rank = StyleRank::from_points(self.points);
        }
    }
}

/// Persistent progression & trophy ledger saved to `17_omega_game/saves/turyn_profile.cfg`.
#[derive(Clone, Debug)]
pub struct TurynProfileSave {
    pub colossus_clears: u32,
    pub best_colossus_sec: f32,
    pub best_colossus_rank: StyleRank,
    pub monolith_clears: u32,
    pub best_monolith_sec: f32,
    pub best_monolith_rank: StyleRank,
    pub singularity_clears: u32,
    pub best_singularity_sec: f32,
    pub best_singularity_rank: StyleRank,
    pub gauntlet_clears: u32,
    pub best_gauntlet_sec: f32,
    pub best_gauntlet_rank: StyleRank,
    pub total_pillar_collapses: u32,
    pub total_astral_cores: u32,
}

impl Default for TurynProfileSave {
    fn default() -> Self {
        Self {
            colossus_clears: 0,
            best_colossus_sec: 0.0,
            best_colossus_rank: StyleRank::C,
            monolith_clears: 0,
            best_monolith_sec: 0.0,
            best_monolith_rank: StyleRank::C,
            singularity_clears: 0,
            best_singularity_sec: 0.0,
            best_singularity_rank: StyleRank::C,
            gauntlet_clears: 0,
            best_gauntlet_sec: 0.0,
            best_gauntlet_rank: StyleRank::C,
            total_pillar_collapses: 0,
            total_astral_cores: 0,
        }
    }
}

impl TurynProfileSave {
    pub fn serialize(&self) -> String {
        format!(
            "# Project: Turyn v2.9.0 Persistent Operative Profile\n\
             colossus_clears={}\n\
             best_colossus_sec={:.3}\n\
             best_colossus_rank={}\n\
             monolith_clears={}\n\
             best_monolith_sec={:.3}\n\
             best_monolith_rank={}\n\
             singularity_clears={}\n\
             best_singularity_sec={:.3}\n\
             best_singularity_rank={}\n\
             gauntlet_clears={}\n\
             best_gauntlet_sec={:.3}\n\
             best_gauntlet_rank={}\n\
             total_pillar_collapses={}\n\
             total_astral_cores={}\n",
            self.colossus_clears,
            self.best_colossus_sec,
            self.best_colossus_rank as u8,
            self.monolith_clears,
            self.best_monolith_sec,
            self.best_monolith_rank as u8,
            self.singularity_clears,
            self.best_singularity_sec,
            self.best_singularity_rank as u8,
            self.gauntlet_clears,
            self.best_gauntlet_sec,
            self.best_gauntlet_rank as u8,
            self.total_pillar_collapses,
            self.total_astral_cores,
        )
    }

    pub fn parse(txt: &str) -> Self {
        let mut out = Self::default();
        for line in txt.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                let key = k.trim();
                let val = v.trim();
                match key {
                    "colossus_clears" => out.colossus_clears = val.parse().unwrap_or(0),
                    "best_colossus_sec" => out.best_colossus_sec = val.parse().unwrap_or(0.0),
                    "best_colossus_rank" => {
                        out.best_colossus_rank = StyleRank::from_code(val.parse().unwrap_or(0))
                    }
                    "monolith_clears" => out.monolith_clears = val.parse().unwrap_or(0),
                    "best_monolith_sec" => out.best_monolith_sec = val.parse().unwrap_or(0.0),
                    "best_monolith_rank" => {
                        out.best_monolith_rank = StyleRank::from_code(val.parse().unwrap_or(0))
                    }
                    "singularity_clears" => out.singularity_clears = val.parse().unwrap_or(0),
                    "best_singularity_sec" => {
                        out.best_singularity_sec = val.parse().unwrap_or(0.0)
                    }
                    "best_singularity_rank" => {
                        out.best_singularity_rank = StyleRank::from_code(val.parse().unwrap_or(0))
                    }
                    "gauntlet_clears" => out.gauntlet_clears = val.parse().unwrap_or(0),
                    "best_gauntlet_sec" => out.best_gauntlet_sec = val.parse().unwrap_or(0.0),
                    "best_gauntlet_rank" => {
                        out.best_gauntlet_rank = StyleRank::from_code(val.parse().unwrap_or(0))
                    }
                    "total_pillar_collapses" => {
                        out.total_pillar_collapses = val.parse().unwrap_or(0)
                    }
                    "total_astral_cores" => out.total_astral_cores = val.parse().unwrap_or(0),
                    _ => {}
                }
            }
        }
        out
    }

    pub fn load_from_disk(path: &Path) -> Self {
        crate::pause_and_campaign::read_verified_cfg_with_backup(path)
            .map(|s| Self::parse(&s))
            .unwrap_or_default()
    }

    pub fn save_to_disk(&self, path: &Path) -> Result<(), String> {
        crate::pause_and_campaign::atomic_write_verified_cfg(path, &self.serialize())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PillarState {
    Standing,
    Toppling,
    Collapsed,
}

/// Destructible Load-Bearing Containment Pillar (*Teardown* x 3D SDF Structural Connectivity)!
#[derive(Copy, Clone, Debug)]
pub struct LoadBearingPillar {
    pub base_pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub state: PillarState,
    pub intact_anchors: u8,
    pub tilt_angle: f32,
    pub angular_vel: f32,
    pub fall_dir: Vec3,
    pub crush_applied: bool,
}

impl LoadBearingPillar {
    pub fn new(base_pos: Vec3, yaw: f32, scale: f32) -> Self {
        Self {
            base_pos,
            yaw,
            scale: scale.max(0.75),
            state: PillarState::Standing,
            intact_anchors: 6,
            tilt_angle: 0.0,
            angular_vel: 0.0,
            fall_dir: Vec3::new(0.0, 0.0, 1.0),
            crush_applied: false,
        }
    }

    /// 6 perimeter/core SDF anchor sample points inside the `1.45m` reinforced base plinth.
    pub fn anchor_points(&self) -> [Vec3; 6] {
        let r = 0.82 * self.scale;
        let y = self.base_pos.y + 0.68;
        [
            Vec3::new(self.base_pos.x, y, self.base_pos.z),
            Vec3::new(self.base_pos.x + r, y, self.base_pos.z),
            Vec3::new(self.base_pos.x - r, y, self.base_pos.z),
            Vec3::new(self.base_pos.x, y, self.base_pos.z + r),
            Vec3::new(self.base_pos.x, y, self.base_pos.z - r),
            Vec3::new(self.base_pos.x, self.base_pos.y + 1.22, self.base_pos.z),
        ]
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FacadeState {
    Intact,
    Fractured,
    ShearingOff,
    Collapsed,
}

/// Milestone v1.8 Destructible Multi-Ton Reinforced Skyscraper Facade / Balcony Slab!
#[derive(Copy, Clone, Debug)]
pub struct DestructibleFacadeWall {
    pub anchor_pos: Vec3,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub state: FacadeState,
    pub fall_vel_y: f32,
    pub ground_y: f32,
    pub hurt_flash: f32,
}

impl DestructibleFacadeWall {
    pub fn new(pos: Vec3, yaw: f32, scale: f32, ground_y: f32) -> Self {
        Self {
            anchor_pos: pos,
            pos,
            yaw,
            scale: scale.max(0.8),
            hp: 160.0,
            max_hp: 160.0,
            state: FacadeState::Intact,
            fall_vel_y: 0.0,
            ground_y,
            hurt_flash: 0.0,
        }
    }
}

/// Milestone v1.8 Volatile Navier Hydro-Capacitor Street Transformer Pylon (`3.1m` CSG crater + `8.5m` EM wave)!
#[derive(Copy, Clone, Debug)]
pub struct VolatileHydroPylon {
    pub pos: Vec3,
    pub hp: f32,
    pub max_hp: f32,
    pub detonated: bool,
    pub chain_fuse: f32,
    pub hurt_flash: f32,
}

impl VolatileHydroPylon {
    pub fn new(pos: Vec3) -> Self {
        Self {
            pos,
            hp: 85.0,
            max_hp: 85.0,
            detonated: false,
            chain_fuse: -1.0,
            hurt_flash: 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SkybridgeState {
    Intact,
    Buckling,
    Plunging,
    Collapsed,
}

/// Milestone v1.9 Tier-4 Multi-Story Collapsible Steel-Truss Rooftop Skybridge Span!
/// Walkable `.OBJ` collider (`SKYBRIDGE-TRUSS-SPAN`) while `Intact` or `Buckling`; shooting its
/// stress-couplings, blasting either tower anchor with `3:CSG`, or detonating an adjacent Rooftop
/// Hydro-Capacitor shears the multi-ton bridge into `Plunging` freefall (`520.0` multi-story sweep
/// crush + mid-air Domino chain-collapse of lower facades, bridges & street capacitors!).
#[derive(Copy, Clone, Debug)]
pub struct DestructibleSkybridgeSpan {
    pub anchor_left: Vec3,
    pub anchor_right: Vec3,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub half_span: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub state: SkybridgeState,
    pub fall_vel_y: f32,
    pub ground_y: f32,
    pub hurt_flash: f32,
}

impl DestructibleSkybridgeSpan {
    pub fn new(pos: Vec3, yaw: f32, scale: f32, ground_y: f32) -> Self {
        let sc = scale.max(0.8);
        let half_span = 4.6 * sc;
        let (sy, cy) = yaw.sin_cos();
        let axis = Vec3::new(cy, 0.0, -sy);
        Self {
            anchor_left: pos - axis * half_span,
            anchor_right: pos + axis * half_span,
            pos,
            yaw,
            scale: sc,
            half_span,
            hp: 190.0,
            max_hp: 190.0,
            state: SkybridgeState::Intact,
            fall_vel_y: 0.0,
            ground_y,
            hurt_flash: 0.0,
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ColossusPhase {
    Phase1GeodesicAegis = 1,
    Phase2OssuaryGravityShaft = 2,
    Phase3SingularityOverdrive = 3,
    Defeated = 4,
}

impl ColossusPhase {
    pub fn hud_tag(self) -> &'static str {
        match self {
            Self::Phase1GeodesicAegis => "P1:AEGIS-WARD",
            Self::Phase2OssuaryGravityShaft => "P2:OSSUARY-RIB",
            Self::Phase3SingularityOverdrive => "P3:SINGULARITY",
            Self::Defeated => "DEFEATED",
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct AegisWardNode {
    pub alive: bool,
    pub hp: f32,
    pub max_hp: f32,
    pub orbit_phase: f32,
    pub world_pos: Vec3,
    pub hurt_flash: f32,
}

#[derive(Clone, Debug)]
pub struct OssuaryColossusBoss {
    pub active: bool,
    pub pos: Vec3,
    pub home_pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub phase: ColossusPhase,
    pub aegis_nodes: [AegisWardNode; 4],
    pub attack_cooldown: f32,
    pub grav_pulse_cooldown: f32,
    pub stagger_timer: f32,
    pub hurt_flash: f32,
    pub clock: f32,
    pub astral_finisher_ready: bool,
    pub executed_by_astral: bool,
}

impl Default for OssuaryColossusBoss {
    fn default() -> Self {
        Self::inactive()
    }
}

impl OssuaryColossusBoss {
    pub fn inactive() -> Self {
        let dummy_node = AegisWardNode {
            alive: false,
            hp: 0.0,
            max_hp: AEGIS_NODE_MAX_HP,
            orbit_phase: 0.0,
            world_pos: Vec3::ZERO,
            hurt_flash: 0.0,
        };
        Self {
            active: false,
            pos: Vec3::new(0.0, 2.8, 12.0),
            home_pos: Vec3::new(0.0, 2.8, 12.0),
            yaw: std::f32::consts::PI,
            hp: COLOSSUS_MAX_HP,
            max_hp: COLOSSUS_MAX_HP,
            phase: ColossusPhase::Phase1GeodesicAegis,
            aegis_nodes: [dummy_node; 4],
            attack_cooldown: 2.0,
            grav_pulse_cooldown: 9.0,
            stagger_timer: 0.0,
            hurt_flash: 0.0,
            clock: 0.0,
            astral_finisher_ready: false,
            executed_by_astral: false,
        }
    }

    pub fn spawn_at(center: Vec3) -> Self {
        let mut b = Self::inactive();
        b.active = true;
        b.pos = center;
        b.home_pos = center;
        b.hp = COLOSSUS_MAX_HP;
        b.max_hp = COLOSSUS_MAX_HP;
        b.phase = ColossusPhase::Phase1GeodesicAegis;
        for i in 0..4 {
            let ang = (i as f32) * std::f32::consts::FRAC_PI_2;
            let (s, c) = ang.sin_cos();
            b.aegis_nodes[i] = AegisWardNode {
                alive: true,
                hp: AEGIS_NODE_MAX_HP,
                max_hp: AEGIS_NODE_MAX_HP,
                orbit_phase: ang,
                world_pos: center + Vec3::new(c * 4.2, 0.9 + ((i & 1) as f32) * 0.8, s * 4.2),
                hurt_flash: 0.0,
            };
        }
        b
    }

    pub fn active_aegis_count(&self) -> usize {
        self.aegis_nodes.iter().filter(|n| n.alive).count()
    }

    pub fn hp_fraction(&self) -> f32 {
        if !self.active || self.phase == ColossusPhase::Defeated {
            0.0
        } else {
            (self.hp / self.max_hp.max(1.0)).clamp(0.0, 1.0)
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct RealityAnchorPylon {
    pub id: u8,
    pub pos: Vec3,
    pub hp: f32,
    pub max_hp: f32,
    pub severed: bool,
    pub hurt_flash: f32,
}

#[derive(Clone, Debug)]
pub struct SabotageGauntletState {
    pub active: bool,
    pub anchors: Vec<RealityAnchorPylon>,
    pub time_limit_sec: f32,
    pub elapsed_sec: f32,
    pub extraction_pos: Vec3,
    pub extraction_unlocked: bool,
    pub completed: bool,
    pub failed_timeout: bool,
}

impl Default for SabotageGauntletState {
    fn default() -> Self {
        Self {
            active: false,
            anchors: Vec::new(),
            time_limit_sec: 90.0,
            elapsed_sec: 0.0,
            extraction_pos: Vec3::new(0.0, 1.6, 22.0),
            extraction_unlocked: false,
            completed: false,
            failed_timeout: false,
        }
    }
}

impl SabotageGauntletState {
    pub fn severed_count(&self) -> usize {
        self.anchors.iter().filter(|a| a.severed).count()
    }
}

#[derive(Clone, Debug)]
pub struct MissionDebriefCard {
    pub open: bool,
    pub mission_title: String,
    pub victory: bool,
    pub elapsed_sec: f32,
    pub final_score: u32,
    pub final_rank: StyleRank,
    pub csg_breaches: u32,
    pub pillar_collapses: u32,
    pub astral_cores: u32,
    pub personal_best_sec: f32,
    pub is_boss_mission: bool,
    pub is_act2_monolith: bool,
    pub is_act3_singularity: bool,
}

impl Default for MissionDebriefCard {
    fn default() -> Self {
        Self {
            open: false,
            mission_title: String::new(),
            victory: true,
            elapsed_sec: 0.0,
            final_score: 0,
            final_rank: StyleRank::C,
            csg_breaches: 0,
            pillar_collapses: 0,
            astral_cores: 0,
            personal_best_sec: 0.0,
            is_boss_mission: false,
            is_act2_monolith: false,
            is_act3_singularity: false,
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MonolithPhase {
    Phase1OcularPanopticon = 1,
    Phase2FoldingGravityMaw = 2,
    Phase3EventHorizonCollapse = 3,
    Defeated = 4,
}

impl MonolithPhase {
    pub fn hud_tag(self) -> &'static str {
        match self {
            Self::Phase1OcularPanopticon => "P1:OCULAR-ARRAY",
            Self::Phase2FoldingGravityMaw => "P2:DIAGONAL-MAW",
            Self::Phase3EventHorizonCollapse => "P3:EVENT-HORIZON",
            Self::Defeated => "DEFEATED",
        }
    }
}

/// Act II Multi-Phase Megastructure Boss (`Concept_01_Sentient_Escher_Monolith.png`):
/// Towering non-Euclidean Escher Limestone & Obsidian Stair Monolith with 6 Shootable Sentient
/// Amber Ocular Gaze-Lock Wall Arrays, a grinding Diagonal Stone Maw around a swirling violet
/// Singularity Pull-Vortex, 90/180-deg Folding Stairwell Gravity Shifts, and Astral Execution!
#[derive(Clone, Debug)]
pub struct SentientEscherMonolithBoss {
    pub active: bool,
    pub pos: Vec3,
    pub home_pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub phase: MonolithPhase,
    pub ocular_nodes: [AegisWardNode; 6],
    pub attack_cooldown: f32,
    pub grav_fold_cooldown: f32,
    pub maw_spin_angle: f32,
    pub stagger_timer: f32,
    pub hurt_flash: f32,
    pub clock: f32,
    pub astral_finisher_ready: bool,
    pub executed_by_astral: bool,
}

impl Default for SentientEscherMonolithBoss {
    fn default() -> Self {
        Self::inactive()
    }
}

impl SentientEscherMonolithBoss {
    pub fn inactive() -> Self {
        let dummy = AegisWardNode {
            alive: false,
            hp: 0.0,
            max_hp: OCULAR_NODE_MAX_HP,
            orbit_phase: 0.0,
            world_pos: Vec3::ZERO,
            hurt_flash: 0.0,
        };
        Self {
            active: false,
            pos: Vec3::new(0.0, 6.0, -6.5),
            home_pos: Vec3::new(0.0, 6.0, -6.5),
            yaw: std::f32::consts::PI,
            hp: MONOLITH_MAX_HP,
            max_hp: MONOLITH_MAX_HP,
            phase: MonolithPhase::Phase1OcularPanopticon,
            ocular_nodes: [dummy; 6],
            attack_cooldown: 1.9,
            grav_fold_cooldown: 8.5,
            maw_spin_angle: 0.0,
            stagger_timer: 0.0,
            hurt_flash: 0.0,
            clock: 0.0,
            astral_finisher_ready: false,
            executed_by_astral: false,
        }
    }

    pub fn spawn_at(center: Vec3) -> Self {
        let mut b = Self::inactive();
        b.active = true;
        b.pos = center;
        b.home_pos = center;
        b.hp = MONOLITH_MAX_HP;
        b.max_hp = MONOLITH_MAX_HP;
        b.phase = MonolithPhase::Phase1OcularPanopticon;
        for i in 0..6 {
            let ang = (i as f32) * (std::f32::consts::TAU / 6.0);
            let (s, c) = ang.sin_cos();
            b.ocular_nodes[i] = AegisWardNode {
                alive: true,
                hp: OCULAR_NODE_MAX_HP,
                max_hp: OCULAR_NODE_MAX_HP,
                orbit_phase: ang,
                world_pos: center + Vec3::new(c * 5.2, -0.6 + ((i % 3) as f32) * 1.15, s * 4.6),
                hurt_flash: 0.0,
            };
        }
        b
    }

    pub fn active_ocular_count(&self) -> usize {
        self.ocular_nodes.iter().filter(|n| n.alive).count()
    }

    pub fn hp_fraction(&self) -> f32 {
        if !self.active || self.phase == MonolithPhase::Defeated {
            0.0
        } else {
            (self.hp / self.max_hp.max(1.0)).clamp(0.0, 1.0)
        }
    }
}

/// Milestone v2.0 Bidirectional Motorized `1,360 UPS` (`34.0 m/s`) Skyline Zipline Cable!
#[derive(Copy, Clone, Debug)]
pub struct SkylineZiplineCable {
    pub id: u8,
    pub anchor_a: Vec3,
    pub anchor_b: Vec3,
    pub label: &'static str,
}

impl SkylineZiplineCable {
    pub fn closest_point(&self, p: Vec3) -> (Vec3, f32, f32) {
        let ab = self.anchor_b - self.anchor_a;
        let len = ab.len().max(0.1);
        let dir = ab * (1.0 / len);
        let t = (p - self.anchor_a).dot(dir).clamp(0.0, len);
        (self.anchor_a + dir * t, t, len)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct ActiveZiplineRide {
    pub cable_idx: usize,
    pub dir_sign: f32, // +1.0 = A -> B, -1.0 = B -> A
    pub progress_m: f32,
    pub len_m: f32,
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SingularityPhase {
    Phase1IridescentPrismAegis = 0,
    Phase2GravityInversionHorizon = 1,
    Phase3EventInfinityCollapse = 2,
    Defeated = 3,
}

impl SingularityPhase {
    pub fn hud_tag(self) -> &'static str {
        match self {
            Self::Phase1IridescentPrismAegis => "PH1:PRISM-AEGIS",
            Self::Phase2GravityInversionHorizon => "PH2:HORIZON-FLIP",
            Self::Phase3EventInfinityCollapse => "PH3:EVENT-INFINITY",
            Self::Defeated => "SEALED",
        }
    }
}

/// Act III Campaign Finale Boss: *The Iridescent Cognitive Singularity* (`3,400 HP`, `Concept_03`)!
#[derive(Clone, Debug)]
pub struct CognitiveSingularityBoss {
    pub active: bool,
    pub pos: Vec3,
    pub home_pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub phase: SingularityPhase,
    pub prism_shards: [AegisWardNode; 4],
    pub attack_cooldown: f32,
    pub grav_invert_cooldown: f32,
    pub gimbal_spin_angle: f32,
    pub stagger_timer: f32,
    pub hurt_flash: f32,
    pub clock: f32,
    pub astral_finisher_ready: bool,
    pub executed_by_astral: bool,
}

impl Default for CognitiveSingularityBoss {
    fn default() -> Self {
        Self::inactive()
    }
}

impl CognitiveSingularityBoss {
    pub fn inactive() -> Self {
        let dummy = AegisWardNode {
            alive: false,
            hp: 0.0,
            max_hp: PRISM_SHARD_MAX_HP,
            orbit_phase: 0.0,
            world_pos: Vec3::ZERO,
            hurt_flash: 0.0,
        };
        Self {
            active: false,
            pos: Vec3::new(0.0, 6.4, 0.0),
            home_pos: Vec3::new(0.0, 6.4, 0.0),
            yaw: std::f32::consts::PI,
            hp: SINGULARITY_MAX_HP,
            max_hp: SINGULARITY_MAX_HP,
            phase: SingularityPhase::Phase1IridescentPrismAegis,
            prism_shards: [dummy; 4],
            attack_cooldown: 1.7,
            grav_invert_cooldown: 7.5,
            gimbal_spin_angle: 0.0,
            stagger_timer: 0.0,
            hurt_flash: 0.0,
            clock: 0.0,
            astral_finisher_ready: false,
            executed_by_astral: false,
        }
    }

    pub fn spawn_at(center: Vec3) -> Self {
        let mut b = Self::inactive();
        b.active = true;
        b.pos = center;
        b.home_pos = center;
        b.hp = SINGULARITY_MAX_HP;
        b.max_hp = SINGULARITY_MAX_HP;
        b.phase = SingularityPhase::Phase1IridescentPrismAegis;
        for i in 0..4 {
            let ang = (i as f32) * std::f32::consts::FRAC_PI_2;
            let (s, c) = ang.sin_cos();
            b.prism_shards[i] = AegisWardNode {
                alive: true,
                hp: PRISM_SHARD_MAX_HP,
                max_hp: PRISM_SHARD_MAX_HP,
                orbit_phase: ang,
                world_pos: center + Vec3::new(c * 5.6, ((i & 1) as f32 - 0.5) * 1.4, s * 5.6),
                hurt_flash: 0.0,
            };
        }
        b
    }

    pub fn active_prism_count(&self) -> usize {
        self.prism_shards.iter().filter(|n| n.alive).count()
    }

    pub fn hp_fraction(&self) -> f32 {
        if !self.active || self.phase == SingularityPhase::Defeated {
            0.0
        } else {
            (self.hp / self.max_hp.max(1.0)).clamp(0.0, 1.0)
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct BossGauntletTemplateIds {
    pub colossus_cage_mesh: usize,
    pub colossus_core_mesh: usize,
    pub colossus_aegis_mesh: usize,
    pub monolith_citadel_mesh: usize,
    pub monolith_maw_mesh: usize,
    pub ocular_gaze_node_mesh: usize,
    pub singularity_crown_mesh: usize,
    pub singularity_heart_mesh: usize,
    pub cognitive_prism_mesh: usize,
    pub zipline_pylon_mesh: usize,
    pub zipline_cable_seg_mesh: usize,
    pub load_pillar_mesh: usize,
    pub reality_anchor_mesh: usize,
    pub urban_facade_mesh: usize,
    pub hydro_pylon_mesh: usize,
    pub skybridge_span_mesh: usize,
}

/// Milestone v2.4 Navier Falls District 2 Mini-Boss: *The Hydro-Harbor Leviathan Warden* (`1,650 HP`)!
/// Guards the South Hydro-Harbor Spillway Pier & `26.8m` Lighthouse (`z = -58.5m`) with 2 orbiting
/// Hydro-Relay Prism Shards (`140 HP` each), EM Capacitor overload stagger, and Astral Execution!
#[derive(Clone, Debug)]
pub struct HarborLeviathanMiniBoss {
    pub active: bool,
    pub aggro_engaged: bool,
    pub defeated: bool,
    pub victory_pending_claim: bool,
    pub pos: Vec3,
    pub home_pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub relay_shards: [AegisWardNode; 2],
    pub attack_cooldown: f32,
    pub stagger_timer: f32,
    pub hurt_flash: f32,
    pub clock: f32,
    pub astral_finisher_ready: bool,
    pub player_within_hud_range: bool,
}

impl Default for HarborLeviathanMiniBoss {
    fn default() -> Self {
        Self::inactive()
    }
}

impl HarborLeviathanMiniBoss {
    pub fn inactive() -> Self {
        let dummy = AegisWardNode {
            alive: false,
            hp: 0.0,
            max_hp: HARBOR_RELAY_SHARD_HP,
            orbit_phase: 0.0,
            world_pos: Vec3::ZERO,
            hurt_flash: 0.0,
        };
        Self {
            active: false,
            aggro_engaged: false,
            defeated: false,
            victory_pending_claim: false,
            pos: Vec3::new(0.0, 4.8, -58.5),
            home_pos: Vec3::new(0.0, 4.8, -58.5),
            yaw: 0.0,
            hp: HARBOR_LEVIATHAN_MAX_HP,
            max_hp: HARBOR_LEVIATHAN_MAX_HP,
            relay_shards: [dummy; 2],
            attack_cooldown: 2.0,
            stagger_timer: 0.0,
            hurt_flash: 0.0,
            clock: 0.0,
            astral_finisher_ready: false,
            player_within_hud_range: false,
        }
    }

    pub fn spawn_at(center: Vec3) -> Self {
        let mut w = Self::inactive();
        w.active = true;
        w.pos = center;
        w.home_pos = center;
        w.hp = HARBOR_LEVIATHAN_MAX_HP;
        w.max_hp = HARBOR_LEVIATHAN_MAX_HP;
        for i in 0..2 {
            let ang = (i as f32) * std::f32::consts::PI;
            let (s, c) = ang.sin_cos();
            w.relay_shards[i] = AegisWardNode {
                alive: true,
                hp: HARBOR_RELAY_SHARD_HP,
                max_hp: HARBOR_RELAY_SHARD_HP,
                orbit_phase: ang,
                world_pos: center + Vec3::new(c * 3.4, 0.4, s * 3.4),
                hurt_flash: 0.0,
            };
        }
        w
    }

    pub fn active_relay_count(&self) -> usize {
        self.relay_shards.iter().filter(|s| s.alive).count()
    }

    pub fn hp_fraction(&self) -> f32 {
        if !self.active || self.defeated {
            0.0
        } else {
            (self.hp / self.max_hp.max(1.0)).clamp(0.0, 1.0)
        }
    }
}

pub const BREACH_ARCHON_TITAN_MAX_HP: f32 = 1950.0;
pub const BREACH_AEGIS_PYLON_HP: f32 = 150.0;
pub const STORY_SUMP_CONDUIT_HP: f32 = 160.0;
pub const STORY_DAM_RELAY_HP: f32 = 150.0;

/// Milestone v2.5 District 4 Story Finale Mini-Boss: *The Breach Plaza Archon Titan* (`1,950 HP`),
/// guarded by 3 orbiting `150 HP` Phase-Aegis Pylons (`0.25x` deflection until shattered, or `-460 HP`
/// CSG/Capacitor/Singularity-Whip overload stagger) and `<= 360 HP` Braided Astral Execution!
#[derive(Clone, Debug)]
pub struct BreachArchonTitanMiniBoss {
    pub active: bool,
    pub aggro_engaged: bool,
    pub defeated: bool,
    pub victory_pending_claim: bool,
    pub pos: Vec3,
    pub home_pos: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub aegis_pylons: [AegisWardNode; 3],
    pub attack_cooldown: f32,
    pub stagger_timer: f32,
    pub hurt_flash: f32,
    pub clock: f32,
    pub astral_finisher_ready: bool,
    pub player_within_hud_range: bool,
}

impl Default for BreachArchonTitanMiniBoss {
    fn default() -> Self {
        Self::inactive()
    }
}

impl BreachArchonTitanMiniBoss {
    pub fn inactive() -> Self {
        let dummy = AegisWardNode {
            alive: false,
            hp: 0.0,
            max_hp: BREACH_AEGIS_PYLON_HP,
            orbit_phase: 0.0,
            world_pos: Vec3::ZERO,
            hurt_flash: 0.0,
        };
        Self {
            active: false,
            aggro_engaged: false,
            defeated: false,
            victory_pending_claim: false,
            pos: Vec3::new(54.0, 10.6, 0.0),
            home_pos: Vec3::new(54.0, 10.6, 0.0),
            yaw: -std::f32::consts::FRAC_PI_2,
            hp: BREACH_ARCHON_TITAN_MAX_HP,
            max_hp: BREACH_ARCHON_TITAN_MAX_HP,
            aegis_pylons: [dummy; 3],
            attack_cooldown: 1.8,
            stagger_timer: 0.0,
            hurt_flash: 0.0,
            clock: 0.0,
            astral_finisher_ready: false,
            player_within_hud_range: false,
        }
    }

    pub fn spawn_at(center: Vec3) -> Self {
        let mut t = Self::inactive();
        t.active = true;
        t.pos = center;
        t.home_pos = center;
        t.hp = BREACH_ARCHON_TITAN_MAX_HP;
        t.max_hp = BREACH_ARCHON_TITAN_MAX_HP;
        for i in 0..3 {
            let ang = (i as f32) * (std::f32::consts::TAU / 3.0);
            let (s, c) = ang.sin_cos();
            t.aegis_pylons[i] = AegisWardNode {
                alive: true,
                hp: BREACH_AEGIS_PYLON_HP,
                max_hp: BREACH_AEGIS_PYLON_HP,
                orbit_phase: ang,
                world_pos: center + Vec3::new(c * 4.1, 0.45, s * 4.1),
                hurt_flash: 0.0,
            };
        }
        t
    }

    pub fn active_pylon_count(&self) -> usize {
        self.aegis_pylons.iter().filter(|p| p.alive).count()
    }

    pub fn hp_fraction(&self) -> f32 {
        if !self.active || self.defeated {
            0.0
        } else {
            (self.hp / self.max_hp.max(1.0)).clamp(0.0, 1.0)
        }
    }
}

/// Milestone v2.5 3-Stage Cross-District Navier Falls Story Contract (*Operation: Floodgate Breach*):
/// - Stage 1 (`D3 Subterranean Monorail Sump`): Shatter Under-River Floodgate Conduit `(0.0, -6.2, 0.0)` -> `NeonRainSquall`
/// - Stage 2 (`D1 North Dam Waterfall Crest`): Shatter Twin Spillway Surge Relays `(+-11.5, 20.8, 40.5)` -> `HydroElectricalStorm`
/// - Stage 3 (`D4 Blacksite-7 Surface Breach Plaza`): Defeat *The Breach Plaza Archon Titan* `(54.0, 10.6, 0.0)`!
#[derive(Clone, Debug)]
pub struct NavierStoryContract {
    pub active: bool,
    pub stage: u8, // 0=Inactive, 1=Sump Conduit, 2=North Dam Twin Relays, 3=Breach Archon Titan, 4=Cleared
    pub sump_conduit: AegisWardNode,
    pub dam_relays: [AegisWardNode; 2],
    pub pending_stage1_claim: bool,
    pub pending_stage2_claim: bool,
    pub pending_weather_escalation: Option<u8>,
}

impl Default for NavierStoryContract {
    fn default() -> Self {
        Self::inactive()
    }
}

impl NavierStoryContract {
    pub fn inactive() -> Self {
        let dummy = AegisWardNode {
            alive: false,
            hp: 0.0,
            max_hp: STORY_DAM_RELAY_HP,
            orbit_phase: 0.0,
            world_pos: Vec3::ZERO,
            hurt_flash: 0.0,
        };
        Self {
            active: false,
            stage: 0,
            sump_conduit: AegisWardNode {
                alive: false,
                hp: 0.0,
                max_hp: STORY_SUMP_CONDUIT_HP,
                orbit_phase: 0.0,
                world_pos: Vec3::new(0.0, -6.2, 0.0),
                hurt_flash: 0.0,
            },
            dam_relays: [dummy; 2],
            pending_stage1_claim: false,
            pending_stage2_claim: false,
            pending_weather_escalation: None,
        }
    }

    pub fn active_dam_relay_count(&self) -> usize {
        self.dam_relays.iter().filter(|r| r.alive).count()
    }
}

#[derive(Clone, Debug)]
pub struct BossAndGauntletDirector {
    pub tpl_ids: BossGauntletTemplateIds,
    pub boss: OssuaryColossusBoss,
    pub monolith: SentientEscherMonolithBoss,
    pub singularity: CognitiveSingularityBoss,
    pub harbor_warden: HarborLeviathanMiniBoss,
    pub breach_titan: BreachArchonTitanMiniBoss,
    pub story_contract: NavierStoryContract,
    pub stairwell_oculars: Vec<AegisWardNode>,
    pub act3_prism_locks: Vec<AegisWardNode>,
    pub ziplines: Vec<SkylineZiplineCable>,
    pub active_zipline: Option<ActiveZiplineRide>,
    pub zipline_detach_cooldown: f32,
    pub zipline_sky_strikes: u32,
    pub pillars: Vec<LoadBearingPillar>,
    pub facades: Vec<DestructibleFacadeWall>,
    pub hydro_pylons: Vec<VolatileHydroPylon>,
    pub skybridges: Vec<DestructibleSkybridgeSpan>,
    pub domino_chain_collapses: u32,
    pub skybridge_collapses: u32,
    pub testbed_stratum_cursor: u8,
    pub gauntlet: SabotageGauntletState,
    pub style: BreachStyleDirector,
    pub debrief: MissionDebriefCard,
    pub profile: TurynProfileSave,
    pub mission_timer_sec: f32,
    pub status_banner: String,
    pub status_timer: f32,
    last_observed_csg_cursor: usize,
    last_observed_kills: u32,
    last_observed_shatters: u32,
    last_observed_astral: u32,
    last_observed_ringouts: u32,
    last_observed_ricochets: u32,
    last_observed_whips: u32,
}

impl BossAndGauntletDirector {
    pub fn new(meshes: &mut MeshWorld, profile_path: Option<&Path>) -> Self {
        let tpl_ids = register_boss_gauntlet_templates(meshes);
        let profile = profile_path
            .map(TurynProfileSave::load_from_disk)
            .unwrap_or_default();
        Self {
            tpl_ids,
            boss: OssuaryColossusBoss::inactive(),
            monolith: SentientEscherMonolithBoss::inactive(),
            singularity: CognitiveSingularityBoss::inactive(),
            harbor_warden: HarborLeviathanMiniBoss::inactive(),
            breach_titan: BreachArchonTitanMiniBoss::inactive(),
            story_contract: NavierStoryContract::inactive(),
            stairwell_oculars: Vec::new(),
            act3_prism_locks: Vec::new(),
            ziplines: Vec::new(),
            active_zipline: None,
            zipline_detach_cooldown: 0.0,
            zipline_sky_strikes: 0,
            pillars: Vec::new(),
            facades: Vec::new(),
            hydro_pylons: Vec::new(),
            skybridges: Vec::new(),
            domino_chain_collapses: 0,
            skybridge_collapses: 0,
            testbed_stratum_cursor: 0,
            gauntlet: SabotageGauntletState::default(),
            style: BreachStyleDirector::new(),
            debrief: MissionDebriefCard::default(),
            profile,
            mission_timer_sec: 0.0,
            status_banner: String::new(),
            status_timer: 0.0,
            last_observed_csg_cursor: 0,
            last_observed_kills: 0,
            last_observed_shatters: 0,
            last_observed_astral: 0,
            last_observed_ringouts: 0,
            last_observed_ricochets: 0,
            last_observed_whips: 0,
        }
    }

    pub fn clear_encounter(&mut self) {
        self.boss = OssuaryColossusBoss::inactive();
        self.monolith = SentientEscherMonolithBoss::inactive();
        self.singularity = CognitiveSingularityBoss::inactive();
        self.harbor_warden = HarborLeviathanMiniBoss::inactive();
        self.breach_titan = BreachArchonTitanMiniBoss::inactive();
        self.story_contract = NavierStoryContract::inactive();
        self.stairwell_oculars.clear();
        self.act3_prism_locks.clear();
        self.ziplines.clear();
        self.active_zipline = None;
        self.zipline_detach_cooldown = 0.0;
        self.pillars.clear();
        self.facades.clear();
        self.hydro_pylons.clear();
        self.skybridges.clear();
        self.gauntlet = SabotageGauntletState::default();
        self.debrief.open = false;
        self.mission_timer_sec = 0.0;
        self.status_banner.clear();
        self.status_timer = 0.0;
    }

    pub fn sync_combat_counters(&mut self, world: &SdfCsgWorld, combat: &CombatArenaState) {
        self.last_observed_csg_cursor = world.write_cursor;
        self.last_observed_kills = combat.kills;
        self.last_observed_shatters = combat.armor_shatters;
        self.last_observed_astral = combat.astral_extractions;
        self.last_observed_ringouts = combat.skyline_ringouts;
        self.last_observed_ricochets = combat.astrolabe_ricochets;
    }

    /// Milestone v2.6.0 Atomic `WorldTransitionGuard` (Fixes REC #027 F9/Slot-Load Cross-Biome Leak):
    /// Atomically purges all encounter bosses, Navier ziplines, facades, pillars, hydro-pylons, and
    /// stale `skybridge_span_mesh` colliders in `meshes.interactive_colliders`, then repopulates
    /// Navier Falls destructibles iff `world.biome == NavierFallsCity && !is_hub_world`!
    pub fn clear_encounter_and_colliders(&mut self, meshes: &mut MeshWorld) {
        self.clear_encounter();
        self.sync_skybridge_colliders(meshes);
    }

    pub fn sync_on_world_transition(
        &mut self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        is_hub_world: bool,
        harbor_warden_cleared: bool,
    ) {
        self.clear_encounter();
        combat.current_biome = world.biome;
        combat.pending_combat_logs.clear();
        if world.biome == crate::sdf_csg_world::ArenaBiome::NavierFallsCity && !is_hub_world {
            self.populate_navier_falls_destructibles(world, combat);
            if harbor_warden_cleared {
                self.harbor_warden.active = false;
                self.harbor_warden.defeated = true;
            }
        }
        self.sync_skybridge_colliders(meshes);
        self.sync_combat_counters(world, combat);
    }

    /// Spawns a Load-Bearing Containment Pillar AND stamps its reinforced `AddBox` CSG base plinth!
    pub fn add_load_bearing_pillar(
        &mut self,
        world: &mut SdfCsgWorld,
        base_pos: Vec3,
        yaw: f32,
        scale: f32,
    ) {
        // Ensure a solid 1.45m reinforced concrete base plinth exists in the 3D SDF so all 6 base
        // anchor probes start solidly grounded (`eval_sdf < 0.0`) until Turyn carves them out!
        let plinth_center = Vec3::new(base_pos.x, base_pos.y + 0.72, base_pos.z);
        let already_has_plinth = world.brushes.iter().any(|b| {
            matches!(b.op, crate::sdf_csg_world::CsgEditOp::AddBox)
                && (b.center - plinth_center).len_sq() < 0.05
        });
        if !already_has_plinth {
            world.push_add_box(plinth_center, 1.35 * scale.max(0.75));
        }
        self.pillars
            .push(LoadBearingPillar::new(base_pos, yaw, scale));
        self.last_observed_csg_cursor = world.write_cursor;
    }

    /// Populates `Navier Falls` Open-Sky Hydro-Metropolis with 4 Load-Bearing Overpass/Arcade
    /// Columns, 4 Elevated Destructible Skyscraper Facade Slabs, and 5 Volatile Hydro-Capacitor
    /// Street Pylons arranged for multi-beat Domino Chain-Demolitions!
    pub fn sync_skybridge_colliders(&self, meshes: &mut MeshWorld) {
        let sb_tpl = self.tpl_ids.skybridge_span_mesh;
        meshes
            .interactive_colliders
            .retain(|inst| inst.mesh_idx != sb_tpl);
        for sb in &self.skybridges {
            if matches!(sb.state, SkybridgeState::Intact | SkybridgeState::Buckling) {
                let hue = if sb.hurt_flash > 0.01 {
                    0.95
                } else if sb.state == SkybridgeState::Buckling {
                    0.86
                } else {
                    0.16
                };
                meshes.interactive_colliders.push(MeshInstance::new(
                    sb_tpl,
                    sb.pos,
                    sb.yaw,
                    sb.scale,
                    hue,
                ));
            }
        }
        meshes.gpu_dirty = true;
        meshes.rebuild_static_tlas();
    }

    pub fn populate_navier_falls_destructibles(
        &mut self,
        world: &mut SdfCsgWorld,
        combat: &CombatArenaState,
    ) {
        self.clear_encounter();
        self.style.reset_mission();
        // 1. 4 Load-Bearing Boulevard Arcade & Highway Overpass Support Columns (Stratum 0)
        for &(px, pz, pyaw) in &[
            (-6.8f32, -5.5f32, 0.35f32),
            (6.8f32, -5.5f32, -0.35f32),
            (-16.6f32, -16.5f32, 0.85f32),
            (16.6f32, 8.5f32, -0.85f32),
        ] {
            self.add_load_bearing_pillar(world, Vec3::new(px, 0.0, pz), pyaw, 1.04);
        }
        // 2. 8 Multi-Altitude Skyscraper Facade, Penthouse Cornice & Spire Water-Tower Slabs (Strata 1..3 -> Street/Terraces!)
        for &(fx, fy, fz, fyaw, fgnd) in &[
            (-17.2f32, 5.8f32, -14.5f32, 1.5708f32, 0.0f32),
            (17.2f32, 5.8f32, -14.5f32, -1.5708f32, 0.0f32),
            (-17.2f32, 6.2f32, 6.5f32, 1.5708f32, 0.0f32),
            (17.2f32, 6.2f32, 6.5f32, -1.5708f32, 0.0f32),
            // High-Altitude Penthouse Cornice & Spire Water-Tower Slabs plunging 15–20m!
            (-19.8f32, 19.8f32, -18.0f32, 1.5708f32, 0.0f32),
            (19.8f32, 19.8f32, -18.0f32, -1.5708f32, 0.0f32),
            (-21.2f32, 26.8f32, 0.0f32, 1.5708f32, 11.6f32),
            (21.2f32, 26.8f32, 0.0f32, -1.5708f32, 11.6f32),
        ] {
            self.facades
                .push(DestructibleFacadeWall::new(Vec3::new(fx, fy, fz), fyaw, 1.08, fgnd));
        }
        // 3. 4 Walkable & Collapsible Multi-Story Steel-Truss Rooftop Skybridges (Stratum 1 y=11.6m & Stratum 2 y=19.6m!)
        for &(bx, by, bz, byaw, bsc, bgnd) in &[
            (-13.2f32, 11.55f32, -9.0f32, 0.0f32, 1.12f32, 0.0f32),
            (13.2f32, 11.55f32, 9.0f32, 0.0f32, 1.12f32, 0.0f32),
            (-13.8f32, 19.55f32, -18.0f32, 0.0f32, 1.18f32, 0.0f32),
            (13.8f32, 19.55f32, 18.0f32, 0.0f32, 1.18f32, 0.0f32),
            // Expansion II Outer Transit Boulevard Collapsible Skybridges (`|x| = 53.5m`)!
            (-53.5f32, 19.55f32, -18.0f32, 0.0f32, 1.22f32, 8.43f32),
            (53.5f32, 19.55f32, 18.0f32, 0.0f32, 1.22f32, 8.43f32),
        ] {
            self.skybridges
                .push(DestructibleSkybridgeSpan::new(Vec3::new(bx, by, bz), byaw, bsc, bgnd));
        }
        // Expansion II Outer Twin-Spire Facade Slabs (`|x| = 60.5m`)
        for &(fx, fy, fz, fyaw, fgnd) in &[
            (-60.4f32, 18.8f32, 0.0f32, 1.5708f32, 0.0f32),
            (60.4f32, 18.8f32, 0.0f32, -1.5708f32, 0.0f32),
        ] {
            self.facades
                .push(DestructibleFacadeWall::new(Vec3::new(fx, fy, fz), fyaw, 1.14, fgnd));
        }
        // 4. 12 Volatile Navier Hydro-Capacitor Pylons across Street, Overpass, Penthouse, Dam Crest, Outer Viaducts & Harbor Pier!
        for &(hx, hy, hz) in &[
            (-8.4f32, 0.0f32, -14.8f32),
            (-6.4f32, 0.0f32, -3.2f32),
            (6.4f32, 0.0f32, -3.2f32),
            (15.6f32, 0.0f32, -14.2f32),
            (0.0f32, 5.2f32, 1.0f32),
            (-18.6f32, 11.6f32, -9.0f32),
            (-19.8f32, 19.6f32, -18.0f32),
            (19.8f32, 19.6f32, 18.0f32),
            (0.0f32, 19.6f32, 40.2f32),
            (-54.0f32, 8.43f32, 0.0f32),
            (54.0f32, 8.43f32, 0.0f32),
            (0.0f32, 0.0f32, -61.5f32),
        ] {
            self.hydro_pylons
                .push(VolatileHydroPylon::new(Vec3::new(hx, hy, hz)));
        }
        // 5. Milestone v2.0: 6 Bidirectional `1,360 UPS` (`34.0 m/s`) Motorized Skyline Ziplines across the 176m x 168m Metropolis!
        self.ziplines = vec![
            SkylineZiplineCable {
                id: 1,
                anchor_a: Vec3::new(0.0, 17.2, -67.2),
                anchor_b: Vec3::new(-18.8, 12.0, -20.0),
                label: "HARBOR LIGHTHOUSE <-> WEST PODIUM TERRACE",
            },
            SkylineZiplineCable {
                id: 2,
                anchor_a: Vec3::new(-19.2, 12.2, -12.0),
                anchor_b: Vec3::new(21.0, 20.0, 12.0),
                label: "WEST PODIUM <-> EAST PENTHOUSE SKY-PLAZA",
            },
            SkylineZiplineCable {
                id: 3,
                anchor_a: Vec3::new(-53.5, 9.0, -18.0),
                anchor_b: Vec3::new(-24.6, 27.2, -18.0),
                label: "WEST OUTER VIADUCT <-> UPPER CITADEL SPIRE",
            },
            SkylineZiplineCable {
                id: 4,
                anchor_a: Vec3::new(63.2, 35.1, 0.0),
                anchor_b: Vec3::new(21.2, 20.0, 0.0),
                label: "EAST TWIN-SPIRE CROWN <-> CROSS-GORGE SKYBRIDGE",
            },
            SkylineZiplineCable {
                id: 5,
                anchor_a: Vec3::new(-24.2, 27.2, 18.0),
                anchor_b: Vec3::new(-4.5, 20.0, 39.5),
                label: "UPPER SPIRE HELIPAD <-> NORTH DAM WATERFALL CREST",
            },
            SkylineZiplineCable {
                id: 6,
                anchor_a: Vec3::new(-62.5, 19.0, -24.0),
                anchor_b: Vec3::new(-11.5, 1.2, -56.0),
                label: "WEST OUTER TWIN-SPIRE <-> SOUTH HARBOR ESPLANADE",
            },
        ];
        // 6. Milestone v2.4 District 2 Mini-Boss: The Hydro-Harbor Leviathan Warden (`1,650 HP`)!
        self.harbor_warden = HarborLeviathanMiniBoss::spawn_at(Vec3::new(0.0, 4.8, -58.5));
        self.sync_combat_counters(world, combat);
        self.status_banner = "NAVIER V2.9: WARP-DRS + MONORAILS + PREFABS".to_string();
        self.status_timer = 4.2;
    }

    /// Attempts to latch Turyn onto the nearest Motorized Skyline Zipline (`F` / `Xbox R3` or `RMB` / `LT`)!
    pub fn try_latch_skyline_zipline(
        &mut self,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if self.ziplines.is_empty() || self.active_zipline.is_some() || self.zipline_detach_cooldown > 0.0 {
            return false;
        }
        let eye = player.eye_pos(cfg);
        let (look_dir, _, _) = player.camera_basis();
        let mut best: Option<(usize, f32, f32, f32)> = None; // (idx, score_dist, t_m, len_m)

        for (ci, cab) in self.ziplines.iter().enumerate() {
            let (cp, t_m, len_m) = cab.closest_point(eye);
            let d_near = (cp - eye).len();
            let d_a = (cab.anchor_a - eye).len();
            let d_b = (cab.anchor_b - eye).len();
            let mut valid = d_near <= 4.35 || d_a <= 4.5 || d_b <= 4.5;
            if !valid && d_near <= 12.5 {
                let to_cp = (cp - eye).normalized_or(look_dir);
                if to_cp.dot(look_dir) >= 0.90 {
                    valid = true;
                }
            }
            if valid && best.map(|(_, bd, _, _)| d_near < bd).unwrap_or(true) {
                best = Some((ci, d_near, t_m, len_m));
            }
        }

        if let Some((ci, _, t_m, len_m)) = best {
            let cab = &self.ziplines[ci];
            let ab_dir = (cab.anchor_b - cab.anchor_a).normalized_or(Vec3::new(0.0, 0.0, 1.0));
            let dir_sign = if t_m <= 2.2 {
                1.0
            } else if t_m >= len_m - 2.2 {
                -1.0
            } else if look_dir.dot(ab_dir) >= 0.0 {
                1.0
            } else {
                -1.0
            };
            let start_t = t_m.clamp(0.6, (len_m - 0.6).max(0.6));
            self.active_zipline = Some(ActiveZiplineRide {
                cable_idx: ci,
                dir_sign,
                progress_m: start_t,
                len_m,
            });
            player.snap_gravity_instant(Vec3::UP);
            player.grapple_anchor = None;
            player.grounded = false;
            player.dash_charges = 2.0;
            sfx_out.push(SfxEvent::local(SfxKind::ZiplineLatch));
            self.status_banner = format!(
                "LATCHED ZIPLINE #{}: {} (SPACE/A = 1360-UPS SUPER-VAULT!)",
                cab.id, cab.label
            );
            self.status_timer = 2.8;
            logs.log(
                time_sec,
                LogCategory::World,
                &format!("LATCHED SKYLINE ZIPLINE #{}: {}", cab.id, cab.label),
            );
            true
        } else {
            false
        }
    }

    /// Steps active `1,360 UPS` Motorized Skyline Zipline traversal & Space/Xbox-A Super-Vault!
    pub fn step_skyline_zipline_ride(
        &mut self,
        dt: f32,
        jump_pressed: bool,
        player: &mut PlayerState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if self.zipline_detach_cooldown > 0.0 {
            self.zipline_detach_cooldown = (self.zipline_detach_cooldown - dt).max(0.0);
        }
        let mut ride = match self.active_zipline {
            Some(r) => r,
            None => return,
        };
        if ride.cable_idx >= self.ziplines.len() {
            self.active_zipline = None;
            return;
        }
        let cab = self.ziplines[ride.cable_idx];
        let ab = cab.anchor_b - cab.anchor_a;
        let len = ab.len().max(0.5);
        let unit_ab = ab * (1.0 / len);
        let travel_dir = unit_ab * ride.dir_sign;
        // Downhill slope boost pushes motorized carrier up to 42.5 m/s (1,360 UPS)!
        let slope_boost = (-travel_dir.y).clamp(-0.15, 0.35) * 18.0;
        let zip_speed = (ZIPLINE_BASE_SPEED_MPS + slope_boost).clamp(43.5, 52.0);

        if jump_pressed {
            // Zipline Super-Vault: Launches Turyn off the cable at ~1,360 UPS with fresh double-dash!
            self.active_zipline = None;
            self.zipline_detach_cooldown = 0.28;
            player.vel = Vec3::new(travel_dir.x, travel_dir.y.max(0.0), travel_dir.z) * (zip_speed * 1.12) + Vec3::new(0.0, 11.4, 0.0);
            player.grounded = false;
            player.dash_charges = 2.0;
            if player.speed_ups() > player.peak_speed_ups {
                player.peak_speed_ups = player.speed_ups();
            }
            self.style.award(
                145.0,
                "1360-UPS ZIPLINE SUPER-VAULT!",
                time_sec,
                logs,
                sfx_out,
            );
            sfx_out.push(SfxEvent::local(SfxKind::ZiplineSuperVault));
            return;
        }

        ride.progress_m += ride.dir_sign * zip_speed * dt;
        let cable_pt = cab.anchor_a + unit_ab * ride.progress_m.clamp(0.0, len);
        player.prev_pos = player.pos;
        player.pos = cable_pt - Vec3::new(0.0, 1.82, 0.0);
        player.vel = travel_dir * zip_speed;
        player.grounded = false;
        player.grapple_anchor = Some(cable_pt);
        if player.speed_ups() > player.peak_speed_ups {
            player.peak_speed_ups = player.speed_ups();
        }

        if (ride.dir_sign > 0.0 && ride.progress_m >= len - 0.65)
            || (ride.dir_sign < 0.0 && ride.progress_m <= 0.65)
        {
            self.active_zipline = None;
            self.zipline_detach_cooldown = 0.32;
            player.grapple_anchor = None;
            player.pos = cable_pt + Vec3::new(0.0, 0.35, 0.0);
            player.vel = travel_dir * (zip_speed * 0.72) + Vec3::new(0.0, 5.8, 0.0);
            sfx_out.push(SfxEvent::local(SfxKind::Land));
        } else {
            self.active_zipline = Some(ride);
        }
    }

    /// Live Navier Falls Scaling Testbed Action (`J` Key / Pause Deck):
    /// Cycles Turyn across the 4 vertical rooftop strata (`11.6m` Podium Avenue -> `19.6m` Cross-Gorge
    /// Penthouse Skybridge -> `26.8m` Upper Spire Helipad -> `19.6m` North Dam Waterfall Crest),
    /// restores collapsed rooftop skybridges/capacitors, and deploys a fresh rooftop combat squad!
    pub fn trigger_navier_skyline_testbed_burst(
        &mut self,
        player: &mut PlayerState,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let tier = self.testbed_stratum_cursor % 6;
        self.testbed_stratum_cursor = self.testbed_stratum_cursor.wrapping_add(1);
        self.active_zipline = None;
        let (warp_pos, warp_yaw, label) = match tier {
            0 => (
                Vec3::new(-19.6, 12.1, -18.0),
                0.45f32,
                "STRATUM 1 (Y=11.6M): PODIUM ROOFTOP AVENUE & PENTHOUSE LOBBY",
            ),
            1 => (
                Vec3::new(-8.5, 20.1, 0.0),
                1.15f32,
                "STRATUM 2 (Y=19.6M): 43M CROSS-GORGE PENTHOUSE SKYBRIDGE",
            ),
            2 => (
                Vec3::new(-24.2, 27.3, -18.0),
                0.55f32,
                "STRATUM 3 (Y=26.8M): UPPER CITADEL SPIRE HELIPAD",
            ),
            3 => (
                Vec3::new(0.0, 20.1, 40.5),
                std::f32::consts::PI,
                "DAM CREST: 28M WATERFALL OVERLOOK",
            ),
            4 => {
                if !self.harbor_warden.active || self.harbor_warden.defeated {
                    self.harbor_warden = HarborLeviathanMiniBoss::spawn_at(Vec3::new(0.0, 4.8, -58.5));
                }
                // Stage 5: Expansion II Harbor Lighthouse & 3-Beacon Cross-District Skyline Relay Sabotage Contract!
                self.gauntlet = SabotageGauntletState {
                    active: true,
                    anchors: vec![
                        RealityAnchorPylon {
                            id: 1,
                            pos: Vec3::new(0.0, 0.0, -52.0),
                            hp: 180.0,
                            max_hp: 180.0,
                            severed: false,
                            hurt_flash: 0.0,
                        },
                        RealityAnchorPylon {
                            id: 2,
                            pos: Vec3::new(0.0, 19.6, 0.0),
                            hp: 180.0,
                            max_hp: 180.0,
                            severed: false,
                            hurt_flash: 0.0,
                        },
                        RealityAnchorPylon {
                            id: 3,
                            pos: Vec3::new(54.0, 8.43, 14.0),
                            hp: 180.0,
                            max_hp: 180.0,
                            severed: false,
                            hurt_flash: 0.0,
                        },
                    ],
                    time_limit_sec: 85.0,
                    elapsed_sec: 0.0,
                    extraction_pos: Vec3::new(0.0, 20.2, 39.5),
                    extraction_unlocked: false,
                    completed: false,
                    failed_timeout: false,
                };
                (
                    Vec3::new(0.0, 1.1, -63.0),
                    0.0f32,
                    "EXPANSION II HARBOR PIER & 3-BEACON CROSS-DISTRICT RELAY (<85S)!",
                )
            }
            _ => (
                Vec3::new(-10.5, -6.95, 0.0),
                std::f32::consts::FRAC_PI_2,
                "D3 SUMP VAULT: UNDER-RIVER RELIC ALTAR",
            ),
        };
        player.snap_gravity_instant(Vec3::UP);
        player.pos = warp_pos;
        player.prev_pos = warp_pos;
        player.vel = Vec3::ZERO;
        player.yaw = warp_yaw;
        player.pitch = -0.10;
        player.dash_charges = 2.0;
        player.grapple_anchor = None;

        // Re-arm any collapsed skybridges or detonated rooftop capacitors for repeatable destruction stress testing!
        for sb in &mut self.skybridges {
            if sb.state == SkybridgeState::Collapsed {
                sb.pos.y = sb.anchor_left.y;
                sb.hp = sb.max_hp;
                sb.fall_vel_y = 0.0;
                sb.state = SkybridgeState::Intact;
            }
        }
        for hp in &mut self.hydro_pylons {
            if hp.detonated && hp.pos.y >= 10.0 {
                hp.detonated = false;
                hp.hp = hp.max_hp;
                hp.chain_fuse = -1.0;
            }
        }
        self.sync_skybridge_colliders(meshes);

        combat.last_player_y = warp_pos.y;
        if combat.enemies.len() < 8 {
            combat.spawn_next_wave(world.biome);
        }
        self.sync_combat_counters(world, combat);
        self.status_banner = format!("SKYLINE TESTBED -> {}", label);
        self.status_timer = 3.8;
        sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
        logs.log(
            time_sec,
            LogCategory::World,
            &format!("NAVIER SKYLINE TESTBED WARP -> {}", label),
        );
    }

    /// Starts the Act I Vertical-Slice Boss Encounter: *Sector 7 Polyhedral Ossuary Colossus*!
    pub fn start_colossus_boss_encounter(
        &mut self,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
    ) {
        self.clear_encounter();
        self.style.reset_mission();
        // Hover towering Colossus unobstructed in the front Sector-7 Magma Containment Vault!
        self.boss = OssuaryColossusBoss::spawn_at(Vec3::new(0.0, 5.4, -7.8));

        // 4 Load-Bearing Containment Shaft Pillars flanking the Colossus basin — blast their
        // concrete plinths with 3:CSG orbs or X/LB Telekinetic Wall-Rip to topple them onto the Boss!
        for &(px, pz, pyaw) in &[
            (-5.4f32, -9.8f32, 0.45f32),
            (5.4f32, -9.8f32, -0.45f32),
            (-5.8f32, -5.2f32, 2.35f32),
            (5.8f32, -5.2f32, -2.35f32),
        ] {
            self.add_load_bearing_pillar(world, Vec3::new(px, 0.0, pz), pyaw, 1.05);
        }

        combat.ai_enabled = true;
        combat.wave = 1;
        self.sync_combat_counters(world, combat);
        self.status_banner =
            "OSSUARY COLOSSUS [4 WARDS / PILLARS]".to_string();
        self.status_timer = 4.2;
        logs.log(
            time_sec,
            LogCategory::Combat,
            "BOSS ENGAGED: SECTOR-7 POLYHEDRAL OSSUARY COLOSSUS (2400HP)",
        );
    }

    /// Starts the High-Replay *Containment Breach Sabotage Gauntlet* (`S-OMEGA` Contract)!
    pub fn start_breach_gauntlet_encounter(
        &mut self,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
    ) {
        self.clear_encounter();
        self.style.reset_mission();

        let anchor_coords = [
            Vec3::new(-7.2, 0.0, -8.0),
            Vec3::new(7.2, 0.0, -8.0),
            Vec3::new(-6.8, 0.0, 14.5),
            Vec3::new(6.8, 0.0, 14.5),
        ];
        let mut anchors = Vec::with_capacity(4);
        for (idx, &ap) in anchor_coords.iter().enumerate() {
            anchors.push(RealityAnchorPylon {
                id: (idx + 1) as u8,
                pos: ap,
                hp: REALITY_ANCHOR_MAX_HP,
                max_hp: REALITY_ANCHOR_MAX_HP,
                severed: false,
                hurt_flash: 0.0,
            });
        }
        self.gauntlet = SabotageGauntletState {
            active: true,
            anchors,
            time_limit_sec: 90.0,
            elapsed_sec: 0.0,
            extraction_pos: Vec3::new(0.0, 1.5, 21.0),
            extraction_unlocked: false,
            completed: false,
            failed_timeout: false,
        };

        // 2 Tactical Load-Bearing Pillars guarding the mid-corridor choke points!
        self.add_load_bearing_pillar(world, Vec3::new(-5.8, 0.0, 4.0), 0.3, 1.0);
        self.add_load_bearing_pillar(world, Vec3::new(5.8, 0.0, 4.0), -0.3, 1.0);

        combat.ai_enabled = true;
        self.sync_combat_counters(world, combat);
        self.status_banner =
            "BREACH: 2/4 ANCHORS | 58.6S LEFT"
                .to_string();
        self.status_timer = 4.0;
        logs.log(
            time_sec,
            LogCategory::World,
            "BREACH GAUNTLET STARTED: 4 REALITY ANCHORS | 90.0S LIMIT",
        );
    }

    /// Returns `(hp_fraction, phase_u8)` for whichever Act I, Act II, or Act III Boss is currently active!
    pub fn active_boss_hud_state(&self) -> (f32, u8) {
        if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
            (self.singularity.hp_fraction(), self.singularity.phase as u8)
        } else if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
            (self.monolith.hp_fraction(), self.monolith.phase as u8)
        } else if self.breach_titan.active
            && !self.breach_titan.defeated
            && (self.breach_titan.aggro_engaged || self.breach_titan.player_within_hud_range)
        {
            let ph = if self.breach_titan.hp <= self.breach_titan.max_hp * 0.50 { 2 } else { 1 };
            (self.breach_titan.hp_fraction(), ph)
        } else if self.harbor_warden.active
            && !self.harbor_warden.defeated
            && (self.harbor_warden.aggro_engaged || self.harbor_warden.player_within_hud_range)
        {
            let ph = if self.harbor_warden.hp <= self.harbor_warden.max_hp * 0.50 { 2 } else { 1 };
            (self.harbor_warden.hp_fraction(), ph)
        } else {
            (self.boss.hp_fraction(), self.boss.phase as u8)
        }
    }

    /// Launches or focuses the 3-Stage Cross-District Navier Falls Story Contract (*Operation: Floodgate Breach*, Key `0`)!
    pub fn start_or_focus_navier_story_contract(
        &mut self,
        resume_stage: u8,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> u8 {
        if self.story_contract.active && (1..=3).contains(&self.story_contract.stage) {
            let stg = self.story_contract.stage;
            self.status_banner = match stg {
                1 => "CONTRACT 1/3: SHATTER D3 SUMP CONDUIT (Y=-6.2M)".to_string(),
                2 => format!(
                    "CONTRACT 2/3: D1 DAM SURGE RELAYS ({}/2 LEFT)",
                    self.story_contract.active_dam_relay_count()
                ),
                _ => "CONTRACT 3/3: DEFEAT D4 BREACH ARCHON TITAN!".to_string(),
            };
            self.status_timer = 3.8;
            sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
            return stg;
        }

        let target_stage = if (1..=3).contains(&resume_stage) {
            resume_stage
        } else {
            1
        };
        let mut sc = NavierStoryContract::inactive();
        sc.active = true;
        sc.stage = target_stage;
        if target_stage == 1 {
            sc.sump_conduit = AegisWardNode {
                alive: true,
                hp: STORY_SUMP_CONDUIT_HP,
                max_hp: STORY_SUMP_CONDUIT_HP,
                orbit_phase: 0.0,
                world_pos: Vec3::new(0.0, -6.2, 0.0),
                hurt_flash: 0.0,
            };
            self.breach_titan = BreachArchonTitanMiniBoss::inactive();
            self.status_banner = "CONTRACT 1/3: D3 SUMP FLOODGATE CONDUIT!".to_string();
        } else if target_stage == 2 {
            for (i, &rx) in [-11.5f32, 11.5f32].iter().enumerate() {
                sc.dam_relays[i] = AegisWardNode {
                    alive: true,
                    hp: STORY_DAM_RELAY_HP,
                    max_hp: STORY_DAM_RELAY_HP,
                    orbit_phase: (i as f32) * std::f32::consts::PI,
                    world_pos: Vec3::new(rx, 20.8, 40.5),
                    hurt_flash: 0.0,
                };
            }
            self.breach_titan = BreachArchonTitanMiniBoss::inactive();
            self.status_banner = "CONTRACT 2/3: D1 DAM TWIN SURGE RELAYS!".to_string();
        } else {
            self.breach_titan = BreachArchonTitanMiniBoss::spawn_at(Vec3::new(54.0, 10.6, 0.0));
            self.status_banner = "CONTRACT 3/3: D4 BREACH ARCHON TITAN!".to_string();
        }
        self.story_contract = sc;
        self.status_timer = 4.2;
        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
        logs.log(
            time_sec,
            LogCategory::World,
            &format!("OPERATION: FLOODGATE BREACH ACTIVE (STAGE {}/3)", target_stage),
        );
        target_stage
    }

    /// Emits high-priority F3 Cognitive Visor compass-and-distance beacon for the active Navier Story Contract!
    pub fn eval_story_contract_visor_beacon(
        &self,
        player_pos: Vec3,
        visor_active: bool,
        time_sec: f32,
        combat: &mut CombatArenaState,
    ) -> Option<String> {
        if !visor_active || !self.story_contract.active {
            return None;
        }
        let (lbl, tgt, col): (&'static str, Vec3, [f32; 3]) = match self.story_contract.stage {
            1 if self.story_contract.sump_conduit.alive => (
                "STG1 SUMP CONDUIT",
                self.story_contract.sump_conduit.world_pos,
                [0.35, 2.45, 1.55],
            ),
            2 => {
                let mut best_r: Option<Vec3> = None;
                for r in &self.story_contract.dam_relays {
                    if r.alive
                        && best_r
                            .map(|bp| (r.world_pos - player_pos).len() < (bp - player_pos).len())
                            .unwrap_or(true)
                    {
                        best_r = Some(r.world_pos);
                    }
                }
                ("STG2 DAM SURGE RELAY", best_r?, [0.40, 2.15, 2.55])
            }
            3 if self.breach_titan.active && !self.breach_titan.defeated => (
                "STG3 BREACH ARCHON TITAN",
                self.breach_titan.pos,
                [2.45, 0.65, 1.85],
            ),
            _ => return None,
        };
        let d = tgt - player_pos;
        let dist_m = d.len();
        let ang = d.x.atan2(d.z);
        let oct = ((ang / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8);
        let dir_str = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][oct as usize];
        let pulse = 0.82 + 0.18 * (time_sec * 6.5).sin();
        combat.fx_ring.push_flash_light(
            tgt + Vec3::new(0.0, 1.2, 0.0),
            8.5,
            [col[0] * pulse, col[1] * pulse, col[2] * pulse],
            1.85,
            0.05,
        );
        Some(format!("F3 CONTRACT: {} [{:.0}M {}]", lbl, dist_m, dir_str))
    }

    /// Populates Act III Episode (*Event: Infinity Core — Blacksite-7 Abyss*) with 4 Cognitive Prism
    /// Locks hovering over the Reactor Ring + 2 Load-Bearing Reactor Containment Pillars!
    pub fn start_act3_abyss_prism_locks(
        &mut self,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
    ) {
        self.clear_encounter();
        self.style.reset_mission();
        let prism_coords = [
            Vec3::new(-11.5, 2.8, -6.5),
            Vec3::new(11.5, 2.8, -6.5),
            Vec3::new(-11.5, 3.4, 8.5),
            Vec3::new(11.5, 3.4, 8.5),
        ];
        for (i, &pp) in prism_coords.iter().enumerate() {
            self.act3_prism_locks.push(AegisWardNode {
                alive: true,
                hp: 135.0,
                max_hp: 135.0,
                orbit_phase: (i as f32) * 1.57,
                world_pos: pp,
                hurt_flash: 0.0,
            });
        }
        self.add_load_bearing_pillar(world, Vec3::new(-10.5, 0.0, 0.0), 0.35, 1.05);
        self.add_load_bearing_pillar(world, Vec3::new(10.5, 0.0, 0.0), -0.35, 1.05);
        self.sync_combat_counters(world, combat);
        self.status_banner =
            "ACT III: EVENT INFINITY ABYSS [SHATTER 4 PRISM LOCKS -> NORTH SINGULARITY RIFT]"
                .to_string();
        self.status_timer = 4.6;
        logs.log(
            time_sec,
            LogCategory::World,
            "ACT III ENGAGED: EVENT INFINITY CORE (BLACKSITE-7 ABYSS | 4 COGNITIVE PRISM LOCKS)",
        );
    }

    /// Starts the Act III Campaign Finale Boss: *The Iridescent Cognitive Singularity* (`3,400 HP`)!
    pub fn start_singularity_boss_encounter(
        &mut self,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
    ) {
        self.clear_encounter();
        self.style.reset_mission();
        self.singularity = CognitiveSingularityBoss::spawn_at(Vec3::new(0.0, 6.2, 0.0));

        // 4 Load-Bearing Reactor Containment Pylons ringed around the 8.2m Abyss Pit!
        for &(px, pz, pyaw) in &[
            (-9.6f32, -5.8f32, 0.55f32),
            (9.6f32, -5.8f32, -0.55f32),
            (-9.6f32, 5.8f32, 2.55f32),
            (9.6f32, 5.8f32, -2.55f32),
        ] {
            self.add_load_bearing_pillar(world, Vec3::new(px, 0.0, pz), pyaw, 1.08);
        }

        combat.ai_enabled = true;
        combat.wave = 3;
        self.sync_combat_counters(world, combat);
        self.status_banner =
            "FINAL BOSS: IRIDESCENT COGNITIVE SINGULARITY [4 PRISM SHARDS | 6:ASTR BANK-SHOTS!]"
                .to_string();
        self.status_timer = 4.8;
        logs.log(
            time_sec,
            LogCategory::Combat,
            "FINAL BOSS ENGAGED: THE IRIDESCENT COGNITIVE SINGULARITY (3400HP | 4 PRISM SHARDS)",
        );
    }

    /// Populates Act II (*The Folding Escher Stairwell*) with 4 shootable Sentient Amber Ocular
    /// Gaze-Lock Wall Arrays watching the folding staircases + 2 destructible Load-Bearing Pillars!
    pub fn start_act2_stairwell_ocular_locks(
        &mut self,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
    ) {
        self.clear_encounter();
        self.style.reset_mission();
        let eye_coords = [
            Vec3::new(-9.5, 4.4, -6.5),
            Vec3::new(9.5, 4.4, -6.5),
            Vec3::new(-11.0, 6.8, 7.5),
            Vec3::new(11.0, 6.8, 7.5),
        ];
        for (i, &ep) in eye_coords.iter().enumerate() {
            self.stairwell_oculars.push(AegisWardNode {
                alive: true,
                hp: 115.0,
                max_hp: 115.0,
                orbit_phase: (i as f32) * 1.57,
                world_pos: ep,
                hurt_flash: 0.0,
            });
        }
        self.add_load_bearing_pillar(world, Vec3::new(-6.4, 0.0, 2.5), 0.35, 1.0);
        self.add_load_bearing_pillar(world, Vec3::new(6.4, 0.0, 2.5), -0.35, 1.0);
        self.sync_combat_counters(world, combat);
        self.status_banner =
            "ACT II: FOLDING ESCHER STAIRWELL [BLIND 4 OCULAR LOCKS -> NORTH RIFT]".to_string();
        self.status_timer = 4.5;
        logs.log(
            time_sec,
            LogCategory::World,
            "ACT II ENGAGED: THE FOLDING ESCHER STAIRWELL (4 SENTIENT OCULAR WALL ARRAYS)",
        );
    }

    /// Starts the Act II Megastructure Boss Encounter: *The Sentient Escher Monolith*!
    pub fn start_monolith_boss_encounter(
        &mut self,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
    ) {
        self.clear_encounter();
        self.style.reset_mission();
        self.monolith = SentientEscherMonolithBoss::spawn_at(Vec3::new(0.0, 6.2, -6.8));

        for &(px, pz, pyaw) in &[
            (-6.2f32, -10.2f32, 0.52f32),
            (6.2f32, -10.2f32, -0.52f32),
            (-6.5f32, -3.6f32, 2.40f32),
            (6.5f32, -3.6f32, -2.40f32),
        ] {
            self.add_load_bearing_pillar(world, Vec3::new(px, 0.0, pz), pyaw, 1.08);
        }

        combat.ai_enabled = true;
        combat.wave = 2;
        self.sync_combat_counters(world, combat);
        self.status_banner =
            "ACT II BOSS: SENTIENT ESCHER MONOLITH [6 OCULAR ARRAYS / SINGULARITY MAW]".to_string();
        self.status_timer = 4.5;
        logs.log(
            time_sec,
            LogCategory::Combat,
            "ACT II BOSS ENGAGED: THE SENTIENT ESCHER MONOLITH (2800HP | 6 OCULAR ARRAYS)",
        );
    }

    /// Evaluates hitscan ray damage against Boss Aegis Ward Nodes, Colossus Torso/Heart & Reality Anchors!
    #[allow(clippy::too_many_arguments)]
    pub fn apply_player_ray_damage(
        &mut self,
        ray: Ray3,
        max_dist: f32,
        base_damage: f32,
        weapon: WeaponSlot,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) -> Option<f32> {
        let mut best_t = max_dist;
        let mut hit_kind = 0u8; // 1 = Aegis(idx), 2 = BossCore/Torso, 3 = Anchor(idx)
        let mut hit_idx = 0usize;

        if self.boss.active && self.boss.phase != ColossusPhase::Defeated {
            for (i, node) in self.boss.aegis_nodes.iter().enumerate() {
                if !node.alive {
                    continue;
                }
                if let Some(t) = ray_sphere_hit(ray, node.world_pos, 1.25, best_t) {
                    best_t = t;
                    hit_kind = 1;
                    hit_idx = i;
                }
            }
            if let Some(t) = ray_sphere_hit(ray, self.boss.pos, 2.85, best_t) {
                best_t = t;
                hit_kind = 2;
            }
        }

        if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
            for (i, node) in self.monolith.ocular_nodes.iter().enumerate() {
                if !node.alive {
                    continue;
                }
                if let Some(t) = ray_sphere_hit(ray, node.world_pos, 1.30, best_t) {
                    best_t = t;
                    hit_kind = 4;
                    hit_idx = i;
                }
            }
            if let Some(t) = ray_sphere_hit(ray, self.monolith.pos, 3.25, best_t) {
                best_t = t;
                hit_kind = 5;
            }
        }

        if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
            for (i, shard) in self.singularity.prism_shards.iter().enumerate() {
                if !shard.alive {
                    continue;
                }
                if let Some(t) = ray_sphere_hit(ray, shard.world_pos, 1.38, best_t) {
                    best_t = t;
                    hit_kind = 10;
                    hit_idx = i;
                }
            }
            if let Some(t) = ray_sphere_hit(ray, self.singularity.pos, 3.35, best_t) {
                best_t = t;
                hit_kind = 11;
            }
        }
        if self.harbor_warden.active && !self.harbor_warden.defeated {
            for (i, sh) in self.harbor_warden.relay_shards.iter().enumerate() {
                if !sh.alive {
                    continue;
                }
                if let Some(t) = ray_sphere_hit(ray, sh.world_pos, 1.32, best_t) {
                    best_t = t;
                    hit_kind = 13;
                    hit_idx = i;
                }
            }
            if let Some(t) = ray_sphere_hit(ray, self.harbor_warden.pos, 2.75, best_t) {
                best_t = t;
                hit_kind = 14;
            }
        }
        if self.story_contract.active {
            if self.story_contract.stage == 1 && self.story_contract.sump_conduit.alive {
                if let Some(t) = ray_sphere_hit(ray, self.story_contract.sump_conduit.world_pos, 1.45, best_t) {
                    best_t = t;
                    hit_kind = 15;
                    hit_idx = 0;
                }
            } else if self.story_contract.stage == 2 {
                for (i, dr) in self.story_contract.dam_relays.iter().enumerate() {
                    if dr.alive {
                        if let Some(t) = ray_sphere_hit(ray, dr.world_pos, 1.45, best_t) {
                            best_t = t;
                            hit_kind = 16;
                            hit_idx = i;
                        }
                    }
                }
            }
        }
        if self.breach_titan.active && !self.breach_titan.defeated {
            for (i, py) in self.breach_titan.aegis_pylons.iter().enumerate() {
                if !py.alive {
                    continue;
                }
                if let Some(t) = ray_sphere_hit(ray, py.world_pos, 1.38, best_t) {
                    best_t = t;
                    hit_kind = 17;
                    hit_idx = i;
                }
            }
            if let Some(t) = ray_sphere_hit(ray, self.breach_titan.pos, 3.05, best_t) {
                best_t = t;
                hit_kind = 18;
            }
        }

        for (i, pr) in self.act3_prism_locks.iter().enumerate() {
            if !pr.alive {
                continue;
            }
            if let Some(t) = ray_sphere_hit(ray, pr.world_pos, 1.32, best_t) {
                best_t = t;
                hit_kind = 12;
                hit_idx = i;
            }
        }

        for (i, oc) in self.stairwell_oculars.iter().enumerate() {
            if !oc.alive {
                continue;
            }
            if let Some(t) = ray_sphere_hit(ray, oc.world_pos, 1.28, best_t) {
                best_t = t;
                hit_kind = 6;
                hit_idx = i;
            }
        }

        if self.gauntlet.active && !self.gauntlet.completed {
            for (i, anc) in self.gauntlet.anchors.iter().enumerate() {
                if anc.severed {
                    continue;
                }
                let center = anc.pos + Vec3::new(0.0, 1.85, 0.0);
                if let Some(t) = ray_sphere_hit(ray, center, 1.35, best_t) {
                    best_t = t;
                    hit_kind = 3;
                    hit_idx = i;
                }
            }
        }

        for (i, fac) in self.facades.iter().enumerate() {
            if matches!(fac.state, FacadeState::ShearingOff | FacadeState::Collapsed) {
                continue;
            }
            if let Some(t) = ray_sphere_hit(ray, fac.pos + Vec3::new(0.0, 1.4, 0.0), 1.95 * fac.scale, best_t) {
                best_t = t;
                hit_kind = 7;
                hit_idx = i;
            }
        }

        for (i, hp_pyl) in self.hydro_pylons.iter().enumerate() {
            if hp_pyl.detonated {
                continue;
            }
            if let Some(t) = ray_sphere_hit(ray, hp_pyl.pos + Vec3::new(0.0, 1.25, 0.0), 1.20, best_t) {
                best_t = t;
                hit_kind = 8;
                hit_idx = i;
            }
        }

        for (i, sb) in self.skybridges.iter().enumerate() {
            if matches!(sb.state, SkybridgeState::Plunging | SkybridgeState::Collapsed) {
                continue;
            }
            for probe_c in [sb.pos, sb.anchor_left, sb.anchor_right] {
                if let Some(t) = ray_sphere_hit(ray, probe_c, 1.65 * sb.scale, best_t) {
                    best_t = t;
                    hit_kind = 9;
                    hit_idx = i;
                }
            }
        }

        if hit_kind == 0 {
            return None;
        }

        let hit_pt = ray.at(best_t);
        combat.hitmarker_timer = 0.14;
        combat.fx_ring.emit_armor_shatter_burst(
            hit_pt,
            if weapon == WeaponSlot::PlasmaRailgun { 0.85 } else { 0.55 },
        );

        match hit_kind {
            1 => {
                self.damage_aegis_node(
                    hit_idx,
                    base_damage,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
            }
            2 => {
                let is_rail = weapon == WeaponSlot::PlasmaRailgun;
                self.damage_colossus_body(
                    base_damage,
                    is_rail,
                    false,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
            }
            3 => {
                self.damage_reality_anchor(
                    hit_idx,
                    base_damage,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
            }
            4 => {
                self.damage_monolith_ocular_node(
                    hit_idx,
                    base_damage,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
            }
            5 => {
                let is_weakpoint_wpn = matches!(
                    weapon,
                    WeaponSlot::PlasmaRailgun | WeaponSlot::OcularReliquaryGaze
                );
                self.damage_monolith_body(
                    base_damage,
                    is_weakpoint_wpn,
                    false,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
            }
            6 => {
                self.damage_stairwell_ocular(hit_idx, base_damage, combat, time_sec, logs, sfx_out);
            }
            7 => {
                self.damage_urban_facade(hit_idx, base_damage, combat, time_sec, logs, sfx_out);
            }
            8 => {
                self.damage_hydro_pylon(hit_idx, base_damage, combat, sfx_out);
            }
            9 => {
                self.damage_rooftop_skybridge(hit_idx, base_damage, combat, time_sec, logs, sfx_out);
            }
            10 => {
                self.damage_singularity_prism_shard(
                    hit_idx,
                    base_damage,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
            }
            11 => {
                let is_weakpoint_wpn = matches!(
                    weapon,
                    WeaponSlot::PlasmaRailgun
                        | WeaponSlot::OcularReliquaryGaze
                        | WeaponSlot::EscherAstrolabeRings
                );
                self.damage_singularity_body(
                    base_damage,
                    is_weakpoint_wpn,
                    false,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
            }
            12 => {
                self.damage_act3_prism_lock(hit_idx, base_damage, combat, time_sec, logs, sfx_out);
            }
            13 => {
                self.damage_harbor_relay_shard(hit_idx, base_damage, combat, time_sec, logs, sfx_out);
            }
            14 => {
                let is_rail = weapon == WeaponSlot::PlasmaRailgun;
                self.damage_harbor_leviathan_body(base_damage, is_rail, false, combat, time_sec, logs, sfx_out);
            }
            15 => {
                self.damage_story_sump_conduit(base_damage, combat, time_sec, logs, sfx_out);
            }
            16 => {
                self.damage_story_dam_relay(hit_idx, base_damage, combat, time_sec, logs, sfx_out);
            }
            17 => {
                self.damage_breach_titan_pylon(hit_idx, base_damage, combat, time_sec, logs, sfx_out);
            }
            18 => {
                let is_rail = matches!(
                    weapon,
                    WeaponSlot::PlasmaRailgun
                        | WeaponSlot::OcularReliquaryGaze
                        | WeaponSlot::EscherAstrolabeRings
                );
                self.damage_breach_archon_titan_body(base_damage, is_rail, false, combat, time_sec, logs, sfx_out);
            }
            _ => {}
        }
        Some(best_t)
    }

    ///Attempts *Ghostwire: Tokyo* Braided Astral Heart Execution against the weakened Colossus (`<= 380 HP`)!
    #[allow(clippy::too_many_arguments)]
    pub fn try_cast_colossus_astral_execution(
        &mut self,
        eye: Vec3,
        look_dir: Vec3,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) -> bool {
        if self.breach_titan.active
            && !self.breach_titan.defeated
            && self.breach_titan.astral_finisher_ready
        {
            let to_t = self.breach_titan.pos - eye;
            let dist_t = to_t.len();
            if (0.5..=36.0).contains(&dist_t) && (to_t * (1.0 / dist_t)).dot(look_dir) >= 0.54 {
                let (_, right, up) = player.camera_basis();
                let hand_pos = player.eye_pos(cfg) - right * 0.30 - up * 0.16 + look_dir * 0.85;
                let core_pt = self.breach_titan.pos;
                self.breach_titan.hp = 0.0;
                self.breach_titan.defeated = true;
                self.breach_titan.victory_pending_claim = true;
                if self.story_contract.active {
                    self.story_contract.stage = 4;
                }
                combat.astral_tether_visual = Some((hand_pos, core_pt, 0.78));
                combat.fx_ring.emit_astral_extraction_burst(core_pt, hand_pos);
                combat.fx_ring.emit_armor_shatter_burst(core_pt, 3.4);
                spawn_shatter_shards(&mut combat.armor_debris, core_pt, 20, 1.45);
                combat.player_hp = combat.max_hp_ceiling.max(225.0);
                player.dash_charges = 2.0;
                combat.chrono_energy = 1.0;
                combat.astral_extractions += 1;
                combat.kills += 1;
                combat.kill_flash_timer = 0.42;
                combat.synergy_flash_timer = 0.55;
                combat.pending_rumble = Some((1.0, 1.0, 0.45));
                self.style.award(
                    850.0,
                    "ARCHON TITAN FLOODGATE SEAL!",
                    time_sec,
                    logs,
                    sfx_out,
                );
                combat.score += 2500;
                sfx_out.push(SfxEvent::local(SfxKind::StormThunderclap));
                sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));
                self.status_banner = "CONTRACT CLEARED: ARCHON TITAN (+800CR +3C)!".to_string();
                self.status_timer = 4.8;
                logs.log(
                    time_sec,
                    LogCategory::Combat,
                    "OPERATION: FLOODGATE BREACH CLEARED — ARCHON TITAN EXECUTED (+800CR +3 CORES)",
                );
                return true;
            }
        }
        if self.harbor_warden.active
            && !self.harbor_warden.defeated
            && self.harbor_warden.astral_finisher_ready
        {
            let to_w = self.harbor_warden.pos - eye;
            let dist_w = to_w.len();
            if (0.5..=34.0).contains(&dist_w) && (to_w * (1.0 / dist_w)).dot(look_dir) >= 0.56 {
                let (_, right, up) = player.camera_basis();
                let hand_pos = player.eye_pos(cfg) - right * 0.30 - up * 0.16 + look_dir * 0.85;
                let core_pt = self.harbor_warden.pos;
                self.harbor_warden.hp = 0.0;
                self.harbor_warden.defeated = true;
                self.harbor_warden.victory_pending_claim = true;
                combat.astral_tether_visual = Some((hand_pos, core_pt, 0.72));
                combat.fx_ring.emit_astral_extraction_burst(core_pt, hand_pos);
                combat.fx_ring.emit_armor_shatter_burst(core_pt, 3.0);
                spawn_shatter_shards(&mut combat.armor_debris, core_pt, 16, 1.35);
                combat.player_hp = combat.max_hp_ceiling.max(150.0);
                player.dash_charges = 2.0;
                combat.chrono_energy = 1.0;
                combat.astral_extractions += 1;
                combat.kill_flash_timer = 0.38;
                combat.synergy_flash_timer = 0.48;
                combat.pending_rumble = Some((0.96, 1.0, 0.40));
                self.style.award(
                    520.0,
                    "LEVIATHAN WARDEN ASTRAL SEAL!",
                    time_sec,
                    logs,
                    sfx_out,
                );
                combat.score += 1650;
                self.status_banner = "HARBOR LEVIATHAN SEALED (+600CR +2C)!".to_string();
                self.status_timer = 4.2;
                sfx_out.push(SfxEvent::local(SfxKind::AstralCoreExtract));
                sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, core_pt));
                logs.log(
                    time_sec,
                    LogCategory::Combat,
                    "NAVIER MINI-BOSS EXECUTED: HYDRO-HARBOR LEVIATHAN WARDEN (+600CR +2 CORES)",
                );
                return true;
            }
        }
        if self.singularity.active
            && self.singularity.phase != SingularityPhase::Defeated
            && self.singularity.astral_finisher_ready
        {
            let to_s = self.singularity.pos - eye;
            let dist_s = to_s.len();
            if (0.5..=38.0).contains(&dist_s) && (to_s * (1.0 / dist_s)).dot(look_dir) >= 0.54 {
                let (_, right, up) = player.camera_basis();
                let hand_pos = player.eye_pos(cfg) - right * 0.30 - up * 0.16 + look_dir * 0.85;
                let core_pt = self.singularity.pos;
                self.singularity.hp = 0.0;
                self.singularity.executed_by_astral = true;
                player.snap_gravity_instant(Vec3::UP);
                combat.astral_tether_visual = Some((hand_pos, core_pt, 0.85));
                combat.fx_ring.emit_astral_extraction_burst(core_pt, hand_pos);
                combat.fx_ring.emit_armor_shatter_burst(core_pt, 3.8);
                spawn_shatter_shards(&mut combat.armor_debris, core_pt, 22, 1.55);
                combat.player_hp = 150.0;
                player.dash_charges = 2.0;
                combat.chrono_energy = 1.0;
                combat.astral_extractions += 1;
                combat.kill_flash_timer = 0.44;
                combat.synergy_flash_timer = 0.60;
                combat.pending_rumble = Some((1.0, 1.0, 0.48));
                self.style.award(
                    900.0,
                    "BRAIDED EVENT-INFINITY SINGULARITY EXECUTION!",
                    time_sec,
                    logs,
                    sfx_out,
                );
                combat.score += 2500;
                sfx_out.push(SfxEvent::local(SfxKind::AstralCoreExtract));
                sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, core_pt));
                self.complete_singularity_victory(combat, time_sec, logs, sfx_out, profile_path);
                return true;
            }
        }
        if self.monolith.active
            && self.monolith.phase != MonolithPhase::Defeated
            && self.monolith.astral_finisher_ready
        {
            let to_m = self.monolith.pos - eye;
            let dist_m = to_m.len();
            if (0.5..=35.0).contains(&dist_m) && (to_m * (1.0 / dist_m)).dot(look_dir) >= 0.58 {
                let (_, right, up) = player.camera_basis();
                let hand_pos = player.eye_pos(cfg) - right * 0.30 - up * 0.16 + look_dir * 0.85;
                let maw_pt = self.monolith.pos;
                self.monolith.hp = 0.0;
                self.monolith.executed_by_astral = true;
                combat.astral_tether_visual = Some((hand_pos, maw_pt, 0.72));
                combat.fx_ring.emit_astral_extraction_burst(maw_pt, hand_pos);
                combat.fx_ring.emit_armor_shatter_burst(maw_pt, 3.2);
                spawn_shatter_shards(&mut combat.armor_debris, maw_pt, 18, 1.45);
                combat.player_hp = 150.0;
                player.dash_charges = 2.0;
                combat.chrono_energy = 1.0;
                combat.astral_extractions += 1;
                combat.kill_flash_timer = 0.38;
                combat.synergy_flash_timer = 0.50;
                combat.pending_rumble = Some((1.0, 1.0, 0.42));
                self.style.award(
                    680.0,
                    "MONOLITH SINGULARITY MAW EXECUTION!",
                    time_sec,
                    logs,
                    sfx_out,
                );
                combat.score += 1800;
                sfx_out.push(SfxEvent::local(SfxKind::AstralCoreExtract));
                sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, maw_pt));
                self.complete_monolith_victory(combat, time_sec, logs, sfx_out, profile_path);
                return true;
            }
        }
        if !self.boss.active
            || self.boss.phase == ColossusPhase::Defeated
            || !self.boss.astral_finisher_ready
        {
            return false;
        }
        let to_boss = self.boss.pos - eye;
        let dist = to_boss.len();
        if !(0.5..=32.0).contains(&dist) {
            return false;
        }
        let dir = to_boss * (1.0 / dist);
        if dir.dot(look_dir) < 0.62 {
            return false;
        }

        let (_, right, up) = player.camera_basis();
        let hand_pos = player.eye_pos(cfg) - right * 0.30 - up * 0.16 + look_dir * 0.85;
        let heart_pt = self.boss.pos;

        self.boss.hp = 0.0;
        self.boss.executed_by_astral = true;
        combat.astral_tether_visual = Some((hand_pos, heart_pt, 0.65));
        combat
            .fx_ring
            .emit_astral_extraction_burst(heart_pt, hand_pos);
        combat.fx_ring.emit_armor_shatter_burst(heart_pt, 2.8);
        spawn_shatter_shards(&mut combat.armor_debris, heart_pt, 16, 1.35);

        combat.player_hp = 150.0;
        player.dash_charges = 2.0;
        combat.chrono_energy = 1.0;
        combat.astral_extractions += 1;
        combat.kill_flash_timer = 0.35;
        combat.synergy_flash_timer = 0.45;
        combat.pending_rumble = Some((0.95, 1.0, 0.38));

        self.style.award(
            600.0,
            "COLOSSUS ASTRAL HEART EXECUTION!",
            time_sec,
            logs,
            sfx_out,
        );
        combat.score += 1500;
        sfx_out.push(SfxEvent::local(SfxKind::AstralCoreExtract));
        sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, heart_pt));

        self.complete_colossus_victory(combat, time_sec, logs, sfx_out, profile_path);
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn damage_aegis_node(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if idx >= 4 || !self.boss.aegis_nodes[idx].alive {
            return;
        }
        let npos = self.boss.aegis_nodes[idx].world_pos;
        self.boss.aegis_nodes[idx].hp -= dmg;
        self.boss.aegis_nodes[idx].hurt_flash = 0.20;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, npos));

        if self.boss.aegis_nodes[idx].hp <= 0.0 {
            self.boss.aegis_nodes[idx].alive = false;
            self.boss.aegis_nodes[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(npos, 1.45);
            spawn_shatter_shards(&mut combat.armor_debris, npos, 8, 0.85);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, npos));

            let rem = self.boss.active_aegis_count();
            self.style.award(
                240.0,
                "AEGIS WARD SHATTERED!",
                time_sec,
                logs,
                sfx_out,
            );
            combat.score += (250.0 * self.style.current_rank.score_multiplier()) as u32;
            logs.log(
                time_sec,
                LogCategory::Combat,
                &format!("COLOSSUS AEGIS WARD SHATTERED ({}/4 REMAIN)", rem),
            );
            self.status_banner = format!("AEGIS WARD SHATTERED! ({}/4 REMAINING)", rem);
            self.status_timer = 2.4;

            // Feedback shockwave damages Colossus directly!
            self.damage_colossus_body(
                145.0,
                false,
                true,
                combat,
                time_sec,
                logs,
                sfx_out,
                profile_path,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_colossus_body(
        &mut self,
        raw_dmg: f32,
        is_rail_weakpoint: bool,
        bypass_aegis: bool,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if !self.boss.active || self.boss.phase == ColossusPhase::Defeated {
            return;
        }
        let wards = self.boss.active_aegis_count();
        let mult = if self.boss.phase == ColossusPhase::Phase1GeodesicAegis
            && wards > 0
            && !bypass_aegis
        {
            0.22 // Outer Geodesic Cage + Aegis Wards deflect 78% of raw fire!
        } else if is_rail_weakpoint && self.boss.phase != ColossusPhase::Phase1GeodesicAegis {
            1.50 // Exposed Ossuary Ribcage & Sinew Heart takes 1.50x Gauss Breacher weakpoint crits!
        } else {
            1.00
        };

        let final_dmg = raw_dmg * mult;
        self.boss.hp = (self.boss.hp - final_dmg).max(0.0);
        self.boss.hurt_flash = 0.18;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, self.boss.pos));

        let hp_frac = self.boss.hp / self.boss.max_hp;
        // Phase 1 -> Phase 2 Transition (`<= 65%` HP or all 4 Aegis Ward Nodes shattered!)
        if self.boss.phase == ColossusPhase::Phase1GeodesicAegis && (wards == 0 || hp_frac <= 0.65)
        {
            self.boss.phase = ColossusPhase::Phase2OssuaryGravityShaft;
            for n in &mut self.boss.aegis_nodes {
                n.alive = false;
                n.hp = 0.0;
            }
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(self.boss.pos, 2.4);
            spawn_shatter_shards(&mut combat.armor_debris, self.boss.pos, 14, 1.25);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, self.boss.pos));
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.boss.pos));
            self.style.award(
                300.0,
                "COLOSSUS CAGE SHATTERED -> PHASE 2!",
                time_sec,
                logs,
                sfx_out,
            );
            self.status_banner =
                "PHASE 2: OSSUARY RIBCAGE EXPOSED (1.5X RAIL CRIT + SHAFT GRAVITY WAVES)!"
                    .to_string();
            self.status_timer = 3.6;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "BOSS PHASE 2: GEODESIC CAGE SHATTERED -> OSSUARY HEART EXPOSED!",
            );
        }

        // Phase 2 -> Phase 3 Transition (`<= 30%` HP)
        if self.boss.phase == ColossusPhase::Phase2OssuaryGravityShaft && hp_frac <= 0.30 {
            self.boss.phase = ColossusPhase::Phase3SingularityOverdrive;
            // Re-ignite 2 high-speed Singularity Ward Orbs + summon 2 CyberDrone escorts!
            for i in 0..2 {
                self.boss.aegis_nodes[i].alive = true;
                self.boss.aegis_nodes[i].hp = 120.0;
                self.boss.aegis_nodes[i].max_hp = 120.0;
                let sx = if i == 0 { -5.5 } else { 5.5 };
                combat.enemies.push(EnemyAgent {
                    kind: EnemyKind::CyberDrone,
                    pos: self.boss.pos + Vec3::new(sx, 1.5, -2.5),
                    vel: Vec3::ZERO,
                    yaw: std::f32::consts::PI,
                    hp: 85.0,
                    max_hp: 85.0,
                    fire_cooldown: 1.2,
                    phase_seed: i as f32 * 1.7,
                    hurt_flash: 0.0,
                });
            }
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.boss.pos));
            self.status_banner =
                "PHASE 3: SINGULARITY OVERDRIVE! WEAKEN BELOW 16% FOR ASTRAL EXECUTION (K/F/R3)!"
                    .to_string();
            self.status_timer = 3.8;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "BOSS PHASE 3: EVENT INFINITY SINGULARITY OVERDRIVE!",
            );
        }

        if self.boss.hp <= 380.0 && self.boss.hp > 0.0 && !self.boss.astral_finisher_ready {
            self.boss.astral_finisher_ready = true;
            self.status_banner =
                "COLOSSUS HEART EXPOSED! PRESS K / F / XBOX R3 FOR ASTRAL TETHER EXECUTION!"
                    .to_string();
            self.status_timer = 4.0;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "COLOSSUS HEART DESTABILIZED -> ASTRAL EXECUTION READY (K/F/R3)!",
            );
        }

        if self.boss.hp <= 0.0 {
            self.complete_colossus_victory(combat, time_sec, logs, sfx_out, profile_path);
        }
    }

    fn complete_colossus_victory(
        &mut self,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if self.boss.phase == ColossusPhase::Defeated {
            return;
        }
        self.boss.phase = ColossusPhase::Defeated;
        self.boss.active = false;
        self.boss.hp = 0.0;
        for n in &mut self.boss.aegis_nodes {
            n.alive = false;
        }
        combat.kills += 1;
        combat.fx_ring.emit_armor_shatter_burst(self.boss.pos, 3.0);
        combat.fx_ring.stamp_scorch_decal(
            Vec3::new(self.boss.pos.x, 0.02, self.boss.pos.z),
            Vec3::UP,
            3.2,
            DecalKind::AstralCoreSigil,
            30.0,
        );
        sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));

        let speed_bonus_pts = ((95.0 - self.mission_timer_sec).max(0.0)) * 3.5;
        let final_rank = self.style.award(
            280.0 + speed_bonus_pts,
            "OSSUARY COLOSSUS SLAIN!",
            time_sec,
            logs,
            sfx_out,
        );
        combat.score += (1200.0 * final_rank.score_multiplier()) as u32;

        self.profile.colossus_clears += 1;
        if self.profile.best_colossus_sec <= 0.01
            || self.mission_timer_sec < self.profile.best_colossus_sec
        {
            self.profile.best_colossus_sec = self.mission_timer_sec.max(0.1);
        }
        if final_rank > self.profile.best_colossus_rank {
            self.profile.best_colossus_rank = final_rank;
        }
        self.profile.total_pillar_collapses += self.style.pillar_collapses;
        self.profile.total_astral_cores += combat.astral_extractions;
        if let Some(p) = profile_path {
            let _ = self.profile.save_to_disk(p);
        }

        self.debrief = MissionDebriefCard {
            open: true,
            mission_title: "ACT I BOSS: POLYHEDRAL OSSUARY COLOSSUS".to_string(),
            victory: true,
            elapsed_sec: self.mission_timer_sec,
            final_score: combat.score,
            final_rank,
            csg_breaches: self.style.csg_breaches,
            pillar_collapses: self.style.pillar_collapses,
            astral_cores: combat.astral_extractions,
            personal_best_sec: self.profile.best_colossus_sec,
            is_boss_mission: true,
            is_act2_monolith: false,
            is_act3_singularity: false,
        };
        self.status_banner = format!(
            "VICTORY! OSSUARY COLOSSUS SLAIN | RANK: {} ({:.1}S)",
            final_rank.tag(),
            self.mission_timer_sec
        );
        self.status_timer = 6.0;
        logs.log(
            time_sec,
            LogCategory::Combat,
            &format!(
                "ACT I BOSS CLEARED IN {:.1}S | FINAL RANK: {}",
                self.mission_timer_sec,
                final_rank.tag()
            ),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn damage_reality_anchor(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        _profile_path: Option<&Path>,
    ) {
        if idx >= self.gauntlet.anchors.len() || self.gauntlet.anchors[idx].severed {
            return;
        }
        let apos = self.gauntlet.anchors[idx].pos + Vec3::new(0.0, 1.85, 0.0);
        self.gauntlet.anchors[idx].hp -= dmg;
        self.gauntlet.anchors[idx].hurt_flash = 0.20;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, apos));

        if self.gauntlet.anchors[idx].hp <= 0.0 {
            self.gauntlet.anchors[idx].severed = true;
            self.gauntlet.anchors[idx].hp = 0.0;
            combat.fx_ring.emit_armor_shatter_burst(apos, 1.65);
            combat.fx_ring.stamp_scorch_decal(
                Vec3::new(apos.x, 0.02, apos.z),
                Vec3::UP,
                2.0,
                DecalKind::AstralCoreSigil,
                25.0,
            );
            spawn_shatter_shards(&mut combat.armor_debris, apos, 10, 0.95);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, apos));

            let sev = self.gauntlet.severed_count();
            let tot = self.gauntlet.anchors.len();
            self.style.award(
                235.0,
                "REALITY ANCHOR SEVERED!",
                time_sec,
                logs,
                sfx_out,
            );
            combat.score += (300.0 * self.style.current_rank.score_multiplier()) as u32;
            logs.log(
                time_sec,
                LogCategory::World,
                &format!("REALITY ANCHOR SEVERED ({}/{})", sev, tot),
            );

            if sev >= tot {
                self.gauntlet.extraction_unlocked = true;
                sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
                self.status_banner =
                    "ALL 4 REALITY ANCHORS SEVERED! SPRINT TO NORTH EXTRACTION RIFT!"
                        .to_string();
                self.status_timer = 4.5;
                logs.log(
                    time_sec,
                    LogCategory::World,
                    "EXTRACTION RIFT UNLOCKED AT NORTH DAIS (0, 21)!",
                );
            } else {
                self.status_banner = format!(
                    "REALITY ANCHOR SEVERED ({}/{} COMPLETE)!",
                    sev, tot
                );
                self.status_timer = 2.6;
            }
        }
    }

    /// 120 Hz fixed-step update for Load-Bearing CSG Pillars, Colossus AI, Gauntlet & Style Rank!
    #[allow(clippy::too_many_arguments)]
    pub fn step_120hz(
        &mut self,
        dt: f32,
        time_sec: f32,
        glyph_visor_on: bool,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
            if self.status_timer <= 0.0 {
                self.status_banner.clear();
            }
        }

        if self.debrief.open {
            return;
        }

        if (self.boss.active && self.boss.phase != ColossusPhase::Defeated)
            || (self.monolith.active && self.monolith.phase != MonolithPhase::Defeated)
            || (self.singularity.active && self.singularity.phase != SingularityPhase::Defeated)
            || (self.gauntlet.active && !self.gauntlet.completed && !self.gauntlet.failed_timeout)
        {
            self.mission_timer_sec += dt;
        }

        // 1. Track player combat feats -> Kinetic Breach Style Director!
        if world.write_cursor != self.last_observed_csg_cursor {
            let diff = world
                .write_cursor
                .wrapping_sub(self.last_observed_csg_cursor)
                .min(8) as u32;
            self.last_observed_csg_cursor = world.write_cursor;
            self.style.csg_breaches += diff;
            self.style
                .award(35.0 * (diff as f32), "CSG REALITY BREACH", time_sec, logs, sfx_out);
        }
        if combat.kills > self.last_observed_kills {
            let dk = combat.kills - self.last_observed_kills;
            self.last_observed_kills = combat.kills;
            let spd = player.speed_ups();
            let riding_zip = self.active_zipline.is_some();
            let grappling = player.grapple_anchor.is_some();
            for _ in 0..dk {
                if riding_zip {
                    self.zipline_sky_strikes += 1;
                    self.style.airborne_kills += 1;
                    self.style
                        .award(180.0, "ZIPLINE SKY-STRIKE!", time_sec, logs, sfx_out);
                } else if grappling {
                    self.style.airborne_kills += 1;
                    self.style
                        .award(185.0, "MEATHOOK SLING KILL!", time_sec, logs, sfx_out);
                } else if spd >= 500.0 || !player.grounded {
                    self.style.airborne_kills += 1;
                    self.style
                        .award(155.0, "960-UPS AIRBORNE KILL!", time_sec, logs, sfx_out);
                } else {
                    self.style
                        .award(95.0, "ANOMALY TERMINATED", time_sec, logs, sfx_out);
                }
            }
        }
        if combat.armor_shatters > self.last_observed_shatters {
            let ds = combat.armor_shatters - self.last_observed_shatters;
            self.last_observed_shatters = combat.armor_shatters;
            self.style.award(
                75.0 * (ds as f32),
                "GEODESIC CAGE SHATTER!",
                time_sec,
                logs,
                sfx_out,
            );
        }
        if combat.astral_extractions > self.last_observed_astral {
            let da = combat.astral_extractions - self.last_observed_astral;
            self.last_observed_astral = combat.astral_extractions;
            self.style.award(
                240.0 * (da as f32),
                "ASTRAL CORE EXTRACTION!",
                time_sec,
                logs,
                sfx_out,
            );
        }
        if combat.skyline_ringouts > self.last_observed_ringouts {
            let dr = combat.skyline_ringouts - self.last_observed_ringouts;
            self.last_observed_ringouts = combat.skyline_ringouts;
            self.style.award(
                260.0 * (dr as f32),
                "SKYLINE RING-OUT!",
                time_sec,
                logs,
                sfx_out,
            );
        }
        if combat.astrolabe_ricochets > self.last_observed_ricochets {
            let db = combat.astrolabe_ricochets - self.last_observed_ricochets;
            self.last_observed_ricochets = combat.astrolabe_ricochets;
            self.style.award(
                65.0 * (db as f32),
                "ASTROLABE BANK-RICOCHET!",
                time_sec,
                logs,
                sfx_out,
            );
        }
        if combat.singularity_whips > self.last_observed_whips {
            self.last_observed_whips = combat.singularity_whips;
            if self.breach_titan.active
                && !self.breach_titan.defeated
                && (player.pos - self.breach_titan.pos).len() <= 24.0
            {
                self.overload_stagger_breach_archon_titan(combat, time_sec, logs, sfx_out);
            }
        } else if combat.singularity_whips < self.last_observed_whips {
            self.last_observed_whips = combat.singularity_whips;
        }
        self.style.step_decay(dt, combat.chrono_timer > 0.0);

        // 2. Intercept airborne player projectiles (Telekinetic CSG Boulders & Grenades) against Boss & Reality Anchors!
        self.step_projectile_impacts(combat, time_sec, logs, sfx_out, profile_path);

        // 3. Step 6-Probe SDF Load-Bearing Pillars, Destructible Urban Facades & Volatile Hydro-Capacitors!
        self.step_load_bearing_pillars(
            dt,
            time_sec,
            player,
            world,
            meshes,
            combat,
            logs,
            sfx_out,
            profile_path,
        );
        self.step_urban_facades_and_hydro_pylons(
            dt,
            time_sec,
            world,
            meshes,
            combat,
            logs,
            sfx_out,
        );

        // 4A. Step Act I Boss: Sector 7 Polyhedral Ossuary Colossus!
        if self.boss.active && self.boss.phase != ColossusPhase::Defeated {
            self.step_colossus_ai(
                dt,
                time_sec,
                glyph_visor_on,
                player,
                cfg,
                combat,
                logs,
                sfx_out,
            );
        }

        // 4B. Step Act II Boss: Sentient Escher Monolith & Stairwell Ocular Gaze-Lock Arrays!
        if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
            self.step_monolith_ai(
                dt,
                time_sec,
                glyph_visor_on,
                player,
                cfg,
                combat,
                logs,
                sfx_out,
            );
        }
        if !self.stairwell_oculars.is_empty() {
            self.step_stairwell_oculars_120hz(dt, glyph_visor_on, player, cfg, combat);
        }
        // 4C. Step Act III Final Boss: The Iridescent Cognitive Singularity & Abyss Prism Locks!
        if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
            self.step_singularity_ai(
                dt,
                time_sec,
                glyph_visor_on,
                player,
                cfg,
                combat,
                logs,
                sfx_out,
            );
        }
        if !self.act3_prism_locks.is_empty() {
            self.step_act3_prism_locks_120hz(dt, glyph_visor_on, player, cfg, combat);
        }
        if self.harbor_warden.active && !self.harbor_warden.defeated {
            self.step_harbor_leviathan_ai(dt, time_sec, player, cfg, combat, logs, sfx_out);
        }
        if self.story_contract.active {
            self.step_navier_story_contract_120hz(dt);
        }
        if self.breach_titan.active && !self.breach_titan.defeated {
            self.step_breach_archon_titan_ai(dt, time_sec, player, cfg, combat, logs, sfx_out);
        }

        // 5. Step Containment Breach Sabotage Gauntlet Timer & Extraction Rift!
        if self.gauntlet.active && !self.gauntlet.completed && !self.gauntlet.failed_timeout {
            self.gauntlet.elapsed_sec += dt;
            for anc in &mut self.gauntlet.anchors {
                if anc.hurt_flash > 0.0 {
                    anc.hurt_flash = (anc.hurt_flash - dt).max(0.0);
                }
            }
            if self.gauntlet.extraction_unlocked {
                let d_ext = (player.pos - self.gauntlet.extraction_pos).len();
                if d_ext <= 3.6 {
                    self.complete_gauntlet_victory(combat, time_sec, logs, sfx_out, profile_path);
                }
            }
            if self.gauntlet.elapsed_sec >= self.gauntlet.time_limit_sec {
                self.gauntlet.failed_timeout = true;
                self.debrief = MissionDebriefCard {
                    open: true,
                    mission_title: "SABOTAGE GAUNTLET: CONTAINMENT COLLAPSED".to_string(),
                    victory: false,
                    elapsed_sec: self.gauntlet.elapsed_sec,
                    final_score: combat.score,
                    final_rank: StyleRank::C,
                    csg_breaches: self.style.csg_breaches,
                    pillar_collapses: self.style.pillar_collapses,
                    astral_cores: combat.astral_extractions,
                    personal_best_sec: self.profile.best_gauntlet_sec,
                    is_boss_mission: false,
                    is_act2_monolith: false,
                    is_act3_singularity: false,
                };
                logs.log(
                    time_sec,
                    LogCategory::World,
                    "GAUNTLET FAILED: 90.0S CONTAINMENT COLLAPSE TIMEOUT",
                );
            }
        }
    }

    fn step_projectile_impacts(
        &mut self,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        let mut hit_events: Vec<(usize, u8, usize, f32)> = Vec::new();
        for (pi, p) in combat.projectiles.iter().enumerate() {
            let is_player_proj = matches!(
                p.kind,
                ProjectileKind::PlayerBouncingCsgBomb
                    | ProjectileKind::PlayerTelekineticBoulder
                    | ProjectileKind::PlayerAstrolabeRazorRing
            );
            if !is_player_proj {
                continue;
            }
            let hit_pad = if p.kind == ProjectileKind::PlayerTelekineticBoulder {
                1.65
            } else {
                0.95
            };
            if self.boss.active && self.boss.phase != ColossusPhase::Defeated {
                let mut matched = false;
                for (ni, node) in self.boss.aegis_nodes.iter().enumerate() {
                    if node.alive && (p.pos - node.world_pos).len() <= 1.25 + hit_pad {
                        hit_events.push((pi, 1, ni, p.damage.max(185.0)));
                        matched = true;
                        break;
                    }
                }
                if !matched && (p.pos - self.boss.pos).len() <= 2.95 + hit_pad {
                    let is_tk = p.kind == ProjectileKind::PlayerTelekineticBoulder;
                    let dmg = if is_tk {
                        p.damage.max(220.0) * 1.35
                    } else {
                        p.damage.max(115.0)
                    };
                    hit_events.push((pi, 2, usize::from(is_tk), dmg));
                    matched = true;
                }
                if matched {
                    continue;
                }
            }
            if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
                let mut matched_m = false;
                for (oi, node) in self.monolith.ocular_nodes.iter().enumerate() {
                    if node.alive && (p.pos - node.world_pos).len() <= 1.30 + hit_pad {
                        hit_events.push((pi, 4, oi, p.damage.max(190.0)));
                        matched_m = true;
                        break;
                    }
                }
                if !matched_m && (p.pos - self.monolith.pos).len() <= 3.30 + hit_pad {
                    let is_tk = p.kind == ProjectileKind::PlayerTelekineticBoulder;
                    let dmg = if is_tk {
                        p.damage.max(230.0) * 1.40
                    } else {
                        p.damage.max(125.0)
                    };
                    hit_events.push((pi, 5, usize::from(is_tk), dmg));
                    matched_m = true;
                }
                if matched_m {
                    continue;
                }
            }
            if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
                let mut matched_s = false;
                for (si, shard) in self.singularity.prism_shards.iter().enumerate() {
                    if shard.alive && (p.pos - shard.world_pos).len() <= 1.38 + hit_pad {
                        hit_events.push((pi, 10, si, p.damage.max(185.0)));
                        matched_s = true;
                        break;
                    }
                }
                if !matched_s && (p.pos - self.singularity.pos).len() <= 3.35 + hit_pad {
                    let banked_astro =
                        p.kind == ProjectileKind::PlayerAstrolabeRazorRing && p.bounces_left < 3;
                    let is_tk = p.kind == ProjectileKind::PlayerTelekineticBoulder;
                    let bypass = banked_astro || is_tk;
                    let dmg = if banked_astro {
                        p.damage * 1.45
                    } else if is_tk {
                        p.damage.max(235.0) * 1.40
                    } else {
                        p.damage.max(115.0)
                    };
                    hit_events.push((pi, 11, usize::from(bypass), dmg));
                    matched_s = true;
                }
                if matched_s {
                    continue;
                }
            }
            if self.harbor_warden.active && !self.harbor_warden.defeated {
                let mut matched_h = false;
                for (ri, sh) in self.harbor_warden.relay_shards.iter().enumerate() {
                    if sh.alive && (p.pos - sh.world_pos).len() <= 1.32 + hit_pad {
                        hit_events.push((pi, 13, ri, p.damage.max(150.0)));
                        matched_h = true;
                        break;
                    }
                }
                if !matched_h && (p.pos - self.harbor_warden.pos).len() <= 2.85 + hit_pad {
                    let is_tk = p.kind == ProjectileKind::PlayerTelekineticBoulder;
                    let dmg = if is_tk { p.damage.max(220.0) * 1.35 } else { p.damage.max(115.0) };
                    hit_events.push((pi, 14, usize::from(is_tk), dmg));
                    matched_h = true;
                }
                if matched_h {
                    continue;
                }
            }
            if self.story_contract.active {
                if self.story_contract.stage == 1
                    && self.story_contract.sump_conduit.alive
                    && (p.pos - self.story_contract.sump_conduit.world_pos).len() <= 1.55 + hit_pad
                {
                    hit_events.push((pi, 15, 0, p.damage.max(165.0)));
                    continue;
                } else if self.story_contract.stage == 2 {
                    let mut matched_dr = false;
                    for (ri, dr) in self.story_contract.dam_relays.iter().enumerate() {
                        if dr.alive && (p.pos - dr.world_pos).len() <= 1.55 + hit_pad {
                            hit_events.push((pi, 16, ri, p.damage.max(160.0)));
                            matched_dr = true;
                            break;
                        }
                    }
                    if matched_dr {
                        continue;
                    }
                }
            }
            if self.breach_titan.active && !self.breach_titan.defeated {
                let mut matched_bt = false;
                for (ri, py) in self.breach_titan.aegis_pylons.iter().enumerate() {
                    if py.alive && (p.pos - py.world_pos).len() <= 1.42 + hit_pad {
                        hit_events.push((pi, 17, ri, p.damage.max(155.0)));
                        matched_bt = true;
                        break;
                    }
                }
                if !matched_bt && (p.pos - self.breach_titan.pos).len() <= 3.10 + hit_pad {
                    let is_tk = p.kind == ProjectileKind::PlayerTelekineticBoulder;
                    let dmg = if is_tk { p.damage.max(240.0) * 1.40 } else { p.damage.max(125.0) };
                    hit_events.push((pi, 18, usize::from(is_tk), dmg));
                    matched_bt = true;
                }
                if matched_bt {
                    continue;
                }
            }
            for (li, pr) in self.act3_prism_locks.iter().enumerate() {
                if pr.alive && (p.pos - pr.world_pos).len() <= 1.32 + hit_pad {
                    hit_events.push((pi, 12, li, p.damage.max(140.0)));
                    break;
                }
            }
            if self.gauntlet.active && !self.gauntlet.completed {
                for (ai, anc) in self.gauntlet.anchors.iter().enumerate() {
                    if !anc.severed
                        && (p.pos - (anc.pos + Vec3::new(0.0, 1.85, 0.0))).len() <= 1.45 + hit_pad
                    {
                        hit_events.push((pi, 3, ai, p.damage.max(165.0)));
                        break;
                    }
                }
            }
            for (fi, fac) in self.facades.iter().enumerate() {
                if !matches!(fac.state, FacadeState::ShearingOff | FacadeState::Collapsed)
                    && (p.pos - (fac.pos + Vec3::new(0.0, 1.4, 0.0))).len() <= 1.95 * fac.scale + hit_pad
                {
                    hit_events.push((pi, 7, fi, p.damage.max(180.0)));
                    break;
                }
            }
            for (hi, hp_pyl) in self.hydro_pylons.iter().enumerate() {
                if !hp_pyl.detonated
                    && (p.pos - (hp_pyl.pos + Vec3::new(0.0, 1.25, 0.0))).len() <= 1.25 + hit_pad
                {
                    hit_events.push((pi, 8, hi, p.damage.max(120.0)));
                    break;
                }
            }
            for (si, sb) in self.skybridges.iter().enumerate() {
                if !matches!(sb.state, SkybridgeState::Plunging | SkybridgeState::Collapsed)
                    && ((p.pos - sb.pos).len() <= 2.1 * sb.scale + hit_pad
                        || (p.pos - sb.anchor_left).len() <= 1.75 * sb.scale + hit_pad
                        || (p.pos - sb.anchor_right).len() <= 1.75 * sb.scale + hit_pad)
                {
                    hit_events.push((pi, 9, si, p.damage.max(210.0)));
                    break;
                }
            }
        }

        // Process in reverse projectile index order so `swap_remove` stays valid!
        for &(pi, kind, target_idx, dmg) in hit_events.iter().rev() {
            if pi < combat.projectiles.len() {
                let p_pos = combat.projectiles[pi].pos;
                combat.projectiles.swap_remove(pi);
                combat.hitmarker_timer = 0.16;
                combat.fx_ring.emit_armor_shatter_burst(p_pos, 1.25);
            }
            match kind {
                1 => self.damage_aegis_node(
                    target_idx,
                    dmg,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                ),
                2 => {
                    if target_idx == 1 {
                        self.style.award(
                            190.0,
                            "TELEKINETIC BOULDER -> COLOSSUS!",
                            time_sec,
                            logs,
                            sfx_out,
                        );
                    }
                    self.damage_colossus_body(
                        dmg,
                        target_idx == 1,
                        target_idx == 1,
                        combat,
                        time_sec,
                        logs,
                        sfx_out,
                        profile_path,
                    );
                }
                3 => self.damage_reality_anchor(
                    target_idx,
                    dmg,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                ),
                4 => self.damage_monolith_ocular_node(
                    target_idx,
                    dmg,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                ),
                5 => {
                    if target_idx == 1 {
                        self.style.award(
                            210.0,
                            "TELEKINETIC SLAB -> MONOLITH MAW!",
                            time_sec,
                            logs,
                            sfx_out,
                        );
                    }
                    self.damage_monolith_body(
                        dmg,
                        target_idx == 1,
                        target_idx == 1,
                        combat,
                        time_sec,
                        logs,
                        sfx_out,
                        profile_path,
                    );
                }
                7 => self.damage_urban_facade(
                    target_idx,
                    dmg,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                ),
                8 => self.damage_hydro_pylon(target_idx, dmg, combat, sfx_out),
                9 => self.damage_rooftop_skybridge(target_idx, dmg, combat, time_sec, logs, sfx_out),
                    10 => self.damage_singularity_prism_shard(
                        target_idx,
                        dmg,
                        combat,
                        time_sec,
                        logs,
                        sfx_out,
                        profile_path,
                    ),
                    11 => self.damage_singularity_body(
                        dmg,
                        true,
                        target_idx != 0,
                        combat,
                        time_sec,
                        logs,
                        sfx_out,
                        profile_path,
                    ),
                    12 => self.damage_act3_prism_lock(target_idx, dmg, combat, time_sec, logs, sfx_out),
                    13 => self.damage_harbor_relay_shard(target_idx, dmg, combat, time_sec, logs, sfx_out),
                    14 => self.damage_harbor_leviathan_body(dmg, target_idx != 0, target_idx != 0, combat, time_sec, logs, sfx_out),
                    15 => self.damage_story_sump_conduit(dmg, combat, time_sec, logs, sfx_out),
                    16 => self.damage_story_dam_relay(target_idx, dmg, combat, time_sec, logs, sfx_out),
                    17 => self.damage_breach_titan_pylon(target_idx, dmg, combat, time_sec, logs, sfx_out),
                    18 => self.damage_breach_archon_titan_body(dmg, target_idx != 0, target_idx != 0, combat, time_sec, logs, sfx_out),
                _ => {}
            }
        }
    }

    pub fn damage_urban_facade(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= self.facades.len()
            || matches!(
                self.facades[idx].state,
                FacadeState::ShearingOff | FacadeState::Collapsed
            )
        {
            return;
        }
        self.facades[idx].hp -= dmg;
        self.facades[idx].hurt_flash = 0.20;
        let fpos = self.facades[idx].pos + Vec3::new(0.0, 1.2, 0.0);
        if self.facades[idx].state == FacadeState::Intact
            && self.facades[idx].hp <= self.facades[idx].max_hp * 0.50
            && self.facades[idx].hp > 0.0
        {
            self.facades[idx].state = FacadeState::Fractured;
            combat.spawn_masonry_rubble_burst(fpos, Vec3::UP, 4, 9.5, true);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, fpos));
        }
        if self.facades[idx].hp <= 0.0 {
            self.facades[idx].hp = 0.0;
            self.facades[idx].state = FacadeState::ShearingOff;
            self.facades[idx].fall_vel_y = -2.8;
            combat.spawn_masonry_rubble_burst(fpos, Vec3::UP, 6, 12.0, true);
            sfx_out.push(SfxEvent::at(SfxKind::StructuralCollapse, fpos));
            self.style
                .award(260.0, "URBAN FACADE SLAB SHEARED!", time_sec, logs, sfx_out);
            self.status_banner = "URBAN FACADE SHEARED -> 420-DMG STREET CRUSH INBOUND!".to_string();
            self.status_timer = 2.6;
        }
    }

    pub fn damage_hydro_pylon(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= self.hydro_pylons.len() || self.hydro_pylons[idx].detonated {
            return;
        }
        self.hydro_pylons[idx].hp -= dmg;
        self.hydro_pylons[idx].hurt_flash = 0.18;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, self.hydro_pylons[idx].pos));
        if self.hydro_pylons[idx].hp <= 0.0 && self.hydro_pylons[idx].chain_fuse < 0.0 {
            self.hydro_pylons[idx].chain_fuse = 0.01;
            combat.hitmarker_timer = 0.22;
        }
    }

    /// Triggers a Domino Structural Chain-Collapse wave from `epicenter`, severing adjacent pillars,
    /// shearing nearby skyscraper facade panels, and igniting volatile Hydro-Capacitors!
    fn trigger_domino_chain_shock(
        &mut self,
        epicenter: Vec3,
        radius: f32,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let mut chained = false;
        for pil in &self.pillars {
            if pil.state == PillarState::Standing && (pil.base_pos - epicenter).len() <= radius {
                world.push_subtract_sphere(pil.base_pos + Vec3::new(0.0, 0.75, 0.0), 2.35);
                chained = true;
            }
        }
        for fi in 0..self.facades.len() {
            if !matches!(
                self.facades[fi].state,
                FacadeState::ShearingOff | FacadeState::Collapsed
            ) && (self.facades[fi].pos - epicenter).len() <= radius + 1.2
            {
                self.damage_urban_facade(fi, 220.0, combat, time_sec, logs, sfx_out);
                chained = true;
            }
        }
        for hi in 0..self.hydro_pylons.len() {
            if !self.hydro_pylons[hi].detonated
                && self.hydro_pylons[hi].chain_fuse < 0.0
                && (self.hydro_pylons[hi].pos - epicenter).len() <= radius + 1.5
            {
                self.hydro_pylons[hi].chain_fuse = 0.14;
                chained = true;
            }
        }
        for si in 0..self.skybridges.len() {
            if !matches!(
                self.skybridges[si].state,
                SkybridgeState::Plunging | SkybridgeState::Collapsed
            ) && ((self.skybridges[si].pos - epicenter).len() <= radius + 2.4
                || (self.skybridges[si].anchor_left - epicenter).len() <= radius + 1.6
                || (self.skybridges[si].anchor_right - epicenter).len() <= radius + 1.6)
            {
                self.damage_rooftop_skybridge(si, 240.0, combat, time_sec, logs, sfx_out);
                chained = true;
            }
        }
        if self.harbor_warden.active
            && !self.harbor_warden.defeated
            && (self.harbor_warden.pos - epicenter).len() <= radius + 5.5
        {
            self.harbor_warden.stagger_timer = 1.6;
            self.damage_harbor_leviathan_body(280.0, true, true, combat, time_sec, logs, sfx_out);
            self.status_banner = "HYDRO-CAPACITOR EM OVERLOADED WARDEN!".to_string();
            self.status_timer = 2.8;
            chained = true;
        }
        if self.breach_titan.active
            && !self.breach_titan.defeated
            && (self.breach_titan.pos - epicenter).len() <= radius + 7.5
        {
            self.overload_stagger_breach_archon_titan(combat, time_sec, logs, sfx_out);
            chained = true;
        }
        if chained {
            self.domino_chain_collapses += 1;
        }
    }

    pub fn damage_rooftop_skybridge(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= self.skybridges.len()
            || matches!(
                self.skybridges[idx].state,
                SkybridgeState::Plunging | SkybridgeState::Collapsed
            )
        {
            return;
        }
        self.skybridges[idx].hp -= dmg;
        self.skybridges[idx].hurt_flash = 0.22;
        let bpos = self.skybridges[idx].pos;
        if self.skybridges[idx].state == SkybridgeState::Intact
            && self.skybridges[idx].hp <= self.skybridges[idx].max_hp * 0.50
            && self.skybridges[idx].hp > 0.0
        {
            self.skybridges[idx].state = SkybridgeState::Buckling;
            combat.spawn_masonry_rubble_burst(bpos, Vec3::UP, 4, 10.5, true);
            sfx_out.push(SfxEvent::at(SfxKind::SkybridgeBuckleGroan, bpos));
        }
        if self.skybridges[idx].hp <= 0.0 {
            self.skybridges[idx].hp = 0.0;
            self.skybridges[idx].state = SkybridgeState::Plunging;
            self.skybridges[idx].fall_vel_y = -3.4;
            combat.spawn_masonry_rubble_burst(self.skybridges[idx].anchor_left, Vec3::UP, 4, 12.0, true);
            combat.spawn_masonry_rubble_burst(self.skybridges[idx].anchor_right, Vec3::UP, 4, 12.0, true);
            sfx_out.push(SfxEvent::at(SfxKind::StructuralCollapse, bpos));
            self.style.award(
                340.0,
                "SKYBRIDGE MULTI-STORY COLLAPSE!",
                time_sec,
                logs,
                sfx_out,
            );
            self.status_banner =
                "ROOFTOP SKYBRIDGE SHEARED -> 520-DMG MULTI-STORY CASCADE!".to_string();
            self.status_timer = 3.0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_urban_facades_and_hydro_pylons(
        &mut self,
        dt: f32,
        time_sec: f32,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let mut domino_events: Vec<(Vec3, f32)> = Vec::new();

        // 1. Step Destructible Urban Facade / Balcony Slabs (including CSG wall-undercut detection!)
        for fi in 0..self.facades.len() {
            if self.facades[fi].hurt_flash > 0.0 {
                self.facades[fi].hurt_flash = (self.facades[fi].hurt_flash - dt).max(0.0);
            }
            match self.facades[fi].state {
                FacadeState::Intact | FacadeState::Fractured => {
                    // Check if a nearby CSG blast undercut or overlapped the facade anchor!
                    for b in world.brushes.iter().rev().take(6) {
                        if b.op == crate::sdf_csg_world::CsgEditOp::SubtractSphere
                            && (b.center - self.facades[fi].anchor_pos).len()
                                <= b.radius_or_half + 1.85
                        {
                            self.damage_urban_facade(fi, 200.0, combat, time_sec, logs, sfx_out);
                            break;
                        }
                    }
                }
                FacadeState::ShearingOff => {
                    self.facades[fi].fall_vel_y -= 24.0 * dt;
                    self.facades[fi].pos.y += self.facades[fi].fall_vel_y * dt;
                    if self.facades[fi].pos.y <= self.facades[fi].ground_y + 0.25 {
                        self.facades[fi].pos.y = self.facades[fi].ground_y;
                        self.facades[fi].state = FacadeState::Collapsed;
                        let impact_pt = self.facades[fi].pos;
                        world.push_combat_subtract_sphere(impact_pt, 2.05);
                        combat.structural_breaches += 1;
                        combat.spawn_masonry_rubble_burst(
                            impact_pt + Vec3::new(0.0, 0.5, 0.0),
                            Vec3::UP,
                            7,
                            13.5,
                            true,
                        );
                        combat.fx_ring.emit_csg_explosion_fx(impact_pt, 2.1);
                        sfx_out.push(SfxEvent::at(SfxKind::StructuralCollapse, impact_pt));
                        combat.pending_rumble = Some((0.88, 0.92, 0.26));

                        // 420-DMG Street Crush beneath the multi-ton falling concrete facade!
                        let mut ei = 0usize;
                        while ei < combat.enemies.len() {
                            if (combat.enemies[ei].pos - impact_pt).len() <= 4.2 {
                                combat.enemies[ei].hp -= 420.0;
                                if combat.enemies[ei].hp <= 0.0 {
                                    combat.fx_ring.emit_armor_shatter_burst(combat.enemies[ei].pos, 1.5);
                                    if ei < combat.enemy_anim.len() {
                                        combat.enemy_anim.swap_remove(ei);
                                    }
                                    combat.enemies.swap_remove(ei);
                                    combat.kills += 1;
                                    combat.score += 380;
                                    continue;
                                }
                            }
                            ei += 1;
                        }
                        logs.log(
                            time_sec,
                            LogCategory::World,
                            &format!(
                                "URBAN FACADE SLAB CRASHED ONTO STREET AT ({:.1}, {:.1})!",
                                impact_pt.x, impact_pt.z
                            ),
                        );
                        domino_events.push((impact_pt, 6.8));
                    }
                }
                FacadeState::Collapsed => {}
            }
        }

        // 2. Step Volatile Navier Hydro-Capacitor Pylons (`3.1m` CSG crater + `8.5m` EM Cage-Strip Wave!)
        for hi in 0..self.hydro_pylons.len() {
            if self.hydro_pylons[hi].detonated {
                continue;
            }
            if self.hydro_pylons[hi].hurt_flash > 0.0 {
                self.hydro_pylons[hi].hurt_flash = (self.hydro_pylons[hi].hurt_flash - dt).max(0.0);
            }
            // Also ignite if caught inside a fresh CSG blast crater!
            if self.hydro_pylons[hi].chain_fuse < 0.0 {
                for b in world.brushes.iter().rev().take(4) {
                    if b.op == crate::sdf_csg_world::CsgEditOp::SubtractSphere
                        && (b.center - self.hydro_pylons[hi].pos).len() <= b.radius_or_half + 1.35
                    {
                        self.hydro_pylons[hi].chain_fuse = 0.04;
                        break;
                    }
                }
            }
            if self.hydro_pylons[hi].chain_fuse >= 0.0 {
                self.hydro_pylons[hi].chain_fuse -= dt;
                if self.hydro_pylons[hi].chain_fuse <= 0.0 {
                    self.hydro_pylons[hi].detonated = true;
                    let hpos = self.hydro_pylons[hi].pos;
                    world.push_combat_subtract_sphere(hpos, 3.10);
                    combat.structural_breaches += 1;
                    combat.spawn_masonry_rubble_burst(
                        hpos + Vec3::new(0.0, 0.8, 0.0),
                        Vec3::UP,
                        6,
                        15.0,
                        true,
                    );
                    combat.fx_ring.emit_csg_explosion_fx(hpos, 3.1);
                    combat.fx_ring.push_flash_light(
                        hpos + Vec3::new(0.0, 1.4, 0.0),
                        11.5,
                        [0.25, 2.35, 2.45],
                        2.6,
                        0.32,
                    );
                    sfx_out.push(SfxEvent::at(SfxKind::HydroCapacitorBlast, hpos));
                    combat.pending_rumble = Some((0.92, 0.96, 0.28));

                    // 8.5m Hydro-EM Overload Wave: 280 AoE damage + instant outer Geodesic Cage Strip!
                    combat.sync_enemy_anim_len();
                    let mut ei = 0usize;
                    while ei < combat.enemies.len() {
                        let ep = combat.enemies[ei].pos;
                        let de = (ep - hpos).len();
                        if de <= 8.5 {
                            let fall = (1.0 - de / 9.5).clamp(0.42, 1.0);
                            let was_armored = !combat.enemies[ei].is_core_exposed();
                            let half_hp = combat.enemies[ei].max_hp * 0.48;
                            combat.enemies[ei].hp = (combat.enemies[ei].hp - 280.0 * fall).min(half_hp);
                            if was_armored && combat.enemies[ei].hp > 0.0 {
                                combat.armor_shatters += 1;
                                combat.fx_ring.emit_armor_shatter_burst(ep + Vec3::new(0.0, 0.9, 0.0), 1.3);
                            }
                            if combat.enemies[ei].hp <= 0.0 {
                                combat.fx_ring.emit_armor_shatter_burst(ep, 1.45);
                                if ei < combat.enemy_anim.len() {
                                    combat.enemy_anim.swap_remove(ei);
                                }
                                combat.enemies.swap_remove(ei);
                                combat.kills += 1;
                                combat.score += 320;
                                continue;
                            } else {
                                let kb = (ep - hpos).normalized_or(Vec3::UP) * (14.0 * fall)
                                    + Vec3::new(0.0, 4.5, 0.0);
                                combat.enemies[ei].vel += kb;
                                combat.enemies[ei].hurt_flash = 0.24;
                                if ei < combat.enemy_anim.len() {
                                    combat.enemy_anim[ei].hurt_stagger = 0.46;
                                }
                            }
                        }
                        ei += 1;
                    }

                    self.style.award(
                        290.0,
                        "HYDRO-CAPACITOR EM CHAIN DETONATION!",
                        time_sec,
                        logs,
                        sfx_out,
                    );
                    self.status_banner =
                        "HYDRO-CAPACITOR DETONATED! (3.1M CRATER + 8.5M EM CAGE-STRIP!)".to_string();
                    self.status_timer = 3.0;
                    logs.log(
                        time_sec,
                        LogCategory::World,
                        &format!(
                            "NAVIER HYDRO-CAPACITOR OVERLOAD AT ({:.1}, {:.1}) -> 3.1M CRATER + 8.5M EM WAVE!",
                            hpos.x, hpos.z
                        ),
                    );
                    domino_events.push((hpos, 7.2));
                }
            }
        }

        // 3. Step Tier-4 Multi-Story Collapsible Steel-Truss Rooftop Skybridges!
        for si in 0..self.skybridges.len() {
            if self.skybridges[si].hurt_flash > 0.0 {
                self.skybridges[si].hurt_flash = (self.skybridges[si].hurt_flash - dt).max(0.0);
            }
            match self.skybridges[si].state {
                SkybridgeState::Intact | SkybridgeState::Buckling => {
                    for b in world.brushes.iter().rev().take(6) {
                        if b.op == crate::sdf_csg_world::CsgEditOp::SubtractSphere {
                            let dl = (b.center - self.skybridges[si].anchor_left).len();
                            let dr = (b.center - self.skybridges[si].anchor_right).len();
                            if dl.min(dr) <= b.radius_or_half + 1.95 {
                                self.damage_rooftop_skybridge(si, 240.0, combat, time_sec, logs, sfx_out);
                                break;
                            }
                        }
                    }
                }
                SkybridgeState::Plunging => {
                    self.skybridges[si].fall_vel_y -= 26.0 * dt;
                    self.skybridges[si].pos.y += self.skybridges[si].fall_vel_y * dt;
                    let cur_p = self.skybridges[si].pos;
                    let h_span = self.skybridges[si].half_span + 1.2;

                    // Mid-air Multi-Story Sweep Crush: crushes enemies & shears lower bridges/facades on the way down!
                    let mut ei = 0usize;
                    while ei < combat.enemies.len() {
                        let ep = combat.enemies[ei].pos;
                        if (ep.x - cur_p.x).abs() <= h_span
                            && (ep.z - cur_p.z).abs() <= 2.4
                            && (ep.y - cur_p.y).abs() <= 2.2
                        {
                            combat.enemies[ei].hp -= 520.0;
                            if combat.enemies[ei].hp <= 0.0 {
                                combat.fx_ring.emit_armor_shatter_burst(ep, 1.6);
                                if ei < combat.enemy_anim.len() {
                                    combat.enemy_anim.swap_remove(ei);
                                }
                                combat.enemies.swap_remove(ei);
                                combat.kills += 1;
                                combat.score += 450;
                                continue;
                            }
                        }
                        ei += 1;
                    }
                    // Shear any lower-stratum skybridge directly beneath this plunging multi-ton truss!
                    for lower_i in 0..self.skybridges.len() {
                        if lower_i != si
                            && matches!(
                                self.skybridges[lower_i].state,
                                SkybridgeState::Intact | SkybridgeState::Buckling
                            )
                            && (self.skybridges[lower_i].pos.x - cur_p.x).abs() <= h_span
                            && (self.skybridges[lower_i].pos.z - cur_p.z).abs() <= 3.5
                            && (self.skybridges[lower_i].pos.y - cur_p.y).abs() <= 2.0
                        {
                            self.damage_rooftop_skybridge(lower_i, 240.0, combat, time_sec, logs, sfx_out);
                            self.domino_chain_collapses += 1;
                        }
                    }

                    if self.skybridges[si].pos.y <= self.skybridges[si].ground_y + 0.30 {
                        self.skybridges[si].pos.y = self.skybridges[si].ground_y;
                        self.skybridges[si].state = SkybridgeState::Collapsed;
                        self.skybridge_collapses += 1;
                        let imp = self.skybridges[si].pos;
                        world.push_combat_subtract_sphere(imp - Vec3::new(2.4, 0.0, 0.0), 2.35);
                        world.push_combat_subtract_sphere(imp + Vec3::new(2.4, 0.0, 0.0), 2.35);
                        combat.structural_breaches += 2;
                        combat.spawn_masonry_rubble_burst(
                            imp + Vec3::new(0.0, 0.7, 0.0),
                            Vec3::UP,
                            9,
                            15.5,
                            true,
                        );
                        combat.fx_ring.emit_csg_explosion_fx(imp, 2.7);
                        sfx_out.push(SfxEvent::at(SfxKind::StructuralCollapse, imp));
                        combat.pending_rumble = Some((0.96, 1.0, 0.32));
                        logs.log(
                            time_sec,
                            LogCategory::World,
                            &format!(
                                "ROOFTOP SKYBRIDGE CRASHED ONTO BOULEVARD AT ({:.1}, {:.1})!",
                                imp.x, imp.z
                            ),
                        );
                        domino_events.push((imp, 8.2));
                    }
                }
                SkybridgeState::Collapsed => {}
            }
        }

        for (ep_pt, rad) in domino_events {
            self.trigger_domino_chain_shock(ep_pt, rad, world, combat, time_sec, logs, sfx_out);
        }
        if !self.skybridges.is_empty() {
            self.sync_skybridge_colliders(meshes);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_load_bearing_pillars(
        &mut self,
        dt: f32,
        time_sec: f32,
        player: &PlayerState,
        world: &mut SdfCsgWorld,
        _meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        let mut boss_crushes: Vec<Vec3> = Vec::new();
        for idx in 0..self.pillars.len() {
            match self.pillars[idx].state {
                PillarState::Standing => {
                    let probes = self.pillars[idx].anchor_points();
                    let mut intact = 0u8;
                    for &pt in &probes {
                        if world.eval_sdf(pt) <= 0.08 {
                            intact += 1;
                        }
                    }
                    self.pillars[idx].intact_anchors = intact;
                    // Severing >= 4 of 6 base SDF anchors triggers Teardown-style Structural Collapse!
                    if intact <= 2 {
                        let base_p = self.pillars[idx].base_pos;
                        let target_dir = if self.singularity.active
                            && self.singularity.phase != SingularityPhase::Defeated
                        {
                            Vec3::new(
                                self.singularity.pos.x - base_p.x,
                                0.0,
                                self.singularity.pos.z - base_p.z,
                            )
                            .normalized_or(Vec3::new(0.0, 0.0, 1.0))
                        } else if self.monolith.active
                            && self.monolith.phase != MonolithPhase::Defeated
                        {
                            Vec3::new(
                                self.monolith.pos.x - base_p.x,
                                0.0,
                                self.monolith.pos.z - base_p.z,
                            )
                            .normalized_or(Vec3::new(0.0, 0.0, 1.0))
                        } else if self.boss.active
                            && self.boss.phase != ColossusPhase::Defeated
                        {
                            Vec3::new(
                                self.boss.pos.x - base_p.x,
                                0.0,
                                self.boss.pos.z - base_p.z,
                            )
                            .normalized_or(Vec3::new(0.0, 0.0, 1.0))
                        } else if let Some(en) = combat.enemies.iter().min_by(|a, b| {
                            (a.pos - base_p)
                                .len_sq()
                                .partial_cmp(&(b.pos - base_p).len_sq())
                                .unwrap_or(std::cmp::Ordering::Equal)
                        }) {
                            Vec3::new(en.pos.x - base_p.x, 0.0, en.pos.z - base_p.z)
                                .normalized_or(Vec3::new(0.0, 0.0, 1.0))
                        } else {
                            Vec3::new(base_p.x - player.pos.x, 0.0, base_p.z - player.pos.z)
                                .normalized_or(Vec3::new(0.0, 0.0, 1.0))
                        };

                        self.pillars[idx].state = PillarState::Toppling;
                        self.pillars[idx].fall_dir = target_dir;
                        self.pillars[idx].angular_vel = 0.65;
                        self.style.pillar_collapses += 1;
                        self.style.award(
                            340.0,
                            "TEARDOWN CSG PILLAR COLLAPSE!",
                            time_sec,
                            logs,
                            sfx_out,
                        );
                        combat.fx_ring.emit_armor_shatter_burst(
                            base_p + Vec3::new(0.0, 1.2, 0.0),
                            1.85,
                        );
                        combat.fx_ring.stamp_scorch_decal(
                            Vec3::new(base_p.x, 0.02, base_p.z),
                            Vec3::UP,
                            2.3,
                            DecalKind::CsgRealityBleed,
                            30.0,
                        );
                        spawn_shatter_shards(
                            &mut combat.armor_debris,
                            base_p + Vec3::new(0.0, 1.8, 0.0),
                            10,
                            0.95,
                        );
                        sfx_out.push(SfxEvent::at(SfxKind::StructuralCollapse, base_p));
                        combat.pending_rumble = Some((0.85, 0.90, 0.30));
                        self.status_banner =
                            "LOAD-BEARING PILLAR SEVERED -> MONOLITH CRUSH INBOUND!".to_string();
                        self.status_timer = 2.8;
                        logs.log(
                            time_sec,
                            LogCategory::World,
                            &format!(
                                "CSG STRUCTURAL COLLAPSE AT ({:.1}, {:.1})!",
                                base_p.x, base_p.z
                            ),
                        );
                    }
                }
                PillarState::Toppling => {
                    self.pillars[idx].angular_vel += 4.3 * dt;
                    self.pillars[idx].tilt_angle =
                        (self.pillars[idx].tilt_angle + self.pillars[idx].angular_vel * dt)
                            .min(1.48);

                    if !self.pillars[idx].crush_applied && self.pillars[idx].tilt_angle >= 0.72 {
                        self.pillars[idx].crush_applied = true;
                        let base_p = self.pillars[idx].base_pos;
                        let fdir = self.pillars[idx].fall_dir;
                        let impact_mid = base_p + fdir * (3.6 * self.pillars[idx].scale);
                        let impact_tip = base_p + fdir * (6.6 * self.pillars[idx].scale);

                        // Crush standard enemies along the 7m toppling monolith corridor!
                        let mut i_en = 0usize;
                        while i_en < combat.enemies.len() {
                            let ep = combat.enemies[i_en].pos;
                            let d_mid = (ep - impact_mid).len();
                            let d_tip = (ep - impact_tip).len();
                            if d_mid <= 3.4 || d_tip <= 3.4 {
                                combat.enemies[i_en].hp -= PILLAR_CRUSH_DAMAGE;
                                if combat.enemies[i_en].hp <= 0.0 {
                                    combat.fx_ring.emit_armor_shatter_burst(ep, 1.5);
                                    if i_en < combat.enemy_anim.len() {
                                        combat.enemy_anim.swap_remove(i_en);
                                    }
                                    combat.enemies.swap_remove(i_en);
                                    combat.kills += 1;
                                    combat.score += 450;
                                    continue;
                                }
                            }
                            i_en += 1;
                        }

                        // Crush Colossus Aegis Ward Nodes & stagger the Ossuary Colossus!
                        if self.boss.active && self.boss.phase != ColossusPhase::Defeated {
                            let d_boss = Vec3::new(
                                self.boss.pos.x - impact_tip.x,
                                0.0,
                                self.boss.pos.z - impact_tip.z,
                            )
                            .len()
                            .min(
                                Vec3::new(
                                    self.boss.pos.x - impact_mid.x,
                                    0.0,
                                    self.boss.pos.z - impact_mid.z,
                                )
                                .len(),
                            );
                            if d_boss <= 7.2 {
                                boss_crushes.push(impact_tip);
                            }
                        }
                        if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
                            let d_sng = Vec3::new(
                                self.singularity.pos.x - impact_tip.x,
                                0.0,
                                self.singularity.pos.z - impact_tip.z,
                            )
                            .len()
                            .min(
                                Vec3::new(
                                    self.singularity.pos.x - impact_mid.x,
                                    0.0,
                                    self.singularity.pos.z - impact_mid.z,
                                )
                                .len(),
                            );
                            if d_sng <= 8.4 {
                                boss_crushes.push(impact_tip);
                            }
                        }
                        if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
                            let d_mon = Vec3::new(
                                self.monolith.pos.x - impact_tip.x,
                                0.0,
                                self.monolith.pos.z - impact_tip.z,
                            )
                            .len()
                            .min(
                                Vec3::new(
                                    self.monolith.pos.x - impact_mid.x,
                                    0.0,
                                    self.monolith.pos.z - impact_mid.z,
                                )
                                .len(),
                            );
                            if d_mon <= 7.8 {
                                boss_crushes.push(impact_tip);
                            }
                        }

                        combat.fx_ring.stamp_scorch_decal(
                            Vec3::new(impact_mid.x, 0.02, impact_mid.z),
                            Vec3::UP,
                            2.5,
                            DecalKind::CsgRealityBleed,
                            30.0,
                        );
                        sfx_out.push(SfxEvent::at(SfxKind::StructuralCollapse, impact_mid));
                        combat.spawn_masonry_rubble_burst(
                            impact_mid + Vec3::new(0.0, 0.6, 0.0),
                            Vec3::UP,
                            6,
                            13.0,
                            true,
                        );
                        self.trigger_domino_chain_shock(
                            impact_tip,
                            7.0,
                            world,
                            combat,
                            time_sec,
                            logs,
                            sfx_out,
                        );
                    }

                    if self.pillars[idx].tilt_angle >= 1.48 {
                        self.pillars[idx].state = PillarState::Collapsed;
                    }
                }
                PillarState::Collapsed => {}
            }
        }

        for crush_pt in boss_crushes {
            if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
                let mut shattered = 0usize;
                for si in 0..4 {
                    if self.singularity.prism_shards[si].alive && shattered < 2 {
                        shattered += 1;
                        self.damage_singularity_prism_shard(
                            si,
                            999.0,
                            combat,
                            time_sec,
                            logs,
                            sfx_out,
                            profile_path,
                        );
                    }
                }
                self.singularity.stagger_timer = 3.0;
                self.damage_singularity_body(
                    620.0,
                    true,
                    true,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
                combat.score += 750;
                logs.log(
                    time_sec,
                    LogCategory::Combat,
                    &format!(
                        "REACTOR PYLON CRUSHED COGNITIVE SINGULARITY AT ({:.1}, {:.1}) (-620HP + STAGGER)!",
                        crush_pt.x, crush_pt.z
                    ),
                );
                continue;
            }
            if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
                let mut blinded = 0usize;
                for oi in 0..6 {
                    if self.monolith.ocular_nodes[oi].alive && blinded < 2 {
                        blinded += 1;
                        self.damage_monolith_ocular_node(
                            oi,
                            999.0,
                            combat,
                            time_sec,
                            logs,
                            sfx_out,
                            profile_path,
                        );
                    }
                }
                self.monolith.stagger_timer = 2.8;
                self.damage_monolith_body(
                    560.0,
                    true,
                    true,
                    combat,
                    time_sec,
                    logs,
                    sfx_out,
                    profile_path,
                );
                combat.score += 650;
                logs.log(
                    time_sec,
                    LogCategory::Combat,
                    &format!(
                        "ESCHER PILLAR CRUSHED SENTIENT MONOLITH AT ({:.1}, {:.1}) (-560HP + STAGGER)!",
                        crush_pt.x, crush_pt.z
                    ),
                );
                continue;
            }
            // Toppling a Load-Bearing Containment Pillar onto the Colossus shatters up to 2 Aegis Ward Nodes
            // AND inflicts 520.0 direct structural crush damage + 2.5s stagger!
            let mut crushed_wards = 0usize;
            for ni in 0..4 {
                if self.boss.aegis_nodes[ni].alive && crushed_wards < 2 {
                    crushed_wards += 1;
                    self.damage_aegis_node(
                        ni,
                        999.0,
                        combat,
                        time_sec,
                        logs,
                        sfx_out,
                        profile_path,
                    );
                }
            }
            self.boss.stagger_timer = 2.6;
            self.damage_colossus_body(
                520.0,
                true,
                true,
                combat,
                time_sec,
                logs,
                sfx_out,
                profile_path,
            );
            combat.score += 600;
            logs.log(
                time_sec,
                LogCategory::Combat,
                &format!(
                    "MONOLITH PILLAR CRUSHED COLOSSUS AT ({:.1}, {:.1}) (-520HP + STAGGER)!",
                    crush_pt.x, crush_pt.z
                ),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_colossus_ai(
        &mut self,
        dt: f32,
        time_sec: f32,
        glyph_visor_on: bool,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let time_scale = if combat.chrono_timer > 0.0
            && (self.boss.pos - combat.chrono_center).len() <= combat.chrono_radius
        {
            0.18
        } else {
            1.0
        };
        let eff_dt = dt * time_scale;
        self.boss.clock += eff_dt;
        if self.boss.hurt_flash > 0.0 {
            self.boss.hurt_flash = (self.boss.hurt_flash - dt).max(0.0);
        }
        if self.boss.stagger_timer > 0.0 {
            self.boss.stagger_timer = (self.boss.stagger_timer - dt).max(0.0);
        }

        // Hovering figure-8 containment shaft patrol + player tracking yaw
        let hover_x = (self.boss.clock * 0.72).sin() * 3.4;
        let hover_y = (self.boss.clock * 1.35).cos() * 0.65;
        let hover_z = (self.boss.clock * 0.48).cos() * 1.8;
        self.boss.pos = self.boss.home_pos + Vec3::new(hover_x, hover_y, hover_z);

        let to_player = player.eye_pos(cfg) - self.boss.pos;
        self.boss.yaw = to_player.x.atan2(to_player.z);

        // Orbiting Geodesic Aegis Ward Nodes
        let orbit_spd = if self.boss.phase == ColossusPhase::Phase3SingularityOverdrive {
            2.15
        } else {
            1.15
        };
        for (i, node) in self.boss.aegis_nodes.iter_mut().enumerate() {
            if node.hurt_flash > 0.0 {
                node.hurt_flash = (node.hurt_flash - dt).max(0.0);
            }
            node.orbit_phase += orbit_spd * eff_dt;
            let (s, c) = node.orbit_phase.sin_cos();
            let rad = 4.35;
            let bob = ((self.boss.clock * 2.2) + (i as f32) * 1.57).sin() * 0.85;
            node.world_pos = self.boss.pos + Vec3::new(c * rad, 0.4 + bob, s * rad);
        }

        if self.boss.stagger_timer > 0.0 {
            return;
        }

        // Phase 2 & 3 Sentient Ocular Gaze-Lock buildup (purged/blocked by F3 Cognitive Hazard Visor!)
        if self.boss.phase != ColossusPhase::Phase1GeodesicAegis {
            if glyph_visor_on {
                combat.gaze_distortion = (combat.gaze_distortion - dt * 1.8).max(0.0);
            } else {
                let look_cos = to_player.normalized_or(Vec3::UP).dot(-player.camera_basis().0);
                if look_cos > 0.55 {
                    combat.gaze_distortion = (combat.gaze_distortion + eff_dt * 0.14).min(0.85);
                }
            }
        }

        // Phase 2 & 3 Periodic Shaft Wall-Gravity Inversion Wave!
        if self.boss.phase != ColossusPhase::Phase1GeodesicAegis {
            self.boss.grav_pulse_cooldown -= eff_dt;
            if self.boss.grav_pulse_cooldown <= 0.0 {
                self.boss.grav_pulse_cooldown = 11.5;
                let wall_axis = if ((self.boss.clock as i32) & 1) == 0 {
                    GravityAxis::PosX
                } else {
                    GravityAxis::NegX
                };
                player.target_grav_up = wall_axis.up_vec();
                player.manual_grav_timer = 5.5;
                sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
                self.status_banner =
                    "COLOSSUS ESCHER GRAVITY WAVE -> 90-DEG SHAFT WALLS ACTIVE (Z TO RESET)!"
                        .to_string();
                self.status_timer = 3.0;
                logs.log(
                    time_sec,
                    LogCategory::World,
                    "COLOSSUS PULSED 90-DEG ESCHER SHAFT GRAVITY WAVE!",
                );
            }
        }

        // Plasma Tri-Bolt & Spiral Singularity Volley
        self.boss.attack_cooldown -= eff_dt;
        if self.boss.attack_cooldown <= 0.0 {
            let dir_p = to_player.normalized_or(Vec3::new(0.0, 0.0, -1.0));
            let side = dir_p.cross(Vec3::UP).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let fan_count = match self.boss.phase {
                ColossusPhase::Phase1GeodesicAegis => 3,
                ColossusPhase::Phase2OssuaryGravityShaft => 5,
                _ => 7,
            };
            let half_f = (fan_count - 1) as f32 * 0.5;
            for k in 0..fan_count {
                let spread = ((k as f32) - half_f) * 0.11;
                let bdir = (dir_p + side * spread).normalized();
                combat.projectiles.push(Projectile {
                    kind: ProjectileKind::EnemyPlasmaBolt,
                    pos: self.boss.pos + bdir * 2.9,
                    vel: bdir * 25.0,
                    ttl: 4.5,
                    damage: 14.0,
                    bounces_left: 0,
                });
            }
            combat.tracer_beams.push(RailBeamVisual {
                start: self.boss.pos,
                end: self.boss.pos + dir_p * 6.5,
                timer: 0.18,
            });
            sfx_out.push(SfxEvent::at(SfxKind::GrenadeLaunch, self.boss.pos));
            self.boss.attack_cooldown = match self.boss.phase {
                ColossusPhase::Phase1GeodesicAegis => 1.85,
                ColossusPhase::Phase2OssuaryGravityShaft => 1.45,
                _ => 1.15,
            };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_harbor_leviathan_ai(
        &mut self,
        dt: f32,
        _time_sec: f32,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
        _logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let dt_eff = if combat.chrono_timer > 0.0 { dt * 0.25 } else { dt };
        self.harbor_warden.clock += dt_eff;
        self.harbor_warden.hurt_flash = (self.harbor_warden.hurt_flash - dt).max(0.0);
        self.harbor_warden.stagger_timer = (self.harbor_warden.stagger_timer - dt_eff).max(0.0);

        let p_eye = player.eye_pos(cfg);
        let dist_p = (p_eye - self.harbor_warden.pos).len();
        self.harbor_warden.player_within_hud_range = player.pos.z < -31.5 || dist_p <= 46.0;
        if !self.harbor_warden.aggro_engaged && (player.pos.z < -34.0 || dist_p <= 38.0) {
            self.harbor_warden.aggro_engaged = true;
            self.status_banner = "MINI-BOSS: HARBOR LEVIATHAN WARDEN!".to_string();
            self.status_timer = 3.2;
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.harbor_warden.pos));
        }

        let sway_x = (self.harbor_warden.clock * 0.95).sin() * 5.2;
        let sway_y = (self.harbor_warden.clock * 1.7).cos() * 0.65;
        self.harbor_warden.pos = self.harbor_warden.home_pos + Vec3::new(sway_x, sway_y, 0.0);
        let to_p = (p_eye - self.harbor_warden.pos).normalized_or(Vec3::new(0.0, 0.0, 1.0));
        self.harbor_warden.yaw = to_p.x.atan2(to_p.z);

        for (i, sh) in self.harbor_warden.relay_shards.iter_mut().enumerate() {
            sh.hurt_flash = (sh.hurt_flash - dt).max(0.0);
            if sh.alive {
                let ang = self.harbor_warden.clock * 1.55 + (i as f32) * std::f32::consts::PI;
                let (s, c) = ang.sin_cos();
                sh.orbit_phase = ang;
                sh.world_pos = self.harbor_warden.pos + Vec3::new(c * 3.5, 0.35 * (ang * 2.0).sin(), s * 3.5);
            }
        }

        if !self.harbor_warden.aggro_engaged
            || !combat.ai_enabled
            || self.harbor_warden.stagger_timer > 0.0
            || dist_p > 64.0
        {
            return;
        }

        self.harbor_warden.attack_cooldown -= dt_eff;
        if self.harbor_warden.attack_cooldown <= 0.0 {
            let enraged = self.harbor_warden.hp <= self.harbor_warden.max_hp * 0.50;
            self.harbor_warden.attack_cooldown = if enraged { 1.35 } else { 1.85 };
            let right = Vec3::new(to_p.z, 0.0, -to_p.x).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let fan: &[f32] = if enraged { &[-0.16, 0.0, 0.16] } else { &[-0.09, 0.09] };
            for &ofs in fan {
                let d = (to_p + right * ofs).normalized_or(to_p);
                combat.projectiles.push(Projectile {
                    kind: ProjectileKind::EnemyPlasmaBolt,
                    pos: self.harbor_warden.pos + d * 1.8,
                    vel: d * 25.0,
                    ttl: 3.6,
                    bounces_left: 0,
                    damage: if enraged { 15.0 } else { 12.0 },
                });
            }
            sfx_out.push(SfxEvent::at(SfxKind::GrenadeLaunch, self.harbor_warden.pos));
        }
    }

    pub fn damage_harbor_relay_shard(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= 2 || !self.harbor_warden.relay_shards[idx].alive {
            return;
        }
        self.harbor_warden.aggro_engaged = true;
        let spos = self.harbor_warden.relay_shards[idx].world_pos;
        self.harbor_warden.relay_shards[idx].hp -= dmg;
        self.harbor_warden.relay_shards[idx].hurt_flash = 0.20;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, spos));
        if self.harbor_warden.relay_shards[idx].hp <= 0.0 {
            self.harbor_warden.relay_shards[idx].alive = false;
            self.harbor_warden.relay_shards[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(spos, 1.5);
            spawn_shatter_shards(&mut combat.armor_debris, spos, 8, 0.85);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, spos));
            let rem = self.harbor_warden.active_relay_count();
            self.style.award(220.0, "HARBOR RELAY SHATTERED!", time_sec, logs, sfx_out);
            self.status_banner = format!("HARBOR RELAY SHATTERED ({}/2 LEFT)!", rem);
            self.status_timer = 2.4;
            self.damage_harbor_leviathan_body(135.0, true, true, combat, time_sec, logs, sfx_out);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_harbor_leviathan_body(
        &mut self,
        raw_dmg: f32,
        is_crit_or_heavy: bool,
        bypass_relays: bool,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if !self.harbor_warden.active || self.harbor_warden.defeated {
            return;
        }
        self.harbor_warden.aggro_engaged = true;
        let relays = self.harbor_warden.active_relay_count();
        let mult = if relays > 0 && !bypass_relays {
            0.35
        } else if is_crit_or_heavy {
            1.35
        } else {
            1.00
        };
        self.harbor_warden.hp = (self.harbor_warden.hp - raw_dmg * mult).max(0.0);
        self.harbor_warden.hurt_flash = 0.18;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, self.harbor_warden.pos));

        if self.harbor_warden.hp <= 320.0 && self.harbor_warden.hp > 0.0 && !self.harbor_warden.astral_finisher_ready {
            self.harbor_warden.astral_finisher_ready = true;
            self.status_banner = "WARDEN EXPOSED: K/F/R3 ASTRAL SEAL!".to_string();
            self.status_timer = 3.6;
        }

        if self.harbor_warden.hp <= 0.0 {
            self.harbor_warden.defeated = true;
            self.harbor_warden.victory_pending_claim = true;
            let p = self.harbor_warden.pos;
            combat.armor_shatters += 1;
            combat.kills += 1;
            combat.score += 1500;
            combat.fx_ring.emit_armor_shatter_burst(p, 2.8);
            spawn_shatter_shards(&mut combat.armor_debris, p, 16, 1.3);
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, p));
            sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));
            self.style.award(460.0, "HARBOR LEVIATHAN DESTROYED!", time_sec, logs, sfx_out);
            self.status_banner = "HARBOR LEVIATHAN CLEARED (+600CR +2C)!".to_string();
            self.status_timer = 4.2;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "NAVIER MINI-BOSS DEFEATED: HYDRO-HARBOR LEVIATHAN WARDEN (+600CR +2 CORES)",
            );
        }
    }

    fn step_navier_story_contract_120hz(&mut self, dt: f32) {
        self.story_contract.sump_conduit.hurt_flash =
            (self.story_contract.sump_conduit.hurt_flash - dt).max(0.0);
        for dr in &mut self.story_contract.dam_relays {
            dr.hurt_flash = (dr.hurt_flash - dt).max(0.0);
        }
    }

    pub fn damage_story_sump_conduit(
        &mut self,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if !self.story_contract.active
            || self.story_contract.stage != 1
            || !self.story_contract.sump_conduit.alive
        {
            return;
        }
        let pos = self.story_contract.sump_conduit.world_pos;
        self.story_contract.sump_conduit.hp -= dmg;
        self.story_contract.sump_conduit.hurt_flash = 0.22;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, pos));
        if self.story_contract.sump_conduit.hp <= 0.0 {
            self.story_contract.sump_conduit.alive = false;
            self.story_contract.sump_conduit.hp = 0.0;
            self.story_contract.stage = 2;
            self.story_contract.pending_stage1_claim = true;
            self.story_contract.pending_weather_escalation = Some(1);
            for (i, &rx) in [-11.5f32, 11.5f32].iter().enumerate() {
                self.story_contract.dam_relays[i] = AegisWardNode {
                    alive: true,
                    hp: STORY_DAM_RELAY_HP,
                    max_hp: STORY_DAM_RELAY_HP,
                    orbit_phase: (i as f32) * std::f32::consts::PI,
                    world_pos: Vec3::new(rx, 20.8, 40.5),
                    hurt_flash: 0.0,
                };
            }
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(pos, 2.0);
            spawn_shatter_shards(&mut combat.armor_debris, pos, 12, 1.05);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, pos));
            sfx_out.push(SfxEvent::local(SfxKind::WeatherSquallShift));
            self.style.award(320.0, "SUMP CONDUIT BREACHED -> SQUALL!", time_sec, logs, sfx_out);
            self.status_banner = "STG 1 CLEARED (+300CR)! SQUALL -> D1 DAM!".to_string();
            self.status_timer = 4.2;
            logs.log(
                time_sec,
                LogCategory::World,
                "CONTRACT STAGE 1 CLEARED: D3 SUMP CONDUIT -> NEON RAIN-SQUALL & D1 DAM RELAYS",
            );
        }
    }

    pub fn damage_story_dam_relay(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if !self.story_contract.active
            || self.story_contract.stage != 2
            || idx >= 2
            || !self.story_contract.dam_relays[idx].alive
        {
            return;
        }
        let pos = self.story_contract.dam_relays[idx].world_pos;
        self.story_contract.dam_relays[idx].hp -= dmg;
        self.story_contract.dam_relays[idx].hurt_flash = 0.22;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, pos));
        if self.story_contract.dam_relays[idx].hp <= 0.0 {
            self.story_contract.dam_relays[idx].alive = false;
            self.story_contract.dam_relays[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(pos, 1.9);
            spawn_shatter_shards(&mut combat.armor_debris, pos, 10, 0.95);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, pos));
            let rem = self.story_contract.active_dam_relay_count();
            if rem > 0 {
                self.style.award(240.0, "DAM SURGE RELAY SHATTERED!", time_sec, logs, sfx_out);
                self.status_banner = format!("DAM SURGE RELAY SHATTERED ({}/2 LEFT)!", rem);
                self.status_timer = 3.0;
            } else {
                self.story_contract.stage = 3;
                self.story_contract.pending_stage2_claim = true;
                self.story_contract.pending_weather_escalation = Some(2);
                self.breach_titan = BreachArchonTitanMiniBoss::spawn_at(Vec3::new(54.0, 10.6, 0.0));
                sfx_out.push(SfxEvent::local(SfxKind::StormThunderclap));
                sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.breach_titan.pos));
                self.style.award(420.0, "HYDRO-STORM UNLEASHED -> ARCHON TITAN!", time_sec, logs, sfx_out);
                self.status_banner = "STG 2 CLEARED (+400CR)! STORM -> D4 TITAN!".to_string();
                self.status_timer = 4.5;
                logs.log(
                    time_sec,
                    LogCategory::World,
                    "CONTRACT STAGE 2 CLEARED: HYDRO-ELECTRICAL STORM -> D4 BREACH PLAZA ARCHON TITAN SPAWNED!",
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_breach_archon_titan_ai(
        &mut self,
        dt: f32,
        _time_sec: f32,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
        _logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let dt_eff = if combat.chrono_timer > 0.0 { dt * 0.25 } else { dt };
        self.breach_titan.clock += dt_eff;
        self.breach_titan.hurt_flash = (self.breach_titan.hurt_flash - dt).max(0.0);
        self.breach_titan.stagger_timer = (self.breach_titan.stagger_timer - dt_eff).max(0.0);

        let p_eye = player.eye_pos(cfg);
        let dist_p = (p_eye - self.breach_titan.pos).len();
        self.breach_titan.player_within_hud_range = player.pos.x > 31.5 || dist_p <= 46.0;
        if !self.breach_titan.aggro_engaged && (player.pos.x > 34.0 || dist_p <= 38.0) {
            self.breach_titan.aggro_engaged = true;
            self.status_banner = "FINALE BOSS: BREACH PLAZA ARCHON TITAN!".to_string();
            self.status_timer = 3.4;
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.breach_titan.pos));
        }

        let sway_z = (self.breach_titan.clock * 0.88).sin() * 5.6;
        let sway_y = (self.breach_titan.clock * 1.65).cos() * 0.72;
        self.breach_titan.pos = self.breach_titan.home_pos + Vec3::new(0.0, sway_y, sway_z);
        let to_p = (p_eye - self.breach_titan.pos).normalized_or(Vec3::new(-1.0, 0.0, 0.0));
        self.breach_titan.yaw = to_p.x.atan2(to_p.z);

        for (i, py) in self.breach_titan.aegis_pylons.iter_mut().enumerate() {
            py.hurt_flash = (py.hurt_flash - dt).max(0.0);
            if py.alive {
                let ang = self.breach_titan.clock * 1.65 + (i as f32) * (std::f32::consts::TAU / 3.0);
                let (s, c) = ang.sin_cos();
                py.orbit_phase = ang;
                py.world_pos = self.breach_titan.pos + Vec3::new(c * 4.1, 0.42 * (ang * 2.0).sin(), s * 4.1);
            }
        }

        if !self.breach_titan.aggro_engaged
            || !combat.ai_enabled
            || self.breach_titan.stagger_timer > 0.0
            || dist_p > 66.0
        {
            return;
        }

        self.breach_titan.attack_cooldown -= dt_eff;
        if self.breach_titan.attack_cooldown <= 0.0 {
            let enraged = self.breach_titan.hp <= self.breach_titan.max_hp * 0.50;
            self.breach_titan.attack_cooldown = if enraged { 1.25 } else { 1.75 };
            let right = Vec3::new(to_p.z, 0.0, -to_p.x).normalized_or(Vec3::new(0.0, 0.0, 1.0));
            let fan: &[f32] = if enraged {
                &[-0.22, -0.11, 0.0, 0.11, 0.22]
            } else {
                &[-0.13, 0.0, 0.13]
            };
            for &ofs in fan {
                let d = (to_p + right * ofs).normalized_or(to_p);
                combat.projectiles.push(Projectile {
                    kind: ProjectileKind::EnemyPlasmaBolt,
                    pos: self.breach_titan.pos + d * 2.0,
                    vel: d * 26.5,
                    ttl: 3.6,
                    bounces_left: 0,
                    damage: if enraged { 16.0 } else { 13.0 },
                });
            }
            sfx_out.push(SfxEvent::at(SfxKind::GrenadeLaunch, self.breach_titan.pos));
        }
    }

    pub fn damage_breach_titan_pylon(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= 3 || !self.breach_titan.aegis_pylons[idx].alive {
            return;
        }
        self.breach_titan.aggro_engaged = true;
        let ppos = self.breach_titan.aegis_pylons[idx].world_pos;
        self.breach_titan.aegis_pylons[idx].hp -= dmg;
        self.breach_titan.aegis_pylons[idx].hurt_flash = 0.20;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, ppos));
        if self.breach_titan.aegis_pylons[idx].hp <= 0.0 {
            self.breach_titan.aegis_pylons[idx].alive = false;
            self.breach_titan.aegis_pylons[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(ppos, 1.65);
            spawn_shatter_shards(&mut combat.armor_debris, ppos, 9, 0.90);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, ppos));
            let rem = self.breach_titan.active_pylon_count();
            self.style.award(240.0, "ARCHON AEGIS PYLON SHATTERED!", time_sec, logs, sfx_out);
            self.status_banner = format!("ARCHON PYLON SHATTERED ({}/3 LEFT)!", rem);
            self.status_timer = 2.5;
            self.damage_breach_archon_titan_body(145.0, true, true, combat, time_sec, logs, sfx_out);
        }
    }

    /// `-460 HP` Overload Stagger triggered by CSG Wall Spall, Hydro-Capacitor EM Wave, or Singularity Whip!
    pub fn overload_stagger_breach_archon_titan(
        &mut self,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if !self.breach_titan.active || self.breach_titan.defeated {
            return;
        }
        self.breach_titan.stagger_timer = 1.85;
        sfx_out.push(SfxEvent::local(SfxKind::StormThunderclap));
        self.style.award(340.0, "ARCHON TITAN EM OVERLOAD (-460)!", time_sec, logs, sfx_out);
        self.damage_breach_archon_titan_body(460.0 / 1.40, true, true, combat, time_sec, logs, sfx_out);
        if !self.breach_titan.defeated && !self.breach_titan.astral_finisher_ready {
            self.status_banner = "ARCHON TITAN OVERLOADED (-460 HP)!".to_string();
            self.status_timer = 3.0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_breach_archon_titan_body(
        &mut self,
        raw_dmg: f32,
        is_crit_or_heavy: bool,
        bypass_pylons: bool,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if !self.breach_titan.active || self.breach_titan.defeated {
            return;
        }
        self.breach_titan.aggro_engaged = true;
        let pylons = self.breach_titan.active_pylon_count();
        let mult = if pylons > 0 && !bypass_pylons {
            0.25
        } else if is_crit_or_heavy {
            1.40
        } else {
            1.00
        };
        self.breach_titan.hp = (self.breach_titan.hp - raw_dmg * mult).max(0.0);
        self.breach_titan.hurt_flash = 0.18;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, self.breach_titan.pos));

        if self.breach_titan.hp <= 360.0
            && self.breach_titan.hp > 0.0
            && !self.breach_titan.astral_finisher_ready
        {
            self.breach_titan.astral_finisher_ready = true;
            self.status_banner = "TITAN EXPOSED: K/F/R3 FLOODGATE SEAL!".to_string();
            self.status_timer = 3.8;
        }

        if self.breach_titan.hp <= 0.0 {
            self.breach_titan.defeated = true;
            self.breach_titan.victory_pending_claim = true;
            if self.story_contract.active {
                self.story_contract.stage = 4;
            }
            let p = self.breach_titan.pos;
            combat.armor_shatters += 1;
            combat.kills += 1;
            combat.score += 2200;
            combat.fx_ring.emit_armor_shatter_burst(p, 3.2);
            spawn_shatter_shards(&mut combat.armor_debris, p, 20, 1.45);
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, p));
            sfx_out.push(SfxEvent::local(SfxKind::StormThunderclap));
            sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));
            self.style.award(780.0, "BREACH ARCHON TITAN DESTROYED!", time_sec, logs, sfx_out);
            self.status_banner = "CONTRACT CLEARED: ARCHON TITAN (+800CR +3C)!".to_string();
            self.status_timer = 4.6;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "OPERATION: FLOODGATE BREACH CLEARED — ARCHON TITAN DESTROYED (+800CR +3 CORES)",
            );
        }
    }

    fn complete_gauntlet_victory(
        &mut self,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        self.gauntlet.completed = true;
        let rem_sec = (self.gauntlet.time_limit_sec - self.gauntlet.elapsed_sec).max(0.0);
        let final_rank = self.style.award(
            260.0 + rem_sec * 5.2,
            "BREACH EXTRACTION COMPLETE!",
            time_sec,
            logs,
            sfx_out,
        );
        combat.score += (1000.0 * final_rank.score_multiplier()) as u32;
        sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));

        self.profile.gauntlet_clears += 1;
        if self.profile.best_gauntlet_sec <= 0.01
            || self.gauntlet.elapsed_sec < self.profile.best_gauntlet_sec
        {
            self.profile.best_gauntlet_sec = self.gauntlet.elapsed_sec.max(0.1);
        }
        if final_rank > self.profile.best_gauntlet_rank {
            self.profile.best_gauntlet_rank = final_rank;
        }
        self.profile.total_pillar_collapses += self.style.pillar_collapses;
        self.profile.total_astral_cores += combat.astral_extractions;
        if let Some(p) = profile_path {
            let _ = self.profile.save_to_disk(p);
        }

        self.debrief = MissionDebriefCard {
            open: true,
            mission_title: "CONTAINMENT BREACH GAUNTLET: ALPHA".to_string(),
            victory: true,
            elapsed_sec: self.gauntlet.elapsed_sec,
            final_score: combat.score,
            final_rank,
            csg_breaches: self.style.csg_breaches,
            pillar_collapses: self.style.pillar_collapses,
            astral_cores: combat.astral_extractions,
            personal_best_sec: self.profile.best_gauntlet_sec,
            is_boss_mission: false,
            is_act2_monolith: false,
            is_act3_singularity: false,
        };
        self.status_banner = format!(
            "BREACH COMPLETE IN {:.1}S | FINAL RANK: {}!",
            self.gauntlet.elapsed_sec,
            final_rank.tag()
        );
        self.status_timer = 6.0;
        logs.log(
            time_sec,
            LogCategory::World,
            &format!(
                "BREACH GAUNTLET CLEARED IN {:.1}S | FINAL RANK: {}",
                self.gauntlet.elapsed_sec,
                final_rank.tag()
            ),
        );
    }

    /// Appends dynamic `.OBJ` instances for the Colossus, Aegis Ward Nodes, Load-Bearing Pillars & Reality Anchors!
    pub fn append_dynamic_instances(&self, out: &mut Vec<MeshInstance>, time_sec: f32) {
        // 1. Standing / Toppling / Collapsed Load-Bearing Containment Pillars
        for p in &self.pillars {
            let (pos, yaw, scale, hue) = match p.state {
                PillarState::Standing => {
                    let stress = 1.0 - (p.intact_anchors as f32 / 6.0).clamp(0.0, 1.0);
                    (p.base_pos, p.yaw, p.scale, 0.08 + stress * 0.55)
                }
                PillarState::Toppling => {
                    let drop = p.tilt_angle.sin() * 2.4;
                    let shift = p.fall_dir * (p.tilt_angle.sin() * 2.8 * p.scale);
                    (
                        Vec3::new(
                            p.base_pos.x + shift.x,
                            (p.base_pos.y - drop * 0.45).max(-0.4),
                            p.base_pos.z + shift.z,
                        ),
                        p.fall_dir.x.atan2(p.fall_dir.z),
                        p.scale * 0.92,
                        0.92,
                    )
                }
                PillarState::Collapsed => {
                    let shift = p.fall_dir * (3.2 * p.scale);
                    (
                        Vec3::new(p.base_pos.x + shift.x, -1.95, p.base_pos.z + shift.z),
                        p.fall_dir.x.atan2(p.fall_dir.z),
                        p.scale * 0.88,
                        0.42,
                    )
                }
            };
            out.push(MeshInstance::new(
                self.tpl_ids.load_pillar_mesh,
                pos,
                yaw,
                scale,
                hue,
            ));
        }

        // 2. Act I Boss: Sector 7 Polyhedral Ossuary Colossus (Inner Ossuary Heart + Outer Geodesic Cage + 4 Aegis Wards)
        if self.boss.active && self.boss.phase != ColossusPhase::Defeated {
            let heart_pulse = 1.0 + (time_sec * 6.5).sin() * 0.08;
            let core_hue = if self.boss.astral_finisher_ready {
                0.52
            } else if self.boss.hurt_flash > 0.01 {
                0.96
            } else {
                0.88
            };
            out.push(MeshInstance::new(
                self.tpl_ids.colossus_core_mesh,
                self.boss.pos - Vec3::new(0.0, 2.2, 0.0),
                self.boss.yaw + time_sec * 0.35,
                1.25 * heart_pulse,
                core_hue,
            ));

            // Outer Geodesic Cage remains bolted over the ribcage during Phase 1!
            if self.boss.phase == ColossusPhase::Phase1GeodesicAegis {
                out.push(MeshInstance::new(
                    self.tpl_ids.colossus_cage_mesh,
                    self.boss.pos - Vec3::new(0.0, 2.35, 0.0),
                    self.boss.yaw,
                    1.32,
                    if self.boss.hurt_flash > 0.01 {
                        0.95
                    } else {
                        0.14
                    },
                ));
            }

            for node in &self.boss.aegis_nodes {
                if node.alive {
                    out.push(MeshInstance::new(
                        self.tpl_ids.colossus_aegis_mesh,
                        node.world_pos - Vec3::new(0.0, 0.65, 0.0),
                        node.orbit_phase * 2.0,
                        1.05,
                        if node.hurt_flash > 0.01 { 0.96 } else { 0.56 },
                    ));
                }
            }
        }

        // 2B. Act II Boss: Sentient Escher Monolith + 6 Ocular Wall Arrays + Stairwell Ocular Nodes!
        if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
            let maw_pulse = 1.0 + (time_sec * 5.8).sin() * 0.07;
            let maw_hue = if self.monolith.astral_finisher_ready {
                0.54
            } else if self.monolith.hurt_flash > 0.01 {
                0.96
            } else {
                0.84
            };
            out.push(MeshInstance::new(
                self.tpl_ids.monolith_citadel_mesh,
                self.monolith.pos - Vec3::new(0.0, 2.8, 0.0),
                self.monolith.yaw,
                1.32,
                if self.monolith.hurt_flash > 0.01 { 0.94 } else { 0.24 },
            ));
            let maw_scale = if self.monolith.phase == MonolithPhase::Phase1OcularPanopticon {
                1.05
            } else {
                1.34 * maw_pulse
            };
            out.push(MeshInstance::new(
                self.tpl_ids.monolith_maw_mesh,
                self.monolith.pos - Vec3::new(0.0, 0.35, 0.0),
                self.monolith.yaw + self.monolith.maw_spin_angle,
                maw_scale,
                maw_hue,
            ));
            for node in &self.monolith.ocular_nodes {
                if node.alive {
                    out.push(MeshInstance::new(
                        self.tpl_ids.ocular_gaze_node_mesh,
                        node.world_pos,
                        self.monolith.yaw + (time_sec * 1.3 + node.orbit_phase).sin() * 0.25,
                        1.08,
                        if node.hurt_flash > 0.01 { 0.96 } else { 0.48 },
                    ));
                }
            }
        }
        for oc in &self.stairwell_oculars {
            if oc.alive {
                out.push(MeshInstance::new(
                    self.tpl_ids.ocular_gaze_node_mesh,
                    oc.world_pos,
                    time_sec * 1.4 + oc.orbit_phase,
                    1.04,
                    if oc.hurt_flash > 0.01 { 0.96 } else { 0.46 },
                ));
            }
        }

        // 2C. Act III Final Boss: The Iridescent Cognitive Singularity + 4 Prism Shards + Abyss Locks!
        if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
            let core_pulse = 1.0 + (time_sec * 6.4).sin() * 0.08;
            let heart_hue = if self.singularity.astral_finisher_ready {
                0.52
            } else if self.singularity.hurt_flash > 0.01 {
                0.96
            } else {
                0.76
            };
            out.push(MeshInstance::new(
                self.tpl_ids.singularity_crown_mesh,
                self.singularity.pos - Vec3::new(0.0, 2.5, 0.0),
                self.singularity.yaw + self.singularity.gimbal_spin_angle * 0.45,
                1.36,
                if self.singularity.hurt_flash > 0.01 { 0.95 } else { 0.66 },
            ));
            let heart_sc = if self.singularity.phase == SingularityPhase::Phase1IridescentPrismAegis {
                1.08
            } else {
                1.42 * core_pulse
            };
            out.push(MeshInstance::new(
                self.tpl_ids.singularity_heart_mesh,
                self.singularity.pos,
                -self.singularity.gimbal_spin_angle * 1.25,
                heart_sc,
                heart_hue,
            ));
            for shard in &self.singularity.prism_shards {
                if shard.alive {
                    out.push(MeshInstance::new(
                        self.tpl_ids.cognitive_prism_mesh,
                        shard.world_pos,
                        time_sec * 2.4 + shard.orbit_phase,
                        1.15,
                        if shard.hurt_flash > 0.01 { 0.96 } else { 0.72 },
                    ));
                }
            }
        }
        if self.harbor_warden.active && !self.harbor_warden.defeated {
            let pulse = 1.0 + (time_sec * 5.8).sin() * 0.07;
            let core_hue = if self.harbor_warden.astral_finisher_ready {
                0.52
            } else if self.harbor_warden.hurt_flash > 0.01 {
                0.96
            } else {
                0.58
            };
            out.push(MeshInstance::new(
                self.tpl_ids.singularity_crown_mesh,
                self.harbor_warden.pos - Vec3::new(0.0, 2.2, 0.0),
                self.harbor_warden.yaw + time_sec * 0.75,
                1.14,
                if self.harbor_warden.hurt_flash > 0.01 { 0.95 } else { 0.54 },
            ));
            out.push(MeshInstance::new(
                self.tpl_ids.monolith_maw_mesh,
                self.harbor_warden.pos,
                -time_sec * 1.35,
                1.12 * pulse,
                core_hue,
            ));
            for sh in &self.harbor_warden.relay_shards {
                if sh.alive {
                    out.push(MeshInstance::new(
                        self.tpl_ids.cognitive_prism_mesh,
                        sh.world_pos,
                        time_sec * 2.2 + sh.orbit_phase,
                        1.06,
                        if sh.hurt_flash > 0.01 { 0.96 } else { 0.56 },
                    ));
                }
            }
        }
        if self.story_contract.active {
            if self.story_contract.stage == 1 && self.story_contract.sump_conduit.alive {
                let c = &self.story_contract.sump_conduit;
                out.push(MeshInstance::new(
                    self.tpl_ids.reality_anchor_mesh,
                    c.world_pos - Vec3::new(0.0, 0.9, 0.0),
                    time_sec * 1.9,
                    1.18,
                    if c.hurt_flash > 0.01 { 0.96 } else { 0.34 },
                ));
                out.push(MeshInstance::new(
                    self.tpl_ids.cognitive_prism_mesh,
                    c.world_pos + Vec3::new(0.0, 0.65, 0.0),
                    -time_sec * 2.4,
                    1.15,
                    0.54,
                ));
            } else if self.story_contract.stage == 2 {
                for dr in &self.story_contract.dam_relays {
                    if dr.alive {
                        out.push(MeshInstance::new(
                            self.tpl_ids.reality_anchor_mesh,
                            dr.world_pos - Vec3::new(0.0, 1.1, 0.0),
                            time_sec * 2.1 + dr.orbit_phase,
                            1.22,
                            if dr.hurt_flash > 0.01 { 0.96 } else { 0.56 },
                        ));
                        out.push(MeshInstance::new(
                            self.tpl_ids.cognitive_prism_mesh,
                            dr.world_pos + Vec3::new(0.0, 0.72, 0.0),
                            -time_sec * 2.7 + dr.orbit_phase,
                            1.16,
                            0.36,
                        ));
                    }
                }
            }
        }
        if self.breach_titan.active && !self.breach_titan.defeated {
            let pulse = 1.0 + (time_sec * 6.2).sin() * 0.08;
            let core_hue = if self.breach_titan.astral_finisher_ready {
                0.34
            } else if self.breach_titan.hurt_flash > 0.01 {
                0.96
            } else {
                0.78
            };
            out.push(MeshInstance::new(
                self.tpl_ids.singularity_crown_mesh,
                self.breach_titan.pos - Vec3::new(0.0, 2.35, 0.0),
                self.breach_titan.yaw + time_sec * 0.85,
                1.28,
                if self.breach_titan.hurt_flash > 0.01 { 0.96 } else { 0.74 },
            ));
            out.push(MeshInstance::new(
                self.tpl_ids.monolith_maw_mesh,
                self.breach_titan.pos,
                -time_sec * 1.55,
                1.26 * pulse,
                core_hue,
            ));
            for py in &self.breach_titan.aegis_pylons {
                if py.alive {
                    out.push(MeshInstance::new(
                        self.tpl_ids.cognitive_prism_mesh,
                        py.world_pos,
                        time_sec * 2.5 + py.orbit_phase,
                        1.14,
                        if py.hurt_flash > 0.01 { 0.96 } else { 0.54 },
                    ));
                }
            }
        }
        for pr in &self.act3_prism_locks {
            if pr.alive {
                out.push(MeshInstance::new(
                    self.tpl_ids.cognitive_prism_mesh,
                    pr.world_pos,
                    time_sec * 2.1 + pr.orbit_phase,
                    1.08,
                    if pr.hurt_flash > 0.01 { 0.96 } else { 0.68 },
                ));
            }
        }

        // 2D. Navier Falls Expansion II: Motorized Skyline Zipline Anchor Pylons & Taut Ley-Cables!
        for (zi, cab) in self.ziplines.iter().enumerate() {
            let ab = cab.anchor_b - cab.anchor_a;
            let yaw_ab = ab.x.atan2(ab.z);
            let active_hue = if self.active_zipline.map(|r| r.cable_idx == zi).unwrap_or(false) {
                0.78
            } else {
                0.52
            };
            out.push(MeshInstance::new(
                self.tpl_ids.zipline_pylon_mesh,
                cab.anchor_a - Vec3::new(0.0, 1.35, 0.0),
                yaw_ab,
                1.0,
                active_hue,
            ));
            out.push(MeshInstance::new(
                self.tpl_ids.zipline_pylon_mesh,
                cab.anchor_b - Vec3::new(0.0, 1.35, 0.0),
                yaw_ab + std::f32::consts::PI,
                1.0,
                active_hue,
            ));
            // Render 5 taut glowing motorized ley-cable relay nodes along each skyline span!
            for seg in 1..=5 {
                let frac = (seg as f32) / 6.0;
                let mid_p = cab.anchor_a + ab * frac;
                out.push(MeshInstance::new(
                    self.tpl_ids.zipline_cable_seg_mesh,
                    mid_p,
                    yaw_ab,
                    1.0,
                    active_hue,
                ));
            }
        }

        // 3. Containment Breach Sabotage Gauntlet Reality Anchor Pylons
        if self.gauntlet.active {
            for anc in &self.gauntlet.anchors {
                if !anc.severed {
                    out.push(MeshInstance::new(
                        self.tpl_ids.reality_anchor_mesh,
                        anc.pos,
                        time_sec * 1.4 + (anc.id as f32),
                        1.08,
                        if anc.hurt_flash > 0.01 { 0.96 } else { 0.76 },
                    ));
                }
            }
        }

        // 4. Milestone v1.8 Destructible Urban Facade Slabs & Volatile Navier Hydro-Capacitor Pylons!
        for fac in &self.facades {
            if fac.state == FacadeState::Collapsed {
                continue;
            }
            let hue = if fac.hurt_flash > 0.01 {
                0.95
            } else if fac.state == FacadeState::ShearingOff {
                0.88
            } else if fac.state == FacadeState::Fractured {
                0.12
            } else {
                0.04
            };
            out.push(MeshInstance::new(
                self.tpl_ids.urban_facade_mesh,
                fac.pos,
                fac.yaw,
                fac.scale,
                hue,
            ));
        }

        for (hi, hp_pyl) in self.hydro_pylons.iter().enumerate() {
            if hp_pyl.detonated {
                continue;
            }
            let hue = if hp_pyl.hurt_flash > 0.01 || hp_pyl.chain_fuse >= 0.0 {
                0.96
            } else {
                0.52 + 0.04 * (time_sec * 4.5 + hi as f32).sin()
            };
            out.push(MeshInstance::new(
                self.tpl_ids.hydro_pylon_mesh,
                hp_pyl.pos,
                (hi as f32) * 0.78,
                1.05,
                hue,
            ));
        }

        for sb in &self.skybridges {
            if sb.state == SkybridgeState::Plunging {
                out.push(MeshInstance::new(
                    self.tpl_ids.skybridge_span_mesh,
                    sb.pos,
                    sb.yaw + (sb.fall_vel_y * 0.008),
                    sb.scale,
                    0.92,
                ));
            }
        }
    }

    /// Formats the active Boss or Breach Gauntlet HUD headline when active!
    pub fn hud_objective_line(&self) -> Option<String> {
        if self.singularity.active && self.singularity.phase != SingularityPhase::Defeated {
            let shards = self.singularity.active_prism_count();
            if self.singularity.astral_finisher_ready {
                Some(format!(
                    "SINGULARITY [{:.0}/{:.0}] >> PRESS K/F/R3 EVENT-INFINITY EXECUTION! <<",
                    self.singularity.hp, self.singularity.max_hp
                ))
            } else if shards > 0 {
                Some(format!(
                    "FINAL BOSS: SINGULARITY [{}] {:.0}/{:.0} | PRISMS:{}/4",
                    self.singularity.phase.hud_tag(),
                    self.singularity.hp,
                    self.singularity.max_hp,
                    shards
                ))
            } else {
                Some(format!(
                    "FINAL BOSS: SINGULARITY [{}] {:.0}/{:.0} (1.60X CORE!)",
                    self.singularity.phase.hud_tag(),
                    self.singularity.hp,
                    self.singularity.max_hp
                ))
            }
        } else if self.act3_prism_locks.iter().any(|p| p.alive) {
            let rem = self.act3_prism_locks.iter().filter(|p| p.alive).count();
            Some(format!(
                "ACT III ABYSS CORE :: {}/4 COGNITIVE PRISM LOCKS ACTIVE",
                rem
            ))
        } else if self.breach_titan.active
            && !self.breach_titan.defeated
            && (self.breach_titan.aggro_engaged || self.breach_titan.player_within_hud_range)
        {
            let pyl = self.breach_titan.active_pylon_count();
            if self.breach_titan.astral_finisher_ready {
                Some(format!(
                    "ARCHON TITAN [{:.0}/{:.0}] >> K/F/R3 FLOODGATE SEAL! <<",
                    self.breach_titan.hp, self.breach_titan.max_hp
                ))
            } else if pyl > 0 {
                Some(format!(
                    "CONTRACT 3/3: ARCHON TITAN {:.0}/{:.0} | PYLONS:{}/3",
                    self.breach_titan.hp, self.breach_titan.max_hp, pyl
                ))
            } else {
                Some(format!(
                    "CONTRACT 3/3: ARCHON TITAN {:.0}/{:.0} [UNSHIELDED 1.4X!]",
                    self.breach_titan.hp, self.breach_titan.max_hp
                ))
            }
        } else if self.story_contract.active && self.story_contract.stage == 1 && self.story_contract.sump_conduit.alive {
            Some(format!(
                "CONTRACT 1/3: D3 SUMP CONDUIT {:.0}/{:.0} HP",
                self.story_contract.sump_conduit.hp, self.story_contract.sump_conduit.max_hp
            ))
        } else if self.story_contract.active && self.story_contract.stage == 2 {
            Some(format!(
                "CONTRACT 2/3: D1 DAM SURGE RELAYS ({}/2 ACTIVE)",
                self.story_contract.active_dam_relay_count()
            ))
        } else if self.monolith.active && self.monolith.phase != MonolithPhase::Defeated {
            let eyes = self.monolith.active_ocular_count();
            if self.monolith.astral_finisher_ready {
                Some(format!(
                    "MONOLITH [{:.0}/{:.0}] >> PRESS K/F/R3 SINGULARITY MAW EXECUTION! <<",
                    self.monolith.hp, self.monolith.max_hp
                ))
            } else if eyes > 0 {
                Some(format!(
                    "ACT II BOSS: ESCHER MONOLITH [{}] {:.0}/{:.0} | EYES:{}/6",
                    self.monolith.phase.hud_tag(),
                    self.monolith.hp,
                    self.monolith.max_hp,
                    eyes
                ))
            } else {
                Some(format!(
                    "ACT II BOSS: ESCHER MONOLITH [{}] {:.0}/{:.0} (1.55X MAW!)",
                    self.monolith.phase.hud_tag(),
                    self.monolith.hp,
                    self.monolith.max_hp
                ))
            }
        } else if self.stairwell_oculars.iter().any(|o| o.alive) {
            let rem = self.stairwell_oculars.iter().filter(|o| o.alive).count();
            Some(format!(
                "ACT II FOLDING STAIRWELL :: {}/4 OCULAR GAZE ARRAYS ACTIVE",
                rem
            ))
        } else if self.boss.active && self.boss.phase != ColossusPhase::Defeated {
            let wards = self.boss.active_aegis_count();
            if self.boss.astral_finisher_ready {
                Some(format!(
                    "COLOSSUS [{:.0}/{:.0}] >> PRESS K/F/R3 ASTRAL HEART EXECUTION! <<",
                    self.boss.hp, self.boss.max_hp
                ))
            } else if wards > 0 {
                Some(format!(
                    "BOSS: OSSUARY COLOSSUS [{}] {:.0}/{:.0} | WARDS:{}/4",
                    self.boss.phase.hud_tag(),
                    self.boss.hp,
                    self.boss.max_hp,
                    wards
                ))
            } else {
                Some(format!(
                    "BOSS: OSSUARY COLOSSUS [{}] {:.0}/{:.0} (1.5X CORE!)",
                    self.boss.phase.hud_tag(),
                    self.boss.hp,
                    self.boss.max_hp
                ))
            }
        } else if self.gauntlet.active && !self.gauntlet.completed && !self.gauntlet.failed_timeout
        {
            let rem = (self.gauntlet.time_limit_sec - self.gauntlet.elapsed_sec).max(0.0);
            if self.gauntlet.extraction_unlocked {
                Some(format!(
                    "BREACH 4/4 ANCHORS SEVERED! -> NORTH RIFT | {:04.1}S LEFT",
                    rem
                ))
            } else {
                Some(format!(
                    "BREACH GAUNTLET: {}/4 ANCHORS | {:04.1}S LEFT",
                    self.gauntlet.severed_count(),
                    rem
                ))
            }
        } else {
            None
        }
    }


    fn step_stairwell_oculars_120hz(
        &mut self,
        dt: f32,
        glyph_visor_on: bool,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
    ) {
        let eye = player.eye_pos(cfg);
        let look_fwd = player.camera_basis().0;
        let ward_shielded = combat
            .ward_turrets
            .iter()
            .any(|wt| (player.pos - wt.pos).len() <= 9.5);
        for oc in &mut self.stairwell_oculars {
            if oc.hurt_flash > 0.0 {
                oc.hurt_flash = (oc.hurt_flash - dt).max(0.0);
            }
            if !oc.alive {
                continue;
            }
            if !glyph_visor_on && !ward_shielded {
                let to_oc = oc.world_pos - eye;
                let d = to_oc.len();
                if d < 28.0 && (to_oc * (1.0 / d.max(0.1))).dot(look_fwd) > 0.55 {
                    combat.gaze_distortion = (combat.gaze_distortion + dt * 0.12).min(0.82);
                }
            }
        }
        if glyph_visor_on && combat.gaze_distortion > 0.0 {
            combat.gaze_distortion = (combat.gaze_distortion - dt * 1.5).max(0.0);
        }
    }

    fn damage_stairwell_ocular(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= self.stairwell_oculars.len() || !self.stairwell_oculars[idx].alive {
            return;
        }
        let opos = self.stairwell_oculars[idx].world_pos;
        self.stairwell_oculars[idx].hp -= dmg;
        self.stairwell_oculars[idx].hurt_flash = 0.22;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, opos));
        if self.stairwell_oculars[idx].hp <= 0.0 {
            self.stairwell_oculars[idx].alive = false;
            self.stairwell_oculars[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.gaze_distortion = (combat.gaze_distortion - 0.35).max(0.0);
            combat.fx_ring.emit_armor_shatter_burst(opos, 1.45);
            spawn_shatter_shards(&mut combat.armor_debris, opos, 7, 0.80);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, opos));
            self.style.award(
                210.0,
                "OCULAR GAZE-LOCK SHATTERED!",
                time_sec,
                logs,
                sfx_out,
            );
            combat.score += 220;
            let rem = self.stairwell_oculars.iter().filter(|o| o.alive).count();
            self.status_banner = if rem == 0 {
                "ALL 4 STAIRWELL OCULAR LOCKS BLINDED -> ENTER NORTH MONOLITH RIFT!".to_string()
            } else {
                format!("OCULAR GAZE-LOCK SHATTERED ({}/4 REMAINING)!", rem)
            };
            self.status_timer = 3.0;
            logs.log(
                time_sec,
                LogCategory::Combat,
                &format!("ACT II STAIRWELL OCULAR NODE BLINDED ({}/4 REMAIN)", rem),
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn damage_monolith_ocular_node(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if idx >= 6 || !self.monolith.ocular_nodes[idx].alive {
            return;
        }
        let npos = self.monolith.ocular_nodes[idx].world_pos;
        self.monolith.ocular_nodes[idx].hp -= dmg;
        self.monolith.ocular_nodes[idx].hurt_flash = 0.22;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, npos));

        if self.monolith.ocular_nodes[idx].hp <= 0.0 {
            self.monolith.ocular_nodes[idx].alive = false;
            self.monolith.ocular_nodes[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.gaze_distortion = (combat.gaze_distortion - 0.30).max(0.0);
            combat.fx_ring.emit_armor_shatter_burst(npos, 1.55);
            spawn_shatter_shards(&mut combat.armor_debris, npos, 8, 0.85);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, npos));

            let rem = self.monolith.active_ocular_count();
            self.style.award(
                225.0,
                "MONOLITH OCULAR EYE BLINDED!",
                time_sec,
                logs,
                sfx_out,
            );
            combat.score += (260.0 * self.style.current_rank.score_multiplier()) as u32;
            logs.log(
                time_sec,
                LogCategory::Combat,
                &format!("SENTIENT MONOLITH OCULAR ARRAY BLINDED ({}/6 REMAIN)", rem),
            );
            self.status_banner = format!("SENTIENT EYE BLINDED! ({}/6 REMAINING)", rem);
            self.status_timer = 2.4;

            self.damage_monolith_body(
                160.0,
                false,
                true,
                combat,
                time_sec,
                logs,
                sfx_out,
                profile_path,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_monolith_body(
        &mut self,
        raw_dmg: f32,
        is_maw_weakpoint: bool,
        bypass_facade: bool,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if !self.monolith.active || self.monolith.phase == MonolithPhase::Defeated {
            return;
        }
        let eyes = self.monolith.active_ocular_count();
        let mult = if self.monolith.phase == MonolithPhase::Phase1OcularPanopticon
            && eyes > 2
            && !bypass_facade
        {
            0.25
        } else if is_maw_weakpoint && self.monolith.phase != MonolithPhase::Phase1OcularPanopticon
        {
            1.55
        } else {
            1.00
        };

        self.monolith.hp = (self.monolith.hp - raw_dmg * mult).max(0.0);
        self.monolith.hurt_flash = 0.18;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, self.monolith.pos));

        let hp_frac = self.monolith.hp / self.monolith.max_hp;
        if self.monolith.phase == MonolithPhase::Phase1OcularPanopticon
            && (eyes <= 2 || hp_frac <= 0.64)
        {
            self.monolith.phase = MonolithPhase::Phase2FoldingGravityMaw;
            for n in &mut self.monolith.ocular_nodes {
                n.alive = false;
                n.hp = 0.0;
            }
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(self.monolith.pos, 2.7);
            spawn_shatter_shards(&mut combat.armor_debris, self.monolith.pos, 14, 1.3);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, self.monolith.pos));
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.monolith.pos));
            self.style.award(
                320.0,
                "MONOLITH DIAGONAL MAW CRACKED -> PHASE 2!",
                time_sec,
                logs,
                sfx_out,
            );
            self.status_banner =
                "PHASE 2: DIAGONAL STONE MAW UNSEALED (1.55X CRIT + SINGULARITY VORTEX + ESCHER FOLD)!"
                    .to_string();
            self.status_timer = 3.8;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "ACT II BOSS PHASE 2: DIAGONAL STONE MAW & SINGULARITY VORTEX UNSEALED!",
            );
        }

        if self.monolith.phase == MonolithPhase::Phase2FoldingGravityMaw && hp_frac <= 0.30 {
            self.monolith.phase = MonolithPhase::Phase3EventHorizonCollapse;
            for i in 0..3 {
                self.monolith.ocular_nodes[i].alive = true;
                self.monolith.ocular_nodes[i].hp = 125.0;
                self.monolith.ocular_nodes[i].max_hp = 125.0;
            }
            for &(kind, sx) in &[
                (EnemyKind::VoidWraith, -6.0f32),
                (EnemyKind::SkitterSpider, 6.0f32),
            ] {
                combat.enemies.push(EnemyAgent {
                    kind,
                    pos: Vec3::new(sx, 1.8, -1.5),
                    vel: Vec3::ZERO,
                    yaw: std::f32::consts::PI,
                    hp: kind.max_hp(),
                    max_hp: kind.max_hp(),
                    fire_cooldown: 1.3,
                    phase_seed: sx.abs() * 0.41,
                    hurt_flash: 0.0,
                });
            }
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.monolith.pos));
            self.status_banner =
                "PHASE 3: EVENT HORIZON COLLAPSE! WEAKEN BELOW 15% FOR MAW EXECUTION (K/F/R3)!"
                    .to_string();
            self.status_timer = 4.0;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "ACT II BOSS PHASE 3: EVENT HORIZON SINGULARITY COLLAPSE!",
            );
        }

        if self.monolith.hp <= 420.0
            && self.monolith.hp > 0.0
            && !self.monolith.astral_finisher_ready
        {
            self.monolith.astral_finisher_ready = true;
            self.status_banner =
                "SINGULARITY MAW DESTABILIZED! PRESS K / F / XBOX R3 FOR ASTRAL EXECUTION!"
                    .to_string();
            self.status_timer = 4.2;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "MONOLITH SINGULARITY MAW READY FOR ASTRAL EXECUTION (K/F/R3)!",
            );
        }

        if self.monolith.hp <= 0.0 {
            self.complete_monolith_victory(combat, time_sec, logs, sfx_out, profile_path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_monolith_ai(
        &mut self,
        dt: f32,
        time_sec: f32,
        glyph_visor_on: bool,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let time_scale = if combat.chrono_timer > 0.0
            && (self.monolith.pos - combat.chrono_center).len() <= combat.chrono_radius
        {
            0.18
        } else {
            1.0
        };
        let eff_dt = dt * time_scale;
        self.monolith.clock += eff_dt;
        self.monolith.maw_spin_angle += eff_dt
            * if self.monolith.phase == MonolithPhase::Phase3EventHorizonCollapse {
                2.65
            } else {
                1.35
            };
        if self.monolith.hurt_flash > 0.0 {
            self.monolith.hurt_flash = (self.monolith.hurt_flash - dt).max(0.0);
        }
        if self.monolith.stagger_timer > 0.0 {
            self.monolith.stagger_timer = (self.monolith.stagger_timer - dt).max(0.0);
        }

        // Slow Escher architectural precession hover
        let hx = (self.monolith.clock * 0.52).sin() * 2.8;
        let hy = (self.monolith.clock * 1.10).cos() * 0.55;
        let hz = (self.monolith.clock * 0.38).cos() * 1.4;
        self.monolith.pos = self.monolith.home_pos + Vec3::new(hx, hy, hz);

        let to_player = player.eye_pos(cfg) - self.monolith.pos;
        self.monolith.yaw = to_player.x.atan2(to_player.z);

        let orb_spd = if self.monolith.phase == MonolithPhase::Phase3EventHorizonCollapse {
            1.85
        } else {
            0.82
        };
        for (i, node) in self.monolith.ocular_nodes.iter_mut().enumerate() {
            if node.hurt_flash > 0.0 {
                node.hurt_flash = (node.hurt_flash - dt).max(0.0);
            }
            node.orbit_phase += orb_spd * eff_dt;
            let (s, c) = node.orbit_phase.sin_cos();
            let rad = 5.15;
            let tier_y = -0.8 + ((i % 3) as f32) * 1.15 + (self.monolith.clock * 2.0 + i as f32).sin() * 0.45;
            node.world_pos = self.monolith.pos + Vec3::new(c * rad, tier_y, s * (rad * 0.88));
        }

        if self.monolith.stagger_timer > 0.0 {
            return;
        }

        // Sentient Ocular Gaze-Lock buildup when eyes are open & neither F3 Visor nor 5:WARD Aura is shielding Turyn!
        let ward_shielded = combat
            .ward_turrets
            .iter()
            .any(|wt| (player.pos - wt.pos).len() <= 9.5);
        if self.monolith.active_ocular_count() > 0 {
            if glyph_visor_on || ward_shielded {
                combat.gaze_distortion = (combat.gaze_distortion - dt * 1.6).max(0.0);
            } else {
                let look_cos = to_player.normalized_or(Vec3::UP).dot(-player.camera_basis().0);
                if look_cos > 0.50 {
                    combat.gaze_distortion = (combat.gaze_distortion + eff_dt * 0.16).min(0.88);
                }
            }
        }

        // Phase 2 & 3 Gravitational Singularity Maw Pull-Vortex + Folding Stairwell Gravity Shifts!
        if self.monolith.phase != MonolithPhase::Phase1OcularPanopticon {
            let pull_vec = self.monolith.pos - player.pos;
            let p_dist = pull_vec.len();
            if (4.5..=28.0).contains(&p_dist) && player.grapple_anchor.is_none() {
                let pull_strength = if self.monolith.phase == MonolithPhase::Phase3EventHorizonCollapse {
                    5.8
                } else {
                    3.8
                };
                player.vel += pull_vec.normalized_or(Vec3::ZERO) * (pull_strength * eff_dt);
            }

            self.monolith.grav_fold_cooldown -= eff_dt;
            if self.monolith.grav_fold_cooldown <= 0.0 {
                self.monolith.grav_fold_cooldown = 10.5;
                let fold_axis = match (self.monolith.clock as i32).rem_euclid(3) {
                    0 => GravityAxis::PosX,
                    1 => GravityAxis::NegX,
                    _ => GravityAxis::NegY,
                };
                player.target_grav_up = fold_axis.up_vec();
                player.manual_grav_timer = 5.8;
                sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
                self.status_banner =
                    "MONOLITH FOLDED ESCHER STAIRWELL GRAVITY (PRESS Z TO RE-ANCHOR)!".to_string();
                self.status_timer = 3.0;
                logs.log(
                    time_sec,
                    LogCategory::World,
                    "SENTIENT MONOLITH SHIFTED ESCHER STAIRWELL GRAVITY AXIS!",
                );
            }
        }

        // Diagonal Monolith Maw Singularity & Mortar Volleys
        self.monolith.attack_cooldown -= eff_dt;
        if self.monolith.attack_cooldown <= 0.0 {
            let dir_p = to_player.normalized_or(Vec3::new(0.0, 0.0, -1.0));
            let side = dir_p.cross(Vec3::UP).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let count = match self.monolith.phase {
                MonolithPhase::Phase1OcularPanopticon => 4,
                MonolithPhase::Phase2FoldingGravityMaw => 6,
                _ => 8,
            };
            let half = (count - 1) as f32 * 0.5;
            for k in 0..count {
                let spread = ((k as f32) - half) * 0.105;
                let elev = (((k & 1) as f32) - 0.5) * 0.06;
                let bdir = (dir_p + side * spread + Vec3::new(0.0, elev, 0.0)).normalized();
                combat.projectiles.push(Projectile {
                    kind: ProjectileKind::EnemyPlasmaBolt,
                    pos: self.monolith.pos + bdir * 3.3,
                    vel: bdir * 25.5,
                    ttl: 4.6,
                    damage: 13.5,
                    bounces_left: 0,
                });
            }
            combat.tracer_beams.push(RailBeamVisual {
                start: self.monolith.pos,
                end: self.monolith.pos + dir_p * 7.5,
                timer: 0.20,
            });
            sfx_out.push(SfxEvent::at(SfxKind::GrenadeLaunch, self.monolith.pos));
            self.monolith.attack_cooldown = match self.monolith.phase {
                MonolithPhase::Phase1OcularPanopticon => 1.80,
                MonolithPhase::Phase2FoldingGravityMaw => 1.40,
                _ => 1.12,
            };
        }
    }

    fn complete_monolith_victory(
        &mut self,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if self.monolith.phase == MonolithPhase::Defeated {
            return;
        }
        self.monolith.phase = MonolithPhase::Defeated;
        self.monolith.active = false;
        self.monolith.hp = 0.0;
        for n in &mut self.monolith.ocular_nodes {
            n.alive = false;
        }
        combat.kills += 1;
        combat.fx_ring.emit_armor_shatter_burst(self.monolith.pos, 3.4);
        combat.fx_ring.stamp_scorch_decal(
            Vec3::new(self.monolith.pos.x, 0.02, self.monolith.pos.z),
            Vec3::UP,
            3.5,
            DecalKind::AstralCoreSigil,
            30.0,
        );
        sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));

        let speed_bonus = ((105.0 - self.mission_timer_sec).max(0.0)) * 3.6;
        let final_rank = self.style.award(
            320.0 + speed_bonus,
            "SENTIENT ESCHER MONOLITH SLAIN!",
            time_sec,
            logs,
            sfx_out,
        );
        combat.score += (1500.0 * final_rank.score_multiplier()) as u32;

        self.profile.monolith_clears += 1;
        if self.profile.best_monolith_sec <= 0.01
            || self.mission_timer_sec < self.profile.best_monolith_sec
        {
            self.profile.best_monolith_sec = self.mission_timer_sec.max(0.1);
        }
        if final_rank > self.profile.best_monolith_rank {
            self.profile.best_monolith_rank = final_rank;
        }
        self.profile.total_pillar_collapses += self.style.pillar_collapses;
        self.profile.total_astral_cores += combat.astral_extractions;
        if let Some(p) = profile_path {
            let _ = self.profile.save_to_disk(p);
        }

        self.debrief = MissionDebriefCard {
            open: true,
            mission_title: "ACT II BOSS: THE SENTIENT ESCHER MONOLITH".to_string(),
            victory: true,
            elapsed_sec: self.mission_timer_sec,
            final_score: combat.score,
            final_rank,
            csg_breaches: self.style.csg_breaches,
            pillar_collapses: self.style.pillar_collapses,
            astral_cores: combat.astral_extractions,
            personal_best_sec: self.profile.best_monolith_sec,
            is_boss_mission: true,
            is_act2_monolith: true,
            is_act3_singularity: false,
        };
        self.status_banner = format!(
            "VICTORY! SENTIENT ESCHER MONOLITH SLAIN | RANK: {} ({:.1}S)",
            final_rank.tag(),
            self.mission_timer_sec
        );
        self.status_timer = 6.0;
        logs.log(
            time_sec,
            LogCategory::Combat,
            &format!(
                "ACT II BOSS CLEARED IN {:.1}S | FINAL RANK: {}",
                self.mission_timer_sec,
                final_rank.tag()
            ),
        );
    }

    fn damage_act3_prism_lock(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= self.act3_prism_locks.len() || !self.act3_prism_locks[idx].alive {
            return;
        }
        let ppos = self.act3_prism_locks[idx].world_pos;
        self.act3_prism_locks[idx].hp -= dmg;
        self.act3_prism_locks[idx].hurt_flash = 0.20;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, ppos));
        if self.act3_prism_locks[idx].hp <= 0.0 {
            self.act3_prism_locks[idx].alive = false;
            self.act3_prism_locks[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(ppos, 1.55);
            spawn_shatter_shards(&mut combat.armor_debris, ppos, 8, 0.90);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, ppos));
            let rem = self.act3_prism_locks.iter().filter(|p| p.alive).count();
            self.style.award(
                245.0,
                "COGNITIVE PRISM LOCK SHATTERED!",
                time_sec,
                logs,
                sfx_out,
            );
            combat.score += 320;
            self.status_banner = if rem == 0 {
                "ALL 4 COGNITIVE PRISM LOCKS SHATTERED! ENTER NORTH SINGULARITY RIFT!".to_string()
            } else {
                format!("COGNITIVE PRISM LOCK SHATTERED ({}/4 REMAIN)!", rem)
            };
            self.status_timer = 3.2;
            logs.log(
                time_sec,
                LogCategory::World,
                &format!("ACT III COGNITIVE PRISM LOCK SHATTERED ({}/4 REMAIN)", rem),
            );
        }
    }

    fn step_act3_prism_locks_120hz(
        &mut self,
        dt: f32,
        glyph_visor_on: bool,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
    ) {
        let eye = player.eye_pos(cfg);
        let look = player.camera_basis().0;
        let ward_ok = combat
            .ward_turrets
            .iter()
            .any(|wt| (player.pos - wt.pos).len() <= 9.5);
        let mut any_gaze = false;
        for pr in &mut self.act3_prism_locks {
            if !pr.alive {
                continue;
            }
            if pr.hurt_flash > 0.0 {
                pr.hurt_flash = (pr.hurt_flash - dt).max(0.0);
            }
            pr.orbit_phase += dt * 1.45;
            let to_p = pr.world_pos - eye;
            let d = to_p.len();
            if d < 28.0 && (to_p * (1.0 / d.max(0.1))).dot(look) > 0.72 {
                any_gaze = true;
            }
        }
        if any_gaze && !glyph_visor_on && !ward_ok {
            combat.gaze_distortion = (combat.gaze_distortion + dt * 0.18).min(0.85);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn damage_singularity_prism_shard(
        &mut self,
        idx: usize,
        dmg: f32,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if idx >= 4 || !self.singularity.prism_shards[idx].alive {
            return;
        }
        let spos = self.singularity.prism_shards[idx].world_pos;
        self.singularity.prism_shards[idx].hp -= dmg;
        self.singularity.prism_shards[idx].hurt_flash = 0.22;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, spos));
        if self.singularity.prism_shards[idx].hp <= 0.0 {
            self.singularity.prism_shards[idx].alive = false;
            self.singularity.prism_shards[idx].hp = 0.0;
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(spos, 1.65);
            spawn_shatter_shards(&mut combat.armor_debris, spos, 10, 0.95);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, spos));
            let rem = self.singularity.active_prism_count();
            self.style.award(
                265.0,
                "IRIDESCENT PRISM SHARD SHATTERED!",
                time_sec,
                logs,
                sfx_out,
            );
            combat.score += (350.0 * self.style.current_rank.score_multiplier()) as u32;
            self.status_banner = format!("IRIDESCENT PRISM SHARD SHATTERED! ({}/4 REMAINING)", rem);
            self.status_timer = 2.6;
            logs.log(
                time_sec,
                LogCategory::Combat,
                &format!("SINGULARITY PRISM SHARD SHATTERED ({}/4 REMAIN)", rem),
            );
            self.damage_singularity_body(
                180.0,
                false,
                true,
                combat,
                time_sec,
                logs,
                sfx_out,
                profile_path,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn damage_singularity_body(
        &mut self,
        raw_dmg: f32,
        is_horizon_weakpoint: bool,
        bypass_aegis: bool,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if !self.singularity.active || self.singularity.phase == SingularityPhase::Defeated {
            return;
        }
        let shards = self.singularity.active_prism_count();
        let mult = if self.singularity.phase == SingularityPhase::Phase1IridescentPrismAegis
            && shards > 0
            && !bypass_aegis
        {
            0.24 // Direct fire deflected 76% unless banked off walls with 6:ASTR or Prism Shards broken!
        } else if is_horizon_weakpoint
            && self.singularity.phase != SingularityPhase::Phase1IridescentPrismAegis
        {
            1.60
        } else {
            1.00
        };

        self.singularity.hp = (self.singularity.hp - raw_dmg * mult).max(0.0);
        self.singularity.hurt_flash = 0.18;
        sfx_out.push(SfxEvent::at(SfxKind::EnemyHit, self.singularity.pos));

        let hp_frac = self.singularity.hp / self.singularity.max_hp;
        if self.singularity.phase == SingularityPhase::Phase1IridescentPrismAegis
            && (shards == 0 || hp_frac <= 0.64)
        {
            self.singularity.phase = SingularityPhase::Phase2GravityInversionHorizon;
            for s in &mut self.singularity.prism_shards {
                s.alive = false;
                s.hp = 0.0;
            }
            combat.armor_shatters += 1;
            combat.fx_ring.emit_armor_shatter_burst(self.singularity.pos, 3.1);
            spawn_shatter_shards(&mut combat.armor_debris, self.singularity.pos, 16, 1.38);
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, self.singularity.pos));
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.singularity.pos));
            self.style.award(
                360.0,
                "PRISM AEGIS SHATTERED -> PHASE 2 HORIZON!",
                time_sec,
                logs,
                sfx_out,
            );
            self.status_banner =
                "PHASE 2: EVENT-HORIZON CORE EXPOSED (1.60X CRIT + 180-DEG CEILING GRAVITY INVERSIONS)!"
                    .to_string();
            self.status_timer = 4.0;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "ACT III BOSS PHASE 2: EVENT-HORIZON CORE EXPOSED (1.60X CRIT + GRAVITY INVERSION)!",
            );
        }

        if self.singularity.phase == SingularityPhase::Phase2GravityInversionHorizon
            && hp_frac <= 0.30
        {
            self.singularity.phase = SingularityPhase::Phase3EventInfinityCollapse;
            for i in 0..2 {
                self.singularity.prism_shards[i].alive = true;
                self.singularity.prism_shards[i].hp = 135.0;
                self.singularity.prism_shards[i].max_hp = 135.0;
            }
            for &(kind, sx, sz) in &[
                (EnemyKind::VoidWraith, -10.5f32, -4.0f32),
                (EnemyKind::CyberDrone, 10.5f32, 4.0f32),
            ] {
                combat.enemies.push(EnemyAgent {
                    kind,
                    pos: Vec3::new(sx, 2.2, sz),
                    vel: Vec3::ZERO,
                    yaw: std::f32::consts::PI,
                    hp: kind.max_hp(),
                    max_hp: kind.max_hp(),
                    fire_cooldown: 1.3,
                    phase_seed: sx.abs() * 0.37,
                    hurt_flash: 0.0,
                });
            }
            sfx_out.push(SfxEvent::at(SfxKind::BossPhaseRoar, self.singularity.pos));
            self.status_banner =
                "PHASE 3: SUPERCRITICAL EVENT-INFINITY COLLAPSE! WEAKEN <=460 HP FOR EXECUTION (K/F/R3)!"
                    .to_string();
            self.status_timer = 4.2;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "ACT III BOSS PHASE 3: SUPERCRITICAL EVENT-INFINITY COLLAPSE!",
            );
        }

        if self.singularity.hp <= 460.0
            && self.singularity.hp > 0.0
            && !self.singularity.astral_finisher_ready
        {
            self.singularity.astral_finisher_ready = true;
            self.status_banner =
                "COGNITIVE SINGULARITY DESTABILIZED! PRESS K / F / XBOX R3 FOR EVENT-INFINITY EXECUTION!"
                    .to_string();
            self.status_timer = 4.5;
            logs.log(
                time_sec,
                LogCategory::Combat,
                "COGNITIVE SINGULARITY READY FOR BRAIDED EVENT-INFINITY EXECUTION (K/F/R3)!",
            );
        }

        if self.singularity.hp <= 0.0 {
            self.complete_singularity_victory(combat, time_sec, logs, sfx_out, profile_path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_singularity_ai(
        &mut self,
        dt: f32,
        time_sec: f32,
        glyph_visor_on: bool,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        combat: &mut CombatArenaState,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let time_scale = if combat.chrono_timer > 0.0
            && (self.singularity.pos - combat.chrono_center).len() <= combat.chrono_radius
        {
            0.20
        } else {
            1.0
        };
        let eff_dt = dt * time_scale;
        self.singularity.clock += eff_dt;
        self.singularity.gimbal_spin_angle += eff_dt
            * if self.singularity.phase == SingularityPhase::Phase3EventInfinityCollapse {
                3.2
            } else {
                1.65
            };
        if self.singularity.hurt_flash > 0.0 {
            self.singularity.hurt_flash = (self.singularity.hurt_flash - dt).max(0.0);
        }
        if self.singularity.stagger_timer > 0.0 {
            self.singularity.stagger_timer = (self.singularity.stagger_timer - dt).max(0.0);
        }

        // Figure-8 orbital precession above the Blacksite-7 Singularity Abyss Pit (`r <= 3.2m`)
        let hx = (self.singularity.clock * 0.68).sin() * 2.6;
        let hy = (self.singularity.clock * 1.35).cos() * 0.75;
        let hz = (self.singularity.clock * 1.36).sin() * 1.6;
        self.singularity.pos = self.singularity.home_pos + Vec3::new(hx, hy, hz);

        let to_player = player.eye_pos(cfg) - self.singularity.pos;
        self.singularity.yaw = to_player.x.atan2(to_player.z);

        let orb_spd = if self.singularity.phase == SingularityPhase::Phase3EventInfinityCollapse {
            2.25
        } else {
            1.05
        };
        for (i, shard) in self.singularity.prism_shards.iter_mut().enumerate() {
            if shard.hurt_flash > 0.0 {
                shard.hurt_flash = (shard.hurt_flash - dt).max(0.0);
            }
            shard.orbit_phase += orb_spd * eff_dt;
            let (s, c) = shard.orbit_phase.sin_cos();
            let rad = 5.6;
            let bob_y = ((self.singularity.clock * 2.4 + (i as f32) * 1.5).sin()) * 0.85;
            shard.world_pos = self.singularity.pos + Vec3::new(c * rad, bob_y, s * rad);
        }

        if self.singularity.stagger_timer > 0.0 {
            return;
        }

        // Class-Unnamed Iridescent Cognitive Gaze Hazard (countered by F3 Visor, 5:WARD Sanctuary, or 6:ASTR bank-shots!)
        let ward_shielded = combat
            .ward_turrets
            .iter()
            .any(|wt| (player.pos - wt.pos).len() <= 9.5);
        if self.singularity.active_prism_count() > 0 {
            if glyph_visor_on || ward_shielded {
                combat.gaze_distortion = (combat.gaze_distortion - dt * 1.8).max(0.0);
            } else {
                let look_cos = to_player.normalized_or(Vec3::UP).dot(-player.camera_basis().0);
                if look_cos > 0.48 {
                    combat.gaze_distortion = (combat.gaze_distortion + eff_dt * 0.22).min(0.92);
                }
            }
        }

        // Phase 2 & 3 Hawking Pull-Vortex + 90/180-Degree Reactor Ceiling Gravity Inversions!
        if self.singularity.phase != SingularityPhase::Phase1IridescentPrismAegis {
            let pull_vec = self.singularity.pos - player.pos;
            let p_dist = pull_vec.len();
            if (5.0..=30.0).contains(&p_dist) && player.grapple_anchor.is_none() {
                let pull_k =
                    if self.singularity.phase == SingularityPhase::Phase3EventInfinityCollapse {
                        6.4
                    } else {
                        4.1
                    };
                player.vel += pull_vec.normalized_or(Vec3::ZERO) * (pull_k * eff_dt);
            }

            self.singularity.grav_invert_cooldown -= eff_dt;
            if self.singularity.grav_invert_cooldown <= 0.0 {
                self.singularity.grav_invert_cooldown = 10.0;
                let inv_axis = match (self.singularity.clock as i32).rem_euclid(3) {
                    0 => GravityAxis::NegY, // 180-Deg Inverted Blacksite-7 Ceiling Catwalks (y=24.8m)!
                    1 => GravityAxis::PosX,
                    _ => GravityAxis::NegX,
                };
                player.target_grav_up = inv_axis.up_vec();
                player.manual_grav_timer = 5.6;
                sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
                self.status_banner =
                    "SINGULARITY INVERTED REACTOR GRAVITY (F3 BRIDGES / Z TO RE-ANCHOR)!"
                        .to_string();
                self.status_timer = 3.0;
                logs.log(
                    time_sec,
                    LogCategory::World,
                    "COGNITIVE SINGULARITY INVERTED BLACKSITE-7 REACTOR GRAVITY!",
                );
            }
        }

        // Spiral Event-Horizon Plasma Volleys
        self.singularity.attack_cooldown -= eff_dt;
        if self.singularity.attack_cooldown <= 0.0 {
            let dir_p = to_player.normalized_or(Vec3::new(0.0, 0.0, -1.0));
            let side = dir_p.cross(Vec3::UP).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let count = match self.singularity.phase {
                SingularityPhase::Phase1IridescentPrismAegis => 5,
                SingularityPhase::Phase2GravityInversionHorizon => 7,
                _ => 9,
            };
            let half = (count - 1) as f32 * 0.5;
            for k in 0..count {
                let spread = ((k as f32) - half) * 0.11;
                let spiral_y = ((self.singularity.clock * 3.0 + k as f32).sin()) * 0.075;
                let bdir = (dir_p + side * spread + Vec3::new(0.0, spiral_y, 0.0)).normalized();
                combat.projectiles.push(Projectile {
                    kind: ProjectileKind::EnemyPlasmaBolt,
                    pos: self.singularity.pos + bdir * 3.4,
                    vel: bdir * 26.5,
                    ttl: 4.5,
                    damage: 14.0,
                    bounces_left: 0,
                });
            }
            sfx_out.push(SfxEvent::at(SfxKind::GrenadeLaunch, self.singularity.pos));
            self.singularity.attack_cooldown = match self.singularity.phase {
                SingularityPhase::Phase1IridescentPrismAegis => 1.75,
                SingularityPhase::Phase2GravityInversionHorizon => 1.35,
                _ => 1.08,
            };
        }
    }

    fn complete_singularity_victory(
        &mut self,
        combat: &mut CombatArenaState,
        time_sec: f32,
        logs: &mut EngineLogRing,
        sfx_out: &mut Vec<SfxEvent>,
        profile_path: Option<&Path>,
    ) {
        if self.singularity.phase == SingularityPhase::Defeated {
            return;
        }
        self.singularity.phase = SingularityPhase::Defeated;
        self.singularity.active = false;
        self.singularity.hp = 0.0;
        for s in &mut self.singularity.prism_shards {
            s.alive = false;
        }
        combat.kills += 1;
        combat.fx_ring.emit_armor_shatter_burst(self.singularity.pos, 4.0);
        sfx_out.push(SfxEvent::local(SfxKind::RankUpFanfare));

        let speed_bonus = ((120.0 - self.mission_timer_sec).max(0.0)) * 3.8;
        let final_rank = self.style.award(
            380.0 + speed_bonus,
            "IRIDESCENT COGNITIVE SINGULARITY SEALED!",
            time_sec,
            logs,
            sfx_out,
        );
        combat.score += (2000.0 * final_rank.score_multiplier()) as u32;

        self.profile.singularity_clears += 1;
        if self.profile.best_singularity_sec <= 0.01
            || self.mission_timer_sec < self.profile.best_singularity_sec
        {
            self.profile.best_singularity_sec = self.mission_timer_sec.max(0.1);
        }
        if final_rank > self.profile.best_singularity_rank {
            self.profile.best_singularity_rank = final_rank;
        }
        self.profile.total_pillar_collapses += self.style.pillar_collapses;
        self.profile.total_astral_cores += combat.astral_extractions;
        if let Some(p) = profile_path {
            let _ = self.profile.save_to_disk(p);
        }

        self.debrief = MissionDebriefCard {
            open: true,
            mission_title: "CAMPAIGN FINALE: IRIDESCENT COGNITIVE SINGULARITY".to_string(),
            victory: true,
            elapsed_sec: self.mission_timer_sec,
            final_score: combat.score,
            final_rank,
            csg_breaches: self.style.csg_breaches,
            pillar_collapses: self.style.pillar_collapses,
            astral_cores: combat.astral_extractions,
            personal_best_sec: self.profile.best_singularity_sec,
            is_boss_mission: true,
            is_act2_monolith: false,
            is_act3_singularity: true,
        };
        self.status_banner = format!(
            "CAMPAIGN FINALE VICTORY! SINGULARITY SEALED | RANK: {} ({:.1}S)",
            final_rank.tag(),
            self.mission_timer_sec
        );
        self.status_timer = 6.5;
        logs.log(
            time_sec,
            LogCategory::Combat,
            &format!(
                "ACT III CAMPAIGN FINALE CLEARED IN {:.1}S | FINAL RANK: {}",
                self.mission_timer_sec,
                final_rank.tag()
            ),
        );
    }

    /// Renders the `64x26` `MenuTex` Victory & `C -> S-OMEGA` Breach Rank Debrief Modal!
    pub fn write_debrief_grid(&self, grid: &mut MenuGridBuffer, pad_connected: bool) {
        let d = &self.debrief;
        grid.clear();
        grid.fill_row_bg(0, BG_HEADER);
        grid.fill_row_bg(1, BG_HEADER);
        grid.write_centered(
            0,
            if d.victory {
                "PROJECT: TURYN V2.9 :: CONTAINMENT BREACH DEBRIEF"
            } else {
                "PROJECT: TURYN V2.9 :: CONTAINMENT COLLAPSE FAILURE"
            },
            if d.victory { FG_CYAN } else { FG_CRIMSON },
        );
        grid.write_centered(1, &d.mission_title, FG_GOLD);

        grid.fill_row_bg(3, BG_SUBPILL);
        grid.write_centered(
            3,
            &format!(
                ">>> FINAL BREACH STYLE GRADE: [ {} ] <<<",
                d.final_rank.tag()
            ),
            d.final_rank.fg_color(),
        );

        grid.write_str(
            5,
            4,
            &format!("CLEAR TIME        : {:05.2} SEC", d.elapsed_sec),
            FG_WHITE,
        );
        grid.write_str(
            7,
            4,
            &format!("PERSONAL BEST     : {:05.2} SEC", d.personal_best_sec),
            FG_EMERALD,
        );
        grid.write_str(
            9,
            4,
            &format!(
                "FINAL SCORE       : {:07} ({:.2}X MULT)",
                d.final_score,
                d.final_rank.score_multiplier()
            ),
            FG_GOLD,
        );
        grid.write_str(
            11,
            4,
            &format!("CSG WALL BREACHES : {:02} CARVED CRATERS", d.csg_breaches),
            FG_CYAN,
        );
        grid.write_str(
            13,
            4,
            &format!(
                "PILLAR COLLAPSES  : {:02} TEARDOWN MONOLITH CRUSHES",
                d.pillar_collapses
            ),
            FG_GOLD,
        );
        grid.write_str(
            15,
            4,
            &format!(
                "ASTRAL EXTRACTIONS: {:02} GHOSTWIRE CORES PULLED",
                d.astral_cores
            ),
            FG_EMERALD,
        );

        grid.fill_row_bg(17, BG_SUBPILL);
        grid.write_centered(
            17,
            &format!(
                "A1:{:02}[{}] | A2:{:02}[{}] | A3:{:02}[{}] | GNT:{:02}[{}]",
                self.profile.colossus_clears,
                self.profile.best_colossus_rank.tag(),
                self.profile.monolith_clears,
                self.profile.best_monolith_rank.tag(),
                self.profile.singularity_clears,
                self.profile.best_singularity_rank.tag(),
                self.profile.gauntlet_clears,
                self.profile.best_gauntlet_rank.tag()
            ),
            FG_CYAN,
        );

        grid.fill_row_bg(20, BG_SELECTED);
        grid.write_centered(
            20,
            if pad_connected {
                "> [A: REPLAY ENCOUNTER]   [B / F7: RETURN TO PANOPTICON HUB] <"
            } else {
                "> [ENTER: REPLAY MISSION]   [F7 / ESC: PANOPTICON HUB] <"
            },
            FG_GOLD,
        );
        grid.texels[20 * 64][3] = 1.0;

        grid.fill_row_bg(24, BG_HEADER);
        grid.fill_row_bg(25, BG_HEADER);
        grid.write_centered(
            24,
            "SAVED TO: 17_OMEGA_GAME/SAVES/TURYN_PROFILE.CFG",
            FG_SLATE,
        );
        grid.write_centered(
            25,
            "PRESS F8 TO SAVE .AVI + TELEMETRY FOOTAGE | F12 FOR LIVE LOGS",
            FG_EMERALD,
        );
    }
}

fn ray_sphere_hit(ray: Ray3, center: Vec3, radius: f32, max_t: f32) -> Option<f32> {
    let oc = ray.origin - center;
    let b = oc.dot(ray.dir);
    let c = oc.len_sq() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let t0 = -b - s;
    let t1 = -b + s;
    let t = if t0 >= 0.05 { t0 } else { t1 };
    if t >= 0.05 && t <= max_t {
        Some(t)
    } else {
        None
    }
}

fn spawn_shatter_shards(
    out: &mut Vec<ArmorDebrisShard>,
    center: Vec3,
    count: usize,
    scale: f32,
) {
    for k in 0..count {
        if out.len() >= 96 {
            out.remove(0);
        }
        let ang = (k as f32) * (std::f32::consts::TAU / (count.max(1) as f32));
        let (s, c) = ang.sin_cos();
        let dir = Vec3::new(c, 0.45 + ((k & 3) as f32) * 0.22, s).normalized();
        out.push(ArmorDebrisShard {
            pos: center + dir * 0.65,
            vel: dir * (8.5 + ((k % 5) as f32) * 2.1),
            yaw: ang,
            spin_rate: 5.5 + (k as f32) * 0.6,
            scale: scale * (0.48 + ((k % 3) as f32) * 0.12),
            ttl: 2.2,
            hue: if (k & 1) == 0 { 0.14 } else { 0.88 },
        });
    }
}

pub fn register_boss_gauntlet_templates(meshes: &mut MeshWorld) -> BossGauntletTemplateIds {
    let colossus_cage_mesh = push_or_find_tpl(
        meshes,
        "COLOSSUS-GEODESIC-CAGE",
        build_colossus_geodesic_cage_obj,
    );
    let colossus_core_mesh = push_or_find_tpl(
        meshes,
        "COLOSSUS-OSSUARY-CORE",
        build_colossus_ossuary_core_obj,
    );
    let colossus_aegis_mesh =
        push_or_find_tpl(meshes, "COLOSSUS-AEGIS-WARD", build_colossus_aegis_ward_obj);
    let monolith_citadel_mesh = push_or_find_tpl(
        meshes,
        "MONOLITH-ESCHER-CITADEL",
        build_monolith_escher_citadel_obj,
    );
    let monolith_maw_mesh = push_or_find_tpl(
        meshes,
        "MONOLITH-SINGULARITY-MAW",
        build_monolith_singularity_maw_obj,
    );
    let ocular_gaze_node_mesh = push_or_find_tpl(
        meshes,
        "SENTIENT-OCULAR-NODE",
        build_sentient_ocular_node_obj,
    );
    let load_pillar_mesh =
        push_or_find_tpl(meshes, "LOAD-BEARING-PILLAR", build_load_bearing_pillar_obj);
    let reality_anchor_mesh = push_or_find_tpl(
        meshes,
        "REALITY-ANCHOR-PYLON",
        build_reality_anchor_pylon_obj,
    );
    let urban_facade_mesh = push_or_find_tpl(
        meshes,
        "URBAN-FACADE-SLAB",
        build_urban_facade_slab_obj,
    );
    let hydro_pylon_mesh = push_or_find_tpl(
        meshes,
        "HYDRO-CAPACITOR-PYLON",
        build_hydro_capacitor_pylon_obj,
    );
    let singularity_crown_mesh = push_or_find_tpl(
        meshes,
        "SINGULARITY-IRIDESCENT-CROWN",
        build_singularity_iridescent_crown_obj,
    );
    let singularity_heart_mesh = push_or_find_tpl(
        meshes,
        "SINGULARITY-HORIZON-HEART",
        build_singularity_horizon_heart_obj,
    );
    let cognitive_prism_mesh = push_or_find_tpl(
        meshes,
        "COGNITIVE-PRISM-SHARD",
        build_cognitive_prism_shard_obj,
    );
    let zipline_pylon_mesh = push_or_find_tpl(
        meshes,
        "SKYLINE-ZIPLINE-PYLON",
        build_skyline_zipline_pylon_obj,
    );
    let zipline_cable_seg_mesh = push_or_find_tpl(
        meshes,
        "ZIPLINE-LEY-CABLE-SEG",
        build_zipline_ley_cable_seg_obj,
    );
    let skybridge_span_mesh = push_or_find_tpl(
        meshes,
        "SKYBRIDGE-TRUSS-SPAN",
        build_skybridge_truss_span_obj,
    );
    BossGauntletTemplateIds {
        colossus_cage_mesh,
        colossus_core_mesh,
        colossus_aegis_mesh,
        monolith_citadel_mesh,
        monolith_maw_mesh,
        ocular_gaze_node_mesh,
        singularity_crown_mesh,
        singularity_heart_mesh,
        cognitive_prism_mesh,
        zipline_pylon_mesh,
        zipline_cable_seg_mesh,
        load_pillar_mesh,
        reality_anchor_mesh,
        urban_facade_mesh,
        hydro_pylon_mesh,
        skybridge_span_mesh,
    }
}

fn push_or_find_tpl(meshes: &mut MeshWorld, name: &str, builder: fn() -> ObjMesh) -> usize {
    if let Some(idx) = meshes.templates.iter().position(|m| m.name == name) {
        idx
    } else {
        let idx = meshes.templates.len();
        meshes.templates.push(builder());
        idx
    }
}

fn build_urban_facade_slab_obj() -> ObjMesh {
    // Multi-panel Art-Deco / Brutalist Reinforced Skyscraper Balcony & Window Facade Slab!
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.35, 0.0),
        Vec3::new(1.85, 1.35, 0.32),
        PBR_CONCRETE_FORMWORK,
        1.4,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.18, 0.42),
        Vec3::new(1.95, 0.18, 0.48),
        PBR_REBAR_SPALL,
        1.5,
    );
    // Twin illuminated Art-Deco window casements + structural steel tie-beams
    for sx in [-0.88f32, 0.88f32] {
        push_obj_box_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx, 1.48, 0.30),
            Vec3::new(0.52, 0.68, 0.08),
            PBR_SENTIENT_OCULAR,
            0.8,
        );
    }
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.62, 0.08),
        Vec3::new(1.92, 0.14, 0.40),
        PBR_HAZARD_STEEL,
        1.6,
    );
    ObjMesh::parse_obj("URBAN-FACADE-SLAB", &s).expect("valid urban facade slab obj")
}

fn build_hydro_capacitor_pylon_obj() -> ObjMesh {
    // Art-Deco Navier Municipal Hydro-Capacitor Transformer Pylon (glowing cyan-teal crystal coils!)
    let mut s = String::with_capacity(10240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.0, 0.52, 0.72, 0.62, 8, PBR_HAZARD_STEEL);
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.52, 2.25, 0.44, 0.40, 8, PBR_CHRONO_CRYSTAL);
    for ry in [0.85f32, 1.38, 1.90] {
        push_obj_ring_torus_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(0.0, ry, 0.0),
            Vec3::UP,
            0.54,
            0.065,
            12,
            5,
            PBR_TITAN_GEODESIC_STEEL,
        );
    }
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.56, 0.0),
        Vec3::new(0.32, 0.38, 0.32),
        0.4,
        PBR_SINGULARITY_HORIZON,
        1.2,
    );
    ObjMesh::parse_obj("HYDRO-CAPACITOR-PYLON", &s).expect("valid hydro capacitor pylon obj")
}

fn build_colossus_geodesic_cage_obj() -> ObjMesh {
    // Concept_02 Sector-7 Polyhedral Ossuary Colossus Outer Fortress:
    // Geodesic icosa-head, protruding dorsal bone chimneys, clawed Titan arms & 3D Torus Halos!
    let mut s = String::with_capacity(24576);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Lower geodesic truss legs & waist fortress
    for sx in [-1.0f32, 1.0f32] {
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 1.15, 0.05, 0.05),
            Vec3::new(sx * 0.92, 1.85, 0.0),
            0.62,
            0.52,
            6,
            PBR_TITAN_GEODESIC_STEEL,
        );
    }
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 1.55, 3.85, 1.35, 2.05, 8, PBR_TITAN_GEODESIC_STEEL);
    // Armored geodesic shoulder cages + clawed articulated forearms + dorsal protruding bone horns!
    for sx in [-1.0f32, 1.0f32] {
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 2.25, 3.55, 0.0),
            Vec3::new(0.88, 0.82, 0.92),
            sx * 0.32,
            PBR_HAZARD_STEEL,
            0.9,
        );
        let elbow = Vec3::new(sx * 2.75, 2.25, 0.42);
        let wrist = Vec3::new(sx * 2.45, 1.05, 1.15);
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 2.22, 3.35, 0.05),
            elbow,
            0.42,
            0.34,
            6,
            PBR_TITAN_GEODESIC_STEEL,
        );
        push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, elbow, wrist, 0.34, 0.28, 6, PBR_BIOLUM_SINEW);
        for ci in [-0.24f32, 0.0, 0.24] {
            push_obj_tube_ab_mtl(
                &mut s,
                &mut vb,
                &mut tb,
                wrist + Vec3::new(ci, 0.0, 0.0),
                wrist + Vec3::new(ci * 1.4 - sx * 0.22, -0.62, 0.42),
                0.095,
                0.024,
                4,
                PBR_OSSUARY_BONE,
            );
        }
        // Concept_02 signature protruding dorsal femur/horn chimneys!
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.78, 3.65, -0.45),
            Vec3::new(sx * 1.48, 5.25, -1.05),
            0.24,
            0.32,
            6,
            PBR_OSSUARY_BONE,
        );
    }
    // Faceted polyhedral icosa-cage head + recessed staring Sentient Amber Eye!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 4.58, 0.18),
        Vec3::new(0.96, 0.92, 0.96),
        0.39,
        PBR_TITAN_GEODESIC_STEEL,
        0.95,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 4.52, 1.02),
        Vec3::new(0.48, 0.26, 0.12),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 3.15, 0.0),
        Vec3::new(0.35, 0.94, 0.12),
        2.55,
        0.095,
        16,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    ObjMesh::parse_obj("COLOSSUS-GEODESIC-CAGE", &s).expect("valid COLOSSUS-GEODESIC-CAGE .OBJ")
}

fn build_colossus_ossuary_core_obj() -> ObjMesh {
    // Concept_02 Inner Calcified Ossuary Ribcage Cathedral + Curved Wraparound Ribs + Pulsing Sinew Heart!
    let mut s = String::with_capacity(24576);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Heavy calcified spinal column
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.15, -0.55),
        Vec3::new(0.0, 4.65, -0.25),
        0.46,
        0.36,
        7,
        PBR_OSSUARY_BONE,
    );
    // 5 Tiers of true 3D curved wraparound Ossuary Cathedral Ribs (`spine -> flank -> sternum`)!
    for tier in 0..5 {
        let ry = 1.05 + (tier as f32) * 0.62;
        let rw = 1.28 + ((tier % 3) as f32) * 0.24;
        for sx in [-1.0f32, 1.0f32] {
            let spine_pt = Vec3::new(0.0, ry + 0.10, -0.52);
            let flank_pt = Vec3::new(sx * rw, ry, 0.16);
            let stern_pt = Vec3::new(sx * 0.36, ry - 0.14, 0.92);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, spine_pt, flank_pt, 0.16, 0.14, 6, PBR_OSSUARY_BONE);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, flank_pt, stern_pt, 0.14, 0.085, 6, PBR_OSSUARY_BONE);
        }
    }
    // Pulsing Wet Bioluminescent Sinew Heart + Singularity Core + Torus Crown Halo!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.45, 0.22),
        Vec3::new(0.95, 1.28, 0.88),
        0.25,
        PBR_BIOLUM_SINEW,
        1.1,
    );
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.52, 0.58),
        Vec3::new(0.56, 0.68, 0.52),
        0.0,
        PBR_SINGULARITY_HORIZON,
        1.2,
    );
    // Bare inner ossuary skull + glowing eye + iridescent torus crown
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 4.45, 0.18),
        Vec3::new(0.62, 0.66, 0.64),
        0.0,
        PBR_OSSUARY_BONE,
        1.2,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 4.42, 0.76),
        Vec3::new(0.38, 0.22, 0.10),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 4.55, -0.05),
        Vec3::new(0.0, 0.35, 0.94),
        1.45,
        0.085,
        16,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    ObjMesh::parse_obj("COLOSSUS-OSSUARY-CORE", &s).expect("valid COLOSSUS-OSSUARY-CORE .OBJ")
}

fn build_colossus_aegis_ward_obj() -> ObjMesh {
    let mut s = String::with_capacity(6144);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        (0.0, 0.0),
        0.0,
        0.70,
        0.12,
        0.72,
        6,
        PBR_CHRONO_CRYSTAL,
    );
    push_obj_prism_y_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        (0.0, 0.0),
        0.70,
        1.40,
        0.72,
        0.12,
        6,
        PBR_CHRONO_CRYSTAL,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.70, 0.0),
        Vec3::new(0.86, 0.12, 0.86),
        PBR_TURYN_ARTIFACT_ALLOY,
        1.0,
    );
    ObjMesh::parse_obj("COLOSSUS-AEGIS-WARD", &s).expect("valid COLOSSUS-AEGIS-WARD .OBJ")
}

fn build_load_bearing_pillar_obj() -> ObjMesh {
    // 7.4m Tall Reinforced Blacksite-7 Concrete & Steel Truss Containment Support Column
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Hazard-steel structural base collar
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.55, 0.0),
        Vec3::new(1.05, 0.55, 1.05),
        PBR_HAZARD_STEEL,
        0.8,
    );
    // Main spalled-rebar & poured-formwork concrete shaft
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 3.85, 0.0),
        Vec3::new(0.78, 2.75, 0.78),
        PBR_CONCRETE_FORMWORK,
        0.65,
    );
    // Exposed steel I-beam corner ribs
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 3.85, 0.0),
        Vec3::new(0.92, 0.35, 0.92),
        PBR_REBAR_SPALL,
        0.9,
    );
    // Upper steel truss load-cap
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 6.95, 0.0),
        Vec3::new(1.18, 0.45, 1.18),
        PBR_TRUSS_GRATING,
        0.8,
    );
    ObjMesh::parse_obj("LOAD-BEARING-PILLAR", &s).expect("valid LOAD-BEARING-PILLAR .OBJ")
}

fn build_reality_anchor_pylon_obj() -> ObjMesh {
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        (0.0, 0.0),
        0.0,
        0.85,
        0.95,
        0.65,
        6,
        PBR_ESCHER_LIMESTONE,
    );
    push_obj_prism_y_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        (0.0, 0.0),
        0.95,
        2.15,
        0.18,
        0.78,
        6,
        PBR_SINGULARITY_HORIZON,
    );
    push_obj_prism_y_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        (0.0, 0.0),
        2.15,
        3.35,
        0.78,
        0.14,
        6,
        PBR_IRIDESCENT_CHROME,
    );
    ObjMesh::parse_obj("REALITY-ANCHOR-PYLON", &s).expect("valid REALITY-ANCHOR-PYLON .OBJ")
}

fn build_monolith_escher_citadel_obj() -> ObjMesh {
    // Concept_01_Sentient_Escher_Monolith.png: Towering Non-Euclidean Rune-Carved Escher Limestone
    // & Obsidian-Stair Inverted Ziggurat with Cantilevered Upside-Down Staircases & Brass Trim!
    let mut s = String::with_capacity(24576);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Lower inverted ziggurat monolith apex & upper split monolith towers
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.10, 1.85, 0.72, 1.95, 4, PBR_ESCHER_LIMESTONE);
    for sx in [-1.0f32, 1.0f32] {
        push_obj_box_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 1.65, 3.15, 0.0),
            Vec3::new(0.76, 2.05, 1.15),
            PBR_ESCHER_LIMESTONE,
            0.85,
        );
        // Non-Euclidean 90-deg & 180-deg cantilevered obsidian Escher staircases!
        for step in 0..4 {
            let st_f = step as f32;
            push_obj_box_mtl(
                &mut s,
                &mut vb,
                &mut tb,
                Vec3::new(sx * (1.15 + st_f * 0.34), 1.45 + st_f * 0.38, 0.75 - st_f * 0.22),
                Vec3::new(0.28, 0.14, 0.42),
                crate::pbr_material_array::PBR_STAIR_OBSIDIAN,
                1.2,
            );
        }
        // Recessed staring Sentient Amber Ocular gallery strips on the monolith towers
        push_obj_box_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 1.65, 3.35, 1.18),
            Vec3::new(0.36, 0.55, 0.08),
            PBR_SENTIENT_OCULAR,
            0.6,
        );
    }
    // Upper floating capstone lintel + engraved artifact-brass containment collar!
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 5.15, 0.0),
        Vec3::new(2.55, 0.44, 1.25),
        PBR_ESCHER_LIMESTONE,
        0.75,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 5.65, 0.0),
        Vec3::new(1.85, 0.16, 0.95),
        PBR_TURYN_ARTIFACT_ALLOY,
        1.1,
    );
    ObjMesh::parse_obj("MONOLITH-ESCHER-CITADEL", &s).expect("valid MONOLITH-ESCHER-CITADEL .OBJ")
}

fn build_monolith_singularity_maw_obj() -> ObjMesh {
    // Concept_01 Diagonal Grinding Stone Jaw Rings + Obsidian Monolith Fangs + Swirling Singularity Horizon!
    let mut s = String::with_capacity(20480);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Central abyssal violet-cyan Event-Horizon Singularity sphere-jewel!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(1.08, 1.16, 0.96),
        0.35,
        PBR_SINGULARITY_HORIZON,
        1.1,
    );
    // Diagonal grinding limestone & iridescent-chrome maw rings
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.58, 0.58, 0.57),
        1.85,
        0.16,
        16,
        6,
        PBR_ESCHER_LIMESTONE,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(-0.58, 0.58, 0.57),
        2.25,
        0.095,
        16,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    // 8 Inward-jutting diagonal obsidian & bone maw fangs around the event horizon!
    for k in 0..8 {
        let ang = (k as f32) * (std::f32::consts::TAU / 8.0);
        let (sa, ca) = ang.sin_cos();
        let outer = Vec3::new(ca * 1.82, sa * 1.82, (ang * 2.0).sin() * 0.28);
        let inner = Vec3::new(ca * 0.92, sa * 0.92, 0.18);
        let mat = if (k & 1) == 0 {
            crate::pbr_material_array::PBR_STAIR_OBSIDIAN
        } else {
            PBR_OSSUARY_BONE
        };
        push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, outer, inner, 0.16, 0.035, 5, mat);
    }
    ObjMesh::parse_obj("MONOLITH-SINGULARITY-MAW", &s).expect("valid MONOLITH-SINGULARITY-MAW .OBJ")
}

fn build_sentient_ocular_node_obj() -> ObjMesh {
    // Shootable Sentient Amber Ocular Gaze-Lock Wall Array (Layer 06 Iris + Limestone Eyelid Petals!)
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.62, 0.56, 0.58),
        0.0,
        PBR_SENTIENT_OCULAR,
        0.85,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.0, 0.18, 0.98),
        0.84,
        0.085,
        12,
        5,
        PBR_ESCHER_LIMESTONE,
    );
    for k in 0..4 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_2 + 0.785;
        let (sa, ca) = ang.sin_cos();
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(ca * 0.76, sa * 0.76, -0.05),
            Vec3::new(ca * 1.18, sa * 1.18, 0.15),
            0.09,
            0.025,
            4,
            PBR_IRIDESCENT_CHROME,
        );
    }
    ObjMesh::parse_obj("SENTIENT-OCULAR-NODE", &s).expect("valid SENTIENT-OCULAR-NODE .OBJ")
}

fn build_skybridge_truss_span_obj() -> ObjMesh {
    // 9.4m Walkable Reinforced Art-Deco Steel-Truss Rooftop Skybridge Span (`y in [-0.28, 0.0]` deck + guardrails!)
    let mut s = String::with_capacity(10240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Walkable top hazard-steel deck slab (`top y = 0.0`)
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, -0.18, 0.0),
        Vec3::new(4.65, 0.18, 1.45),
        PBR_HAZARD_STEEL,
        1.8,
    );
    // Side structural I-beam truss guardrails (`y = 0.0 .. 0.88`)
    for sz in [-1.32f32, 1.32f32] {
        push_obj_box_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(0.0, 0.46, sz),
            Vec3::new(4.60, 0.42, 0.14),
            PBR_TRUSS_GRATING,
            2.2,
        );
    }
    // Glowing underside ley-stress shear couplings at center & twin end-anchors!
    for sx in [-4.15f32, 0.0f32, 4.15f32] {
        push_obj_box_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx, -0.46, 0.0),
            Vec3::new(0.45, 0.16, 1.38),
            PBR_CHRONO_CRYSTAL,
            1.1,
        );
    }
    ObjMesh::parse_obj("SKYBRIDGE-TRUSS-SPAN", &s).expect("valid skybridge truss span obj")
}


fn build_singularity_iridescent_crown_obj() -> ObjMesh {
    // Concept_03 Blacksite-7 Iridescent Cognitive Singularity Outer Crown:
    // Triple Interlocking Liquid-Chrome Ophanim Gimbal Rings + Fractured Brutalist/Emerald-Code Monolith Ribs!
    let mut s = String::with_capacity(20480);
    let mut vb = 1usize;
    let mut tb = 1usize;
    let c = Vec3::new(0.0, 2.5, 0.0);
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        c,
        Vec3::new(0.28, 0.92, 0.26),
        2.75,
        0.13,
        18,
        6,
        PBR_IRIDESCENT_CHROME,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        c,
        Vec3::new(-0.82, 0.48, 0.30),
        2.35,
        0.11,
        16,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        c,
        Vec3::new(0.15, 0.32, -0.93),
        1.98,
        0.095,
        16,
        5,
        PBR_TITAN_GEODESIC_STEEL,
    );
    for k in 0..6 {
        let ang = (k as f32) * std::f32::consts::TAU / 6.0;
        let (sa, ca) = ang.sin_cos();
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            c + Vec3::new(ca * 1.85, -1.65, sa * 1.85),
            c + Vec3::new(ca * 2.55, 1.75, sa * 2.55),
            0.22,
            0.09,
            5,
            PBR_CONCRETE_FORMWORK,
        );
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            c + Vec3::new(ca * 2.72, 0.0, sa * 2.72),
            Vec3::new(0.24, 0.42, 0.24),
            ang,
            PBR_SENTIENT_OCULAR,
            0.8,
        );
    }
    ObjMesh::parse_obj("SINGULARITY-IRIDESCENT-CROWN", &s)
        .expect("valid SINGULARITY-IRIDESCENT-CROWN .OBJ")
}

fn build_singularity_horizon_heart_obj() -> ObjMesh {
    // Hyper-Luminous Event-Horizon Core + Bioluminescent Sinew Tendrils + Staring Ocular Slits!
    let mut s = String::with_capacity(14336);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(1.18, 1.48, 1.18),
        0.0,
        PBR_SINGULARITY_HORIZON,
        1.2,
    );
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(1.36, 0.82, 1.36),
        0.785,
        PBR_IRIDESCENT_CHROME,
        1.1,
    );
    for k in 0..4 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_2;
        let (sa, ca) = ang.sin_cos();
        push_obj_box_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(ca * 1.05, 0.0, sa * 1.05),
            Vec3::new(0.24, 0.16, 0.24),
            PBR_SENTIENT_OCULAR,
            0.6,
        );
    }
    ObjMesh::parse_obj("SINGULARITY-HORIZON-HEART", &s)
        .expect("valid SINGULARITY-HORIZON-HEART .OBJ")
}

fn build_cognitive_prism_shard_obj() -> ObjMesh {
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.58, 1.05, 0.58),
        0.0,
        PBR_IRIDESCENT_CHROME,
        1.1,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::UP,
        0.78,
        0.055,
        12,
        4,
        PBR_CHRONO_CRYSTAL,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.0, 0.54),
        Vec3::new(0.24, 0.14, 0.10),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("COGNITIVE-PRISM-SHARD", &s).expect("valid COGNITIVE-PRISM-SHARD .OBJ")
}

fn build_skyline_zipline_pylon_obj() -> ObjMesh {
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.0, 0.35, 0.62, 0.52, 6, PBR_HAZARD_STEEL);
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.30, 0.0),
        Vec3::new(0.0, 1.65, 0.0),
        0.16,
        0.13,
        6,
        PBR_TITAN_GEODESIC_STEEL,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.42, 0.18),
        Vec3::new(1.0, 0.0, 0.0),
        0.28,
        0.055,
        10,
        4,
        PBR_CHRONO_CRYSTAL,
    );
    ObjMesh::parse_obj("SKYLINE-ZIPLINE-PYLON", &s).expect("valid SKYLINE-ZIPLINE-PYLON .OBJ")
}

fn build_zipline_ley_cable_seg_obj() -> ObjMesh {
    let mut s = String::with_capacity(4096);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.0, -2.6),
        Vec3::new(0.0, 0.0, 2.6),
        0.048,
        0.048,
        5,
        PBR_CHRONO_CRYSTAL,
    );
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.14, 0.14, 0.22),
        0.0,
        PBR_IRIDESCENT_CHROME,
        1.0,
    );
    ObjMesh::parse_obj("ZIPLINE-LEY-CABLE-SEG", &s).expect("valid ZIPLINE-LEY-CABLE-SEG .OBJ")
}
