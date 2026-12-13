// =============================================================================
// editor_omlvl.rs - Phase 4 In-Window `Tab` / Xbox `View` 3D Forge Level Editor,
// 3D RGB Axis Transform Gizmos, Holographic CSG & .OBJ Ghost Previews, 64-Step
// Undo/Redo Stack, Play-In-Editor (PIE) Snapshot, & `.omlvl` Save/Load/Hot-Reload
// Zero External Crates | Zero HTTP Ports | 100% Mouse/KB & Xbox Controller Ready
// =============================================================================

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::audio_winmm::{SfxEvent, SfxKind};
use crate::combat_ecs_ai::{ArenaPickup, CombatArenaState, EnemyAgent, EnemyKind};
use crate::math3d::{camera_basis_from_yaw_pitch, Ray3, Vec3};
use crate::obj_mesh_bvh::{MeshInstance, MeshWorld};
use crate::physics_boomer::{hybrid_raycast, BoomerMoveConfig, PlayerState};
use crate::sdf_csg_world::{ArenaBiome, CsgBrush, CsgEditOp, SdfCsgWorld, MAX_CSG_BRUSHES};
use crate::win32_window::EditorInputEvents;
use crate::world_interactives::{
    BlastAirlockDoor, BreakableBulkhead, DoorLockMode, EscherGravityVolume, EscherPortalArch,
    GravityAxis, InteractiveWorldState, MovingKinematicPlatform, PlatformTrajectoryKind,
    PortalLinkKind, SavedBulkhead, SavedDoor, SavedGravityVol, SavedInteractives,
    SavedMovingPlatform, SavedPortalArch, SavedTrigger, TriggerKind, WorldTrigger,
};

pub const MAX_UNDO_STEPS: usize = 64;
pub const PERSISTENT_PICKUP_TTL: f32 = 9999.0;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EditorTool {
    CsgSculpt = 0,
    ObjProp = 1,
    EnemySpawner = 2,
    PickupAndSpawn = 3,
    GizmoInspector = 4,
    WorldInteractive = 5,
}

impl EditorTool {
    pub fn from_index(idx: usize) -> Self {
        match idx % 6 {
            0 => Self::CsgSculpt,
            1 => Self::ObjProp,
            2 => Self::EnemySpawner,
            3 => Self::PickupAndSpawn,
            4 => Self::GizmoInspector,
            _ => Self::WorldInteractive,
        }
    }

    pub fn cycle(self, delta: i32) -> Self {
        let next = (self as i32 + delta).rem_euclid(6) as usize;
        Self::from_index(next)
    }

    pub fn index_1based(self) -> usize {
        (self as usize) + 1
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WorldSubTool {
    AirlockDoor = 0,
    TriggerAndDossier = 1,
    SecretBulkhead = 2,
    EscherGravityVol = 3,
    EscherPortalArch = 4,
    ModularPrefab = 5,
}

impl WorldSubTool {
    pub fn cycle(self, delta: isize) -> Self {
        match ((self as isize) + delta).rem_euclid(6) {
            0 => Self::AirlockDoor,
            1 => Self::TriggerAndDossier,
            2 => Self::SecretBulkhead,
            3 => Self::EscherGravityVol,
            4 => Self::EscherPortalArch,
            _ => Self::ModularPrefab,
        }
    }
}

/// Milestone v2.9.0 Modular `.omlvl` Sub-Scene Prefabs (`levels/prefabs/*.omlvl`)!
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PrefabKind {
    SniperBastion = 0,
    LinkedPortalGate = 1,
    MonorailStation = 2,
    CapacitorDomino = 3,
}

impl PrefabKind {
    pub const ALL: [Self; 4] = [
        Self::SniperBastion,
        Self::LinkedPortalGate,
        Self::MonorailStation,
        Self::CapacitorDomino,
    ];

    pub fn cycle(self) -> Self {
        match self {
            Self::SniperBastion => Self::LinkedPortalGate,
            Self::LinkedPortalGate => Self::MonorailStation,
            Self::MonorailStation => Self::CapacitorDomino,
            Self::CapacitorDomino => Self::SniperBastion,
        }
    }

    pub const fn short_tag(self) -> &'static str {
        match self {
            Self::SniperBastion => "BASTION",
            Self::LinkedPortalGate => "PORTAL",
            Self::MonorailStation => "MONORAIL",
            Self::CapacitorDomino => "DOMINO",
        }
    }

    pub const fn filename(self) -> &'static str {
        match self {
            Self::SniperBastion => "sniper_bastion.omlvl",
            Self::LinkedPortalGate => "linked_portal_gate.omlvl",
            Self::MonorailStation => "monorail_station.omlvl",
            Self::CapacitorDomino => "capacitor_domino.omlvl",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GizmoTarget {
    ObjProp(usize),
    CsgBrush(usize),
    Enemy(usize),
    Door(usize),
    Trigger(usize),
    Bulkhead(usize),
    GravVol(usize),
    Portal(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedObjProp {
    pub template_name: String,
    pub fallback_idx: usize,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub tint_hue: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedEnemySpawn {
    pub kind: EnemyKind,
    pub pos: Vec3,
    pub yaw: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct SavedPickupSpawn {
    pub pos: Vec3,
    pub hp_bonus: f32,
}

/// Deterministic, Git-friendly `.omlvl` v1 Level Document capturing CSG brushes,
/// `.OBJ` props, Enemy AI encounters, Overcharge Crystals, and Custom Spawn.
#[derive(Clone, Debug)]
pub struct LevelDocument {
    pub title: String,
    pub biome: ArenaBiome,
    pub spawn_pos: Vec3,
    pub spawn_yaw: f32,
    pub grid_snap: f32,
    pub brushes: Vec<CsgBrush>,
    pub props: Vec<SavedObjProp>,
    pub enemies: Vec<SavedEnemySpawn>,
    pub pickups: Vec<SavedPickupSpawn>,
    pub interactives: SavedInteractives,
}

impl LevelDocument {
    pub fn capture_from_world(
        title: &str,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        grid_snap: f32,
    ) -> Self {
        Self::capture_from_world_with_interactives(title, world, meshes, combat, None, grid_snap)
    }

    pub fn capture_from_world_with_interactives(
        title: &str,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        inter: Option<&InteractiveWorldState>,
        grid_snap: f32,
    ) -> Self {
        let (spawn_pos, spawn_yaw) = combat
            .custom_spawn
            .unwrap_or_else(|| world.biome.spawn_point());
        let mut props = Vec::with_capacity(meshes.instances.len());
        for inst in &meshes.instances {
            let tname = meshes
                .templates
                .get(inst.mesh_idx)
                .map(|m| sanitize_token(&m.name))
                .unwrap_or_else(|| "SENTINEL-MECH".to_string());
            props.push(SavedObjProp {
                template_name: tname,
                fallback_idx: inst.mesh_idx,
                pos: inst.pos,
                yaw: inst.yaw,
                scale: inst.scale,
                tint_hue: inst.tint_hue,
            });
        }
        let enemies = combat
            .enemies
            .iter()
            .map(|e| SavedEnemySpawn {
                kind: e.kind,
                pos: e.pos,
                yaw: e.yaw,
            })
            .collect();
        let pickups = combat
            .pickups
            .iter()
            .map(|p| SavedPickupSpawn {
                pos: p.pos,
                hp_bonus: p.hp_bonus,
            })
            .collect();
        Self {
            title: title.to_string(),
            biome: world.biome,
            spawn_pos,
            spawn_yaw,
            grid_snap,
            brushes: world.brushes.clone(),
            props,
            enemies,
            pickups,
            interactives: inter.map(|iw| iw.to_saved()).unwrap_or_default(),
        }
    }

    pub fn apply_to_world(
        &self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        player: &mut PlayerState,
        move_player_to_spawn: bool,
    ) {
        self.apply_to_world_with_interactives(
            world,
            meshes,
            combat,
            None,
            player,
            move_player_to_spawn,
        );
    }

    pub fn apply_to_world_with_interactives(
        &self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: Option<&mut InteractiveWorldState>,
        player: &mut PlayerState,
        move_player_to_spawn: bool,
    ) {
        world.biome = self.biome;
        world.brushes.clear();
        for b in self.brushes.iter().take(MAX_CSG_BRUSHES) {
            world.brushes.push(*b);
        }
        world.write_cursor = world.brushes.len();
        world.recompute_csg_bounds();

        meshes.instances.clear();
        let user_cap = meshes.user_template_count.max(1).min(meshes.templates.len().max(1));
        for sp in &self.props {
            let resolved_idx = meshes
                .templates
                .iter()
                .take(user_cap)
                .position(|m| sanitize_token(&m.name).eq_ignore_ascii_case(&sp.template_name))
                .unwrap_or(sp.fallback_idx % user_cap);
            meshes.instances.push(MeshInstance::new(
                resolved_idx,
                sp.pos,
                sp.yaw,
                sp.scale,
                sp.tint_hue,
            ));
        }
        meshes.gpu_dirty = true;

        combat.custom_spawn = Some((self.spawn_pos, self.spawn_yaw));
        combat.projectiles.clear();
        combat.tracer_beams.clear();
        combat.enemies.clear();
        combat.wave = 1;
        combat.wave_intermission = 0.0;
        for (i, se) in self.enemies.iter().enumerate() {
            let hp = se.kind.max_hp();
            combat.enemies.push(EnemyAgent {
                kind: se.kind,
                pos: se.pos,
                vel: Vec3::ZERO,
                yaw: se.yaw,
                hp,
                max_hp: hp,
                fire_cooldown: 0.9 + (i as f32) * 0.25,
                phase_seed: (i as f32) * 1.4,
                hurt_flash: 0.0,
            });
        }

        combat.pickups.clear();
        for (i, pk) in self.pickups.iter().enumerate() {
            combat.pickups.push(ArenaPickup {
                pos: pk.pos,
                hp_bonus: pk.hp_bonus,
                spin_phase: (i as f32) * 0.9,
                ttl: PERSISTENT_PICKUP_TTL,
            });
        }

        let is_hub = self.title.to_ascii_lowercase().contains("panopticon");
        if let Some(iw) = inter {
            iw.load_from_saved(&self.interactives, is_hub, world, meshes);
        } else {
            meshes.interactive_colliders.clear();
            world.active_portals.clear();
            world.active_grav_zones.clear();
        }
        if is_hub && self.enemies.is_empty() {
            combat.wave_intermission = 0.0;
        }

        if move_player_to_spawn {
            combat.player_hp = 100.0;
            *player = PlayerState::spawn_at(self.spawn_pos, self.spawn_yaw);
        }
    }

    pub fn serialize_omlvl(&self) -> String {
        let mut out = String::with_capacity(2048);
        out.push_str("OMLVL 1\n");
        out.push_str("# Station 17 Project: Turyn v1.8.0 Hybrid .OBJ + 3D SDF/256-CSG Level File\n");
        out.push_str(&format!("title {}\n", sanitize_title(&self.title)));
        out.push_str(&format!("biome {}\n", biome_to_token(self.biome)));
        out.push_str(&format!(
            "spawn {:.4} {:.4} {:.4} {:.4}\n",
            self.spawn_pos.x, self.spawn_pos.y, self.spawn_pos.z, self.spawn_yaw
        ));
        out.push_str(&format!("grid_snap {:.2}\n", self.grid_snap));

        for b in &self.brushes {
            let kw = match b.op {
                CsgEditOp::SubtractSphere => "csg_sub",
                CsgEditOp::AddBox => "csg_box",
            };
            out.push_str(&format!(
                "{} {:.4} {:.4} {:.4} {:.4}\n",
                kw, b.center.x, b.center.y, b.center.z, b.radius_or_half
            ));
        }

        for p in &self.props {
            out.push_str(&format!(
                "obj {} {} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\n",
                sanitize_token(&p.template_name),
                p.fallback_idx,
                p.pos.x,
                p.pos.y,
                p.pos.z,
                p.yaw,
                p.scale,
                p.tint_hue
            ));
        }

        for e in &self.enemies {
            out.push_str(&format!(
                "enemy {} {:.4} {:.4} {:.4} {:.4}\n",
                enemy_to_token(e.kind),
                e.pos.x,
                e.pos.y,
                e.pos.z,
                e.yaw
            ));
        }

        for pk in &self.pickups {
            out.push_str(&format!(
                "pickup {:.4} {:.4} {:.4} {:.2}\n",
                pk.pos.x, pk.pos.y, pk.pos.z, pk.hp_bonus
            ));
        }

        for d in &self.interactives.doors {
            let (m_tok, arg) = d.lock.to_tokens();
            out.push_str(&format!(
                "door {} {} {:.4} {:.4} {:.4} {:.4} {:.4}\n",
                m_tok, arg, d.pos.x, d.pos.y, d.pos.z, d.yaw, d.scale
            ));
        }
        for t in &self.interactives.triggers {
            let (k_tok, arg) = t.kind.to_tokens();
            out.push_str(&format!(
                "trigger {} {} {:.4} {:.4} {:.4} {:.4} {:.4}\n",
                k_tok, arg, t.pos.x, t.pos.y, t.pos.z, t.yaw, t.radius
            ));
        }
        for b in &self.interactives.bulkheads {
            out.push_str(&format!(
                "bulkhead {:.4} {:.4} {:.4} {:.4} {:.4} {:.2}\n",
                b.pos.x, b.pos.y, b.pos.z, b.yaw, b.scale, b.hp
            ));
        }
        for g in &self.interactives.grav_vols {
            out.push_str(&format!(
                "grav_vol {} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\n",
                g.axis.to_token(),
                g.center.x,
                g.center.y,
                g.center.z,
                g.half_ext.x,
                g.half_ext.y,
                g.half_ext.z
            ));
        }
        for p in &self.interactives.portals {
            let (l_tok, arg) = p.link.to_tokens();
            out.push_str(&format!(
                "portal {} {} {} {:.4} {:.4} {:.4} {:.4}\n",
                l_tok,
                arg,
                p.up_axis.to_token(),
                p.pos.x,
                p.pos.y,
                p.pos.z,
                p.yaw
            ));
        }
        for mp in &self.interactives.platforms {
            out.push_str(&format!(
                "platform {} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4} {:.4}\n",
                mp.kind.to_token(),
                mp.anchor_a.x,
                mp.anchor_a.y,
                mp.anchor_a.z,
                mp.anchor_b.x,
                mp.anchor_b.y,
                mp.anchor_b.z,
                mp.speed,
                mp.phase_offset,
                mp.scale
            ));
        }
        out
    }

    pub fn parse_omlvl(text: &str) -> Result<Self, String> {
        let mut saw_header = false;
        let mut title = "Omega Custom Arena".to_string();
        let mut biome = ArenaBiome::CyberColosseum;
        let (mut spawn_pos, mut spawn_yaw) = biome.spawn_point();
        let mut custom_spawn_seen = false;
        let mut grid_snap = 0.0f32;
        let mut brushes = Vec::new();
        let mut props = Vec::new();
        let mut enemies = Vec::new();
        let mut pickups = Vec::new();
        let mut interactives = SavedInteractives::default();

        for (line_no, raw_line) in text.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let toks: Vec<&str> = line.split_whitespace().collect();
            if toks.is_empty() {
                continue;
            }
            match toks[0] {
                "OMLVL" => {
                    if !matches!(toks.get(1).copied(), Some("1") | Some("2")) {
                        return Err(format!("Line {}: unsupported OMLVL version", line_no + 1));
                    }
                    saw_header = true;
                }
                "title" => {
                    if toks.len() > 1 {
                        title = toks[1..].join(" ");
                    }
                }
                "biome" => {
                    if let Some(b_tok) = toks.get(1) {
                        biome = parse_biome_token(b_tok)?;
                        if !custom_spawn_seen {
                            let (sp, sy) = biome.spawn_point();
                            spawn_pos = sp;
                            spawn_yaw = sy;
                        }
                    }
                }
                "spawn" => {
                    if toks.len() < 5 {
                        return Err(format!("Line {}: spawn requires x y z yaw", line_no + 1));
                    }
                    spawn_pos = Vec3::new(
                        parse_f32(toks[1], line_no)?,
                        parse_f32(toks[2], line_no)?,
                        parse_f32(toks[3], line_no)?,
                    );
                    spawn_yaw = parse_f32(toks[4], line_no)?;
                    custom_spawn_seen = true;
                }
                "grid_snap" => {
                    if let Some(gs) = toks.get(1) {
                        grid_snap = parse_f32(gs, line_no)?.clamp(0.0, 4.0);
                    }
                }
                "csg_sub" | "csg_box" => {
                    if toks.len() < 5 {
                        return Err(format!("Line {}: {} requires x y z r", line_no + 1, toks[0]));
                    }
                    if brushes.len() < MAX_CSG_BRUSHES {
                        let op = if toks[0] == "csg_sub" {
                            CsgEditOp::SubtractSphere
                        } else {
                            CsgEditOp::AddBox
                        };
                        let r = parse_f32(toks[4], line_no)?;
                        let clamped = match op {
                            CsgEditOp::SubtractSphere => r.clamp(0.4, 5.0),
                            CsgEditOp::AddBox => r.clamp(0.4, 4.0),
                        };
                        brushes.push(CsgBrush {
                            center: Vec3::new(
                                parse_f32(toks[1], line_no)?,
                                parse_f32(toks[2], line_no)?,
                                parse_f32(toks[3], line_no)?,
                            ),
                            radius_or_half: clamped,
                            op,
                        });
                    }
                }
                "obj" => {
                    if toks.len() < 9 {
                        return Err(format!(
                            "Line {}: obj requires name idx x y z yaw scale hue",
                            line_no + 1
                        ));
                    }
                    let fallback_idx = toks[2].parse::<usize>().unwrap_or(0);
                    props.push(SavedObjProp {
                        template_name: toks[1].to_string(),
                        fallback_idx,
                        pos: Vec3::new(
                            parse_f32(toks[3], line_no)?,
                            parse_f32(toks[4], line_no)?,
                            parse_f32(toks[5], line_no)?,
                        ),
                        yaw: parse_f32(toks[6], line_no)?,
                        scale: parse_f32(toks[7], line_no)?.clamp(0.15, 5.0),
                        tint_hue: parse_f32(toks[8], line_no)?,
                    });
                }
                "enemy" => {
                    if toks.len() < 6 {
                        return Err(format!(
                            "Line {}: enemy requires kind x y z yaw",
                            line_no + 1
                        ));
                    }
                    enemies.push(SavedEnemySpawn {
                        kind: parse_enemy_token(toks[1])?,
                        pos: Vec3::new(
                            parse_f32(toks[2], line_no)?,
                            parse_f32(toks[3], line_no)?,
                            parse_f32(toks[4], line_no)?,
                        ),
                        yaw: parse_f32(toks[5], line_no)?,
                    });
                }
                "pickup" => {
                    if toks.len() < 5 {
                        return Err(format!("Line {}: pickup requires x y z hp", line_no + 1));
                    }
                    pickups.push(SavedPickupSpawn {
                        pos: Vec3::new(
                            parse_f32(toks[1], line_no)?,
                            parse_f32(toks[2], line_no)?,
                            parse_f32(toks[3], line_no)?,
                        ),
                        hp_bonus: parse_f32(toks[4], line_no)?.clamp(5.0, 150.0),
                    });
                }
                "door" => {
                    if toks.len() < 8 {
                        return Err(format!("Line {}: door requires mode arg x y z yaw scale", line_no + 1));
                    }
                    let arg = toks[2].parse::<u8>().unwrap_or(1);
                    interactives.doors.push(SavedDoor {
                        lock: DoorLockMode::from_tokens(toks[1], arg),
                        pos: Vec3::new(
                            parse_f32(toks[3], line_no)?,
                            parse_f32(toks[4], line_no)?,
                            parse_f32(toks[5], line_no)?,
                        ),
                        yaw: parse_f32(toks[6], line_no)?,
                        scale: parse_f32(toks[7], line_no)?.clamp(0.4, 3.0),
                    });
                }
                "trigger" => {
                    if toks.len() < 8 {
                        return Err(format!("Line {}: trigger requires kind arg x y z yaw rad", line_no + 1));
                    }
                    let arg = toks[2].parse::<u8>().unwrap_or(1);
                    interactives.triggers.push(SavedTrigger {
                        kind: TriggerKind::from_tokens(toks[1], arg),
                        pos: Vec3::new(
                            parse_f32(toks[3], line_no)?,
                            parse_f32(toks[4], line_no)?,
                            parse_f32(toks[5], line_no)?,
                        ),
                        yaw: parse_f32(toks[6], line_no)?,
                        radius: parse_f32(toks[7], line_no)?.clamp(1.2, 12.0),
                    });
                }
                "bulkhead" => {
                    if toks.len() < 7 {
                        return Err(format!("Line {}: bulkhead requires x y z yaw scale hp", line_no + 1));
                    }
                    interactives.bulkheads.push(SavedBulkhead {
                        pos: Vec3::new(
                            parse_f32(toks[1], line_no)?,
                            parse_f32(toks[2], line_no)?,
                            parse_f32(toks[3], line_no)?,
                        ),
                        yaw: parse_f32(toks[4], line_no)?,
                        scale: parse_f32(toks[5], line_no)?.clamp(0.4, 3.0),
                        hp: parse_f32(toks[6], line_no)?.clamp(20.0, 500.0),
                    });
                }
                "grav_vol" => {
                    if toks.len() < 8 {
                        return Err(format!("Line {}: grav_vol requires axis cx cy cz hx hy hz", line_no + 1));
                    }
                    interactives.grav_vols.push(SavedGravityVol {
                        axis: GravityAxis::from_token(toks[1]),
                        center: Vec3::new(
                            parse_f32(toks[2], line_no)?,
                            parse_f32(toks[3], line_no)?,
                            parse_f32(toks[4], line_no)?,
                        ),
                        half_ext: Vec3::new(
                            parse_f32(toks[5], line_no)?.max(0.8),
                            parse_f32(toks[6], line_no)?.max(0.8),
                            parse_f32(toks[7], line_no)?.max(0.8),
                        ),
                    });
                }
                "portal" => {
                    if toks.len() < 8 {
                        return Err(format!("Line {}: portal requires mode arg up_axis x y z yaw", line_no + 1));
                    }
                    let arg = toks[2].parse::<u8>().unwrap_or(1);
                    interactives.portals.push(SavedPortalArch {
                        link: PortalLinkKind::from_tokens(toks[1], arg),
                        up_axis: GravityAxis::from_token(toks[3]),
                        pos: Vec3::new(
                            parse_f32(toks[4], line_no)?,
                            parse_f32(toks[5], line_no)?,
                            parse_f32(toks[6], line_no)?,
                        ),
                        yaw: parse_f32(toks[7], line_no)?,
                    });
                }
                "platform" => {
                    if toks.len() < 11 {
                        return Err(format!(
                            "Line {}: platform requires kind ax ay az bx by bz speed phase scale",
                            line_no + 1
                        ));
                    }
                    interactives.platforms.push(SavedMovingPlatform {
                        kind: PlatformTrajectoryKind::from_token(toks[1]),
                        anchor_a: Vec3::new(
                            parse_f32(toks[2], line_no)?,
                            parse_f32(toks[3], line_no)?,
                            parse_f32(toks[4], line_no)?,
                        ),
                        anchor_b: Vec3::new(
                            parse_f32(toks[5], line_no)?,
                            parse_f32(toks[6], line_no)?,
                            parse_f32(toks[7], line_no)?,
                        ),
                        speed: parse_f32(toks[8], line_no)?.clamp(1.0, 32.0),
                        phase_offset: parse_f32(toks[9], line_no)?,
                        scale: parse_f32(toks[10], line_no)?.clamp(0.4, 3.0),
                    });
                }
                other => {
                    return Err(format!("Line {}: unknown .omlvl directive '{}'", line_no + 1, other));
                }
            }
        }

        if !saw_header {
            return Err("Missing 'OMLVL 1' header in .omlvl file".to_string());
        }

        Ok(Self {
            title,
            biome,
            spawn_pos,
            spawn_yaw,
            grid_snap,
            brushes,
            props,
            enemies,
            pickups,
            interactives,
        })
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        fs::write(path, self.serialize_omlvl()).map_err(|e| e.to_string())
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let txt = fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::parse_omlvl(&txt)
    }
}

/// Curated built-in `.omlvl` level seeded to `levels/slot_1.omlvl` on first boot!
pub fn build_default_citadel_gauntlet_omlvl(meshes: &MeshWorld) -> LevelDocument {
    let mech_name = meshes
        .templates
        .first()
        .map(|m| sanitize_token(&m.name))
        .unwrap_or_else(|| "SENTINEL-MECH".to_string());
    let crate_name = meshes
        .templates
        .get(1)
        .map(|m| sanitize_token(&m.name))
        .unwrap_or_else(|| "HEX-CRATE".to_string());
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| sanitize_token(&m.name))
        .unwrap_or_else(|| "BOOSTER-ARCH".to_string());

    LevelDocument {
        title: "Omega Citadel Gauntlet".to_string(),
        biome: ArenaBiome::CyberColosseum,
        spawn_pos: Vec3::new(0.0, 2.2, -21.0),
        spawn_yaw: 0.0,
        grid_snap: 0.5,
        brushes: vec![
            // Twin blown-open sniper windows through the flank pillars + stepped holo-bridge!
            CsgBrush {
                center: Vec3::new(9.2, 3.6, -11.0),
                radius_or_half: 2.35,
                op: CsgEditOp::SubtractSphere,
            },
            CsgBrush {
                center: Vec3::new(-9.2, 3.6, -11.0),
                radius_or_half: 2.35,
                op: CsgEditOp::SubtractSphere,
            },
            CsgBrush {
                center: Vec3::new(0.0, 1.1, -15.0),
                radius_or_half: 1.15,
                op: CsgEditOp::AddBox,
            },
            CsgBrush {
                center: Vec3::new(0.0, 2.5, -8.5),
                radius_or_half: 1.25,
                op: CsgEditOp::AddBox,
            },
        ],
        props: vec![
            SavedObjProp {
                template_name: arch_name.clone(),
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, -11.5),
                yaw: 0.0,
                scale: 1.15,
                tint_hue: 0.55,
            },
            SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, 4.5),
                yaw: 0.0,
                scale: 1.20,
                tint_hue: 0.12,
            },
            SavedObjProp {
                template_name: mech_name.clone(),
                fallback_idx: 0,
                pos: Vec3::new(-6.5, 0.0, -7.5),
                yaw: 0.35,
                scale: 1.15,
                tint_hue: 0.0,
            },
            SavedObjProp {
                template_name: mech_name,
                fallback_idx: 0,
                pos: Vec3::new(6.5, 0.0, -7.5),
                yaw: -0.35,
                scale: 1.15,
                tint_hue: 0.28,
            },
            SavedObjProp {
                template_name: crate_name.clone(),
                fallback_idx: 1,
                pos: Vec3::new(-4.5, 0.0, -14.0),
                yaw: 0.4,
                scale: 1.0,
                tint_hue: 0.18,
            },
            SavedObjProp {
                template_name: crate_name,
                fallback_idx: 1,
                pos: Vec3::new(4.5, 0.0, -14.0),
                yaw: -0.4,
                scale: 1.0,
                tint_hue: 0.72,
            },
        ],
        enemies: vec![
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-7.5, 5.5, -4.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(7.5, 5.5, -4.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-4.0, 0.5, 2.5),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(5.5, 0.5, 6.0),
                yaw: std::f32::consts::PI,
            },
            SavedEnemySpawn {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(0.0, 3.0, 12.0),
                yaw: std::f32::consts::PI,
            },
        ],
        pickups: vec![
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 2.4, -15.0),
                hp_bonus: 35.0,
            },
            SavedPickupSpawn {
                pos: Vec3::new(0.0, 3.9, -8.5),
                hp_bonus: 50.0,
            },
        ],
        interactives: SavedInteractives {
            doors: vec![SavedDoor {
                pos: Vec3::new(0.0, 0.0, 4.5),
                yaw: 0.0,
                scale: 1.0,
                lock: DoorLockMode::SwitchChannel(1),
            }],
            triggers: vec![
                SavedTrigger {
                    pos: Vec3::new(-5.4, 0.0, -11.5),
                    yaw: 0.4,
                    radius: 2.3,
                    kind: TriggerKind::SwitchChannel(1),
                },
                SavedTrigger {
                    pos: Vec3::new(4.8, 0.0, -18.5),
                    yaw: -0.35,
                    radius: 2.5,
                    kind: TriggerKind::DossierTerminal(2),
                },
            ],
            bulkheads: vec![SavedBulkhead {
                pos: Vec3::new(9.2, 0.0, -11.0),
                yaw: 0.0,
                scale: 0.95,
                hp: 105.0,
            }],
            grav_vols: vec![SavedGravityVol {
                center: Vec3::new(29.5, 5.0, -4.0),
                half_ext: Vec3::new(4.8, 5.2, 10.5),
                axis: GravityAxis::NegX,
            }],
            portals: vec![
                SavedPortalArch {
                    pos: Vec3::new(-12.5, 0.0, -16.5),
                    yaw: 0.25,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
                SavedPortalArch {
                    pos: Vec3::new(12.5, 4.4, 12.5),
                    yaw: std::f32::consts::PI - 0.25,
                    up_axis: GravityAxis::PosY,
                    link: PortalLinkKind::PairedPortal(1),
                },
            ],
            platforms: Vec::new(),
        },
    }
}

/// Builds one of the 4 built-in modular `.omlvl` Sub-Scene Prefabs in local prefab coordinates (`origin = (0,0,0)`).
pub fn build_builtin_prefab_omlvl(kind: PrefabKind, meshes: &MeshWorld) -> LevelDocument {
    let crate_name = meshes
        .templates
        .get(1)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "HEX-CRATE.OBJ".to_string());
    let arch_name = meshes
        .templates
        .get(2)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "ARCH-GATE.OBJ".to_string());

    match kind {
        PrefabKind::SniperBastion => LevelDocument {
            title: "Prefab: Elevated Escher Sniper Bastion".to_string(),
            biome: ArenaBiome::NavierFallsCity,
            spawn_pos: Vec3::ZERO,
            spawn_yaw: 0.0,
            grid_snap: 0.5,
            brushes: vec![
                CsgBrush {
                    center: Vec3::new(0.0, 1.15, 0.0),
                    radius_or_half: 1.55,
                    op: CsgEditOp::AddBox,
                },
                CsgBrush {
                    center: Vec3::new(0.0, 2.45, 1.25),
                    radius_or_half: 0.92,
                    op: CsgEditOp::SubtractSphere,
                },
            ],
            props: vec![
                SavedObjProp {
                    template_name: crate_name.clone(),
                    fallback_idx: 1,
                    pos: Vec3::new(-1.25, 2.70, 0.45),
                    yaw: 0.25,
                    scale: 0.95,
                    tint_hue: 0.22,
                },
                SavedObjProp {
                    template_name: crate_name,
                    fallback_idx: 1,
                    pos: Vec3::new(1.25, 2.70, 0.45),
                    yaw: -0.25,
                    scale: 0.95,
                    tint_hue: 0.64,
                },
            ],
            enemies: vec![SavedEnemySpawn {
                kind: EnemyKind::ArtilleryTurret,
                pos: Vec3::new(0.0, 2.85, -0.35),
                yaw: 0.0,
            }],
            pickups: vec![SavedPickupSpawn {
                pos: Vec3::new(0.0, 3.35, -1.10),
                hp_bonus: 40.0,
            }],
            interactives: SavedInteractives::default(),
        },
        PrefabKind::LinkedPortalGate => LevelDocument {
            title: "Prefab: Linked Non-Euclidean Flanking Portal Gate".to_string(),
            biome: ArenaBiome::NavierFallsCity,
            spawn_pos: Vec3::ZERO,
            spawn_yaw: 0.0,
            grid_snap: 0.5,
            brushes: vec![CsgBrush {
                center: Vec3::new(0.0, 4.2, 13.5),
                radius_or_half: 1.65,
                op: CsgEditOp::AddBox,
            }],
            props: vec![SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, 0.0),
                yaw: 0.0,
                scale: 1.08,
                tint_hue: 0.58,
            }],
            enemies: Vec::new(),
            pickups: vec![SavedPickupSpawn {
                pos: Vec3::new(0.0, 6.25, 13.5),
                hp_bonus: 50.0,
            }],
            interactives: SavedInteractives {
                portals: vec![
                    SavedPortalArch {
                        pos: Vec3::new(0.0, 0.0, 0.0),
                        yaw: 0.0,
                        up_axis: GravityAxis::PosY,
                        link: PortalLinkKind::PairedPortal(1),
                    },
                    SavedPortalArch {
                        pos: Vec3::new(0.0, 5.85, 13.5),
                        yaw: std::f32::consts::PI,
                        up_axis: GravityAxis::PosY,
                        link: PortalLinkKind::PairedPortal(1),
                    },
                ],
                ..Default::default()
            },
        },
        PrefabKind::MonorailStation => LevelDocument {
            title: "Prefab: Navier Elevated Monorail Boarding Station & Convoy".to_string(),
            biome: ArenaBiome::NavierFallsCity,
            spawn_pos: Vec3::ZERO,
            spawn_yaw: 0.0,
            grid_snap: 0.5,
            brushes: vec![CsgBrush {
                center: Vec3::new(-3.8, 0.85, 0.0),
                radius_or_half: 1.35,
                op: CsgEditOp::AddBox,
            }],
            props: vec![SavedObjProp {
                template_name: arch_name,
                fallback_idx: 2,
                pos: Vec3::new(0.0, 0.0, -2.2),
                yaw: 0.0,
                scale: 1.15,
                tint_hue: 0.44,
            }],
            enemies: Vec::new(),
            pickups: vec![SavedPickupSpawn {
                pos: Vec3::new(-3.8, 2.65, 0.0),
                hp_bonus: 45.0,
            }],
            interactives: SavedInteractives {
                platforms: vec![SavedMovingPlatform {
                    kind: PlatformTrajectoryKind::LinearShuttle,
                    anchor_a: Vec3::new(0.0, 1.45, 0.0),
                    anchor_b: Vec3::new(0.0, 1.45, 24.0),
                    speed: 19.5,
                    phase_offset: 0.0,
                    scale: 1.0,
                }],
                ..Default::default()
            },
        },
        PrefabKind::CapacitorDomino => LevelDocument {
            title: "Prefab: Breaching Bulkhead & Switch Domino Cluster".to_string(),
            biome: ArenaBiome::NavierFallsCity,
            spawn_pos: Vec3::ZERO,
            spawn_yaw: 0.0,
            grid_snap: 0.5,
            brushes: Vec::new(),
            props: vec![
                SavedObjProp {
                    template_name: crate_name.clone(),
                    fallback_idx: 1,
                    pos: Vec3::new(-1.85, 0.0, 1.15),
                    yaw: 0.35,
                    scale: 1.0,
                    tint_hue: 0.16,
                },
                SavedObjProp {
                    template_name: crate_name,
                    fallback_idx: 1,
                    pos: Vec3::new(1.85, 0.0, 1.15),
                    yaw: -0.35,
                    scale: 1.0,
                    tint_hue: 0.78,
                },
            ],
            enemies: vec![SavedEnemySpawn {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(0.0, 0.35, 2.85),
                yaw: std::f32::consts::PI,
            }],
            pickups: Vec::new(),
            interactives: SavedInteractives {
                bulkheads: vec![SavedBulkhead {
                    pos: Vec3::new(0.0, 0.0, 0.0),
                    yaw: 0.0,
                    scale: 1.0,
                    hp: 110.0,
                }],
                triggers: vec![SavedTrigger {
                    pos: Vec3::new(-2.4, 0.0, -1.2),
                    yaw: 0.25,
                    radius: 2.4,
                    kind: TriggerKind::SwitchChannel(1),
                }],
                ..Default::default()
            },
        },
    }
}

/// GPU uniform overlay descriptor consumed by `GpuGameUniforms::build_with_combat`.
#[derive(Clone, Debug)]
pub struct EditorGpuOverlay {
    pub active: bool,
    /// `0` = RGB Axis Triad Only, `1` = Subtract Sphere Wireframe + Triad,
    /// `2` = Add Box Wireframe Cage + Triad, `3` = Highlighted Selection Cage + Triad.
    pub ghost_kind: u32,
    pub gizmo_pos: Vec3,
    pub gizmo_radius: f32,
    pub gizmo_yaw: f32,
    pub grid_snap: f32,
    pub spawn_pos: Vec3,
    pub spawn_yaw: f32,
    pub top_hud_line: String,
    pub bot_hud_line: String,
}

impl Default for EditorGpuOverlay {
    fn default() -> Self {
        Self {
            active: false,
            ghost_kind: 0,
            gizmo_pos: Vec3::ZERO,
            gizmo_radius: 1.0,
            gizmo_yaw: 0.0,
            grid_snap: 0.0,
            spawn_pos: Vec3::ZERO,
            spawn_yaw: 0.0,
            top_hud_line: String::new(),
            bot_hud_line: String::new(),
        }
    }
}

pub struct WorldEditorState {
    pub active: bool,
    pub tool: EditorTool,
    pub csg_op: CsgEditOp,
    pub brush_radius: f32,
    pub prop_yaw_deg: f32,
    pub prop_scale: f32,
    pub enemy_kind: EnemyKind,
    pub grid_snap: f32,
    pub reach_dist: f32,
    pub cursor_pos: Vec3,
    pub hovered_target: Option<GizmoTarget>,
    drag_active: Option<(GizmoTarget, f32)>,
    drag_pre_snapshot: Option<LevelDocument>,
    pub active_slot: usize, // 0..4 -> slot_1.omlvl .. slot_4.omlvl
    pub levels_dir: PathBuf,
    pub watched_path: Option<PathBuf>,
    watched_mtime: Option<SystemTime>,
    hot_reload_accum: f32,
    pub pie_snapshot: Option<LevelDocument>,
    pub undo_stack: Vec<LevelDocument>,
    pub redo_stack: Vec<LevelDocument>,
    pub toast_msg: String,
    pub toast_timer: f32,
    pub world_subtool: WorldSubTool,
    pub door_lock_mode: DoorLockMode,
    pub trigger_kind: TriggerKind,
    pub grav_axis: GravityAxis,
    pub portal_link: PortalLinkKind,
    pub prefab_kind: PrefabKind,
}

impl WorldEditorState {
    pub fn new(levels_dir: PathBuf) -> Self {
        Self {
            active: false,
            tool: EditorTool::CsgSculpt,
            csg_op: CsgEditOp::SubtractSphere,
            brush_radius: 1.85,
            prop_yaw_deg: 0.0,
            prop_scale: 1.00,
            enemy_kind: EnemyKind::StrikerMech,
            grid_snap: 0.5,
            reach_dist: 12.0,
            cursor_pos: Vec3::new(0.0, 1.5, -10.0),
            hovered_target: None,
            drag_active: None,
            drag_pre_snapshot: None,
            active_slot: 0,
            levels_dir,
            watched_path: None,
            watched_mtime: None,
            hot_reload_accum: 0.0,
            pie_snapshot: None,
            undo_stack: Vec::with_capacity(MAX_UNDO_STEPS),
            redo_stack: Vec::with_capacity(MAX_UNDO_STEPS),
            toast_msg: String::new(),
            toast_timer: 0.0,
            world_subtool: WorldSubTool::AirlockDoor,
            door_lock_mode: DoorLockMode::SwitchChannel(1),
            trigger_kind: TriggerKind::SwitchChannel(1),
            grav_axis: GravityAxis::NegX,
            portal_link: PortalLinkKind::PairedPortal(1),
            prefab_kind: PrefabKind::SniperBastion,
        }
    }

    pub fn slot_path(&self, slot_idx: usize) -> PathBuf {
        self.levels_dir
            .join(format!("slot_{}.omlvl", (slot_idx % 4) + 1))
    }

    pub fn active_slot_path(&self) -> PathBuf {
        self.slot_path(self.active_slot)
    }

    pub fn prefabs_dir(&self) -> PathBuf {
        self.levels_dir.join("prefabs")
    }

    pub fn prefab_path(&self, kind: PrefabKind) -> PathBuf {
        self.prefabs_dir().join(kind.filename())
    }

    pub fn ensure_default_prefabs_on_disk(&self, meshes: &MeshWorld) {
        let pdir = self.prefabs_dir();
        let _ = fs::create_dir_all(&pdir);
        for kind in PrefabKind::ALL {
            let pp = pdir.join(kind.filename());
            if !pp.exists() {
                let doc = build_builtin_prefab_omlvl(kind, meshes);
                let _ = doc.save_to_file(&pp);
            }
        }
    }

    /// Stamps a modular `.omlvl` Sub-Scene Prefab at `origin` rotated by `yaw_rad` with 1-step atomic Undo!
    #[allow(clippy::too_many_arguments)]
    pub fn stamp_prefab_into_world(
        &mut self,
        kind: PrefabKind,
        origin: Vec3,
        yaw_rad: f32,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        mut inter: Option<&mut InteractiveWorldState>,
    ) -> usize {
        self.ensure_default_prefabs_on_disk(meshes);
        let prefab_doc = LevelDocument::load_from_file(&self.prefab_path(kind))
            .unwrap_or_else(|_| build_builtin_prefab_omlvl(kind, meshes));
        self.record_undo_snapshot_v13(world, meshes, combat, inter.as_deref());

        let (sy, cy) = yaw_rad.sin_cos();
        let xform_pt = |lp: Vec3| -> Vec3 {
            Vec3::new(
                origin.x + lp.x * cy + lp.z * sy,
                origin.y + lp.y,
                origin.z - lp.x * sy + lp.z * cy,
            )
        };
        let mut stamped = 0usize;

        for b in &prefab_doc.brushes {
            let wp = xform_pt(b.center);
            match b.op {
                CsgEditOp::SubtractSphere => world.push_subtract_sphere(wp, b.radius_or_half),
                CsgEditOp::AddBox => world.push_add_box(wp, b.radius_or_half),
            }
            stamped += 1;
        }

        for p in &prefab_doc.props {
            let tpl_idx = meshes
                .templates
                .iter()
                .position(|m| m.name.eq_ignore_ascii_case(&p.template_name))
                .unwrap_or_else(|| p.fallback_idx.min(meshes.templates.len().saturating_sub(1)));
            if meshes.instances.len() >= 96 {
                meshes.instances.remove(0);
            }
            meshes.instances.push(MeshInstance::new(
                tpl_idx,
                xform_pt(p.pos),
                p.yaw + yaw_rad,
                p.scale * self.prop_scale.clamp(0.5, 2.0),
                p.tint_hue,
            ));
            meshes.gpu_dirty = true;
            stamped += 1;
        }
        if !prefab_doc.props.is_empty() {
            meshes.rebuild_static_tlas();
        }

        for e in &prefab_doc.enemies {
            let hp = e.kind.max_hp();
            let idx_n = combat.enemies.len();
            combat.enemies.push(EnemyAgent {
                kind: e.kind,
                pos: xform_pt(e.pos),
                vel: Vec3::ZERO,
                yaw: e.yaw + yaw_rad,
                hp,
                max_hp: hp,
                fire_cooldown: 1.0 + (idx_n as f32) * 0.18,
                phase_seed: (idx_n as f32) * 1.3,
                hurt_flash: 0.0,
            });
            stamped += 1;
        }

        for pk in &prefab_doc.pickups {
            combat.pickups.push(ArenaPickup {
                pos: xform_pt(pk.pos),
                hp_bonus: pk.hp_bonus,
                spin_phase: (combat.pickups.len() as f32) * 0.7,
                ttl: PERSISTENT_PICKUP_TTL,
            });
            stamped += 1;
        }

        if let Some(iw) = inter.as_deref_mut() {
            let next_pair_id = iw
                .portals
                .iter()
                .filter_map(|ep| match ep.link {
                    PortalLinkKind::PairedPortal(id) => Some(id),
                    _ => None,
                })
                .max()
                .unwrap_or(0)
                .saturating_add(1)
                .min(8);

            for d in &prefab_doc.interactives.doors {
                iw.doors.push(BlastAirlockDoor {
                    pos: xform_pt(d.pos),
                    yaw: d.yaw + yaw_rad,
                    scale: d.scale,
                    lock: d.lock,
                    open_frac: 0.0,
                    unlocked: d.lock == DoorLockMode::ProximityAuto,
                });
                stamped += 1;
            }
            for t in &prefab_doc.interactives.triggers {
                iw.triggers.push(WorldTrigger {
                    pos: xform_pt(t.pos),
                    yaw: t.yaw + yaw_rad,
                    radius: t.radius,
                    kind: t.kind,
                    activated: false,
                });
                stamped += 1;
            }
            for bh in &prefab_doc.interactives.bulkheads {
                iw.bulkheads.push(BreakableBulkhead {
                    pos: xform_pt(bh.pos),
                    yaw: bh.yaw + yaw_rad,
                    scale: bh.scale,
                    hp: bh.hp,
                    max_hp: bh.hp,
                    shattered: false,
                });
                stamped += 1;
            }
            for gv in &prefab_doc.interactives.grav_vols {
                iw.grav_vols.push(EscherGravityVolume {
                    center: xform_pt(gv.center),
                    half_ext: gv.half_ext,
                    axis: gv.axis,
                });
                stamped += 1;
            }
            for pt in &prefab_doc.interactives.portals {
                let link = match pt.link {
                    PortalLinkKind::PairedPortal(_) => PortalLinkKind::PairedPortal(next_pair_id),
                    other => other,
                };
                iw.portals.push(EscherPortalArch {
                    pos: xform_pt(pt.pos),
                    yaw: pt.yaw + yaw_rad,
                    up_axis: pt.up_axis,
                    link,
                });
                stamped += 1;
            }
            for mp in &prefab_doc.interactives.platforms {
                let (aa, ab) = match mp.kind {
                    PlatformTrajectoryKind::LinearShuttle => (xform_pt(mp.anchor_a), xform_pt(mp.anchor_b)),
                    PlatformTrajectoryKind::OrbitalBridge => (xform_pt(mp.anchor_a), mp.anchor_b),
                };
                iw.platforms.push(MovingKinematicPlatform::from_saved(&SavedMovingPlatform {
                    kind: mp.kind,
                    anchor_a: aa,
                    anchor_b: ab,
                    speed: mp.speed,
                    phase_offset: mp.phase_offset,
                    scale: mp.scale,
                }));
                stamped += 1;
            }
            iw.sync_world_and_colliders(world, meshes);
        }
        stamped
    }

    pub fn ensure_default_slot1_on_disk(&self, meshes: &MeshWorld) {
        let _ = fs::create_dir_all(&self.levels_dir);
        self.ensure_default_prefabs_on_disk(meshes);
        let p1 = self.slot_path(0);
        if !p1.exists() {
            let doc = build_default_citadel_gauntlet_omlvl(meshes);
            let _ = doc.save_to_file(&p1);
        }
    }

    pub fn set_toast(&mut self, msg: impl Into<String>) {
        self.toast_msg = msg.into();
        self.toast_timer = 2.4;
    }

    pub fn toggle_mode_with_interactives(
        &mut self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &mut CombatArenaState,
        inter: &InteractiveWorldState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        self.active = !self.active;
        self.drag_active = None;
        self.drag_pre_snapshot = None;
        if self.active {
            player.vel = Vec3::ZERO;
            player.grapple_anchor = None;
            player.rail_beam = None;
            player.snap_gravity_instant(Vec3::UP);
            player.manual_grav_timer = 0.0;
            self.set_toast("FORGE EDITOR V1.4 ON");
        } else {
            self.pie_snapshot = Some(LevelDocument::capture_from_world_with_interactives(
                "PIE Live Snapshot",
                world,
                meshes,
                combat,
                Some(inter),
                self.grid_snap,
            ));
            player.vel = Vec3::ZERO;
            if !combat.enemies.is_empty() {
                combat.ai_enabled = true;
            }
            self.set_toast("PLAY MODE");
        }
        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
        self.active
    }

    pub fn save_active_slot_with_interactives(
        &mut self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        inter: &InteractiveWorldState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> Result<PathBuf, String> {
        let path = self.active_slot_path();
        let title = format!("Omega Slot {}", self.active_slot + 1);
        let doc = LevelDocument::capture_from_world_with_interactives(
            &title,
            world,
            meshes,
            combat,
            Some(inter),
            self.grid_snap,
        );
        doc.save_to_file(&path)?;
        self.watched_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        self.watched_path = Some(path.clone());
        self.pie_snapshot = Some(doc);
        self.set_toast(format!("SAVED SLOT_{}.OMLVL", self.active_slot + 1));
        sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
        Ok(path)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn load_path_with_interactives(
        &mut self,
        path: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        player: &mut PlayerState,
        move_player_to_spawn: bool,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> Result<(), String> {
        let doc = LevelDocument::load_from_file(path)?;
        self.grid_snap = doc.grid_snap;
        doc.apply_to_world_with_interactives(
            world,
            meshes,
            combat,
            Some(inter),
            player,
            move_player_to_spawn,
        );
        self.watched_mtime = fs::metadata(path).and_then(|m| m.modified()).ok();
        self.watched_path = Some(path.to_path_buf());
        self.pie_snapshot = Some(doc);
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("LEVEL.OMLVL")
            .to_ascii_uppercase();
        self.set_toast(format!("LOADED {}", fname));
        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
        Ok(())
    }

    pub fn poll_hot_reload_with_interactives(
        &mut self,
        dt: f32,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: &mut InteractiveWorldState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        self.toast_timer = (self.toast_timer - dt).max(0.0);
        self.hot_reload_accum += dt;
        if self.hot_reload_accum < 0.50 {
            return false;
        }
        self.hot_reload_accum = 0.0;
        let path = match self.watched_path {
            Some(ref p) => p.clone(),
            None => return false,
        };
        let new_mtime = match fs::metadata(&path).and_then(|m| m.modified()) {
            Ok(mt) => mt,
            Err(_) => return false,
        };
        if let Some(prev_mt) = self.watched_mtime {
            if new_mtime > prev_mt {
                self.watched_mtime = Some(new_mtime);
                if let Ok(doc) = LevelDocument::load_from_file(&path) {
                    doc.apply_to_world_with_interactives(
                        world,
                        meshes,
                        combat,
                        Some(inter),
                        player,
                        false,
                    );
                    self.pie_snapshot = Some(doc);
                    self.set_toast("HOT-RELOADED .OMLVL!");
                    sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                    return true;
                }
            }
        } else {
            self.watched_mtime = Some(new_mtime);
        }
        false
    }

    pub fn undo_with_interactives(
        &mut self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: Option<&mut InteractiveWorldState>,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if let Some(prev_doc) = self.undo_stack.pop() {
            let cur_doc = LevelDocument::capture_from_world_with_interactives(
                "RedoStep",
                world,
                meshes,
                combat,
                inter.as_deref(),
                self.grid_snap,
            );
            if self.redo_stack.len() >= MAX_UNDO_STEPS {
                self.redo_stack.remove(0);
            }
            self.redo_stack.push(cur_doc);
            prev_doc.apply_to_world_with_interactives(world, meshes, combat, inter, player, false);
            self.set_toast(format!("UNDO ({})", self.undo_stack.len()));
            sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
            true
        } else {
            self.set_toast("UNDO EMPTY");
            false
        }
    }

    pub fn redo_with_interactives(
        &mut self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        inter: Option<&mut InteractiveWorldState>,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if let Some(next_doc) = self.redo_stack.pop() {
            let cur_doc = LevelDocument::capture_from_world_with_interactives(
                "UndoStep",
                world,
                meshes,
                combat,
                inter.as_deref(),
                self.grid_snap,
            );
            if self.undo_stack.len() >= MAX_UNDO_STEPS {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(cur_doc);
            next_doc.apply_to_world_with_interactives(world, meshes, combat, inter, player, false);
            self.set_toast(format!("REDO ({})", self.redo_stack.len()));
            sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
            true
        } else {
            self.set_toast("REDO EMPTY");
            false
        }
    }

    fn record_undo_snapshot_v13(
        &mut self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        inter: Option<&InteractiveWorldState>,
    ) {
        let snap = LevelDocument::capture_from_world_with_interactives(
            "UndoStep",
            world,
            meshes,
            combat,
            inter,
            self.grid_snap,
        );
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    pub fn toggle_mode(
        &mut self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &mut CombatArenaState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        self.active = !self.active;
        self.drag_active = None;
        self.drag_pre_snapshot = None;
        if self.active {
            // Entering Tab 3D Forge Editor: clear grapple/velocity so camera hovers cleanly!
            player.vel = Vec3::ZERO;
            player.grapple_anchor = None;
            player.rail_beam = None;
            self.set_toast("FORGE EDITOR ON");
        } else {
            // Exiting Tab Editor into Play Mode: capture Play-In-Editor (PIE) snapshot so `R` resets cleanly!
            self.pie_snapshot = Some(LevelDocument::capture_from_world(
                "PIE Live Snapshot",
                world,
                meshes,
                combat,
                self.grid_snap,
            ));
            player.vel = Vec3::ZERO;
            // Ensure AI is enabled if user placed enemies in the level!
            if !combat.enemies.is_empty() {
                combat.ai_enabled = true;
            }
            self.set_toast("PLAY MODE");
        }
        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
        self.active
    }

    fn record_undo_snapshot(
        &mut self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
    ) {
        let snap = LevelDocument::capture_from_world(
            "UndoStep",
            world,
            meshes,
            combat,
            self.grid_snap,
        );
        if self.undo_stack.len() >= MAX_UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
    }

    pub fn undo(
        &mut self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if let Some(prev_doc) = self.undo_stack.pop() {
            let cur_doc = LevelDocument::capture_from_world(
                "RedoStep",
                world,
                meshes,
                combat,
                self.grid_snap,
            );
            if self.redo_stack.len() >= MAX_UNDO_STEPS {
                self.redo_stack.remove(0);
            }
            self.redo_stack.push(cur_doc);
            prev_doc.apply_to_world(world, meshes, combat, player, false);
            self.set_toast(format!("UNDO ({})", self.undo_stack.len()));
            sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
            true
        } else {
            self.set_toast("UNDO EMPTY");
            false
        }
    }

    pub fn redo(
        &mut self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if let Some(next_doc) = self.redo_stack.pop() {
            let cur_doc = LevelDocument::capture_from_world(
                "UndoStep",
                world,
                meshes,
                combat,
                self.grid_snap,
            );
            if self.undo_stack.len() >= MAX_UNDO_STEPS {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(cur_doc);
            next_doc.apply_to_world(world, meshes, combat, player, false);
            self.set_toast(format!("REDO ({})", self.redo_stack.len()));
            sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
            true
        } else {
            self.set_toast("REDO EMPTY");
            false
        }
    }

    pub fn save_active_slot(
        &mut self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> Result<PathBuf, String> {
        let path = self.active_slot_path();
        let title = format!("Omega Slot {}", self.active_slot + 1);
        let doc = LevelDocument::capture_from_world(&title, world, meshes, combat, self.grid_snap);
        doc.save_to_file(&path)?;
        self.watched_mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        self.watched_path = Some(path.clone());
        self.pie_snapshot = Some(doc);
        self.set_toast(format!("SAVED SLOT_{}.OMLVL", self.active_slot + 1));
        sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
        Ok(path)
    }

    pub fn load_path(
        &mut self,
        path: &Path,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        player: &mut PlayerState,
        move_player_to_spawn: bool,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> Result<(), String> {
        let doc = LevelDocument::load_from_file(path)?;
        self.grid_snap = doc.grid_snap;
        doc.apply_to_world(world, meshes, combat, player, move_player_to_spawn);
        self.watched_mtime = fs::metadata(path).and_then(|m| m.modified()).ok();
        self.watched_path = Some(path.to_path_buf());
        self.pie_snapshot = Some(doc);
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("LEVEL.OMLVL")
            .to_ascii_uppercase();
        self.set_toast(format!("LOADED {}", fname));
        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
        Ok(())
    }

    /// Checks every `0.5s` whether the watched `.omlvl` file on disk has been modified externally
    /// (e.g. edited in VS Code / Notepad / Antigravity IDE) and hot-reloads the 3D arena live!
    pub fn poll_hot_reload(
        &mut self,
        dt: f32,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        player: &mut PlayerState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        self.toast_timer = (self.toast_timer - dt).max(0.0);
        self.hot_reload_accum += dt;
        if self.hot_reload_accum < 0.50 {
            return false;
        }
        self.hot_reload_accum = 0.0;

        let path = match self.watched_path {
            Some(ref p) => p.clone(),
            None => return false,
        };
        let new_mtime = match fs::metadata(&path).and_then(|m| m.modified()) {
            Ok(mt) => mt,
            Err(_) => return false,
        };
        if let Some(prev_mt) = self.watched_mtime {
            if new_mtime > prev_mt {
                self.watched_mtime = Some(new_mtime);
                if let Ok(doc) = LevelDocument::load_from_file(&path) {
                    doc.apply_to_world(world, meshes, combat, player, false);
                    self.pie_snapshot = Some(doc);
                    self.set_toast("HOT-RELOADED .OMLVL!");
                    sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                    return true;
                }
            }
        } else {
            self.watched_mtime = Some(new_mtime);
        }
        false
    }

    pub fn cycle_grid_snap(&mut self) -> f32 {
        self.grid_snap = if self.grid_snap < 0.1 {
            0.5
        } else if self.grid_snap < 0.75 {
            1.0
        } else if self.grid_snap < 1.5 {
            2.0
        } else {
            0.0
        };
        if self.grid_snap > 0.0 {
            self.set_toast(format!("GRID SNAP {:.1}M", self.grid_snap));
        } else {
            self.set_toast("GRID SNAP OFF");
        }
        self.grid_snap
    }

    #[inline]
    pub fn snap_point(&self, p: Vec3) -> Vec3 {
        if self.grid_snap <= 0.01 {
            p
        } else {
            let g = self.grid_snap;
            Vec3::new(
                (p.x / g).round() * g,
                (p.y / g).round() * g,
                (p.z / g).round() * g,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step_editor_frame(
        &mut self,
        ed: &EditorInputEvents,
        move_forward: f32,
        move_right: f32,
        dt: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> Option<(f32, f32, f32)> {
        self.step_editor_frame_with_interactives(
            ed,
            move_forward,
            move_right,
            dt,
            player,
            cfg,
            world,
            meshes,
            combat,
            None,
            sfx_out,
        )
    }

    /// Updates 6DoF free-fly camera, 3D cursor raycast, gizmo picking, and all 6 Editor tools!
    #[allow(clippy::too_many_arguments)]
    pub fn step_editor_frame_with_interactives(
        &mut self,
        ed: &EditorInputEvents,
        move_forward: f32,
        move_right: f32,
        dt: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        mut inter: Option<&mut InteractiveWorldState>,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> Option<(f32, f32, f32)> {
        let mut rumble_out: Option<(f32, f32, f32)> = None;

        // 1. 6DoF Free-Fly Forge Camera
        let (cam_fwd, cam_right, _cam_up) = camera_basis_from_yaw_pitch(player.yaw, player.pitch);
        let speed = if ed.fly_boost { 29.0 } else { 13.5 };
        let fly_vel = cam_fwd * (move_forward * speed)
            + cam_right * (move_right * speed)
            + Vec3::new(0.0, ed.fly_vertical * speed, 0.0);
        player.prev_pos = player.pos;
        player.pos += fly_vel * dt;
        player.pos.x = player.pos.x.clamp(-60.0, 60.0);
        player.pos.y = player.pos.y.clamp(-32.0, 48.0);
        player.pos.z = player.pos.z.clamp(-60.0, 60.0);
        player.vel = fly_vel;
        player.dynamic_fov_deg = if ed.fly_boost { 101.0 } else { 95.0 };

        // 2. Global Editor Hotkeys (Tool selection, Grid Snap, Slot Cycle, Undo/Redo)
        if let Some(t_idx) = ed.select_tool {
            self.tool = EditorTool::from_index(t_idx);
            self.drag_active = None;
            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
        } else if ed.cycle_tool_delta != 0 {
            self.tool = self.tool.cycle(ed.cycle_tool_delta);
            self.drag_active = None;
            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
            rumble_out = Some((0.15, 0.30, 0.05));
        }

        if ed.toggle_grid_snap_g {
            self.cycle_grid_snap();
            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
        }
        if ed.cycle_slot_f6 {
            self.active_slot = (self.active_slot + 1) % 4;
            self.set_toast(format!("ACTIVE SLOT_{}.OMLVL", self.active_slot + 1));
            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
        }
        if ed.undo_pressed {
            if self.undo_with_interactives(world, meshes, combat, inter, player, sfx_out) {
                rumble_out = Some((0.25, 0.40, 0.07));
            }
            return rumble_out;
        }
        if ed.redo_pressed {
            if self.redo_with_interactives(world, meshes, combat, inter, player, sfx_out) {
                rumble_out = Some((0.25, 0.40, 0.07));
            }
            return rumble_out;
        }

        // 3. Tool-Specific Sub-Mode, Template Cycle & Wheel / D-Pad Size/Yaw Adjustments
        if ed.cycle_item_delta != 0 {
            match self.tool {
                EditorTool::CsgSculpt => {
                    self.csg_op = match self.csg_op {
                        CsgEditOp::SubtractSphere => CsgEditOp::AddBox,
                        CsgEditOp::AddBox => CsgEditOp::SubtractSphere,
                    };
                }
                EditorTool::ObjProp => {
                    meshes.cycle_user_template(ed.cycle_item_delta);
                }
                EditorTool::EnemySpawner => {
                    let cur = self.enemy_kind as isize;
                    let nxt = (cur + ed.cycle_item_delta).rem_euclid(6) as usize;
                    self.enemy_kind = EnemyKind::from_index(nxt);
                }
                EditorTool::PickupAndSpawn | EditorTool::GizmoInspector => {
                    self.active_slot =
                        ((self.active_slot as isize + ed.cycle_item_delta).rem_euclid(4)) as usize;
                    self.set_toast(format!("ACTIVE SLOT_{}.OMLVL", self.active_slot + 1));
                }
                EditorTool::WorldInteractive => {
                    self.world_subtool = self.world_subtool.cycle(ed.cycle_item_delta);
                }
            }
            sfx_out.push(SfxEvent::local(SfxKind::CsgBuildBlock));
        }

        if ed.swap_submode_pressed {
            match self.tool {
                EditorTool::CsgSculpt => {
                    self.csg_op = match self.csg_op {
                        CsgEditOp::SubtractSphere => CsgEditOp::AddBox,
                        CsgEditOp::AddBox => CsgEditOp::SubtractSphere,
                    };
                }
                EditorTool::ObjProp | EditorTool::EnemySpawner | EditorTool::PickupAndSpawn => {
                    self.prop_yaw_deg = (self.prop_yaw_deg + 45.0).rem_euclid(360.0);
                }
                EditorTool::GizmoInspector => {
                    if let Some(GizmoTarget::ObjProp(idx)) = self.hovered_target {
                        if idx < meshes.instances.len() {
                            self.record_undo_snapshot_v13(world, meshes, combat, inter.as_deref());
                            meshes.instances[idx].yaw += std::f32::consts::FRAC_PI_4;
                            meshes.gpu_dirty = true;
                        }
                    }
                }
                EditorTool::WorldInteractive => {
                    match self.world_subtool {
                        WorldSubTool::AirlockDoor => self.door_lock_mode = self.door_lock_mode.cycle(),
                        WorldSubTool::TriggerAndDossier => self.trigger_kind = self.trigger_kind.cycle(),
                        WorldSubTool::SecretBulkhead => {
                            self.prop_yaw_deg = (self.prop_yaw_deg + 45.0).rem_euclid(360.0);
                        }
                        WorldSubTool::EscherGravityVol => self.grav_axis = self.grav_axis.cycle(),
                        WorldSubTool::EscherPortalArch => self.portal_link = self.portal_link.cycle(),
                        WorldSubTool::ModularPrefab => self.prefab_kind = self.prefab_kind.cycle(),
                    }
                }
            }
            sfx_out.push(SfxEvent::local(SfxKind::Footstep));
        }

        if ed.size_or_rot_wheel != 0 {
            let w_f = ed.size_or_rot_wheel as f32;
            match self.tool {
                EditorTool::CsgSculpt => {
                    self.brush_radius = (self.brush_radius + w_f * 0.25).clamp(0.50, 4.50);
                }
                EditorTool::ObjProp => {
                    if ed.shift_held {
                        self.prop_scale = (self.prop_scale + w_f * 0.15).clamp(0.40, 2.60);
                    } else {
                        self.prop_yaw_deg = (self.prop_yaw_deg + w_f * 15.0).rem_euclid(360.0);
                    }
                }
                EditorTool::EnemySpawner
                | EditorTool::PickupAndSpawn
                | EditorTool::WorldInteractive => {
                    if self.tool == EditorTool::WorldInteractive && ed.shift_held {
                        self.brush_radius = (self.brush_radius + w_f * 0.40).clamp(1.5, 8.0);
                    } else {
                        self.prop_yaw_deg = (self.prop_yaw_deg + w_f * 15.0).rem_euclid(360.0);
                    }
                }
                EditorTool::GizmoInspector => {
                    if let Some((target, ref mut dist_grab)) = self.drag_active {
                        if ed.shift_held {
                            *dist_grab = (*dist_grab + w_f * 1.0).clamp(2.5, 42.0);
                        } else {
                            apply_wheel_to_target(target, w_f, world, meshes);
                        }
                    } else if let Some(ht) = self.hovered_target {
                        self.record_undo_snapshot(world, meshes, combat);
                        apply_wheel_to_target(ht, w_f, world, meshes);
                    }
                }
            }
        }

        // 4. 3D Surface / Open-Air Cursor Raycast & Nearest Entity Hover Pick
        let eye = player.eye_pos(cfg);
        let aim_ray = Ray3::new(eye, cam_fwd);
        self.hovered_target = pick_gizmo_entity(&aim_ray, world, meshes, combat, inter.as_deref(), 38.0);

        // Handle active 3D Gizmo Telekinetic Drag (`Tool 5: GizmoInspector`)
        if self.tool == EditorTool::GizmoInspector {
            if ed.primary_pressed {
                if let Some(ht) = self.hovered_target {
                    let grab_d = entity_center(ht, world, meshes, combat, inter.as_deref())
                        .map(|c| (c - eye).len().clamp(2.5, 42.0))
                        .unwrap_or(self.reach_dist);
                    self.drag_pre_snapshot = Some(LevelDocument::capture_from_world_with_interactives(
                        "PreDrag",
                        world,
                        meshes,
                        combat,
                        inter.as_deref(),
                        self.grid_snap,
                    ));
                    self.drag_active = Some((ht, grab_d));
                    sfx_out.push(SfxEvent::local(SfxKind::GrappleLatch));
                    rumble_out = Some((0.25, 0.45, 0.08));
                }
            }
            if let Some((target, grab_d)) = self.drag_active {
                if ed.primary_held {
                    let raw_pt = eye + cam_fwd * grab_d;
                    let snapped = self.snap_point(raw_pt);
                    self.cursor_pos = snapped;
                    self.hovered_target = Some(target);
                    move_gizmo_entity(target, snapped, world, meshes, combat, inter.as_deref_mut());
                    return rumble_out;
                } else {
                    if let Some(pre) = self.drag_pre_snapshot.take() {
                        if self.undo_stack.len() >= MAX_UNDO_STEPS {
                            self.undo_stack.remove(0);
                        }
                        self.undo_stack.push(pre);
                        self.redo_stack.clear();
                    }
                    self.drag_active = None;
                    sfx_out.push(SfxEvent::local(SfxKind::GrappleRelease));
                }
            }
        } else {
            self.drag_active = None;
            self.drag_pre_snapshot = None;
        }

        let raw_cursor = if let Some(hit) = hybrid_raycast(world, meshes, aim_ray, 34.0) {
            match self.tool {
                EditorTool::CsgSculpt => match self.csg_op {
                    CsgEditOp::SubtractSphere => hit.point - hit.normal * (self.brush_radius * 0.25),
                    CsgEditOp::AddBox => hit.point + hit.normal * (self.brush_radius * 0.92),
                },
                EditorTool::ObjProp | EditorTool::EnemySpawner | EditorTool::WorldInteractive => hit.point + hit.normal * 0.05,
                EditorTool::PickupAndSpawn => hit.point + Vec3::new(0.0, 0.45, 0.0),
                EditorTool::GizmoInspector => {
                    if let Some(ht) = self.hovered_target {
                        entity_center(ht, world, meshes, combat, inter.as_deref()).unwrap_or(hit.point)
                    } else {
                        hit.point
                    }
                }
            }
        } else {
            eye + cam_fwd * self.reach_dist
        };
        self.cursor_pos = if self.tool == EditorTool::GizmoInspector && self.hovered_target.is_some()
        {
            raw_cursor
        } else {
            self.snap_point(raw_cursor)
        };

        // 5. Execute Primary (`LMB` / Xbox `RT`), Secondary (`RMB` / Xbox `LT`), & Delete Actions!
        let yaw_rad = self.prop_yaw_deg.to_radians();
        if ed.delete_pressed {
            if self.delete_hovered_v13(world, meshes, combat, inter.as_deref_mut(), sfx_out) {
                rumble_out = Some((0.40, 0.55, 0.09));
            }
            return rumble_out;
        }

        match self.tool {
            EditorTool::CsgSculpt => {
                if ed.primary_pressed || ed.secondary_pressed {
                    let op = if ed.secondary_pressed {
                        match self.csg_op {
                            CsgEditOp::SubtractSphere => CsgEditOp::AddBox,
                            CsgEditOp::AddBox => CsgEditOp::SubtractSphere,
                        }
                    } else {
                        self.csg_op
                    };
                    self.record_undo_snapshot(world, meshes, combat);
                    match op {
                        CsgEditOp::SubtractSphere => {
                            world.push_subtract_sphere(self.cursor_pos, self.brush_radius);
                            sfx_out.push(SfxEvent::at(SfxKind::CsgCarveBlast, self.cursor_pos));
                            rumble_out = Some((0.55, 0.45, 0.11));
                        }
                        CsgEditOp::AddBox => {
                            world.push_add_box(self.cursor_pos, self.brush_radius.min(4.0));
                            sfx_out.push(SfxEvent::at(SfxKind::CsgBuildBlock, self.cursor_pos));
                            rumble_out = Some((0.35, 0.50, 0.09));
                        }
                    }
                }
            }
            EditorTool::ObjProp => {
                if ed.primary_pressed {
                    self.record_undo_snapshot(world, meshes, combat);
                    let hue = ((meshes.instances.len() as f32) * 0.23).fract();
                    if meshes.instances.len() >= 96 {
                        meshes.instances.remove(0);
                    }
                    meshes.instances.push(MeshInstance::new(
                        meshes.active_template,
                        self.cursor_pos,
                        yaw_rad,
                        self.prop_scale,
                        hue,
                    ));
                    meshes.gpu_dirty = true;
                    sfx_out.push(SfxEvent::at(SfxKind::CsgBuildBlock, self.cursor_pos));
                    rumble_out = Some((0.35, 0.55, 0.09));
                } else if ed.secondary_pressed
                    && self.delete_hovered_v13(world, meshes, combat, inter.as_deref_mut(), sfx_out)
                {
                    rumble_out = Some((0.40, 0.55, 0.09));
                }
            }
            EditorTool::EnemySpawner => {
                if ed.primary_pressed {
                    self.record_undo_snapshot(world, meshes, combat);
                    let hp = self.enemy_kind.max_hp();
                    let spawn_y = match self.enemy_kind {
                        EnemyKind::CyberDrone => self.cursor_pos.y + 2.2,
                        EnemyKind::VoidWraith => self.cursor_pos.y + 1.25,
                        EnemyKind::OmegaOverlord => self.cursor_pos.y + 1.4,
                        _ => self.cursor_pos.y + 0.35,
                    };
                    let idx_n = combat.enemies.len();
                    combat.enemies.push(EnemyAgent {
                        kind: self.enemy_kind,
                        pos: Vec3::new(self.cursor_pos.x, spawn_y, self.cursor_pos.z),
                        vel: Vec3::ZERO,
                        yaw: yaw_rad,
                        hp,
                        max_hp: hp,
                        fire_cooldown: 1.0 + (idx_n as f32) * 0.2,
                        phase_seed: (idx_n as f32) * 1.3,
                        hurt_flash: 0.0,
                    });
                    sfx_out.push(SfxEvent::at(SfxKind::CsgBuildBlock, self.cursor_pos));
                    rumble_out = Some((0.40, 0.60, 0.10));
                } else if ed.secondary_pressed
                    && self.delete_hovered_v13(world, meshes, combat, inter.as_deref_mut(), sfx_out)
                {
                    rumble_out = Some((0.40, 0.55, 0.09));
                }
            }
            EditorTool::PickupAndSpawn => {
                if ed.primary_pressed {
                    self.record_undo_snapshot(world, meshes, combat);
                    let phase = (combat.pickups.len() as f32) * 0.8;
                    combat.pickups.push(ArenaPickup {
                        pos: self.cursor_pos,
                        hp_bonus: 35.0,
                        spin_phase: phase,
                        ttl: PERSISTENT_PICKUP_TTL,
                    });
                    sfx_out.push(SfxEvent::at(SfxKind::PickupChime, self.cursor_pos));
                    rumble_out = Some((0.25, 0.50, 0.08));
                } else if ed.secondary_pressed {
                    self.record_undo_snapshot(world, meshes, combat);
                    let sp = Vec3::new(
                        self.cursor_pos.x,
                        self.cursor_pos.y + 0.35,
                        self.cursor_pos.z,
                    );
                    combat.custom_spawn = Some((sp, yaw_rad));
                    self.set_toast("SET PLAYER SPAWN!");
                    sfx_out.push(SfxEvent::at(SfxKind::ArenaSwitch, sp));
                    rumble_out = Some((0.35, 0.65, 0.10));
                }
            }
            EditorTool::GizmoInspector => {
                if ed.secondary_pressed
                    && self.delete_hovered_v13(world, meshes, combat, inter.as_deref_mut(), sfx_out)
                {
                    rumble_out = Some((0.45, 0.60, 0.10));
                }
            }
            EditorTool::WorldInteractive => {
                if ed.primary_pressed {
                    self.record_undo_snapshot_v13(world, meshes, combat, inter.as_deref());
                    if let Some(iw) = inter.as_deref_mut() {
                        match self.world_subtool {
                            WorldSubTool::AirlockDoor => {
                                iw.doors.push(BlastAirlockDoor {
                                    pos: self.cursor_pos,
                                    yaw: yaw_rad,
                                    scale: 1.0,
                                    lock: self.door_lock_mode,
                                    open_frac: 0.0,
                                    unlocked: self.door_lock_mode == DoorLockMode::ProximityAuto,
                                });
                                self.set_toast(format!("PLACED AIRLOCK [{}]", self.door_lock_mode.short_tag()));
                            }
                            WorldSubTool::TriggerAndDossier => {
                                iw.triggers.push(WorldTrigger {
                                    pos: self.cursor_pos,
                                    yaw: yaw_rad,
                                    radius: 2.5,
                                    kind: self.trigger_kind,
                                    activated: false,
                                });
                                self.set_toast(format!("PLACED TRIGGER [{}]", self.trigger_kind.short_tag()));
                            }
                            WorldSubTool::SecretBulkhead => {
                                iw.bulkheads.push(BreakableBulkhead {
                                    pos: self.cursor_pos,
                                    yaw: yaw_rad,
                                    scale: 1.0,
                                    hp: 110.0,
                                    max_hp: 110.0,
                                    shattered: false,
                                });
                                self.set_toast("PLACED SECRET BULKHEAD");
                            }
                            WorldSubTool::EscherGravityVol => {
                                let he = self.brush_radius.max(2.6);
                                iw.grav_vols.push(EscherGravityVolume {
                                    center: self.cursor_pos + Vec3::new(0.0, he, 0.0),
                                    half_ext: Vec3::new(he, he, he),
                                    axis: self.grav_axis,
                                });
                                self.set_toast(format!("PLACED GRAVITY [{}]", self.grav_axis.short_tag()));
                            }
                            WorldSubTool::EscherPortalArch => {
                                iw.portals.push(EscherPortalArch {
                                    pos: self.cursor_pos,
                                    yaw: yaw_rad,
                                    up_axis: GravityAxis::PosY,
                                    link: self.portal_link,
                                });
                                self.set_toast(format!("PLACED PORTAL [{}]", self.portal_link.short_tag()));
                            }
                            WorldSubTool::ModularPrefab => {}
                        }
                        if self.world_subtool != WorldSubTool::ModularPrefab {
                            iw.sync_world_and_colliders(world, meshes);
                            sfx_out.push(SfxEvent::at(SfxKind::CsgBuildBlock, self.cursor_pos));
                            rumble_out = Some((0.40, 0.62, 0.10));
                        }
                    }
                    if self.world_subtool == WorldSubTool::ModularPrefab {
                        // Pop the empty pre-recorded undo slot so `stamp_prefab_into_world` records 1 clean atomic undo!
                        let _ = self.undo_stack.pop();
                        let kind = self.prefab_kind;
                        let cnt = self.stamp_prefab_into_world(
                            kind,
                            self.cursor_pos,
                            yaw_rad,
                            world,
                            meshes,
                            combat,
                            inter.as_deref_mut(),
                        );
                        self.set_toast(format!("STAMPED PREFAB [{}] ({} ENT)", kind.short_tag(), cnt));
                        sfx_out.push(SfxEvent::at(SfxKind::CsgBuildBlock, self.cursor_pos));
                        rumble_out = Some((0.48, 0.68, 0.12));
                    }
                } else if ed.secondary_pressed
                    && self.delete_hovered_v13(world, meshes, combat, inter.as_deref_mut(), sfx_out)
                {
                    rumble_out = Some((0.40, 0.55, 0.09));
                }
            }
        }

        rumble_out
    }

    fn delete_hovered_v13(
        &mut self,
        world: &mut SdfCsgWorld,
        meshes: &mut MeshWorld,
        combat: &mut CombatArenaState,
        mut inter: Option<&mut InteractiveWorldState>,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        let ht = match self.hovered_target {
            Some(t) => t,
            None => return false,
        };
        self.record_undo_snapshot_v13(world, meshes, combat, inter.as_deref());
        match ht {
            GizmoTarget::ObjProp(idx) => {
                if idx < meshes.instances.len() {
                    meshes.instances.remove(idx);
                    meshes.gpu_dirty = true;
                    self.hovered_target = None;
                    self.set_toast("DELETED .OBJ PROP");
                    sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                    return true;
                }
            }
            GizmoTarget::CsgBrush(idx) => {
                if idx < world.brushes.len() {
                    world.brushes.remove(idx);
                    world.write_cursor = world.brushes.len();
        world.recompute_csg_bounds();
                    self.hovered_target = None;
                    self.set_toast("DELETED CSG BRUSH");
                    sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                    return true;
                }
            }
            GizmoTarget::Enemy(idx) => {
                if idx < combat.enemies.len() {
                    combat.enemies.remove(idx);
                    self.hovered_target = None;
                    self.set_toast("DELETED AI SPAWN");
                    sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                    return true;
                }
            }
            GizmoTarget::Door(idx) => {
                if let Some(iw) = inter.as_deref_mut() {
                    if idx < iw.doors.len() {
                        iw.doors.remove(idx);
                        iw.sync_world_and_colliders(world, meshes);
                        self.hovered_target = None;
                        self.set_toast("DELETED AIRLOCK");
                        sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                        return true;
                    }
                }
            }
            GizmoTarget::Trigger(idx) => {
                if let Some(iw) = inter.as_deref_mut() {
                    if idx < iw.triggers.len() {
                        iw.triggers.remove(idx);
                        self.hovered_target = None;
                        self.set_toast("DELETED TRIGGER");
                        sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                        return true;
                    }
                }
            }
            GizmoTarget::Bulkhead(idx) => {
                if let Some(iw) = inter.as_deref_mut() {
                    if idx < iw.bulkheads.len() {
                        iw.bulkheads.remove(idx);
                        iw.sync_world_and_colliders(world, meshes);
                        self.hovered_target = None;
                        self.set_toast("DELETED BULKHEAD");
                        sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                        return true;
                    }
                }
            }
            GizmoTarget::GravVol(idx) => {
                if let Some(iw) = inter.as_deref_mut() {
                    if idx < iw.grav_vols.len() {
                        iw.grav_vols.remove(idx);
                        iw.sync_world_and_colliders(world, meshes);
                        self.hovered_target = None;
                        self.set_toast("DELETED GRAV VOL");
                        sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                        return true;
                    }
                }
            }
            GizmoTarget::Portal(idx) => {
                if let Some(iw) = inter.as_deref_mut() {
                    if idx < iw.portals.len() {
                        iw.portals.remove(idx);
                        iw.sync_world_and_colliders(world, meshes);
                        self.hovered_target = None;
                        self.set_toast("DELETED PORTAL");
                        sfx_out.push(SfxEvent::local(SfxKind::EnemyExplode));
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Appends the live 3D holographic `.OBJ` / AI / Crystal ghost mesh preview at `self.cursor_pos`!
    pub fn append_ghost_mesh_preview(
        &self,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        time_sec: f32,
        out: &mut Vec<MeshInstance>,
    ) {
        if !self.active {
            return;
        }
        let yaw_rad = self.prop_yaw_deg.to_radians();
        match self.tool {
            EditorTool::ObjProp => {
                out.push(MeshInstance::new(
                    meshes.active_template,
                    self.cursor_pos,
                    yaw_rad,
                    self.prop_scale,
                    0.50 + 0.08 * (time_sec * 5.0).sin(),
                ));
            }
            EditorTool::EnemySpawner => {
                let (m_idx, sc, off_y) = match self.enemy_kind {
                    EnemyKind::CyberDrone => (combat.tpl_ids.drone_mesh, 0.98, 1.7),
                    EnemyKind::StrikerMech => (combat.tpl_ids.striker_mesh, 0.88, 0.35),
                    EnemyKind::ArtilleryTurret => (combat.tpl_ids.turret_mesh, 0.96, 0.35),
                    EnemyKind::OmegaOverlord => (combat.tpl_ids.overlord_mesh, 1.52, 0.9),
                    EnemyKind::SkitterSpider => (combat.tpl_ids.spider_mesh, 0.96, 0.32),
                    EnemyKind::VoidWraith => (combat.tpl_ids.wraith_mesh, 0.98, 0.95),
                };
                out.push(MeshInstance::new(
                    m_idx,
                    Vec3::new(
                        self.cursor_pos.x,
                        self.cursor_pos.y + off_y,
                        self.cursor_pos.z,
                    ),
                    yaw_rad,
                    sc,
                    0.48,
                ));
            }
            EditorTool::PickupAndSpawn => {
                out.push(MeshInstance::new(
                    combat.tpl_ids.pickup_mesh,
                    Vec3::new(
                        self.cursor_pos.x,
                        self.cursor_pos.y + 0.45,
                        self.cursor_pos.z,
                    ),
                    time_sec * 3.0,
                    0.58,
                    0.38,
                ));
            }
            EditorTool::WorldInteractive if self.world_subtool == WorldSubTool::ModularPrefab => {
                let pdoc = build_builtin_prefab_omlvl(self.prefab_kind, meshes);
                let (sy, cy) = yaw_rad.sin_cos();
                let hue = 0.46 + 0.10 * (time_sec * 5.2).sin();
                for p in &pdoc.props {
                    let wp = Vec3::new(
                        self.cursor_pos.x + p.pos.x * cy + p.pos.z * sy,
                        self.cursor_pos.y + p.pos.y,
                        self.cursor_pos.z - p.pos.x * sy + p.pos.z * cy,
                    );
                    out.push(MeshInstance::new(
                        p.fallback_idx.min(meshes.templates.len().saturating_sub(1)),
                        wp,
                        p.yaw + yaw_rad,
                        p.scale * self.prop_scale.clamp(0.5, 2.0),
                        hue,
                    ));
                }
            }
            EditorTool::CsgSculpt | EditorTool::GizmoInspector | EditorTool::WorldInteractive => {}
        }
    }

    pub fn build_gpu_overlay(
        &self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        fps_display: f32,
        glyph_mode: bool,
        pad_connected: bool,
    ) -> EditorGpuOverlay {
        if !self.active {
            return EditorGpuOverlay::default();
        }
        let (spawn_pos, spawn_yaw) = combat
            .custom_spawn
            .unwrap_or_else(|| world.biome.spawn_point());

        let (ghost_kind, gizmo_radius, gizmo_yaw) = match self.tool {
            EditorTool::CsgSculpt => match self.csg_op {
                CsgEditOp::SubtractSphere => (1u32, self.brush_radius, 0.0),
                CsgEditOp::AddBox => (2u32, self.brush_radius, 0.0),
            },
            EditorTool::ObjProp => (0u32, self.prop_scale * 1.35, self.prop_yaw_deg.to_radians()),
            EditorTool::EnemySpawner | EditorTool::PickupAndSpawn => {
                (0u32, 1.35, self.prop_yaw_deg.to_radians())
            }
            EditorTool::WorldInteractive => {
                if self.world_subtool == WorldSubTool::EscherGravityVol {
                    (2u32, self.brush_radius.max(2.6), self.prop_yaw_deg.to_radians())
                } else if self.world_subtool == WorldSubTool::ModularPrefab {
                    (2u32, 2.35, self.prop_yaw_deg.to_radians())
                } else {
                    (2u32, 1.65, self.prop_yaw_deg.to_radians())
                }
            }
            EditorTool::GizmoInspector => {
                if let Some(ht) = self.hovered_target {
                    let rad = match ht {
                        GizmoTarget::CsgBrush(i) => world
                            .brushes
                            .get(i)
                            .map(|b| b.radius_or_half)
                            .unwrap_or(1.5),
                        GizmoTarget::ObjProp(i) => meshes
                            .instances
                            .get(i)
                            .map(|m| m.scale * 1.45)
                            .unwrap_or(1.5),
                        GizmoTarget::Enemy(i) => combat
                            .enemies
                            .get(i)
                            .map(|e| e.kind.hit_radius())
                            .unwrap_or(1.4),
                        _ => 1.8,
                    };
                    let yw = match ht {
                        GizmoTarget::ObjProp(i) => {
                            meshes.instances.get(i).map(|m| m.yaw).unwrap_or(0.0)
                        }
                        GizmoTarget::Enemy(i) => {
                            combat.enemies.get(i).map(|e| e.yaw).unwrap_or(0.0)
                        }
                        _ => 0.0,
                    };
                    (3u32, rad, yw)
                } else {
                    (0u32, 1.2, 0.0)
                }
            }
        };

        let short_arena = match world.biome {
            ArenaBiome::CyberColosseum => "COLOSS",
            ArenaBiome::MoltenForgeVault => "FORGE",
            ArenaBiome::InfiniteDysonTrenches => "DYSON",
            ArenaBiome::NavierFallsCity => "NAVIER",
            ArenaBiome::EventInfinityAbyss => "ABYSS",
        };
        let tool_tag = match self.tool {
            EditorTool::CsgSculpt => match self.csg_op {
                CsgEditOp::SubtractSphere => "1:CSG-CARVE",
                CsgEditOp::AddBox => "1:CSG-BOX",
            },
            EditorTool::ObjProp => {
                let lbl: String = meshes
                    .active_template_label()
                    .split(|c: char| c == '-' || c == '.')
                    .next()
                    .unwrap_or("OBJ")
                    .chars()
                    .take(4)
                    .collect();
                // Static-friendly formatting below
                return self.finish_overlay_strings(
                    world,
                    meshes,
                    combat,
                    fps_display,
                    glyph_mode,
                    pad_connected,
                    short_arena,
                    &format!("2:OBJ[{}]", lbl),
                    ghost_kind,
                    gizmo_radius,
                    gizmo_yaw,
                    spawn_pos,
                    spawn_yaw,
                );
            }
            EditorTool::EnemySpawner => match self.enemy_kind {
                EnemyKind::CyberDrone => "3:AI[DRONE]",
                EnemyKind::StrikerMech => "3:AI[STRKR]",
                EnemyKind::ArtilleryTurret => "3:AI[TURRT]",
                EnemyKind::OmegaOverlord => "3:AI[OVRLD]",
                EnemyKind::SkitterSpider => "3:AI[ARACH]",
                EnemyKind::VoidWraith => "3:AI[WRTH]",
            },
            EditorTool::PickupAndSpawn => "4:CRYS+SPWN",
            EditorTool::GizmoInspector => {
                if self.drag_active.is_some() {
                    "5:GIZMO[DRG]"
                } else if self.hovered_target.is_some() {
                    "5:GIZMO[SEL]"
                } else {
                    "5:GIZMO"
                }
            }
            EditorTool::WorldInteractive => {
                let wtag = match self.world_subtool {
                    WorldSubTool::AirlockDoor => format!("6:DOOR[{}]", self.door_lock_mode.short_tag()),
                    WorldSubTool::TriggerAndDossier => format!("6:TRIG[{}]", self.trigger_kind.short_tag()),
                    WorldSubTool::SecretBulkhead => "6:BULKHEAD".to_string(),
                    WorldSubTool::EscherGravityVol => format!("6:GRAV[{}]", self.grav_axis.short_tag()),
                    WorldSubTool::EscherPortalArch => format!("6:PORT[{}]", self.portal_link.short_tag()),
                    WorldSubTool::ModularPrefab => format!("6:PREFAB[{}]", self.prefab_kind.short_tag()),
                };
                return self.finish_overlay_strings(
                    world,
                    meshes,
                    combat,
                    fps_display,
                    glyph_mode,
                    pad_connected,
                    short_arena,
                    &wtag,
                    ghost_kind,
                    gizmo_radius,
                    gizmo_yaw,
                    spawn_pos,
                    spawn_yaw,
                );
            }
        };

        self.finish_overlay_strings(
            world,
            meshes,
            combat,
            fps_display,
            glyph_mode,
            pad_connected,
            short_arena,
            tool_tag,
            ghost_kind,
            gizmo_radius,
            gizmo_yaw,
            spawn_pos,
            spawn_yaw,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_overlay_strings(
        &self,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        combat: &CombatArenaState,
        fps_display: f32,
        glyph_mode: bool,
        pad_connected: bool,
        short_arena: &str,
        tool_tag: &str,
        ghost_kind: u32,
        gizmo_radius: f32,
        gizmo_yaw: f32,
        spawn_pos: Vec3,
        spawn_yaw: f32,
    ) -> EditorGpuOverlay {
        let snap_lbl = if self.grid_snap > 0.01 {
            format!("G:{:.1}M", self.grid_snap)
        } else {
            "G:OFF".to_string()
        };
        let status_or_pad = if self.toast_timer > 0.01 && !self.toast_msg.is_empty() {
            self.toast_msg.chars().take(20).collect::<String>()
        } else if pad_connected {
            format!("SL{}|XBOX", self.active_slot + 1)
        } else {
            format!("SLOT{}:F6", self.active_slot + 1)
        };
        let vis_lbl = if glyph_mode { "GLYPH" } else { "HDR" };

        let top_hud_line = format!(
            "TURYN FORGE V2.9 | {} | {:.0} FPS | {} | {} | {} | {}",
            short_arena,
            fps_display.clamp(0.0, 9999.0),
            vis_lbl,
            tool_tag,
            snap_lbl,
            status_or_pad
        );

        let sz_val = match self.tool {
            EditorTool::CsgSculpt => self.brush_radius,
            EditorTool::ObjProp => self.prop_scale,
            _ => gizmo_radius,
        };
        let hint = if pad_connected {
            "RT:DO LT:ALT LB/RB:TL X:UND ST:SAV"
        } else {
            "1-6:TL LMB/RMB Q:SUB Z:UND F5/F9"
        };
        let bot_hud_line = format!(
            "SZ:{:.2} YAW:{:03.0} | UND:{:02} | CSG:{:03} OBJ:{:02} AI:{:02} | {}",
            sz_val,
            self.prop_yaw_deg.clamp(0.0, 359.0),
            self.undo_stack.len().min(99),
            world.brushes.len().min(256),
            meshes.instances.len().min(99),
            combat.enemies.len().min(99),
            hint
        );

        EditorGpuOverlay {
            active: true,
            ghost_kind,
            gizmo_pos: self.cursor_pos,
            gizmo_radius: gizmo_radius.max(0.35),
            gizmo_yaw,
            grid_snap: self.grid_snap,
            spawn_pos,
            spawn_yaw,
            top_hud_line,
            bot_hud_line,
        }
    }
}

fn pick_gizmo_entity(
    ray: &Ray3,
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    combat: &CombatArenaState,
    inter: Option<&InteractiveWorldState>,
    max_t: f32,
) -> Option<GizmoTarget> {
    let mut best_t = max_t;
    let mut best: Option<GizmoTarget> = None;

    for (i, inst) in meshes.instances.iter().enumerate() {
        let c = inst.pos + Vec3::new(0.0, 1.15 * inst.scale, 0.0);
        if let Some(t) = ray_sphere_pick(ray, c, 1.45 * inst.scale, best_t) {
            best_t = t;
            best = Some(GizmoTarget::ObjProp(i));
        }
    }
    for (i, e) in combat.enemies.iter().enumerate() {
        let c = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
        if let Some(t) = ray_sphere_pick(ray, c, e.kind.hit_radius() * 1.15, best_t) {
            best_t = t;
            best = Some(GizmoTarget::Enemy(i));
        }
    }
    for (i, b) in world.brushes.iter().enumerate() {
        if let Some(t) = ray_sphere_pick(ray, b.center, b.radius_or_half.max(0.75), best_t) {
            best_t = t;
            best = Some(GizmoTarget::CsgBrush(i));
        }
    }
    if let Some(iw) = inter {
        for (i, d) in iw.doors.iter().enumerate() {
            if let Some(t) = ray_sphere_pick(ray, d.pos + Vec3::new(0.0, 1.6, 0.0), 1.9, best_t) {
                best_t = t;
                best = Some(GizmoTarget::Door(i));
            }
        }
        for (i, tr) in iw.triggers.iter().enumerate() {
            if let Some(t) = ray_sphere_pick(ray, tr.pos + Vec3::new(0.0, 1.0, 0.0), 1.2, best_t) {
                best_t = t;
                best = Some(GizmoTarget::Trigger(i));
            }
        }
        for (i, bh) in iw.bulkheads.iter().enumerate() {
            if !bh.shattered {
                if let Some(t) = ray_sphere_pick(ray, bh.pos + Vec3::new(0.0, 1.6, 0.0), 1.9, best_t) {
                    best_t = t;
                    best = Some(GizmoTarget::Bulkhead(i));
                }
            }
        }
        for (i, gv) in iw.grav_vols.iter().enumerate() {
            if let Some(t) = ray_sphere_pick(ray, gv.center, 2.0, best_t) {
                best_t = t;
                best = Some(GizmoTarget::GravVol(i));
            }
        }
        for (i, pt) in iw.portals.iter().enumerate() {
            if let Some(t) = ray_sphere_pick(ray, pt.pos + Vec3::new(0.0, 2.0, 0.0), 2.1, best_t) {
                best_t = t;
                best = Some(GizmoTarget::Portal(i));
            }
        }
    }
    best
}

fn entity_center(
    target: GizmoTarget,
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    combat: &CombatArenaState,
    inter: Option<&InteractiveWorldState>,
) -> Option<Vec3> {
    match target {
        GizmoTarget::ObjProp(i) => meshes.instances.get(i).map(|m| m.pos),
        GizmoTarget::CsgBrush(i) => world.brushes.get(i).map(|b| b.center),
        GizmoTarget::Enemy(i) => combat.enemies.get(i).map(|e| e.pos),
        GizmoTarget::Door(i) => inter.and_then(|iw| iw.doors.get(i).map(|d| d.pos)),
        GizmoTarget::Trigger(i) => inter.and_then(|iw| iw.triggers.get(i).map(|t| t.pos)),
        GizmoTarget::Bulkhead(i) => inter.and_then(|iw| iw.bulkheads.get(i).map(|b| b.pos)),
        GizmoTarget::GravVol(i) => inter.and_then(|iw| iw.grav_vols.get(i).map(|g| g.center)),
        GizmoTarget::Portal(i) => inter.and_then(|iw| iw.portals.get(i).map(|p| p.pos)),
    }
}

fn move_gizmo_entity(
    target: GizmoTarget,
    new_pos: Vec3,
    world: &mut SdfCsgWorld,
    meshes: &mut MeshWorld,
    combat: &mut CombatArenaState,
    inter: Option<&mut InteractiveWorldState>,
) {
    match target {
        GizmoTarget::ObjProp(i) => {
            if let Some(m) = meshes.instances.get_mut(i) {
                m.pos = new_pos;
                meshes.gpu_dirty = true;
            }
        }
        GizmoTarget::CsgBrush(i) => {
            if let Some(b) = world.brushes.get_mut(i) {
                b.center = new_pos;
            }
            world.recompute_csg_bounds();
        }
        GizmoTarget::Enemy(i) => {
            if let Some(e) = combat.enemies.get_mut(i) {
                e.pos = new_pos;
            }
        }
        GizmoTarget::Door(i) => {
            if let Some(iw) = inter {
                if let Some(d) = iw.doors.get_mut(i) {
                    d.pos = new_pos;
                }
                iw.sync_world_and_colliders(world, meshes);
            }
        }
        GizmoTarget::Trigger(i) => {
            if let Some(iw) = inter {
                if let Some(t) = iw.triggers.get_mut(i) {
                    t.pos = new_pos;
                }
            }
        }
        GizmoTarget::Bulkhead(i) => {
            if let Some(iw) = inter {
                if let Some(b) = iw.bulkheads.get_mut(i) {
                    b.pos = new_pos;
                }
                iw.sync_world_and_colliders(world, meshes);
            }
        }
        GizmoTarget::GravVol(i) => {
            if let Some(iw) = inter {
                if let Some(g) = iw.grav_vols.get_mut(i) {
                    g.center = new_pos;
                }
                iw.sync_world_and_colliders(world, meshes);
            }
        }
        GizmoTarget::Portal(i) => {
            if let Some(iw) = inter {
                if let Some(p) = iw.portals.get_mut(i) {
                    p.pos = new_pos;
                }
                iw.sync_world_and_colliders(world, meshes);
            }
        }
    }
}

fn apply_wheel_to_target(
    target: GizmoTarget,
    wheel_f: f32,
    world: &mut SdfCsgWorld,
    meshes: &mut MeshWorld,
) {
    match target {
        GizmoTarget::ObjProp(i) => {
            if let Some(m) = meshes.instances.get_mut(i) {
                m.yaw += wheel_f * (15.0f32.to_radians());
                meshes.gpu_dirty = true;
            }
        }
        GizmoTarget::CsgBrush(i) => {
            if let Some(b) = world.brushes.get_mut(i) {
                let hi = match b.op {
                    CsgEditOp::SubtractSphere => 5.0,
                    CsgEditOp::AddBox => 4.0,
                };
                b.radius_or_half = (b.radius_or_half + wheel_f * 0.25).clamp(0.40, hi);
            }
            world.recompute_csg_bounds();
        }
        _ => {}
    }
}

#[inline]
fn ray_sphere_pick(ray: &Ray3, center: Vec3, radius: f32, max_t: f32) -> Option<f32> {
    let oc = ray.origin - center;
    let b = oc.dot(ray.dir);
    let c = oc.len_sq() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let t0 = -b - s;
    if t0 > 0.15 && t0 < max_t {
        Some(t0)
    } else {
        let t1 = -b + s;
        if t1 > 0.15 && t1 < max_t {
            Some(t1)
        } else {
            None
        }
    }
}

fn sanitize_token(s: &str) -> String {
    let out: String = s
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        "MESH".to_string()
    } else {
        out
    }
}

fn sanitize_title(s: &str) -> String {
    let t: String = s
        .chars()
        .filter(|&c| c != '\r' && c != '\n')
        .take(64)
        .collect();
    if t.trim().is_empty() {
        "Omega Custom Arena".to_string()
    } else {
        t
    }
}

fn biome_to_token(b: ArenaBiome) -> &'static str {
    match b {
        ArenaBiome::CyberColosseum => "CyberColosseum",
        ArenaBiome::MoltenForgeVault => "MoltenForgeVault",
        ArenaBiome::InfiniteDysonTrenches => "InfiniteDysonTrenches",
        ArenaBiome::NavierFallsCity => "NavierFallsCity",
        ArenaBiome::EventInfinityAbyss => "EventInfinityAbyss",
    }
}

fn parse_biome_token(s: &str) -> Result<ArenaBiome, String> {
    if s.eq_ignore_ascii_case("CyberColosseum") || s == "0" {
        Ok(ArenaBiome::CyberColosseum)
    } else if s.eq_ignore_ascii_case("MoltenForgeVault") || s == "1" {
        Ok(ArenaBiome::MoltenForgeVault)
    } else if s.eq_ignore_ascii_case("InfiniteDysonTrenches") || s == "2" {
        Ok(ArenaBiome::InfiniteDysonTrenches)
    } else if s.eq_ignore_ascii_case("NavierFallsCity")
        || s.eq_ignore_ascii_case("NavierFalls")
        || s == "3"
    {
        Ok(ArenaBiome::NavierFallsCity)
    } else if s.eq_ignore_ascii_case("EventInfinityAbyss")
        || s.eq_ignore_ascii_case("BlacksiteAbyss")
        || s == "4"
    {
        Ok(ArenaBiome::EventInfinityAbyss)
    } else {
        Err(format!("Unknown biome '{}'", s))
    }
}

fn enemy_to_token(k: EnemyKind) -> &'static str {
    match k {
        EnemyKind::CyberDrone => "CyberDrone",
        EnemyKind::StrikerMech => "StrikerMech",
        EnemyKind::ArtilleryTurret => "ArtilleryTurret",
        EnemyKind::OmegaOverlord => "OmegaOverlord",
        EnemyKind::SkitterSpider => "SkitterSpider",
        EnemyKind::VoidWraith => "VoidWraith",
    }
}

fn parse_enemy_token(s: &str) -> Result<EnemyKind, String> {
    if s.eq_ignore_ascii_case("CyberDrone") || s.eq_ignore_ascii_case("Drone") || s == "0" {
        Ok(EnemyKind::CyberDrone)
    } else if s.eq_ignore_ascii_case("StrikerMech") || s.eq_ignore_ascii_case("Striker") || s == "1"
    {
        Ok(EnemyKind::StrikerMech)
    } else if s.eq_ignore_ascii_case("ArtilleryTurret")
        || s.eq_ignore_ascii_case("Turret")
        || s == "2"
    {
        Ok(EnemyKind::ArtilleryTurret)
    } else if s.eq_ignore_ascii_case("OmegaOverlord")
        || s.eq_ignore_ascii_case("Overlord")
        || s == "3"
    {
        Ok(EnemyKind::OmegaOverlord)
    } else if s.eq_ignore_ascii_case("SkitterSpider")
        || s.eq_ignore_ascii_case("Arachne")
        || s.eq_ignore_ascii_case("Spider")
        || s == "4"
    {
        Ok(EnemyKind::SkitterSpider)
    } else if s.eq_ignore_ascii_case("VoidWraith")
        || s.eq_ignore_ascii_case("Wraith")
        || s == "5"
    {
        Ok(EnemyKind::VoidWraith)
    } else {
        Err(format!("Unknown enemy archetype '{}'", s))
    }
}

fn parse_f32(tok: &str, line_no: usize) -> Result<f32, String> {
    let v: f32 = tok
        .parse()
        .map_err(|_| format!("Line {}: invalid float '{}'", line_no + 1, tok))?;
    if !v.is_finite() {
        return Err(format!("Line {}: non-finite float '{}'", line_no + 1, tok));
    }
    Ok(v)
}
