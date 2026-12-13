// =============================================================================
// world_interactives.rs - Project Turyn (OmegaGame v1.3.0) Interactive `.omlvl`
// World Entities: Blast Airlock Doors, Switch/Wave/Dossier Triggers, Breakable
// Secret Rebar Bulkheads, 90/180-Deg M.C. Escher Gravity-Flip Stairwell Volumes,
// & Non-Euclidean Single-Pass Ray-Portals + Panopticon Sanctuary Sector Rifts!
// Zero External Crates | Zero HTTP Ports | 100% Mouse, Keyboard & Xbox Ready
// =============================================================================

use crate::audio_winmm::{SfxEvent, SfxKind};
use crate::combat_ecs_ai::{
    ArenaPickup, CombatArenaState, EnemyAgent, EnemyKind, ProjectileKind,
};
use crate::math3d::{Ray3, Vec3};
use crate::obj_mesh_bvh::{
    push_obj_box_mtl, push_obj_prism_y_mtl, MeshInstance, MeshWorld, ObjMesh,
};
use crate::pause_and_campaign::{
    MenuGridBuffer, BG_HEADER, BG_SELECTED, BG_SUBPILL, FG_CRIMSON, FG_CYAN, FG_EMERALD, FG_GOLD,
    FG_SLATE, FG_WHITE,
};
use crate::pbr_material_array::{
    PBR_CHRONO_CRYSTAL, PBR_CSG_REALITY_BLEED, PBR_ESCHER_LIMESTONE, PBR_HAZARD_STEEL,
    PBR_LEY_BASALT, PBR_REBAR_SPALL, PBR_SENTIENT_OCULAR, PBR_SINGULARITY_HORIZON,
    PBR_STAIR_OBSIDIAN, PBR_TITAN_GEODESIC_STEEL, PBR_TRUSS_GRATING, PBR_TURYN_ARTIFACT_ALLOY,
};
use crate::physics_boomer::{BoomerMoveConfig, PlayerState};
use crate::sdf_csg_world::{
    CsgEditOp, GpuGravityZone, GpuRayPortal, SdfCsgWorld, MAX_ACTIVE_GRAV_ZONES,
    MAX_ACTIVE_PORTALS,
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DoorLockMode {
    ProximityAuto,
    SwitchChannel(u8),
    WaveClear,
}

impl DoorLockMode {
    pub fn cycle(self) -> Self {
        match self {
            Self::ProximityAuto => Self::SwitchChannel(1),
            Self::SwitchChannel(1) => Self::SwitchChannel(2),
            Self::SwitchChannel(_) => Self::WaveClear,
            Self::WaveClear => Self::ProximityAuto,
        }
    }

    pub fn to_tokens(self) -> (&'static str, u8) {
        match self {
            Self::ProximityAuto => ("auto", 0),
            Self::SwitchChannel(ch) => ("switch", ch),
            Self::WaveClear => ("wave", 0),
        }
    }

    pub fn from_tokens(mode: &str, arg: u8) -> Self {
        match mode.to_ascii_lowercase().as_str() {
            "switch" => Self::SwitchChannel(arg.clamp(1, 8)),
            "wave" => Self::WaveClear,
            _ => Self::ProximityAuto,
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::ProximityAuto => "AUTO",
            Self::SwitchChannel(1) => "SW#1",
            Self::SwitchChannel(_) => "SW#2",
            Self::WaveClear => "WAVE",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TriggerKind {
    SwitchChannel(u8),
    WaveAmbush(u8),
    DossierTerminal(u8),
    ArtifactUpgradeBench,
    RelicCacheVault(u8),
}

impl TriggerKind {
    pub fn cycle(self) -> Self {
        match self {
            Self::SwitchChannel(1) => Self::SwitchChannel(2),
            Self::SwitchChannel(_) => Self::WaveAmbush(3),
            Self::WaveAmbush(_) => Self::DossierTerminal(1),
            Self::DossierTerminal(1) => Self::DossierTerminal(2),
            Self::DossierTerminal(2) => Self::DossierTerminal(3),
            Self::DossierTerminal(3) => Self::DossierTerminal(4),
            Self::DossierTerminal(4) => Self::DossierTerminal(5),
            Self::DossierTerminal(5) => Self::DossierTerminal(6),
            Self::DossierTerminal(6) => Self::DossierTerminal(7),
            Self::DossierTerminal(7) => Self::DossierTerminal(8),
            Self::DossierTerminal(_) => Self::ArtifactUpgradeBench,
            Self::ArtifactUpgradeBench => Self::RelicCacheVault(1),
            Self::RelicCacheVault(_) => Self::SwitchChannel(1),
        }
    }

    pub fn to_tokens(self) -> (&'static str, u8) {
        match self {
            Self::SwitchChannel(c) => ("switch", c),
            Self::WaveAmbush(cnt) => ("ambush", cnt),
            Self::DossierTerminal(id) => ("dossier", id),
            Self::ArtifactUpgradeBench => ("upgrade_bench", 1),
            Self::RelicCacheVault(id) => ("relic_cache", id),
        }
    }

    pub fn from_tokens(kind: &str, arg: u8) -> Self {
        match kind.to_ascii_lowercase().as_str() {
            "ambush" => Self::WaveAmbush(arg.clamp(1, 8)),
            "dossier" => Self::DossierTerminal(arg.clamp(1, 8)),
            "upgrade_bench" | "bench" | "forge" => Self::ArtifactUpgradeBench,
            "relic_cache" | "relic" | "vault" => Self::RelicCacheVault(arg.clamp(1, 8)),
            _ => Self::SwitchChannel(arg.clamp(1, 8)),
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::SwitchChannel(1) => "SW#1",
            Self::SwitchChannel(_) => "SW#2",
            Self::WaveAmbush(_) => "AMBSH",
            Self::DossierTerminal(1) => "DOS#1",
            Self::DossierTerminal(2) => "DOS#2",
            Self::DossierTerminal(3) => "DOS#3",
            Self::DossierTerminal(4) => "DOS#4",
            Self::DossierTerminal(5) => "DOS#5",
            Self::DossierTerminal(6) => "DOS#6",
            Self::DossierTerminal(7) => "DOS#7",
            Self::DossierTerminal(_) => "DOS#8",
            Self::ArtifactUpgradeBench => "FORGE",
            Self::RelicCacheVault(_) => "RELIC",
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GravityAxis {
    PosY = 0, // Standard Floor (+Y up)
    NegX = 1, // 90-Deg East Wall (+X surface, -X up!)
    PosX = 2, // 90-Deg West Wall (-X surface, +X up!)
    NegZ = 3, // 90-Deg North Wall (+Z surface, -Z up!)
    PosZ = 4, // 90-Deg South Wall (-Z surface, +Z up!)
    NegY = 5, // 180-Deg Inverted Escher Ceiling (-Y up!)
}

impl GravityAxis {
    pub fn up_vec(self) -> Vec3 {
        match self {
            Self::PosY => Vec3::new(0.0, 1.0, 0.0),
            Self::NegX => Vec3::new(-1.0, 0.0, 0.0),
            Self::PosX => Vec3::new(1.0, 0.0, 0.0),
            Self::NegZ => Vec3::new(0.0, 0.0, -1.0),
            Self::PosZ => Vec3::new(0.0, 0.0, 1.0),
            Self::NegY => Vec3::new(0.0, -1.0, 0.0),
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::NegX => Self::PosX,
            Self::PosX => Self::NegZ,
            Self::NegZ => Self::PosZ,
            Self::PosZ => Self::NegY,
            Self::NegY => Self::PosY,
            Self::PosY => Self::NegX,
        }
    }

    pub fn to_token(self) -> &'static str {
        match self {
            Self::PosY => "pos_y",
            Self::NegX => "neg_x",
            Self::PosX => "pos_x",
            Self::NegZ => "neg_z",
            Self::PosZ => "pos_z",
            Self::NegY => "neg_y",
        }
    }

    pub fn from_token(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "neg_x" => Self::NegX,
            "pos_x" => Self::PosX,
            "neg_z" => Self::NegZ,
            "pos_z" => Self::PosZ,
            "neg_y" => Self::NegY,
            _ => Self::PosY,
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::PosY => "+Y:FLR",
            Self::NegX => "-X:90E",
            Self::PosX => "+X:90W",
            Self::NegZ => "-Z:90N",
            Self::PosZ => "+Z:90S",
            Self::NegY => "-Y:180",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PortalLinkKind {
    /// Bi-directional Non-Euclidean Ray & Capsule Portal paired with another `PairedPortal(id)`!
    PairedPortal(u8),
    /// Sector Rift (`0` = Return to Panopticon Sanctuary Hub, `1..=3` = Launch Sector 1/2/3 `.omlvl`)!
    SectorTransition(u8),
}

impl PortalLinkKind {
    pub fn cycle(self) -> Self {
        match self {
            Self::PairedPortal(1) => Self::PairedPortal(2),
            Self::PairedPortal(_) => Self::SectorTransition(1),
            Self::SectorTransition(1) => Self::SectorTransition(2),
            Self::SectorTransition(2) => Self::SectorTransition(3),
            Self::SectorTransition(3) => Self::SectorTransition(4),
            Self::SectorTransition(4) => Self::SectorTransition(5),
            Self::SectorTransition(5) => Self::SectorTransition(6),
            Self::SectorTransition(6) => Self::SectorTransition(7),
            Self::SectorTransition(7) => Self::SectorTransition(8),
            Self::SectorTransition(8) => Self::SectorTransition(9),
            Self::SectorTransition(9) => Self::SectorTransition(10),
            Self::SectorTransition(10) => Self::SectorTransition(0),
            Self::SectorTransition(_) => Self::PairedPortal(1),
        }
    }

    pub fn to_tokens(self) -> (&'static str, u8) {
        match self {
            Self::PairedPortal(id) => ("pair", id),
            Self::SectorTransition(st) => ("sector", st),
        }
    }

    pub fn from_tokens(mode: &str, arg: u8) -> Self {
        match mode.to_ascii_lowercase().as_str() {
            "sector" => Self::SectorTransition(arg.min(10)),
            _ => Self::PairedPortal(arg.clamp(1, 8)),
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::PairedPortal(1) => "PAIR#1",
            Self::PairedPortal(_) => "PAIR#2",
            Self::SectorTransition(0) => "HUB-RFT",
            Self::SectorTransition(1) => "SEC-1",
            Self::SectorTransition(2) => "SEC-2",
            Self::SectorTransition(3) => "SEC-3",
            Self::SectorTransition(4) => "BOSS-7",
            Self::SectorTransition(5) => "GAUNT",
            Self::SectorTransition(6) => "ACT2-ST",
            Self::SectorTransition(7) => "MONOLTH",
            Self::SectorTransition(8) => "NAVIER",
            Self::SectorTransition(9) => "ACT3-AB",
            Self::SectorTransition(_) => "SINGULR",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedDoor {
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub lock: DoorLockMode,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedTrigger {
    pub pos: Vec3,
    pub yaw: f32,
    pub radius: f32,
    pub kind: TriggerKind,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedBulkhead {
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub hp: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedGravityVol {
    pub center: Vec3,
    pub half_ext: Vec3,
    pub axis: GravityAxis,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedPortalArch {
    pub pos: Vec3,
    pub yaw: f32,
    pub up_axis: GravityAxis,
    pub link: PortalLinkKind,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PlatformTrajectoryKind {
    LinearShuttle,
    OrbitalBridge,
}

impl PlatformTrajectoryKind {
    pub const fn to_token(self) -> &'static str {
        match self {
            Self::LinearShuttle => "linear",
            Self::OrbitalBridge => "orbital",
        }
    }

    pub fn from_token(tok: &str) -> Self {
        if tok.eq_ignore_ascii_case("orbital") || tok.eq_ignore_ascii_case("orbit") {
            Self::OrbitalBridge
        } else {
            Self::LinearShuttle
        }
    }

    pub const fn short_tag(self) -> &'static str {
        match self {
            Self::LinearShuttle => "SHUTTLE",
            Self::OrbitalBridge => "ORBIT",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedMovingPlatform {
    pub kind: PlatformTrajectoryKind,
    pub anchor_a: Vec3,
    pub anchor_b: Vec3,
    pub speed: f32,
    pub phase_offset: f32,
    pub scale: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct MovingKinematicPlatform {
    pub kind: PlatformTrajectoryKind,
    pub anchor_a: Vec3,
    pub anchor_b: Vec3,
    pub speed: f32,
    pub phase: f32,
    pub scale: f32,
    pub pos: Vec3,
    pub prev_pos: Vec3,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub vel: Vec3,
    pub angular_vel_yaw: f32,
}

impl MovingKinematicPlatform {
    pub fn from_saved(s: &SavedMovingPlatform) -> Self {
        let sc = s.scale.clamp(0.4, 3.0);
        let spd = s.speed.clamp(1.0, 32.0);
        let (pos, yaw, vel, ang_v) = Self::eval_kinematics(s.kind, s.anchor_a, s.anchor_b, spd, s.phase_offset);
        Self {
            kind: s.kind,
            anchor_a: s.anchor_a,
            anchor_b: s.anchor_b,
            speed: spd,
            phase: s.phase_offset,
            scale: sc,
            pos,
            prev_pos: pos,
            yaw,
            prev_yaw: yaw,
            vel,
            angular_vel_yaw: ang_v,
        }
    }

    #[inline]
    pub fn eval_kinematics(
        kind: PlatformTrajectoryKind,
        a: Vec3,
        b: Vec3,
        speed: f32,
        phase: f32,
    ) -> (Vec3, f32, Vec3, f32) {
        match kind {
            PlatformTrajectoryKind::LinearShuttle => {
                let span = b - a;
                let dist = span.len().max(2.0);
                let omega = (2.0 * speed) / dist;
                let u = 0.5 - 0.5 * phase.cos();
                let du_dt = 0.5 * phase.sin() * omega;
                let pos = a + span * u;
                let vel = span * du_dt;
                let yaw = if span.x.abs() + span.z.abs() > 1e-3 {
                    span.x.atan2(span.z)
                } else {
                    0.0
                };
                (pos, yaw, vel, 0.0)
            }
            PlatformTrajectoryKind::OrbitalBridge => {
                let rad = b.x.abs().max(3.0);
                let bob_y = b.y;
                let omega = speed / rad;
                let (sp, cp) = phase.sin_cos();
                let pos = Vec3::new(
                    a.x + rad * cp,
                    a.y + bob_y * (2.0 * phase).sin(),
                    a.z + rad * sp,
                );
                let vel = Vec3::new(
                    -rad * omega * sp,
                    2.0 * omega * bob_y * (2.0 * phase).cos(),
                    rad * omega * cp,
                );
                let yaw = (-sp).atan2(cp);
                (pos, yaw, vel, -omega)
            }
        }
    }

    #[inline]
    pub fn omega(&self) -> f32 {
        match self.kind {
            PlatformTrajectoryKind::LinearShuttle => {
                let dist = (self.anchor_b - self.anchor_a).len().max(2.0);
                (2.0 * self.speed) / dist
            }
            PlatformTrajectoryKind::OrbitalBridge => {
                self.speed / self.anchor_b.x.abs().max(3.0)
            }
        }
    }

    pub fn step_dt(&mut self, dt: f32) {
        self.prev_pos = self.pos;
        self.prev_yaw = self.yaw;
        self.phase = (self.phase + self.omega() * dt).rem_euclid(std::f32::consts::TAU);
        let (np, ny, nv, nang) =
            Self::eval_kinematics(self.kind, self.anchor_a, self.anchor_b, self.speed, self.phase);
        self.pos = np;
        self.yaw = ny;
        self.vel = if dt > 1e-5 { (np - self.prev_pos) * (1.0 / dt) } else { nv };
        let mut dyaw = ny - self.prev_yaw;
        while dyaw > std::f32::consts::PI {
            dyaw -= std::f32::consts::TAU;
        }
        while dyaw < -std::f32::consts::PI {
            dyaw += std::f32::consts::TAU;
        }
        self.angular_vel_yaw = if dt > 1e-5 { dyaw / dt } else { nang };
    }

    #[inline]
    pub fn point_velocity_at(&self, wp: Vec3) -> Vec3 {
        let r = wp - self.pos;
        let rot_v = Vec3::new(
            r.z * self.angular_vel_yaw,
            0.0,
            -r.x * self.angular_vel_yaw,
        );
        self.vel + rot_v
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedInteractives {
    pub doors: Vec<SavedDoor>,
    pub triggers: Vec<SavedTrigger>,
    pub bulkheads: Vec<SavedBulkhead>,
    pub grav_vols: Vec<SavedGravityVol>,
    pub portals: Vec<SavedPortalArch>,
    pub platforms: Vec<SavedMovingPlatform>,
}

impl SavedInteractives {
    pub fn is_empty(&self) -> bool {
        self.doors.is_empty()
            && self.triggers.is_empty()
            && self.bulkheads.is_empty()
            && self.grav_vols.is_empty()
            && self.portals.is_empty()
            && self.platforms.is_empty()
    }

    pub fn total_count(&self) -> usize {
        self.doors.len()
            + self.triggers.len()
            + self.bulkheads.len()
            + self.grav_vols.len()
            + self.portals.len()
            + self.platforms.len()
    }
}

#[derive(Copy, Clone, Debug)]
pub struct BlastAirlockDoor {
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub lock: DoorLockMode,
    pub open_frac: f32,
    pub unlocked: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct WorldTrigger {
    pub pos: Vec3,
    pub yaw: f32,
    pub radius: f32,
    pub kind: TriggerKind,
    pub activated: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct BreakableBulkhead {
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub shattered: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct EscherGravityVolume {
    pub center: Vec3,
    pub half_ext: Vec3,
    pub axis: GravityAxis,
}

#[derive(Copy, Clone, Debug)]
pub struct EscherPortalArch {
    pub pos: Vec3,
    pub yaw: f32,
    pub up_axis: GravityAxis,
    pub link: PortalLinkKind,
}

impl EscherPortalArch {
    /// Outward aperture normal, local up vector, and aperture center (`+2.05m` along `up_vec` from base `pos`).
    pub fn aperture_frame(&self) -> (Vec3, Vec3, Vec3) {
        let up = self.up_axis.up_vec();
        let (sy, cy) = self.yaw.sin_cos();
        let raw_n = if up.y.abs() > 0.7 {
            Vec3::new(sy, 0.0, cy)
        } else if up.x.abs() > 0.7 {
            // Wall-mounted 90-degree Escher portal: normal points out from the wall (`up`),
            // while aperture local-up runs vertically along `+Y` (or rotated by yaw)!
            return (self.pos + up * 0.25, up, Vec3::new(0.0, cy.signum(), sy * 0.0).normalized_or(Vec3::UP));
        } else {
            return (self.pos + up * 0.25, up, Vec3::UP);
        };
        let n = (raw_n - up * raw_n.dot(up)).normalized_or(Vec3::new(0.0, 0.0, 1.0));
        (self.pos + up * 2.05, n, up)
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct InteractiveTemplateIds {
    pub airlock_door_mesh: usize,
    pub switch_pylon_mesh: usize,
    pub secret_bulkhead_mesh: usize,
    pub escher_grav_mesh: usize,
    pub portal_arch_mesh: usize,
    pub portal_frame_arch_mesh: usize,
    pub monorail_car_mesh: usize,
}

#[derive(Clone, Debug)]
pub struct InteractiveWorldState {
    pub tpl_ids: InteractiveTemplateIds,
    pub doors: Vec<BlastAirlockDoor>,
    pub triggers: Vec<WorldTrigger>,
    pub bulkheads: Vec<BreakableBulkhead>,
    pub grav_vols: Vec<EscherGravityVolume>,
    pub portals: Vec<EscherPortalArch>,
    pub platforms: Vec<MovingKinematicPlatform>,
    pub unlocked_channels: u16,
    pub active_dossier: Option<u8>,
    pub newly_recovered_dossier: Option<u8>,
    pub newly_claimed_relic_cache: Option<u8>,
    pub pending_open_upgrade_bench: bool,
    pub pending_sector_warp: Option<u8>,
    pub status_banner: String,
    pub status_timer: f32,
    pub is_hub_world: bool,
    last_observed_csg_cursor: usize,
    platforms_stepped_pre_physics: bool,
}

impl InteractiveWorldState {
    pub fn new(meshes: &mut MeshWorld) -> Self {
        let tpl_ids = register_interactive_obj_templates(meshes);
        Self {
            tpl_ids,
            doors: Vec::new(),
            triggers: Vec::new(),
            bulkheads: Vec::new(),
            grav_vols: Vec::new(),
            portals: Vec::new(),
            platforms: Vec::new(),
            unlocked_channels: 0,
            active_dossier: None,
            newly_recovered_dossier: None,
            newly_claimed_relic_cache: None,
            pending_open_upgrade_bench: false,
            pending_sector_warp: None,
            status_banner: String::new(),
            status_timer: 0.0,
            is_hub_world: false,
            last_observed_csg_cursor: 0,
            platforms_stepped_pre_physics: false,
        }
    }

    pub fn clear(&mut self, world: &mut SdfCsgWorld, meshes: &mut MeshWorld) {
        self.doors.clear();
        self.triggers.clear();
        self.bulkheads.clear();
        self.grav_vols.clear();
        self.portals.clear();
        self.platforms.clear();
        self.platforms_stepped_pre_physics = false;
        self.unlocked_channels = 0;
        self.active_dossier = None;
        self.newly_recovered_dossier = None;
        self.newly_claimed_relic_cache = None;
        self.pending_open_upgrade_bench = false;
        self.pending_sector_warp = None;
        self.status_banner.clear();
        self.status_timer = 0.0;
        self.is_hub_world = false;
        self.last_observed_csg_cursor = world.write_cursor;
        world.active_portals.clear();
        world.active_grav_zones.clear();
        meshes.interactive_colliders.clear();
        meshes.kinematic_colliders.clear();
    }

    pub fn to_saved(&self) -> SavedInteractives {
        SavedInteractives {
            doors: self
                .doors
                .iter()
                .map(|d| SavedDoor {
                    pos: d.pos,
                    yaw: d.yaw,
                    scale: d.scale,
                    lock: d.lock,
                })
                .collect(),
            triggers: self
                .triggers
                .iter()
                .map(|t| SavedTrigger {
                    pos: t.pos,
                    yaw: t.yaw,
                    radius: t.radius,
                    kind: t.kind,
                })
                .collect(),
            bulkheads: self
                .bulkheads
                .iter()
                .filter(|b| !b.shattered)
                .map(|b| SavedBulkhead {
                    pos: b.pos,
                    yaw: b.yaw,
                    scale: b.scale,
                    hp: b.max_hp,
                })
                .collect(),
            grav_vols: self
                .grav_vols
                .iter()
                .map(|g| SavedGravityVol {
                    center: g.center,
                    half_ext: g.half_ext,
                    axis: g.axis,
                })
                .collect(),
            portals: self
                .portals
                .iter()
                .map(|p| SavedPortalArch {
                    pos: p.pos,
                    yaw: p.yaw,
                    up_axis: p.up_axis,
                    link: p.link,
                })
                .collect(),
            platforms: self
                .platforms
                .iter()
                .map(|mp| SavedMovingPlatform {
                    kind: mp.kind,
                    anchor_a: mp.anchor_a,
                    anchor_b: mp.anchor_b,
                    speed: mp.speed,
                    phase_offset: mp.phase,
                    scale: mp.scale,
                })
                .collect(),
        }
    }

    pub fn load_from_saved(
        &mut self,
        saved: &SavedInteractives,
        is_hub: bool,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
    ) {
        self.clear(world, meshes);
        self.is_hub_world = is_hub;
        for sd in &saved.doors {
            self.doors.push(BlastAirlockDoor {
                pos: sd.pos,
                yaw: sd.yaw,
                scale: sd.scale.clamp(0.4, 3.0),
                lock: sd.lock,
                open_frac: 0.0,
                unlocked: sd.lock == DoorLockMode::ProximityAuto,
            });
        }
        for st in &saved.triggers {
            self.triggers.push(WorldTrigger {
                pos: st.pos,
                yaw: st.yaw,
                radius: st.radius.clamp(1.2, 12.0),
                kind: st.kind,
                activated: false,
            });
        }
        for sb in &saved.bulkheads {
            let hp = sb.hp.clamp(20.0, 500.0);
            self.bulkheads.push(BreakableBulkhead {
                pos: sb.pos,
                yaw: sb.yaw,
                scale: sb.scale.clamp(0.4, 3.0),
                hp,
                max_hp: hp,
                shattered: false,
            });
        }
        for sg in &saved.grav_vols {
            self.grav_vols.push(EscherGravityVolume {
                center: sg.center,
                half_ext: sg.half_ext.max_elem(0.8),
                axis: sg.axis,
            });
        }
        for sp in &saved.portals {
            self.portals.push(EscherPortalArch {
                pos: sp.pos,
                yaw: sp.yaw,
                up_axis: sp.up_axis,
                link: sp.link,
            });
        }
        for smp in &saved.platforms {
            self.platforms.push(MovingKinematicPlatform::from_saved(smp));
        }
        self.sync_world_and_colliders(world, meshes);
    }

    pub fn set_banner(&mut self, msg: impl Into<String>) {
        self.status_banner = msg.into();
        self.status_timer = 2.6;
    }

    /// Synchronizes solid Airlock Doors, Unbroken Secret Bulkheads & Portal Stone Archways into
    /// `meshes.interactive_colliders`, syncs 120 Hz Monorail Convoys into `meshes.kinematic_colliders`
    /// (with 0 `VtxStaticTex` uploads and 0 `static_tlas` rebuilds!), and packs Portals & Gravity Zones!
    pub fn sync_kinematic_colliders(&self, meshes: &mut MeshWorld) {
        meshes.kinematic_colliders.clear();
        for mp in &self.platforms {
            meshes.kinematic_colliders.push(MeshInstance::new(
                self.tpl_ids.monorail_car_mesh,
                mp.pos,
                mp.yaw,
                mp.scale,
                0.56,
            ));
        }
    }

    pub fn sync_world_and_colliders(&self, world: &mut SdfCsgWorld, meshes: &mut MeshWorld) {
        let prev_sig = meshes.compute_static_signature();
        meshes.interactive_colliders.clear();

        // 1. Solid sliding Blast Airlock Doors (`open_frac` slides door +3.65m upward!)
        for d in &self.doors {
            let lift_y = d.open_frac * 3.65 * d.scale;
            let hue = if d.unlocked || d.open_frac > 0.1 {
                0.38 // Emerald unlocked indicator
            } else {
                0.91 // Crimson locked indicator
            };
            meshes.interactive_colliders.push(MeshInstance::new(
                self.tpl_ids.airlock_door_mesh,
                Vec3::new(d.pos.x, d.pos.y + lift_y, d.pos.z),
                d.yaw,
                d.scale,
                hue,
            ));
        }

        // 2. Unbroken Secret Rebar Bulkheads
        for b in &self.bulkheads {
            if !b.shattered {
                let dmg_frac = 1.0 - (b.hp / b.max_hp.max(1.0)).clamp(0.0, 1.0);
                meshes.interactive_colliders.push(MeshInstance::new(
                    self.tpl_ids.secret_bulkhead_mesh,
                    b.pos,
                    b.yaw,
                    b.scale,
                    0.18 + dmg_frac * 0.72,
                ));
            }
        }

        // 3. Physical Stone Portal Archway Pillars (open 2.7m x 3.85m center aperture!)
        for p in &self.portals {
            if p.up_axis == GravityAxis::PosY {
                let hue = match p.link {
                    PortalLinkKind::PairedPortal(1) => 0.56,
                    PortalLinkKind::PairedPortal(_) => 0.78,
                    PortalLinkKind::SectorTransition(1) => 0.34,
                    PortalLinkKind::SectorTransition(2) => 0.10,
                    PortalLinkKind::SectorTransition(3) => 0.84,
                    PortalLinkKind::SectorTransition(4) => 0.96,
                    PortalLinkKind::SectorTransition(5) => 0.64,
                    PortalLinkKind::SectorTransition(6) => 0.42,
                    PortalLinkKind::SectorTransition(7) => 0.88,
                    PortalLinkKind::SectorTransition(_) => 0.50,
                };
                meshes.interactive_colliders.push(MeshInstance::new(
                    self.tpl_ids.portal_frame_arch_mesh,
                    p.pos,
                    p.yaw,
                    1.0,
                    hue,
                ));
            }
        }
        if meshes.compute_static_signature() != prev_sig {
            meshes.gpu_dirty = true;
            meshes.rebuild_static_tlas();
        }
        self.sync_kinematic_colliders(meshes);

        // 4. Sync GPU/CPU Non-Euclidean Ray-Portals (`world.active_portals`)
        world.active_portals.clear();
        for (i, p) in self.portals.iter().enumerate() {
            if world.active_portals.len() >= MAX_ACTIVE_PORTALS {
                break;
            }
            let (s_pos, s_n, s_up) = p.aperture_frame();
            match p.link {
                PortalLinkKind::PairedPortal(pid) => {
                    // Find partner portal with matching `PairedPortal(pid)`
                    if let Some((_, partner)) = self
                        .portals
                        .iter()
                        .enumerate()
                        .find(|&(j, other)| j != i && other.link == PortalLinkKind::PairedPortal(pid))
                    {
                        let (d_pos, d_n, d_up) = partner.aperture_frame();
                        world.active_portals.push(GpuRayPortal {
                            src_pos: s_pos,
                            src_normal: s_n,
                            src_up: s_up,
                            half_w: 1.32,
                            half_h: 1.88,
                            dst_pos: d_pos,
                            dst_normal: d_n,
                            dst_up: d_up,
                            warp_rays: true,
                            color_mode: 0,
                        });
                    }
                }
                PortalLinkKind::SectorTransition(sec) => {
                    let cm = match sec {
                        1 => 1,
                        2 => 2,
                        3 => 3,
                        4 => 2,
                        5 => 3,
                        _ => 4,
                    };
                    world.active_portals.push(GpuRayPortal {
                        src_pos: s_pos,
                        src_normal: s_n,
                        src_up: s_up,
                        half_w: 1.32,
                        half_h: 1.88,
                        dst_pos: s_pos,
                        dst_normal: s_n,
                        dst_up: s_up,
                        warp_rays: false,
                        color_mode: cm,
                    });
                }
            }
        }

        // 5. Sync GPU/CPU Escher Gravity-Flip Zones (`world.active_grav_zones`)
        world.active_grav_zones.clear();
        for g in self.grav_vols.iter().take(MAX_ACTIVE_GRAV_ZONES) {
            world.active_grav_zones.push(GpuGravityZone {
                center: g.center,
                half_ext: g.half_ext,
                up_dir: g.axis.up_vec(),
            });
        }
    }

    /// Appends non-solid visual markers (Switch/Dossier Pylons & Escher Obsidian Gravity Frames)
    /// to `dynamic_instances` for Pass-0A rendering!
    pub fn append_dynamic_visuals(&self, time_sec: f32, out: &mut Vec<MeshInstance>) {
        for t in &self.triggers {
            let hue = match t.kind {
                TriggerKind::SwitchChannel(_) => {
                    if t.activated { 0.36 } else { 0.08 }
                }
                TriggerKind::WaveAmbush(_) => {
                    if t.activated { 0.40 } else { 0.88 }
                }
                TriggerKind::DossierTerminal(_) => 0.55 + 0.06 * (time_sec * 3.5).sin(),
                TriggerKind::ArtifactUpgradeBench => 0.14 + 0.08 * (time_sec * 4.2).sin(),
                TriggerKind::RelicCacheVault(_) => {
                    if t.activated { 0.42 } else { 0.28 + 0.10 * (time_sec * 5.0).sin() }
                }
            };
            let sc = match t.kind {
                TriggerKind::ArtifactUpgradeBench => 1.28,
                TriggerKind::RelicCacheVault(_) => if t.activated { 0.88 } else { 1.34 },
                _ => 1.0,
            };
            let spin_yaw = match t.kind {
                TriggerKind::ArtifactUpgradeBench => t.yaw + time_sec * 0.85,
                TriggerKind::RelicCacheVault(_) if !t.activated => t.yaw + time_sec * 1.45,
                _ => t.yaw,
            };
            out.push(MeshInstance::new(
                self.tpl_ids.switch_pylon_mesh,
                t.pos,
                spin_yaw,
                sc,
                hue,
            ));
        }
        for g in &self.grav_vols {
            let yaw = match g.axis {
                GravityAxis::NegX => std::f32::consts::FRAC_PI_2,
                GravityAxis::PosX => -std::f32::consts::FRAC_PI_2,
                GravityAxis::NegZ => 0.0,
                GravityAxis::PosZ => std::f32::consts::PI,
                _ => time_sec * 0.4,
            };
            out.push(MeshInstance::new(
                self.tpl_ids.escher_grav_mesh,
                Vec3::new(g.center.x, (g.center.y - g.half_ext.y + 0.05).max(0.02), g.center.z),
                yaw,
                1.0,
                0.68,
            ));
        }
        for mp in &self.platforms {
            let hue = 0.54 + 0.08 * (time_sec * 3.8 + mp.phase).sin();
            out.push(MeshInstance::new(
                self.tpl_ids.monorail_car_mesh,
                mp.pos,
                mp.yaw,
                mp.scale,
                hue,
            ));
        }
    }

    /// Milestone v2.9.0 Pre-Physics 120 Hz Galilean Moving-Platform & Monorail Convoy Step:
    /// Advances all `MovingKinematicPlatform` trajectories, carries `player` position & yaw without
    /// slip when standing on a convoy deck (`|lx| <= 2.38, |lz| <= 4.68, ly in [0.16..0.72 + R]`),
    /// arms `player.platform_vel` + `0.18s` `platform_coyote_timer` for `1,550+ UPS` Super-Jumps,
    /// and updates `meshes.kinematic_colliders` with 0 `VtxStaticTex` uploads!
    pub fn step_moving_platforms_and_carry_120hz(
        &mut self,
        dt: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        meshes: &mut MeshWorld,
    ) {
        self.advance_platforms_and_carry_internal(dt, player, cfg, meshes);
        self.platforms_stepped_pre_physics = true;
    }

    fn advance_platforms_and_carry_internal(
        &mut self,
        dt: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        meshes: &mut MeshWorld,
    ) {
        if self.platforms.is_empty() {
            meshes.kinematic_colliders.clear();
            return;
        }
        let mut carried = false;
        let u = player.grav_up.normalized_or(Vec3::UP);
        for mp in &mut self.platforms {
            // Check rider footprint against pre-step platform frame before advancing `mp`!
            let prev_inst = MeshInstance::new(0, mp.pos, mp.yaw, mp.scale, 0.0);
            let foot_probe = player.pos;
            let loc = prev_inst.world_to_local_point(foot_probe);
            let on_deck = !carried
                && player.vel.dot(u) <= 4.5
                && loc.x.abs() <= 2.40
                && loc.z.abs() <= 4.72
                && loc.y >= 0.14
                && loc.y <= 0.62 + (cfg.capsule_radius / mp.scale) + 0.22;

            mp.step_dt(dt);

            if on_deck {
                carried = true;
                let mut dyaw = mp.yaw - mp.prev_yaw;
                while dyaw > std::f32::consts::PI {
                    dyaw -= std::f32::consts::TAU;
                }
                while dyaw < -std::f32::consts::PI {
                    dyaw += std::f32::consts::TAU;
                }
                let rel = player.pos - mp.prev_pos;
                let (sd, cd) = dyaw.sin_cos();
                let rot_rel = Vec3::new(
                    rel.x * cd + rel.z * sd,
                    rel.y,
                    -rel.x * sd + rel.z * cd,
                );
                let target_y = mp.pos.y + 0.44 * mp.scale;
                let mut next_pos = mp.pos + rot_rel;
                if next_pos.y < target_y {
                    next_pos.y = target_y;
                }
                player.pos = next_pos;
                player.yaw += dyaw;
                player.platform_vel = mp.point_velocity_at(player.pos);
                player.platform_coyote_timer = 0.18;
            }
        }
        self.sync_kinematic_colliders(meshes);
    }

    /// Handles ranged weapon hits on `SwitchChannel` Pylons & `BreakableBulkhead`s, OR contextual
    /// `F` / `Xbox R3` interaction with nearby Blacksite-7 Dossier Terminals & Switch Pylons!
    pub fn try_contextual_interact(
        &mut self,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if self.active_dossier.is_some() {
            self.active_dossier = None;
            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
            return true;
        }
        let eye = player.eye_pos(cfg);
        let (cam_fwd, _, _) = player.camera_basis();
        for i in 0..self.triggers.len() {
            let t_center = self.triggers[i].pos + Vec3::new(0.0, 1.15, 0.0);
            let to_t = t_center - eye;
            let dist = to_t.len();
            if dist <= 4.2 && (dist < 2.1 || (to_t * (1.0 / dist)).dot(cam_fwd) > 0.62) {
                match self.triggers[i].kind {
                    TriggerKind::DossierTerminal(doc_id) => {
                        self.triggers[i].activated = true;
                        self.active_dossier = Some(doc_id);
                        self.newly_recovered_dossier = Some(doc_id);
                        sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                        return true;
                    }
                    TriggerKind::ArtifactUpgradeBench => {
                        self.triggers[i].activated = true;
                        self.pending_open_upgrade_bench = true;
                        sfx_out.push(SfxEvent::local(SfxKind::ArtifactUpgradeForge));
                        return true;
                    }
                    TriggerKind::RelicCacheVault(cid) => {
                        if !self.triggers[i].activated {
                            self.triggers[i].activated = true;
                            self.newly_claimed_relic_cache = Some(cid);
                            self.set_banner("RELIC VAULT: +350CR +2 CORES!");
                            sfx_out.push(SfxEvent::local(SfxKind::ArtifactUpgradeForge));
                            sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                            return true;
                        }
                    }
                    TriggerKind::SwitchChannel(ch) => {
                        if !self.triggers[i].activated {
                            self.triggers[i].activated = true;
                            self.unlocked_channels |= 1u16 << (ch & 15);
                            self.set_banner(format!("AIRLOCK CHANNEL #{} UNLOCKED!", ch));
                            sfx_out.push(SfxEvent::at(SfxKind::AirlockHydraulic, self.triggers[i].pos));
                        }
                        return true;
                    }
                    TriggerKind::WaveAmbush(_) => {}
                }
            }
        }
        false
    }

    /// Allows shooting a `SwitchChannel` Pylon at range (boomer-shooter style!) or damaging a Bulkhead.
    pub fn notify_weapon_ray(
        &mut self,
        ray: Ray3,
        max_dist: f32,
        kinetic_dmg: f32,
        is_explosive_or_heavy: bool,
        world: &mut SdfCsgWorld,
        combat: &mut CombatArenaState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        for t in &mut self.triggers {
            if let TriggerKind::SwitchChannel(ch) = t.kind {
                if !t.activated {
                    let c = t.pos + Vec3::new(0.0, 1.35, 0.0);
                    let oc = ray.origin - c;
                    let b = oc.dot(ray.dir);
                    let c_val = oc.len_sq() - 0.95 * 0.95;
                    let disc = b * b - c_val;
                    if disc >= 0.0 {
                        let th = -b - disc.sqrt();
                        if th > 0.05 && th <= max_dist + 0.4 {
                            t.activated = true;
                            self.unlocked_channels |= 1u16 << (ch & 15);
                            self.status_banner = format!("SHOT SWITCH #{}: AIRLOCK OPEN!", ch);
                            self.status_timer = 2.6;
                            sfx_out.push(SfxEvent::at(SfxKind::AirlockHydraulic, t.pos));
                        }
                    }
                }
            }
        }
        if is_explosive_or_heavy {
            for b in &mut self.bulkheads {
                if !b.shattered {
                    let c = b.pos + Vec3::new(0.0, 1.8 * b.scale, 0.0);
                    let oc = ray.origin - c;
                    let proj = oc.dot(ray.dir);
                    let rad = 2.1 * b.scale;
                    let disc = proj * proj - (oc.len_sq() - rad * rad);
                    if disc >= 0.0 {
                        let th = -proj - disc.sqrt();
                        if th > 0.05 && th <= max_dist + 0.6 {
                            b.hp -= kinetic_dmg;
                            if b.hp <= 0.0 {
                                shatter_bulkhead(b, world, combat, sfx_out);
                                self.status_banner = "SECRET BULKHEAD BREACHED! (+250)".to_string();
                                self.status_timer = 2.8;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Advances all Milestone v1.3 interactive world systems at `120 Hz`!
    #[allow(clippy::too_many_arguments)]
    pub fn step_world_interactives_120hz(
        &mut self,
        dt: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if !self.platforms_stepped_pre_physics {
            self.advance_platforms_and_carry_internal(dt, player, cfg, meshes);
        }
        self.platforms_stepped_pre_physics = false;
        self.status_timer = (self.status_timer - dt).max(0.0);
        if self.is_hub_world {
            // Keep Panopticon Sanctuary Hub peaceful unless an explicit Firing Range ambush is triggered!
            combat.wave_intermission = 0.0;
        }

        // 1. Detect fresh CSG subtraction craters (`3:CSG`, `Q`/`RB` CSG Bomb, TK Slab throw, or Slab-Shrapnel!)
        //    to shatter nearby `BreakableBulkhead` secret walls!
        if world.write_cursor != self.last_observed_csg_cursor {
            self.last_observed_csg_cursor = world.write_cursor;
            if let Some(last_b) = world.brushes.last().copied() {
                if last_b.op == CsgEditOp::SubtractSphere {
                    let mut breached_any = false;
                    for bh in &mut self.bulkheads {
                        if !bh.shattered {
                            let bh_center = bh.pos + Vec3::new(0.0, 1.65 * bh.scale, 0.0);
                            let d = (bh_center - last_b.center).len();
                            if d <= last_b.radius_or_half + 2.35 * bh.scale {
                                bh.hp -= 140.0;
                                if bh.hp <= 0.0 {
                                    shatter_bulkhead(bh, world, combat, sfx_out);
                                    breached_any = true;
                                }
                            }
                        }
                    }
                    if breached_any {
                        self.set_banner("SECRET BULKHEAD BREACHED! (+250)");
                    }
                }
            }
        }

        // Also check direct projectile impact against BreakableBulkheads (e.g. thrown Telekinetic Boulder!)
        for pi in (0..combat.projectiles.len()).rev() {
            let pk = combat.projectiles[pi].kind;
            if pk == ProjectileKind::PlayerTelekineticBoulder
                || pk == ProjectileKind::PlayerBouncingCsgBomb
                || pk == ProjectileKind::PlayerAstrolabeRazorRing
            {
                let ppos = combat.projectiles[pi].pos;
                let mut hit_bh = false;
                for bh in &mut self.bulkheads {
                    if !bh.shattered {
                        let bh_c = bh.pos + Vec3::new(0.0, 1.75 * bh.scale, 0.0);
                        if (ppos - bh_c).len() <= 2.15 * bh.scale {
                            bh.hp -= combat.projectiles[pi].damage.max(125.0);
                            if bh.hp <= 0.0 {
                                shatter_bulkhead(bh, world, combat, sfx_out);
                                self.status_banner = "SECRET BULKHEAD SHATTERED! (+250)".to_string();
                                self.status_timer = 2.8;
                            }
                            hit_bh = true;
                            break;
                        }
                    }
                }
                if hit_bh {
                    combat.projectiles.swap_remove(pi);
                }
            }
        }

        let p_center = player.pos + player.grav_up * 0.9;

        // 2. Step Switch / Ambush / Dossier Triggers
        let mut unlocked_now = self.unlocked_channels;
        let mut banner_msg: Option<String> = None;
        for t in &mut self.triggers {
            let d = (p_center - (t.pos + Vec3::new(0.0, 1.0, 0.0))).len();
            match t.kind {
                TriggerKind::SwitchChannel(ch) => {
                    if !t.activated && d <= t.radius.max(2.1) {
                        t.activated = true;
                        unlocked_now |= 1u16 << (ch & 15);
                        banner_msg = Some(format!("SWITCH #{} ACTIVATED: AIRLOCK UNLOCKED!", ch));
                        sfx_out.push(SfxEvent::at(SfxKind::AirlockHydraulic, t.pos));
                    }
                }
                TriggerKind::WaveAmbush(cnt) => {
                    if !t.activated && d <= t.radius.max(3.6) {
                        t.activated = true;
                        let n = (cnt as usize).clamp(1, 6);
                        for k in 0..n {
                            let ang = (k as f32) * std::f32::consts::TAU / (n as f32);
                            let (s, c) = ang.sin_cos();
                            let kind = if k % 2 == 0 {
                                EnemyKind::StrikerMech
                            } else {
                                EnemyKind::CyberDrone
                            };
                            let sy = if kind == EnemyKind::CyberDrone {
                                t.pos.y + 3.2
                            } else {
                                t.pos.y + 0.4
                            };
                            let hp = kind.max_hp();
                            combat.enemies.push(EnemyAgent {
                                kind,
                                pos: Vec3::new(t.pos.x + c * 5.2, sy, t.pos.z + s * 5.2),
                                vel: Vec3::ZERO,
                                yaw: ang + std::f32::consts::PI,
                                hp,
                                max_hp: hp,
                                fire_cooldown: 0.8 + (k as f32) * 0.25,
                                phase_seed: (k as f32) * 1.1,
                                hurt_flash: 0.0,
                            });
                        }
                        banner_msg = Some("CONTAINMENT AMBUSH TRIGGERED!".to_string());
                        sfx_out.push(SfxEvent::at(SfxKind::ChronoShearPulse, t.pos));
                    }
                }
                TriggerKind::DossierTerminal(doc_id) => {
                    if d <= 2.9 && self.status_timer <= 0.1 {
                        banner_msg = Some(format!("DOSSIER #{}: PRESS F / XBOX R3", doc_id));
                    }
                }
                TriggerKind::ArtifactUpgradeBench => {
                    if d <= 3.2 && self.status_timer <= 0.1 {
                        banner_msg = Some("FORGE READY: F / F6 OR XBOX R3".to_string());
                    }
                }
                TriggerKind::RelicCacheVault(cid) => {
                    if !t.activated && d <= 2.25 {
                        t.activated = true;
                        self.newly_claimed_relic_cache = Some(cid);
                        combat.player_hp = (combat.player_hp + 60.0).min(combat.max_hp_ceiling.max(165.0));
                        combat.score += 500;
                        banner_msg = Some("RELIC VAULT: +350CR +2 CORES!".to_string());
                        sfx_out.push(SfxEvent::local(SfxKind::ArtifactUpgradeForge));
                        sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                    } else if !t.activated && d <= 3.6 && self.status_timer <= 0.1 {
                        banner_msg = Some("RELIC VAULT: APPROACH OR PRESS F".to_string());
                    }
                }
            }
        }
        self.unlocked_channels = unlocked_now;
        if let Some(m) = banner_msg {
            self.status_banner = m;
            self.status_timer = 2.2;
        }

        // 3. Step Blast Airlock Doors (`ProximityAuto`, `SwitchChannel`, `WaveClear`)
        let wave_cleared = combat.enemies.is_empty();
        for d in &mut self.doors {
            let was_unlocked = d.unlocked;
            let should_open = match d.lock {
                DoorLockMode::ProximityAuto => {
                    d.unlocked = true;
                    (p_center - (d.pos + Vec3::new(0.0, 1.6, 0.0))).len() <= 5.4 * d.scale
                }
                DoorLockMode::SwitchChannel(ch) => {
                    let open = (self.unlocked_channels & (1u16 << (ch & 15))) != 0;
                    d.unlocked = open;
                    open
                }
                DoorLockMode::WaveClear => {
                    d.unlocked = wave_cleared;
                    wave_cleared
                }
            };
            if d.unlocked && !was_unlocked && d.lock != DoorLockMode::ProximityAuto {
                sfx_out.push(SfxEvent::at(SfxKind::AirlockHydraulic, d.pos));
            }
            let target_open = if should_open { 1.0f32 } else { 0.0f32 };
            if (d.open_frac - target_open).abs() > 1e-3 {
                if d.open_frac < 0.05 && target_open > 0.5 && d.lock == DoorLockMode::ProximityAuto {
                    sfx_out.push(SfxEvent::at(SfxKind::AirlockHydraulic, d.pos));
                }
                let rate = 2.6 * dt;
                if d.open_frac < target_open {
                    d.open_frac = (d.open_frac + rate).min(1.0);
                } else {
                    d.open_frac = (d.open_frac - rate * 0.75).max(0.0);
                }
            }
        }

        // 4. Step 90/180-Degree M.C. Escher Gravity-Flip Stairwell Volumes!
        let mut inside_grav_axis: Option<GravityAxis> = None;
        for g in &self.grav_vols {
            let rel = (p_center - g.center).abs();
            if rel.x <= g.half_ext.x && rel.y <= g.half_ext.y && rel.z <= g.half_ext.z {
                inside_grav_axis = Some(g.axis);
                break;
            }
        }
        if let Some(ax) = inside_grav_axis {
            let desired = ax.up_vec();
            if player.target_grav_up.dot(desired) < 0.95 {
                player.set_target_gravity(desired);
                player.manual_grav_timer = 0.0;
                self.status_banner = format!("ESCHER GRAVITY SHIFT: {}", ax.short_tag());
                self.status_timer = 2.0;
                sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
            }
        } else if player.manual_grav_timer <= 0.0
            && !self.grav_vols.is_empty()
            && player.target_grav_up.dot(Vec3::UP) < 0.95
        {
            // Smoothly restore +Y floor gravity once Turyn leaps clear of an Escher stairwell volume!
            player.set_target_gravity(Vec3::UP);
            sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
        }

        // 5. Step Non-Euclidean Portal Archway Traversal (Turyn Capsule + Airborne Projectiles!)
        if player.portal_cooldown <= 0.0 && !self.portals.is_empty() {
            let seg_a = player.prev_pos + player.grav_up * 1.05;
            let seg_b = player.pos + player.grav_up * 1.05;
            for (i, p) in self.portals.iter().enumerate() {
                let (s_pos, s_n, s_up) = p.aperture_frame();
                let da = (seg_a - s_pos).dot(s_n);
                let db = (seg_b - s_pos).dot(s_n);
                // Detect crossing the aperture plane OR walking right into the event-horizon core (`|db| < 0.42`)
                let crossed = (da * db <= 0.0 && (da - db).abs() > 1e-4)
                    || (db.abs() < 0.42 && player.vel.dot(s_n).abs() > 0.4);
                if !crossed {
                    continue;
                }
                let rel = seg_b - s_pos;
                let s_right = s_up.cross(s_n).normalized_or(Vec3::new(1.0, 0.0, 0.0));
                let lx = rel.dot(s_right);
                let ly = rel.dot(s_up);
                if lx.abs() > 1.38 || ly.abs() > 1.95 {
                    continue;
                }

                match p.link {
                    PortalLinkKind::PairedPortal(pid) => {
                        if let Some((_, partner)) = self
                            .portals
                            .iter()
                            .enumerate()
                            .find(|&(j, other)| j != i && other.link == PortalLinkKind::PairedPortal(pid))
                        {
                            let (d_pos, d_n, d_up) = partner.aperture_frame();
                            let entry_sign = if player.vel.dot(s_n) <= 0.0 { 1.0 } else { -1.0 };
                            let in_n = -s_n * entry_sign;
                            let out_n = d_n * entry_sign;
                            let d_right = d_up.cross(out_n).normalized_or(Vec3::new(1.0, 0.0, 0.0));

                            // Transform velocity vector seamlessly across the non-Euclidean portal frame!
                            let vx = player.vel.dot(s_right);
                            let vy = player.vel.dot(s_up);
                            let vz = player.vel.dot(in_n).max(4.5);
                            player.vel = -d_right * vx + d_up * vy + out_n * vz;

                            // Snap Turyn's local gravity up-vector to match the destination portal's `d_up`!
                            player.snap_gravity_instant(d_up);
                            let new_center = d_pos - d_right * (lx * 0.5) + d_up * (ly * 0.5) + out_n * 0.88;
                            player.pos = new_center - d_up * 1.05;
                            player.prev_pos = player.pos;
                            player.grapple_anchor = None;

                            // Re-align camera yaw along `out_n` in the new gravity frame so forward momentum feels effortless!
                            let n_ref = player.grav_north;
                            let e_ref = d_up.cross(n_ref).normalized_or(Vec3::new(1.0, 0.0, 0.0));
                            let look_tan = (out_n - d_up * out_n.dot(d_up)).normalized_or(n_ref);
                            player.yaw = look_tan.dot(e_ref).atan2(look_tan.dot(n_ref));
                            player.portal_cooldown = 0.34;
                            if d_up.dot(Vec3::UP) < 0.92 {
                                player.manual_grav_timer = player.manual_grav_timer.max(8.0);
                            }
                            self.status_banner = "NON-EUCLIDEAN PORTAL TRANSIT!".to_string();
                            self.status_timer = 1.8;
                            sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
                            break;
                        }
                    }
                    PortalLinkKind::SectorTransition(sec) => {
                        player.portal_cooldown = 0.65;
                        self.pending_sector_warp = Some(sec);
                        sfx_out.push(SfxEvent::local(SfxKind::PortalEventWarp));
                        break;
                    }
                }
            }
        }

        // Teleport airborne projectiles (Telekinetic Boulders, CSG Bombs, Plasma Bolts) through PairedPortals!
        if !self.portals.is_empty() {
            for proj in &mut combat.projectiles {
                let prev_p = proj.pos - proj.vel * dt;
                for (i, p) in self.portals.iter().enumerate() {
                    if let PortalLinkKind::PairedPortal(pid) = p.link {
                        let (s_pos, s_n, s_up) = p.aperture_frame();
                        let da = (prev_p - s_pos).dot(s_n);
                        let db = (proj.pos - s_pos).dot(s_n);
                        if da * db <= 0.0 && (da - db).abs() > 1e-4 {
                            let s_right = s_up.cross(s_n).normalized_or(Vec3::new(1.0, 0.0, 0.0));
                            let rel = proj.pos - s_pos;
                            let lx = rel.dot(s_right);
                            let ly = rel.dot(s_up);
                            if lx.abs() <= 1.32 && ly.abs() <= 1.88 {
                                if let Some((_, partner)) = self.portals.iter().enumerate().find(|&(j, o)| {
                                    j != i && o.link == PortalLinkKind::PairedPortal(pid)
                                }) {
                                    let (d_pos, d_n, d_up) = partner.aperture_frame();
                                    let entry_sign = if proj.vel.dot(s_n) <= 0.0 { 1.0 } else { -1.0 };
                                    let in_n = -s_n * entry_sign;
                                    let out_n = d_n * entry_sign;
                                    let d_right = d_up.cross(out_n).normalized_or(Vec3::new(1.0, 0.0, 0.0));
                                    let vx = proj.vel.dot(s_right);
                                    let vy = proj.vel.dot(s_up);
                                    let vz = proj.vel.dot(in_n).abs();
                                    proj.pos = d_pos - d_right * lx + d_up * ly + out_n * 0.45;
                                    proj.vel = -d_right * vx + d_up * vy + out_n * vz;
                                    sfx_out.push(SfxEvent::at(SfxKind::PortalEventWarp, proj.pos));
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }

        self.sync_world_and_colliders(world, meshes);
    }

    /// Renders a diegetic `64x26` `MenuTex` **Blacksite-7 Classified Containment Dossier** screen!

    /// Milestone v2.3 Diegetic F3 Cognitive Visor 3D Objective Beacon:
    /// Finds the highest-priority nearby objective (Unread Dossier, Artifact Upgrade Forge,
    /// Locked Switch Pylon, or Sector Extraction Rift), emits a pulsing 3D beacon flash into
    /// `combat.fx_ring`, and returns a compact HUD compass-and-distance readout!
    pub fn eval_f3_visor_objective_beacon(
        &self,
        player_pos: Vec3,
        recovered_dossiers_mask: u16,
        visor_active: bool,
        time_sec: f32,
        combat: &mut CombatArenaState,
    ) -> Option<String> {
        if !visor_active {
            return None;
        }
        let mut best: Option<(&'static str, Vec3, f32, [f32; 3])> = None;
        let mut consider = |label: &'static str, pos: Vec3, prio_bias: f32, col: [f32; 3]| {
            let dist = (pos - player_pos).len();
            let score = dist + prio_bias;
            let take = match best {
                None => true,
                Some((_, _, prev_s, _)) => score < prev_s,
            };
            if take {
                best = Some((label, pos, score, col));
            }
        };

        for t in &self.triggers {
            match t.kind {
                TriggerKind::DossierTerminal(id) => {
                    let bit = 1u16 << (id & 15);
                    if (recovered_dossiers_mask & bit) == 0 {
                        consider("UNREAD DOSSIER", t.pos + Vec3::new(0.0, 1.4, 0.0), -12.0, [0.35, 2.25, 2.45]);
                    }
                }
                TriggerKind::RelicCacheVault(_) if !t.activated => {
                    consider("RELIC VAULT CACHE", t.pos + Vec3::new(0.0, 1.5, 0.0), -15.0, [0.45, 2.45, 1.35]);
                }
                TriggerKind::ArtifactUpgradeBench => {
                    consider("ARTIFACT FORGE", t.pos + Vec3::new(0.0, 1.6, 0.0), -4.0, [2.35, 1.85, 0.38]);
                }
                TriggerKind::SwitchChannel(_) if !t.activated => {
                    consider("AIRLOCK SWITCH", t.pos + Vec3::new(0.0, 1.4, 0.0), -8.0, [2.35, 0.95, 0.25]);
                }
                _ => {}
            }
        }
        for p in &self.portals {
            if let PortalLinkKind::SectorTransition(sec) = p.link {
                let lbl = match sec {
                    0 => "PANOPTICON RIFT",
                    8 => "NAVIER CITY RIFT",
                    9 | 10 => "ACT III ABYSS RIFT",
                    _ => "SECTOR PORTAL RIFT",
                };
                consider(lbl, p.pos + Vec3::new(0.0, 2.0, 0.0), 6.0, [1.55, 0.55, 2.45]);
            }
        }

        let (label, target_pos, _, col) = best?;
        let delta = target_pos - player_pos;
        let dist_m = delta.len();
        let compass = compass_octant_xz(delta.x, delta.z);
        let pulse = 0.80 + 0.20 * (time_sec * 6.0).sin();
        combat.fx_ring.push_flash_light(
            target_pos + Vec3::new(0.0, 1.2 + 0.4 * pulse, 0.0),
            6.5,
            [col[0] * pulse, col[1] * pulse, col[2] * pulse],
            1.65,
            0.05,
        );
        Some(format!("F3 BEACON: {} [{:.0}M {}]", label, dist_m, compass))
    }

    pub fn write_dossier_grid(&self, doc_id: u8, grid: &mut MenuGridBuffer, pad_connected: bool) {
        grid.clear();
        grid.fill_row_bg(0, BG_HEADER);
        grid.fill_row_bg(1, BG_HEADER);
        grid.write_centered(
            0,
            "BLACKSITE-7 ARCHIVE :: CLASSIFIED CONTAINMENT DOSSIER",
            FG_CYAN,
        );

        let (sub_hdr, lines): (&str, &[(&str, f32)]) = match doc_id {
            1 => (
                "LOG 01-OMEGA // EVENT: INFINITY & THE PANOPTICON ROTUNDA",
                &[
                    ("CLEARANCE : DIRECTORATE EYES ONLY // SECTOR 01 HUB", FG_GOLD),
                    ("TIMESTAMP : T+00:04:19 POST-FAULTLINE COLLAPSE", FG_EMERALD),
                    ("", FG_WHITE),
                    ("DEEP BENEATH BLACKSITE-7, DRILL SHAFT 09 BREACHED AN", FG_WHITE),
                    ("ANCIENT NON-EUCLIDEAN MONOLITH OLDER THAN THE CRUST.", FG_WHITE),
                    ("BRUTALIST CONCRETE, STEEL TRUSSES, CALCIFIED BONE AND", FG_WHITE),
                    ("M.C. ESCHER STAIRWELLS FUSED INTO PREDATORY GEOMETRY.", FG_WHITE),
                    ("", FG_WHITE),
                    ("ONLY OPERATIVE TURYN SURVIVED DIRECT SINGULARITY GAZE.", FG_CYAN),
                    ("THE PANOPTICON SANCTUARY REMAINS PHASE-ANCHORED ABOVE", FG_WHITE),
                    ("THE ABYSS. STEP THROUGH THE 3 ASTROLABE ARCHWAYS TO", FG_WHITE),
                    ("DESCEND INTO SECTORS 1-3 OR TEST ARSENAL IN THE RANGE.", FG_EMERALD),
                    ("", FG_WHITE),
                    ("TACTICAL NOTE: PRESS Z (OR XBOX DPAD-LEFT) AIMING AT", FG_GOLD),
                    ("ANY MONOLITH WALL OR CEILING TO FOLD LOCAL GRAVITY 90D!", FG_GOLD),
                ],
            ),
            2 => (
                "LOG 02-VISOR // COGNITIVE HAZARD FILTER & PHANTOM BRIDGES",
                &[
                    ("SUBJECT   : NEURAL BRAILLE-GLYPH TACTICAL VISOR (F3)", FG_GOLD),
                    ("HAZARD ID : CLASS-UNNAMED IRIDESCENT SINGULARITY", FG_CRIMSON),
                    ("", FG_WHITE),
                    ("STARING UNFILTERED AT CLASS-UNNAMED OVERLORDS INDUCES", FG_WHITE),
                    ("OIL-SLICK CHROMATIC RETINAL WARP AND NEURAL BLEED.", FG_WHITE),
                    ("ACTIVATING F3 (XBOX DPAD-UP) ENGAGES TURYN'S DIEGETIC", FG_CYAN),
                    ("2X4 TRUECOLOR BRAILLE COGNITIVE FILTER VISOR:", FG_CYAN),
                    ("", FG_WHITE),
                    ("  1. SOLIDIFIES PHASE-SHIFTED PHANTOM ESCHER WALKWAYS", FG_EMERALD),
                    ("     INTO WALKABLE & GRAPPLEABLE CRYSTAL SKY-BRIDGES.", FG_WHITE),
                    ("  2. PURGES SINGULARITY GAZE DISTORTION IMMEDIATELY.", FG_EMERALD),
                    ("  3. SYNCS MK.VII GAUSS BREACHER (1:RAIL) TO PIERCE", FG_EMERALD),
                    ("     STRAIGHT THROUGH 4.5M WALLS FOR 125 CRIT DAMAGE!", FG_WHITE),
                    ("", FG_WHITE),
                    ("COMBINE WITH X/LB SLAB RIP + T/X 15% CHRONO-SHEAR DOME!", FG_GOLD),
                ],
            ),
            4 => (
                "LOG 04-NAVIER // NAVIER FALLS HYDRO-METROPOLIS ARCHIVE",
                &[
                    ("DISTRICT  : NAVIER FALLS HYDRO-CANYON & DAM PLAZA", FG_CYAN),
                    ("STATUS    : FREE-ROAM PROTOTYPE SECTOR // QUARANTINED", FG_GOLD),
                    ("", FG_WHITE),
                    ("BUILT ATOP THE 28-METER NAVIER HYDRO-TURBINE GORGE,", FG_WHITE),
                    ("THIS ART-DECO METROPOLIS POWERED THE FIRST ESCHER", FG_WHITE),
                    ("FOLDING LATTICE BEFORE THE CONTAINMENT RUPTURE.", FG_WHITE),
                    ("", FG_WHITE),
                    ("URBAN DEMOLITION ADVISORY: SHAPED-CHARGE 3:CSG ORBS", FG_EMERALD),
                    ("BORE STRAIGHT THROUGH ARCADE WALLS AND SPALL COVER!", FG_EMERALD),
                    ("SHEAR ELEVATED SKYSCRAPER FACADES ONTO PATROLS OR", FG_CYAN),
                    ("DETONATE VOLATILE HYDRO-CAPACITOR PYLONS FOR 8.5M", FG_CYAN),
                    ("EM CAGE-STRIPPING DOMINO CHAIN DEMOLITIONS!", FG_CYAN),
                    ("", FG_WHITE),
                    ("TOGGLE F3 VISOR TO SOLIDIFY PHANTOM MONORAIL SKYWALKS!", FG_GOLD),
                ],
            ),
            5 => (
                "LOG 05-SKYLINE // NAVIER VERTICAL SKYLINE & SCALING TESTBED",
                &[
                    ("SECTOR    : STRATA 1-3 ROOFTOPS, PENTHOUSES & DAM CREST", FG_CYAN),
                    ("ELEVATION : +11.6M PODIUMS -> +19.6M SKYBRIDGE -> +26.8M SPIRES", FG_GOLD),
                    ("", FG_WHITE),
                    ("NAVIER FALLS NOW SERVES AS THE LIVE LARGE-SCALE &", FG_WHITE),
                    ("MULTI-STORY DESTRUCTION TESTBED FOR PROJECT: TURYN.", FG_WHITE),
                    ("", FG_WHITE),
                    ("  1. BREACH HOLLOW PENTHOUSE SKY-LOBBIES (Y=12..16M)", FG_EMERALD),
                    ("     WITH 3:CSG BORES FOR BACK-FACE SPALL CONCUSSIONS!", FG_WHITE),
                    ("  2. SHEAR WALKABLE STEEL ROOFTOP SKYBRIDGES TO CRUSH", FG_CYAN),
                    ("     PATROLS BELOW IN 520-DMG MULTI-STORY CASCADES!", FG_WHITE),
                    ("  3. BLAST ANOMALIES OFF ROOFTOPS OR INTO THE GORGE", FG_EMERALD),
                    ("     FOR +260 STYLE SKYLINE RING-OUT SHATTERS!", FG_WHITE),
                    ("", FG_WHITE),
                    ("PRESS J ANYTIME TO CYCLE SKYLINE STRATA & SPAWN WAVES!", FG_GOLD),
                ],
            ),
            6 => (
                "LOG 06-INFINITY // EVENT: INFINITY & THE COGNITIVE SINGULARITY",
                &[
                    ("SECTOR    : BLACKSITE-7 SUBTERRANEAN ABYSS CORE (ACT III)", FG_CRIMSON),
                    ("ARTIFACT  : SLOT 6 ESCHER ASTROLABE (3-BOUNCE RAZOR RINGS)", FG_GOLD),
                    ("", FG_WHITE),
                    ("AT Y=-5.2M BELOW DRILL SHAFT 09, THE IRIDESCENT COGNITIVE", FG_WHITE),
                    ("SINGULARITY HAS RUPTURED CONTAINMENT. EMERALD REALITY-CODE", FG_WHITE),
                    ("BLEEDS THROUGH BRUTALIST WALLS WHILE LIQUID-CHROME PRISM", FG_WHITE),
                    ("SHARDS PROJECT CLASS-UNNAMED RETINAL GAZE DISTORTION.", FG_WHITE),
                    ("", FG_WHITE),
                    ("  1. EQUIP 6:ASTR (KEY 6) TO BANK-RICOCHET RAZOR RINGS", FG_EMERALD),
                    ("     AROUND CORNERS (+30%/BOUNCE) WITHOUT GAZE EXPOSURE!", FG_WHITE),
                    ("  2. TOGGLE F3 VISOR FOR BRAILLE-CODE CHASM SKY-BRIDGES", FG_CYAN),
                    ("     AND 180-DEGREE INVERTED CEILING CATWALK DUELS!", FG_WHITE),
                    ("  3. WEAKEN SINGULARITY <=460 HP & PRESS K/F/R3 TO SEAL!", FG_GOLD),
                ],
            ),
            7 => (
                "LOG 07-HARBOR // SOUTH HYDRO-HARBOR & THE LEVIATHAN SEAL",
                &[
                    ("DISTRICT  : DISTRICT 2 // SOUTH HYDRO-HARBOR & LIGHTHOUSE", FG_CYAN),
                    ("GUARDIAN  : HYDRO-HARBOR LEVIATHAN WARDEN (1,650 HP)", FG_CRIMSON),
                    ("", FG_WHITE),
                    ("BEYOND THE TWIN SEAWALL ARCHWAYS AT Z=-40.5M, THE OUTER", FG_WHITE),
                    ("BREAKWATER BASTIONS GUARD NAVIER'S COASTAL RELAY PIER.", FG_WHITE),
                    ("AN OPHANIM LEVIATHAN WARDEN NOW ORBITS THE LIGHTHOUSE", FG_WHITE),
                    ("ESPLANADE SHIELDED BY TWIN HYDRO-RELAY PRISM SHARDS.", FG_WHITE),
                    ("", FG_WHITE),
                    ("  1. SHATTER ITS 2 ORBITING HYDRO-RELAY SHARDS OR BLAST", FG_EMERALD),
                    ("     THE PIER HYDRO-CAPACITOR FOR 280 EM STAGGER!", FG_WHITE),
                    ("  2. WEAKEN THE WARDEN <=320 HP & PRESS K/F/R3 FOR A", FG_CYAN),
                    ("     BRAIDED ASTRAL EXECUTION (+600 CR + 2 CORES)!", FG_GOLD),
                    ("  3. RIDE ZIPLINE #1 FROM LIGHTHOUSE TO WEST PODIUMS!", FG_EMERALD),
                ],
            ),
            8 => (
                "LOG 08-SUMP // SUBTERRANEAN MONORAIL SUMP & BEDROCK VAULT",
                &[
                    ("DISTRICT  : DISTRICT 3 // SUB-BOULEVARD MONORAIL SUMP", FG_EMERALD),
                    ("DEPTH     : Y=-7.8M SUBWAY TUBES & UNDER-RIVER VAULT", FG_GOLD),
                    ("", FG_WHITE),
                    ("BENEATH WEST & EAST BOULEVARDS (|X|=14.2M), FLOODED", FG_WHITE),
                    ("MONORAIL MAINTENANCE TUBES CONVERGE IN AN ANCIENT", FG_WHITE),
                    ("RELIC VAULT CARVED DIRECTLY UNDER THE HYDRO-CANAL BED.", FG_WHITE),
                    ("", FG_WHITE),
                    ("  1. DROP THROUGH THE 4 OPEN STREET SUBWAY SHAFTS AT", FG_CYAN),
                    ("     (|X|=14.2M, Z=-26.5M / +23.5M) TO ENTER THE SUMP!", FG_WHITE),
                    ("  2. CLAIM THE UNDER-RIVER RELIC ALTAR (+350 CR + 2", FG_EMERALD),
                    ("     ASTRAL CORES) AMID EMERALD REALITY-BLEED VEINS!", FG_WHITE),
                    ("  3. HIT THE SHAFT JUMP-PADS TO LAUNCH STRAIGHT TO SKY!", FG_GOLD),
                ],
            ),
            9 => (
                "LOG 09-STORM // OPERATION: FLOODGATE BREACH & ARCHON TITAN",
                &[
                    ("CONTRACT  : 3-STAGE CROSS-DISTRICT NAVIER STORY OPERATION", FG_EMERALD),
                    ("THREAT    : BREACH PLAZA ARCHON TITAN (1,950 HP + 3 PYLONS)", FG_CRIMSON),
                    ("", FG_WHITE),
                    ("HYDRO-ELECTRICAL SURGES LINK THE UNDER-RIVER SUMP CONDUIT", FG_WHITE),
                    ("TO THE Y=19.6M NORTH DAM SPILLWAY AND BLACKSITE-7 BREACH.", FG_WHITE),
                    ("", FG_WHITE),
                    ("  1. PRESS KEY 0 TO LAUNCH OPERATION: FLOODGATE BREACH!", FG_CYAN),
                    ("  2. SHATTER D3 SUMP CONDUIT (+300CR -> NEON RAIN-SQUALL)", FG_EMERALD),
                    ("     & D1 DAM TWIN SURGE RELAYS (+400CR -> HYDRO-STORM)!", FG_WHITE),
                    ("  3. KEY 9 CYCLES WEATHER | STAGGER TITAN (-460HP) VIA", FG_CYAN),
                    ("     CSG/CAPACITOR/WHIP & EXECUTE <=360HP (+800CR +3C)!", FG_GOLD),
                ],
            ),
            _ => (
                "LOG 03-TITAN // SECTOR 7 POLYHEDRAL OSSUARY COLOSSUS",
                &[
                    ("THREAT    : GEOMETRIC METAL-OVER-FLESH ANOMALY", FG_CRIMSON),
                    ("LOCATION  : SECTOR 7 CONTAINMENT SHAFTS & FORGE CORE", FG_GOLD),
                    ("", FG_WHITE),
                    ("BLACKSITE STRUCTURAL TRUSSES HAVE GRAFTED AROUND", FG_WHITE),
                    ("CALCIFIED RIB-BONE AND BIOLUMINESCENT SINEW CORES.", FG_WHITE),
                    ("WATCH FOR CRACKED REBAR BULKHEADS LEAKING EMERALD", FG_CYAN),
                    ("SUB-SURFACE CODE: SHATTER THEM WITH 3:CSG OR THROWN", FG_CYAN),
                    ("TELEKINETIC MONOLITH SLABS TO UNCOVER SECRET CACHES!", FG_CYAN),
                    ("", FG_WHITE),
                    ("NON-EUCLIDEAN PORTAL ARCHWAYS ALLOW INSTANT 960 UPS", FG_EMERALD),
                    ("FLANKING AND THROUGH-PORTAL GAUSS RAILGUN SNIPING.", FG_EMERALD),
                    ("SHOOT GLOWING RUNE SWITCH PYLONS AT RANGE TO UNSEAL", FG_WHITE),
                    ("LOCKED BLAST AIRLOCKS WITHOUT BREAKING BUNNY-HOP FLOW!", FG_WHITE),
                    ("", FG_WHITE),
                    ("NEXT TARGET: MULTI-LAYER ARMOR STRIPPING (V1.4)!", FG_GOLD),
                ],
            ),
        };

        grid.write_centered(1, sub_hdr, FG_GOLD);
        for (i, &(txt, fg)) in lines.iter().enumerate() {
            let r = 4 + i;
            if r < 23 && !txt.is_empty() {
                grid.write_str(r, 3, txt, fg);
            }
        }
        grid.fill_row_bg(24, BG_SELECTED);
        grid.fill_row_bg(25, BG_SUBPILL);
        grid.write_centered(
            24,
            if pad_connected {
                "DOSSIER DECODED // PRESS A, B, R3 OR START TO CLOSE"
            } else {
                "DOSSIER DECODED // PRESS F, ENTER, SPACE OR ESC TO CLOSE"
            },
            FG_EMERALD,
        );
        grid.write_centered(
            25,
            "PROJECT: TURYN V2.9.1 :: WARP-DRS, MONORAIL CONVOYS & .OMLVL PREFABS",
            FG_SLATE,
        );
    }
}

fn shatter_bulkhead(
    bh: &mut BreakableBulkhead,
    world: &mut SdfCsgWorld,
    combat: &mut CombatArenaState,
    sfx_out: &mut Vec<SfxEvent>,
) {
    bh.shattered = true;
    bh.hp = 0.0;
    let blast_c = bh.pos + Vec3::new(0.0, 1.5 * bh.scale, 0.0);
    world.push_subtract_sphere(blast_c, (2.15 * bh.scale).clamp(1.2, 4.2));
    combat.score += 250;
    combat.pickups.push(ArenaPickup {
        pos: Vec3::new(bh.pos.x, bh.pos.y + 0.35, bh.pos.z),
        hp_bonus: 50.0,
        spin_phase: 0.5,
        ttl: 9999.0,
    });
    sfx_out.push(SfxEvent::at(SfxKind::CsgCarveBlast, blast_c));
    sfx_out.push(SfxEvent::at(SfxKind::PickupChime, blast_c));
}

pub fn register_interactive_obj_templates(meshes: &mut MeshWorld) -> InteractiveTemplateIds {
    let airlock_door_mesh = push_or_find_tpl(meshes, "BLAST-AIRLOCK", build_blast_airlock_obj);
    let switch_pylon_mesh = push_or_find_tpl(meshes, "RUNE-SWITCH-PYLON", build_switch_pylon_obj);
    let secret_bulkhead_mesh =
        push_or_find_tpl(meshes, "SECRET-BULKHEAD", build_secret_bulkhead_obj);
    let escher_grav_mesh = push_or_find_tpl(meshes, "ESCHER-GRAV-STAIR", build_escher_grav_obj);
    let portal_frame_arch_mesh =
        push_or_find_tpl(meshes, "ESCHER-PORTAL-ARCH", build_portal_arch_obj);
    let monorail_car_mesh =
        push_or_find_tpl(meshes, "MONORAIL-CONVOY-CAR", build_monorail_convoy_car_obj);
    InteractiveTemplateIds {
        airlock_door_mesh,
        switch_pylon_mesh,
        secret_bulkhead_mesh,
        escher_grav_mesh,
        portal_arch_mesh: portal_frame_arch_mesh,
        portal_frame_arch_mesh,
        monorail_car_mesh,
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

fn build_blast_airlock_obj() -> ObjMesh {
    // Heavy Blacksite-7 Armored Blast Airlock Door (3.8m wide x 3.6m tall x 0.48m thick)
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.80, 0.0),
        Vec3::new(1.85, 1.78, 0.22),
        PBR_HAZARD_STEEL,
        0.55,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-1.88, 1.82, 0.0),
        Vec3::new(0.18, 1.82, 0.34),
        PBR_TRUSS_GRATING,
        0.75,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(1.88, 1.82, 0.0),
        Vec3::new(0.18, 1.82, 0.34),
        PBR_TRUSS_GRATING,
        0.75,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.85, 0.0),
        Vec3::new(0.68, 0.22, 0.28),
        PBR_CHRONO_CRYSTAL,
        0.95,
    );
    ObjMesh::parse_obj("BLAST-AIRLOCK", &s).expect("valid BLAST-AIRLOCK .OBJ")
}

fn build_switch_pylon_obj() -> ObjMesh {
    // Blacksite-7 / Arcane Switch & Dossier Console Pylon
    let mut s = String::with_capacity(6144);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        (0.0, 0.0),
        0.0,
        0.95,
        0.55,
        0.40,
        6,
        PBR_ESCHER_LIMESTONE,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.12, 0.0),
        Vec3::new(0.46, 0.18, 0.34),
        PBR_TURYN_ARTIFACT_ALLOY,
        1.1,
    );
    push_obj_prism_y_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        (0.0, 0.0),
        1.32,
        1.88,
        0.26,
        0.04,
        6,
        PBR_SENTIENT_OCULAR,
    );
    ObjMesh::parse_obj("RUNE-SWITCH-PYLON", &s).expect("valid RUNE-SWITCH-PYLON .OBJ")
}

fn build_secret_bulkhead_obj() -> ObjMesh {
    // Cracked Spalled-Rebar Concrete Bulkhead leaking Layer-11 Emerald CSG Reality-Bleed seams!
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.75, 0.0),
        Vec3::new(1.92, 1.75, 0.32),
        PBR_REBAR_SPALL,
        0.55,
    );
    // Glowing emerald/violet Reality-Bleed fracture cross-seams signaling destructibility!
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.75, 0.0),
        Vec3::new(1.55, 0.14, 0.36),
        PBR_CSG_REALITY_BLEED,
        0.95,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-0.25, 1.75, 0.0),
        Vec3::new(0.14, 1.42, 0.36),
        PBR_CSG_REALITY_BLEED,
        0.95,
    );
    ObjMesh::parse_obj("SECRET-BULKHEAD", &s).expect("valid SECRET-BULKHEAD .OBJ")
}

fn build_escher_grav_obj() -> ObjMesh {
    // M.C. Escher Stepped Obsidian Gravity-Inversion Plinth
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.10, 0.0),
        Vec3::new(1.75, 0.10, 1.75),
        PBR_STAIR_OBSIDIAN,
        0.65,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.24, 0.45),
        Vec3::new(1.25, 0.08, 0.42),
        PBR_LEY_BASALT,
        0.85,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.40, 1.05),
        Vec3::new(0.85, 0.10, 0.35),
        PBR_STAIR_OBSIDIAN,
        0.85,
    );
    ObjMesh::parse_obj("ESCHER-GRAV-STAIR", &s).expect("valid ESCHER-GRAV-STAIR .OBJ")
}

fn build_portal_arch_obj() -> ObjMesh {
    // Sculpted Non-Euclidean Escher Limestone + Astral Bronze Portal Archway
    // Inner open aperture spans x in [-1.34, +1.34], y in [0.0, 3.94] so rays & Turyn pass cleanly!
    let mut s = String::with_capacity(10_240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-1.68, 2.05, 0.0),
        Vec3::new(0.32, 2.05, 0.38),
        PBR_ESCHER_LIMESTONE,
        0.55,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(1.68, 2.05, 0.0),
        Vec3::new(0.32, 2.05, 0.38),
        PBR_ESCHER_LIMESTONE,
        0.55,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-1.35, 2.02, 0.0),
        Vec3::new(0.05, 1.92, 0.24),
        PBR_SINGULARITY_HORIZON,
        0.95,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(1.35, 2.02, 0.0),
        Vec3::new(0.05, 1.92, 0.24),
        PBR_SINGULARITY_HORIZON,
        0.95,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 4.24, 0.0),
        Vec3::new(2.12, 0.28, 0.44),
        PBR_ESCHER_LIMESTONE,
        0.55,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 4.62, 0.0),
        Vec3::new(0.62, 0.16, 0.50),
        PBR_TURYN_ARTIFACT_ALLOY,
        0.95,
    );
    ObjMesh::parse_obj("ESCHER-PORTAL-ARCH", &s).expect("valid ESCHER-PORTAL-ARCH .OBJ")
}

fn build_monorail_convoy_car_obj() -> ObjMesh {
    // Sculpted Art-Deco Navier Hydro-Metropolis Magnetic Monorail Convoy Carriage:
    // Flat walkable 4.6m x 9.2m Geodesic Titan Steel roof deck at `y = 0.44m`, Chrono-Crystal
    // mag-lev coils underneath (`y = -0.36..0.0m`), and Astral Bronze prow cowlings!
    let mut s = String::with_capacity(10_240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Main flat walkable passenger/cargo roof deck (`x in [-2.30, +2.30], y in [0.04, 0.44], z in [-4.60, +4.60]`)
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.24, 0.0),
        Vec3::new(2.30, 0.20, 4.60),
        PBR_TITAN_GEODESIC_STEEL,
        0.52,
    );
    // Hazard-chevron side rub-rails
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-2.34, 0.22, 0.0),
        Vec3::new(0.06, 0.16, 4.40),
        PBR_HAZARD_STEEL,
        0.65,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(2.34, 0.22, 0.0),
        Vec3::new(0.06, 0.16, 4.40),
        PBR_HAZARD_STEEL,
        0.65,
    );
    //Glowing Chrono-Crystal Mag-Lev Bogie Skids underneath (`y < 0.04` so roof stays 100% flat!)
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, -0.14, -2.85),
        Vec3::new(1.75, 0.18, 1.15),
        PBR_CHRONO_CRYSTAL,
        0.92,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, -0.14, 2.85),
        Vec3::new(1.75, 0.18, 1.15),
        PBR_CHRONO_CRYSTAL,
        0.92,
    );
    // Fore & aft Turyn Artifact Alloy aerodynamic prow cowlings (`y <= 0.43m` flush with roof!)
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.20, 4.82),
        Vec3::new(1.85, 0.18, 0.24),
        PBR_TURYN_ARTIFACT_ALLOY,
        0.85,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.20, -4.82),
        Vec3::new(1.85, 0.18, 0.24),
        PBR_TURYN_ARTIFACT_ALLOY,
        0.85,
    );
    ObjMesh::parse_obj("MONORAIL-CONVOY-CAR", &s).expect("valid MONORAIL-CONVOY-CAR .OBJ")
}

#[inline]
pub fn compass_octant_xz(dx: f32, dz: f32) -> &'static str {
    let ang = dx.atan2(dz); // 0 = +Z (North), +PI/2 = +X (East)
    let oct = ((ang / std::f32::consts::TAU + 1.0).rem_euclid(1.0) * 8.0 + 0.5).floor() as usize & 7;
    match oct {
        0 => "N",
        1 => "NE",
        2 => "E",
        3 => "SE",
        4 => "S",
        5 => "SW",
        6 => "W",
        _ => "NW",
    }
}
