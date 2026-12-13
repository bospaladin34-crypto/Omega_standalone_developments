// =============================================================================
// combat_ecs_ai.rs - Project Turyn (OmegaGame v1.2.0) Arsenal, SoA/Arena ECS,
// 4 Volumetric Multi-Material Hardware-.OBJ Enemy AI Archetypes, Projectiles,
// Crystal Pickups, Hitmarkers, Haptic Rumble & Progressive Wave Director
// =============================================================================

use crate::audio_winmm::{SfxEvent, SfxKind};
use crate::gpu_fx_ring::{DecalKind, GpuFxRingBuffer};
use crate::math3d::{camera_basis_from_yaw_pitch, Ray3, Vec3};
use crate::obj_mesh_bvh::{
    push_obj_box_mtl, push_obj_octa_jewel_mtl, push_obj_prism_y_mtl, push_obj_ring_torus_mtl,
    push_obj_tube_ab_mtl, MeshInstance, MeshWorld, ObjMesh,
};
use crate::pbr_material_array::{
    PBR_BIOLUM_SINEW, PBR_CHRONO_CRYSTAL, PBR_CONCRETE_FORMWORK, PBR_CSG_REALITY_BLEED, PBR_ESCHER_LIMESTONE, PBR_HAZARD_STEEL,
    PBR_IRIDESCENT_CHROME, PBR_LEY_BASALT, PBR_OSSUARY_BONE, PBR_REBAR_SPALL, PBR_SENTIENT_OCULAR,
    PBR_SINGULARITY_HORIZON, PBR_STAIR_OBSIDIAN, PBR_TITAN_GEODESIC_STEEL, PBR_TRUSS_GRATING,
};
use crate::physics_boomer::{
    hybrid_raycast, hybrid_raycast_portal_aware, BoomerMoveConfig, PlayerState, RailBeamVisual,
};
use crate::sdf_csg_world::{ArenaBiome, SdfCsgWorld};

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WeaponSlot {
    PlasmaRailgun = 0,
    PulseShotgun = 1,
    CsgCraterLauncher = 2,
    OcularReliquaryGaze = 3,
    IcosahedralWardCenser = 4,
    EscherAstrolabeRings = 5,
}

impl WeaponSlot {
    pub const ALL: [WeaponSlot; 6] = [
        Self::PlasmaRailgun,
        Self::PulseShotgun,
        Self::CsgCraterLauncher,
        Self::OcularReliquaryGaze,
        Self::IcosahedralWardCenser,
        Self::EscherAstrolabeRings,
    ];

    pub fn from_index(i: usize) -> Self {
        match i % 6 {
            0 => Self::PlasmaRailgun,
            1 => Self::PulseShotgun,
            2 => Self::CsgCraterLauncher,
            3 => Self::OcularReliquaryGaze,
            4 => Self::IcosahedralWardCenser,
            _ => Self::EscherAstrolabeRings,
        }
    }

    pub fn next(self) -> Self {
        Self::from_index((self as usize) + 1)
    }

    pub fn prev(self) -> Self {
        Self::from_index((self as usize) + 5)
    }

    pub fn hud_tag(self) -> &'static str {
        match self {
            Self::PlasmaRailgun => "1:RAIL",
            Self::PulseShotgun => "2:SHOT",
            Self::CsgCraterLauncher => "3:CSG",
            Self::OcularReliquaryGaze => "4:GAZE",
            Self::IcosahedralWardCenser => "5:WARD",
            Self::EscherAstrolabeRings => "6:ASTR",
        }
    }
}

/// Autonomous floating 20-face polyhedral Geodesic Ward Turret deployed by `5:WARD`!
#[derive(Copy, Clone, Debug)]
pub struct DeployedWardTurret {
    pub pos: Vec3,
    pub ttl: f32,
    pub zap_cooldown: f32,
    pub spin_phase: f32,
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    CyberDrone = 0,
    StrikerMech = 1,
    ArtilleryTurret = 2,
    OmegaOverlord = 3,
    SkitterSpider = 4,
    VoidWraith = 5,
}

impl EnemyKind {
    pub const ALL: [EnemyKind; 6] = [
        Self::CyberDrone,
        Self::StrikerMech,
        Self::ArtilleryTurret,
        Self::OmegaOverlord,
        Self::SkitterSpider,
        Self::VoidWraith,
    ];

    pub fn from_index(idx: usize) -> Self {
        Self::ALL[idx % 6]
    }

    pub fn max_hp(self) -> f32 {
        match self {
            Self::CyberDrone => 70.0,
            Self::StrikerMech => 145.0,
            Self::ArtilleryTurret => 190.0,
            Self::OmegaOverlord => 480.0,
            Self::SkitterSpider => 95.0,
            Self::VoidWraith => 165.0,
        }
    }

    pub fn hit_radius(self) -> f32 {
        match self {
            Self::CyberDrone => 0.95,
            Self::StrikerMech => 1.25,
            Self::ArtilleryTurret => 1.35,
            Self::OmegaOverlord => 2.15,
            Self::SkitterSpider => 1.08,
            Self::VoidWraith => 1.22,
        }
    }

    pub fn score_value(self) -> u32 {
        match self {
            Self::CyberDrone => 100,
            Self::StrikerMech => 200,
            Self::ArtilleryTurret => 250,
            Self::OmegaOverlord => 750,
            Self::SkitterSpider => 165,
            Self::VoidWraith => 240,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::CyberDrone => "DRONE",
            Self::StrikerMech => "STRIKER",
            Self::ArtilleryTurret => "SENTINEL",
            Self::OmegaOverlord => "OVERLORD",
            Self::SkitterSpider => "ARACHNE",
            Self::VoidWraith => "WRAITH",
        }
    }

    pub fn codex_title(self) -> &'static str {
        match self {
            Self::CyberDrone => "OCULAR SERAPH INTERCEPTOR",
            Self::StrikerMech => "OSSUARY MANTIS STALKER",
            Self::ArtilleryTurret => "ESCHER OPHANIM RELIQUARY",
            Self::OmegaOverlord => "POLYHEDRAL ARCHON PRAETORIAN",
            Self::SkitterSpider => "ARACHNE REBAR WEAVER",
            Self::VoidWraith => "COGNITIVE PHASE WEAVER",
        }
    }

    /// Milestone v2.4 Two-Faction Ecosystem Classification:
    /// - `EnemyFaction::BlacksiteWardens`: Automated Ocular/Ophanim/Archon security constructs
    /// - `EnemyFaction::OssuarySwarm`: Feral calcified Mantis/Arachne/Phase-Weaver breachers
    #[inline]
    pub fn faction(self) -> EnemyFaction {
        match self {
            Self::CyberDrone | Self::ArtilleryTurret | Self::OmegaOverlord => {
                EnemyFaction::BlacksiteWardens
            }
            Self::StrikerMech | Self::SkitterSpider | Self::VoidWraith => {
                EnemyFaction::OssuarySwarm
            }
        }
    }
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EnemyFaction {
    BlacksiteWardens = 1,
    OssuarySwarm = 2,
}

impl EnemyFaction {
    #[inline]
    pub fn bolt_tag_byte(self) -> u8 {
        match self {
            Self::BlacksiteWardens => 0x40,
            Self::OssuarySwarm => 0x80,
        }
    }

    #[inline]
    pub fn from_bolt_tag(tag: u8) -> Option<Self> {
        if (tag & 0x40) != 0 {
            Some(Self::BlacksiteWardens)
        } else if (tag & 0x80) != 0 {
            Some(Self::OssuarySwarm)
        } else {
            None
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct EnemyAgent {
    pub kind: EnemyKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub fire_cooldown: f32,
    pub phase_seed: f32,
    pub hurt_flash: f32,
}

impl EnemyAgent {
    /// Returns `true` once the outer Polyhedral Geodesic Steel Cage (`upper 50% HP`) has been
    /// blasted off, exposing the inner pulsing Ossuary Bone & Bioluminescent Flesh Core!
    #[inline]
    pub fn is_core_exposed(&self) -> bool {
        self.hp <= self.max_hp * 0.5001
    }

    #[inline]
    pub fn armor_fraction(&self) -> f32 {
        let half = (self.max_hp * 0.5).max(1.0);
        ((self.hp - half) / half).clamp(0.0, 1.0)
    }
}

/// Physical flying, spinning 3D `.OBJ` Geodesic Titan Steel armor shard detached on cage shatter!
#[derive(Copy, Clone, Debug)]
pub struct ArmorDebrisShard {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub spin_rate: f32,
    pub scale: f32,
    pub ttl: f32,
    pub hue: f32,
}

/// Milestone v1.8 Physical 3D `.OBJ` Reinforced Concrete & Twisted Rebar Rubble Chunk ejected by
/// CSG wall breaches, back-face wall spalling, and collapsing urban facades (deals shrapnel damage!).
#[derive(Copy, Clone, Debug)]
pub struct MasonryRubbleChunk {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub spin_rate: f32,
    pub scale: f32,
    pub ttl: f32,
    pub lethal_shrapnel: bool,
}

/// Milestone v1.8 Per-Agent Velocity-Coupled Gait, Hit-Stagger Flinch, Attack Windup & Lunge State.
#[derive(Copy, Clone, Debug, Default)]
pub struct EnemyLocomotionAnim {
    pub stride_phase: f32,
    pub hurt_stagger: f32,
    pub attack_windup: f32,
    pub lunge_timer: f32,
    pub bank_roll: f32,
}

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    PlayerBouncingCsgBomb = 0,
    EnemyPlasmaBolt = 1,
    EnemyMortarOrb = 2,
    PlayerTelekineticBoulder = 3,
    PlayerAstrolabeRazorRing = 4,
}

#[derive(Copy, Clone, Debug)]
pub struct Projectile {
    pub kind: ProjectileKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub ttl: f32,
    pub bounces_left: u8,
    pub damage: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct ArenaPickup {
    pub pos: Vec3,
    pub hp_bonus: f32,
    pub spin_phase: f32,
    pub ttl: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct HeldTkSlab {
    pub supercharged: bool,
    pub spin_phase: f32,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct CombatTemplateIds {
    pub drone_mesh: usize,
    pub striker_mesh: usize,
    pub turret_mesh: usize,
    pub overlord_mesh: usize,
    pub spider_mesh: usize,
    pub wraith_mesh: usize,
    pub drone_core_mesh: usize,
    pub striker_core_mesh: usize,
    pub turret_core_mesh: usize,
    pub overlord_core_mesh: usize,
    pub spider_core_mesh: usize,
    pub wraith_core_mesh: usize,
    pub drone_wing_mesh: usize,
    pub striker_scythe_mesh: usize,
    pub turret_gimbal_mesh: usize,
    pub overlord_halo_mesh: usize,
    pub spider_legs_mesh: usize,
    pub striker_limb_b_mesh: usize,
    pub spider_legs_b_mesh: usize,
    pub wraith_mantle_mesh: usize,
    pub armor_shard_mesh: usize,
    pub masonry_rubble_mesh: usize,
    pub projectile_mesh: usize,
    pub pickup_mesh: usize,
    pub tk_boulder_mesh: usize,
    pub ward_turret_mesh: usize,
    pub astrolabe_ring_proj_mesh: usize,
    pub user_prop_count: usize,
}

#[derive(Clone, Debug)]
pub struct CombatArenaState {
    pub active_weapon: WeaponSlot,
    pub player_hp: f32,
    pub score: u32,
    pub kills: u32,
    pub wave: u32,
    pub wave_intermission: f32,
    pub ai_enabled: bool,
    pub enemies: Vec<EnemyAgent>,
    pub projectiles: Vec<Projectile>,
    pub pickups: Vec<ArenaPickup>,
    pub tracer_beams: Vec<RailBeamVisual>,
    pub hitmarker_timer: f32,
    pub kill_flash_timer: f32,
    pub hurt_flash_timer: f32,
    pub pending_rumble: Option<(f32, f32, f32)>,
    pub custom_spawn: Option<(Vec3, f32)>,
    pub tpl_ids: CombatTemplateIds,
    // Milestone v1.2 Reality-Warper Spells, Cross-Hand Somatic Synergy & F3 Cognitive Visor State
    pub held_tk_slab: Option<HeldTkSlab>,
    pub tk_cooldown: f32,
    pub chrono_center: Vec3,
    pub chrono_radius: f32,
    pub chrono_timer: f32,
    pub chrono_energy: f32,
    pub suspended_flechettes: Vec<(Vec3, Vec3, f32)>,
    pub visor_active: bool,
    pub gaze_distortion: f32,
    pub synergy_flash_timer: f32,
    pub synergy_count: u32,
    // Milestone v1.4 Multi-Layer Destructible Enemy Anatomy, Astral Core Tether & Zero-Alloc GPU FX Ring
    pub armor_debris: Vec<ArmorDebrisShard>,
    pub armor_shatters: u32,
    pub astral_extractions: u32,
    pub astral_tether_visual: Option<(Vec3, Vec3, f32)>, // (hand_pos, core_pos, timer)
    pub fx_ring: GpuFxRingBuffer,
    pub pending_combat_logs: Vec<String>,
    // Milestone v1.7 Ancient Artifact Arsenal State (`4:GAZE` Petrification & `5:WARD` Geodesic Turrets)
    pub petrify_ledger: Vec<(u32, f32, f32)>,
    pub petrify_shatters: u32,
    pub ward_turrets: Vec<DeployedWardTurret>,
    pub ward_chain_zaps: u32,
    pub ward_log_cooldown: f32,
    // Milestone v1.8 Upgraded Structural Breach Shrapnel & Tactical Enemy Gait/Stagger Ledger
    pub masonry_rubble: Vec<MasonryRubbleChunk>,
    pub structural_breaches: u32,
    pub wall_spall_breaches: u32,
    pub skyline_ringouts: u32,
    pub astrolabe_ricochets: u32,
    // Milestone v2.3 Upgrade Mastery Modifiers & Somatic Combo Counters
    pub weapon_damage_mult: f32,
    pub max_hp_ceiling: f32,
    pub extra_astrolabe_bounces: u8,
    pub singularity_whips: u32,
    pub boomerang_recalls: u32,
    pub recalled_hit_mask: u32,
    pub faction_skirmish_hits: u32,
    pub last_player_y: f32,
    pub current_biome: ArenaBiome,
    pub ai_tick_counter: u32,
    pub enemy_anim: Vec<EnemyLocomotionAnim>,
    rng_state: u32,
}

impl CombatArenaState {
    pub fn new(meshes: &mut MeshWorld, biome: ArenaBiome) -> Self {
        let tpl_ids = register_combat_obj_templates(meshes);
        let mut st = Self {
            active_weapon: WeaponSlot::PlasmaRailgun,
            player_hp: 100.0,
            score: 0,
            kills: 0,
            wave: 0,
            wave_intermission: 0.0,
            ai_enabled: true,
            enemies: Vec::with_capacity(32),
            projectiles: Vec::with_capacity(64),
            pickups: Vec::with_capacity(24),
            tracer_beams: Vec::with_capacity(16),
            hitmarker_timer: 0.0,
            kill_flash_timer: 0.0,
            hurt_flash_timer: 0.0,
            pending_rumble: None,
            custom_spawn: None,
            tpl_ids,
            held_tk_slab: None,
            tk_cooldown: 0.0,
            chrono_center: Vec3::ZERO,
            chrono_radius: 12.5,
            chrono_timer: 0.0,
            chrono_energy: 1.0,
            suspended_flechettes: Vec::with_capacity(32),
            visor_active: false,
            gaze_distortion: 0.0,
            synergy_flash_timer: 0.0,
            synergy_count: 0,
            armor_debris: Vec::with_capacity(48),
            armor_shatters: 0,
            astral_extractions: 0,
            astral_tether_visual: None,
            fx_ring: GpuFxRingBuffer::new(),
            pending_combat_logs: Vec::with_capacity(16),
            petrify_ledger: Vec::with_capacity(16),
            petrify_shatters: 0,
            ward_turrets: Vec::with_capacity(4),
            ward_chain_zaps: 0,
            ward_log_cooldown: 0.0,
            masonry_rubble: Vec::with_capacity(32),
            structural_breaches: 0,
            wall_spall_breaches: 0,
            skyline_ringouts: 0,
            astrolabe_ricochets: 0,
            weapon_damage_mult: 1.0,
            max_hp_ceiling: 150.0,
            extra_astrolabe_bounces: 0,
            singularity_whips: 0,
            boomerang_recalls: 0,
            recalled_hit_mask: 0,
            faction_skirmish_hits: 0,
            last_player_y: 0.0,
            current_biome: biome,
            ai_tick_counter: 0,
            enemy_anim: Vec::with_capacity(32),
            rng_state: 0xA53C_9E17,
        };
        st.spawn_next_wave(biome);
        st
    }

    pub fn reset_for_biome(&mut self, biome: ArenaBiome) {
        self.current_biome = biome;
        self.player_hp = 100.0;
        self.enemies.clear();
        self.projectiles.clear();
        self.pickups.clear();
        self.tracer_beams.clear();
        self.wave = 0;
        self.wave_intermission = 0.0;
        self.hurt_flash_timer = 0.0;
        self.held_tk_slab = None;
        self.tk_cooldown = 0.0;
        self.chrono_timer = 0.0;
        self.chrono_energy = 1.0;
        self.suspended_flechettes.clear();
        self.gaze_distortion = 0.0;
        self.synergy_flash_timer = 0.0;
        self.armor_debris.clear();
        self.astral_tether_visual = None;
        self.petrify_ledger.clear();
        self.ward_turrets.clear();
        self.ward_log_cooldown = 0.0;
        self.masonry_rubble.clear();
        self.last_player_y = 0.0;
        self.enemy_anim.clear();
        self.fx_ring.clear();
        self.pending_combat_logs.clear();
        self.custom_spawn = None;
        if self.ai_enabled {
            self.spawn_next_wave(biome);
        }
    }

    pub fn toggle_peaceful_mode(&mut self, biome: ArenaBiome) -> bool {
        self.ai_enabled = !self.ai_enabled;
        if !self.ai_enabled {
            self.enemies.clear();
            self.projectiles.clear();
        } else if self.enemies.is_empty() {
            self.spawn_next_wave(biome);
        }
        self.ai_enabled
    }

    fn next_rand01(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        ((self.rng_state >> 8) as f32) / 16_777_216.0
    }

    fn push_rumble(&mut self, low: f32, high: f32, dur: f32) {
        match self.pending_rumble {
            Some((el, eh, ed)) => {
                self.pending_rumble = Some((el.max(low), eh.max(high), ed.max(dur)));
            }
            None => {
                self.pending_rumble = Some((low, high, dur));
            }
        }
    }

    pub fn spawn_next_wave(&mut self, biome: ArenaBiome) {
        self.current_biome = biome;
        self.wave += 1;
        let w = self.wave;
        let count = (3 + w as usize).min(10);
        let radius = match biome {
            ArenaBiome::CyberColosseum => 17.5,
            ArenaBiome::MoltenForgeVault => 13.5,
            ArenaBiome::InfiniteDysonTrenches => 16.0,
            ArenaBiome::NavierFallsCity => 15.5,
            ArenaBiome::EventInfinityAbyss => 11.8,
        };
        let base_y = match biome {
            ArenaBiome::MoltenForgeVault => 3.5,
            _ => 0.4,
        };

        for i in 0..count {
            let ang = (i as f32) * std::f32::consts::TAU / (count as f32) + (w as f32) * 0.45;
            let (s, c) = ang.sin_cos();
            let kind = if (w % 3 == 0) && i == 0 {
                EnemyKind::OmegaOverlord
            } else if w == 1 {
                match i % 4 {
                    0 => EnemyKind::CyberDrone,
                    1 => EnemyKind::StrikerMech,
                    2 => EnemyKind::ArtilleryTurret,
                    _ => EnemyKind::SkitterSpider,
                }
            } else {
                match i % 5 {
                    0 => EnemyKind::CyberDrone,
                    1 => EnemyKind::StrikerMech,
                    2 => EnemyKind::ArtilleryTurret,
                    3 => EnemyKind::SkitterSpider,
                    _ => EnemyKind::VoidWraith,
                }
            };
            let spawn_y = match kind {
                EnemyKind::CyberDrone => base_y + 4.8 + (i as f32 % 2.0) * 1.6,
                EnemyKind::VoidWraith => base_y + 1.85 + (i as f32 % 2.0) * 0.65,
                EnemyKind::OmegaOverlord => base_y + 2.2,
                _ => base_y + 0.5,
            };
            let hp = kind.max_hp() * (1.0 + ((w.saturating_sub(1)) as f32) * 0.12);
            let spawn_pos = if biome == ArenaBiome::NavierFallsCity {
                // Milestone v1.9 Altitude-Adaptive 4-Stratum Urban & Skyline Squad Distribution!
                // When Turyn fights on the rooftops (`last_player_y >= 8.5m`) or from Wave 2+, squads deploy
                // across Podium Avenues (11.6m), Penthouse Plazas/Skybridge/Dam Crest (19.6m) & Spire Helipads (26.8m)!
                let rooftop_focus = self.last_player_y >= 8.5;
                let tier_sel = if rooftop_focus {
                    (i + (w as usize)) % 4 // 0=Podium 11.6m, 1=Penthouse/Skybridge 19.6m, 2=Spire Helipad 26.8m, 3=Dam Crest 19.6m
                } else if w >= 2 && (i % 3 == 2) {
                    i % 2 // Mix rooftop snipers/flankers into street waves from Wave 2+!
                } else {
                    99 // Ground boulevards & y=5.2m overpass
                };
                let sx = if (i & 1) == 0 { -1.0f32 } else { 1.0f32 };
                match tier_sel {
                    0 => Vec3::new(
                        sx * 19.6,
                        11.6 + spawn_y,
                        -18.0 + ((i as f32) * 12.0) % 36.0,
                    ),
                    1 => {
                        if i % 3 == 0 {
                            Vec3::new((i as f32 - 2.0) * 3.2, 19.6 + spawn_y, 0.0) // 43m Cross-Gorge 19.6m Skybridge!
                        } else {
                            Vec3::new(sx * 21.6, 19.6 + spawn_y, if (i & 2) == 0 { -18.0 } else { 18.0 })
                        }
                    }
                    2 => Vec3::new(
                        sx * 24.4,
                        26.8 + spawn_y,
                        if (i & 2) == 0 { -18.0 } else { 18.0 },
                    ),
                    3 => Vec3::new(
                        ((i as f32) - 2.5) * 5.5,
                        19.6 + spawn_y,
                        40.5, // North Hydro-Dam Waterfall Crest Promenade!
                    ),
                    _ => {
                        let lane_x = match i % 4 {
                            0 => -10.2,
                            1 => 10.2,
                            2 => -14.8,
                            _ => 0.0,
                        };
                        let lane_z = match i % 4 {
                            3 => if (i & 4) == 0 { -13.0 } else { 1.0 },
                            _ => -10.0 + ((i as f32) * 5.2) % 24.0,
                        };
                        let overpass_y = if (i % 4 == 3) && (i & 4) != 0 { 5.2 } else { 0.0 };
                        Vec3::new(lane_x, overpass_y + spawn_y, lane_z)
                    }
                }
            } else {
                Vec3::new(c * radius, spawn_y, s * radius + 2.0)
            };
            self.enemies.push(EnemyAgent {
                kind,
                pos: spawn_pos,
                vel: Vec3::ZERO,
                yaw: ang + std::f32::consts::PI,
                hp,
                max_hp: hp,
                fire_cooldown: 1.0 + (i as f32) * 0.35,
                phase_seed: (i as f32) * 1.7,
                hurt_flash: 0.0,
            });
        }
    }

    pub fn controller_aim_assist_delta(&self, eye: Vec3, yaw: f32, pitch: f32) -> (f32, f32) {
        if self.enemies.is_empty() {
            return (0.0, 0.0);
        }
        let (fwd, right, up) = camera_basis_from_yaw_pitch(yaw, pitch);
        let mut best_dot = 0.965f32;
        let mut pull_yaw = 0.0f32;
        let mut pull_pitch = 0.0f32;
        for e in &self.enemies {
            let aim_pt = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.55, 0.0);
            let to_e = aim_pt - eye;
            let dist = to_e.len();
            if !(2.0..48.0).contains(&dist) {
                continue;
            }
            let dir = to_e * (1.0 / dist);
            let d = dir.dot(fwd);
            if d > best_dot {
                best_dot = d;
                pull_yaw = dir.dot(right) * 0.32;
                pull_pitch = dir.dot(up) * 0.24;
            }
        }
        (pull_yaw, pull_pitch)
    }

    pub fn append_dynamic_mesh_instances(&self, time_sec: f32, out: &mut Vec<MeshInstance>) {
        self.append_dynamic_mesh_instances_with_player(time_sec, None, out);
    }

    pub fn append_dynamic_mesh_instances_with_player(
        &self,
        time_sec: f32,
        player_pose: Option<(Vec3, f32, f32)>, // (eye_pos, yaw, pitch)
        out: &mut Vec<MeshInstance>,
    ) {
        let basis_pose = player_pose.map(|(eye, yaw, pitch)| {
            let (fwd, right, up) = camera_basis_from_yaw_pitch(yaw, pitch);
            (eye, yaw, fwd, right, up)
        });
        self.append_dynamic_mesh_instances_with_basis(time_sec, basis_pose, out);
    }

    pub fn append_dynamic_mesh_instances_with_basis(
        &self,
        time_sec: f32,
        player_basis: Option<(Vec3, f32, Vec3, Vec3, Vec3)>, // (eye, yaw, fwd, right, up)
        out: &mut Vec<MeshInstance>,
    ) {
        let chrono_on = self.chrono_timer > 0.0;
        let dense_squad = self.enemies.len() >= 6;
        let limb_lod_r2 = if dense_squad { 28.0 * 28.0 } else { 38.0 * 38.0 };
        for (e_i, e) in self.enemies.iter().enumerate() {
            if self.current_biome == ArenaBiome::NavierFallsCity {
                if let Some((peye, _, _, _, _)) = player_basis {
                    if is_enemy_occluded_in_navier(peye, e.pos) {
                        continue;
                    }
                }
            }
            let anim = self.enemy_anim.get(e_i).copied().unwrap_or_default();
            let (cage_idx, core_idx, limb_idx, sc) = match e.kind {
                EnemyKind::CyberDrone => (
                    self.tpl_ids.drone_mesh,
                    self.tpl_ids.drone_core_mesh,
                    self.tpl_ids.drone_wing_mesh,
                    0.98,
                ),
                EnemyKind::StrikerMech => (
                    self.tpl_ids.striker_mesh,
                    self.tpl_ids.striker_core_mesh,
                    self.tpl_ids.striker_scythe_mesh,
                    0.88,
                ),
                EnemyKind::ArtilleryTurret => (
                    self.tpl_ids.turret_mesh,
                    self.tpl_ids.turret_core_mesh,
                    self.tpl_ids.turret_gimbal_mesh,
                    0.96,
                ),
                EnemyKind::OmegaOverlord => (
                    self.tpl_ids.overlord_mesh,
                    self.tpl_ids.overlord_core_mesh,
                    self.tpl_ids.overlord_halo_mesh,
                    1.52,
                ),
                EnemyKind::SkitterSpider => (
                    self.tpl_ids.spider_mesh,
                    self.tpl_ids.spider_core_mesh,
                    self.tpl_ids.spider_legs_mesh,
                    0.96,
                ),
                EnemyKind::VoidWraith => (
                    self.tpl_ids.wraith_mesh,
                    self.tpl_ids.wraith_core_mesh,
                    self.tpl_ids.wraith_mantle_mesh,
                    0.98,
                ),
            };
            let in_chrono = chrono_on && (e.pos - self.chrono_center).len() <= self.chrono_radius;
            let anim_t = if in_chrono { time_sec * 0.18 } else { time_sec };
            let exposed = e.is_core_exposed();
            let core_pulse = 0.86 + 0.12 * (anim_t * 9.5 + e.phase_seed).sin();
            let core_hue = if e.hurt_flash > 0.01 {
                0.96
            } else if exposed {
                core_pulse
            } else {
                0.78
            };
            // Milestone v1.8 Velocity-Coupled Stride Bob, Hit-Stagger Flinch & Attack Windup Pose!
            let h_spd = Vec3::new(e.vel.x, 0.0, e.vel.z).len();
            let stride_arg = if anim.stride_phase > 0.001 {
                anim.stride_phase
            } else {
                anim_t * (2.2 + h_spd * 1.15) + e.phase_seed
            };
            let stride_s = stride_arg.sin();
            let stride_amp = (h_spd / 5.5).clamp(0.18, 1.0) * if exposed { 1.30 } else { 1.0 };
            let (sy_e, cy_e) = e.yaw.sin_cos();
            let fwd_e = Vec3::new(sy_e, 0.0, cy_e);
            let right_e = Vec3::new(cy_e, 0.0, -sy_e);

            let hover_bob = match e.kind {
                EnemyKind::CyberDrone => (anim_t * 4.2 + e.phase_seed).sin() * 0.11,
                EnemyKind::VoidWraith => (anim_t * 3.1 + e.phase_seed).sin() * 0.16,
                EnemyKind::OmegaOverlord => (anim_t * 2.4 + e.phase_seed).sin() * 0.09,
                EnemyKind::StrikerMech => (stride_arg * 2.0).cos().abs() * 0.065 * stride_amp,
                EnemyKind::SkitterSpider => (stride_arg * 2.0).sin().abs() * 0.055 * stride_amp,
                EnemyKind::ArtilleryTurret => -anim.attack_windup * 0.08,
            };
            let foot_y = match e.kind {
                EnemyKind::CyberDrone | EnemyKind::OmegaOverlord => e.pos.y - 0.5 + hover_bob,
                EnemyKind::VoidWraith => e.pos.y - 0.35 + hover_bob,
                _ => e.pos.y + hover_bob,
            };
            // Physical Hit-Stagger Recoil & Lunge Forward Surge on torso base_pos + yaw!
            let stagger_recoil = (anim.hurt_stagger * 3.2).min(1.0);
            let lunge_surge = if anim.lunge_timer > 0.0 { 0.22 } else { 0.0 };
            let bank_shift = anim.bank_roll * 0.18;
            let base_pos = Vec3::new(e.pos.x, foot_y, e.pos.z)
                - fwd_e * (stagger_recoil * 0.18 - lunge_surge)
                + right_e * bank_shift;
            let body_yaw = e.yaw
                + stagger_recoil * ((e.phase_seed * 7.0).sin().signum() * 0.22)
                + anim.bank_roll * 0.16;

            // Layer 1 (Inner Anatomy): Pulsing Ossuary Rib-Bone & Bioluminescent Sinew Core (.OBJ)
            // Milestone v2.1: Beyond 68.0m when outer Geodesic Cage is intact (`!exposed`), elide hidden inner core!
            let core_cull_r = if self.current_biome == ArenaBiome::NavierFallsCity || self.enemies.len() >= 5 {
                44.0
            } else {
                68.0
            };
            let show_inner_core = exposed
                || player_basis
                    .map(|(peye, _, _, _, _)| (e.pos - peye).len_sq() <= core_cull_r * core_cull_r)
                    .unwrap_or(true);
            if show_inner_core {
                let core_sc = if exposed {
                    sc * (1.03 + 0.045 * (anim_t * 10.0 + e.phase_seed).sin())
                } else {
                    sc * 0.94
                };
                out.push(MeshInstance::new(
                    core_idx,
                    base_pos,
                    body_yaw + if exposed { (anim_t * 5.0 + e.phase_seed).sin() * 0.07 } else { 0.0 },
                    core_sc,
                    core_hue,
                ));
            }

            // Layer 2 (Outer Anatomy): Detachable Polyhedral Geodesic Steel Cage (.OBJ) — vanishes when shattered!
            let base_hue = match e.kind {
                EnemyKind::CyberDrone => 0.58,
                EnemyKind::StrikerMech => 0.06,
                EnemyKind::ArtilleryTurret => 0.16,
                EnemyKind::OmegaOverlord => 0.82,
                EnemyKind::SkitterSpider => 0.32,
                EnemyKind::VoidWraith => 0.74,
            };
            let cage_hue = if e.hurt_flash > 0.01 {
                0.92
            } else if anim.attack_windup > 0.05 {
                0.98
            } else if in_chrono {
                0.94
            } else {
                base_hue
            };
            if !exposed {
                out.push(MeshInstance::new(cage_idx, base_pos, body_yaw, sc, cage_hue));
            }

            // Layer 3 (120 Hz Articulated Appendages — Upgraded v1.8 Dual-Phase Bipedal & Hexapod Tripod Stride!):
            let keep_limb_when_exposed =
                matches!(e.kind, EnemyKind::SkitterSpider | EnemyKind::StrikerMech);
            let within_limb_lod = player_basis
                .map(|(peye, _, _, _, _)| (e.pos - peye).len_sq() <= limb_lod_r2)
                .unwrap_or(true);
            if (!exposed || keep_limb_when_exposed) && within_limb_lod {
                let limb_hue = if exposed { core_hue } else { cage_hue };
                match e.kind {
                    EnemyKind::StrikerMech => {
                        // True Alternating Left/Right Bipedal Digitigrade Stride + Scythe Windup/Lunge!
                        let swing = stride_s * 0.28 * stride_amp;
                        let step_fwd = stride_s * 0.22 * stride_amp;
                        let lift_l = stride_s.max(0.0) * 0.11 * stride_amp;
                        let lift_r = (-stride_s).max(0.0) * 0.11 * stride_amp;
                        let windup_flare = anim.attack_windup * 0.42 - if anim.lunge_timer > 0.0 { 0.34 } else { 0.0 };
                        out.push(MeshInstance::new(
                            self.tpl_ids.striker_scythe_mesh,
                            base_pos + fwd_e * step_fwd + Vec3::new(0.0, lift_l, 0.0),
                            body_yaw + swing - windup_flare,
                            sc,
                            limb_hue,
                        ));
                        out.push(MeshInstance::new(
                            self.tpl_ids.striker_limb_b_mesh,
                            base_pos - fwd_e * step_fwd + Vec3::new(0.0, lift_r, 0.0),
                            body_yaw - swing + windup_flare,
                            sc,
                            limb_hue,
                        ));
                    }
                    EnemyKind::SkitterSpider => {
                        // Biologically Faithful 3+3 Hexapod Alternating Tripod Gait (Tripod A vs Tripod B)!
                        let trip_swing = stride_s * 0.23 * stride_amp;
                        let trip_fwd = stride_s * 0.19 * stride_amp;
                        let lift_a = stride_s.max(0.0) * 0.12 * stride_amp;
                        let lift_b = (-stride_s).max(0.0) * 0.12 * stride_amp;
                        out.push(MeshInstance::new(
                            self.tpl_ids.spider_legs_mesh,
                            base_pos + fwd_e * trip_fwd + Vec3::new(0.0, lift_a, 0.0),
                            body_yaw + trip_swing,
                            sc,
                            limb_hue,
                        ));
                        out.push(MeshInstance::new(
                            self.tpl_ids.spider_legs_b_mesh,
                            base_pos - fwd_e * trip_fwd + Vec3::new(0.0, lift_b, 0.0),
                            body_yaw - trip_swing,
                            sc,
                            limb_hue,
                        ));
                    }
                    EnemyKind::CyberDrone => {
                        let wing_f = 1.0 + anim.attack_windup * 1.5;
                        out.push(MeshInstance::new(
                            limb_idx,
                            base_pos + Vec3::new(0.0, 0.035 * (anim_t * 9.0 + e.phase_seed).cos(), 0.0),
                            body_yaw + 0.19 * wing_f * (anim_t * 9.0 + e.phase_seed).sin(),
                            sc,
                            limb_hue,
                        ));
                    }
                    EnemyKind::ArtilleryTurret => {
                        let spin_boost = anim_t * 2.35 + anim.attack_windup * 3.6 + e.phase_seed;
                        out.push(MeshInstance::new(
                            limb_idx,
                            base_pos + Vec3::new(0.0, 0.05 * (anim_t * 3.2 + e.phase_seed).sin(), 0.0),
                            spin_boost,
                            sc * (1.0 + anim.attack_windup * 0.06),
                            limb_hue,
                        ));
                    }
                    EnemyKind::OmegaOverlord => {
                        out.push(MeshInstance::new(
                            limb_idx,
                            base_pos + Vec3::new(0.0, 0.08 * (anim_t * 2.5 + e.phase_seed).cos(), 0.0),
                            -anim_t * 1.75 - anim.attack_windup * 2.2 + e.phase_seed,
                            sc * (1.0 + anim.attack_windup * 0.05),
                            limb_hue,
                        ));
                    }
                    EnemyKind::VoidWraith => {
                        out.push(MeshInstance::new(
                            limb_idx,
                            base_pos + Vec3::new(0.0, 0.10 * (anim_t * 3.8 + e.phase_seed).cos(), 0.0),
                            -anim_t * 2.55 + e.phase_seed,
                            sc,
                            limb_hue,
                        ));
                    }
                }
            }
        }

        // Physical flying & tumbling 3D `.OBJ` Geodesic Steel Armor Shards from shattered cages!
        for sh in &self.armor_debris {
            out.push(MeshInstance::new(
                self.tpl_ids.armor_shard_mesh,
                sh.pos,
                sh.yaw,
                sh.scale,
                sh.hue,
            ));
        }

        // Milestone v1.8 Physical Flying 3D `.OBJ` Concrete & Rebar Masonry Rubble Chunks!
        for rb in &self.masonry_rubble {
            out.push(MeshInstance::new(
                self.tpl_ids.masonry_rubble_mesh,
                rb.pos,
                rb.yaw,
                rb.scale,
                if rb.lethal_shrapnel { 0.12 } else { 0.04 },
            ));
        }

        for p in &self.projectiles {
            match p.kind {
                ProjectileKind::PlayerTelekineticBoulder => {
                    out.push(MeshInstance::new(
                        self.tpl_ids.tk_boulder_mesh,
                        p.pos,
                        time_sec * 7.5,
                        0.82,
                        if p.damage > 200.0 { 0.92 } else { 0.25 },
                    ));
                }
                ProjectileKind::PlayerAstrolabeRazorRing => {
                    let bank_glow = if p.bounces_left < 3 { 0.74 } else { 0.36 };
                    out.push(MeshInstance::new(
                        self.tpl_ids.astrolabe_ring_proj_mesh,
                        p.pos,
                        time_sec * 18.0,
                        0.76,
                        bank_glow,
                    ));
                }
                _ => {
                    let (sc, hue) = match p.kind {
                        ProjectileKind::PlayerBouncingCsgBomb => (0.42, 0.08),
                        ProjectileKind::EnemyPlasmaBolt => (0.28, 0.78),
                        ProjectileKind::EnemyMortarOrb => (0.48, 0.90),
                        ProjectileKind::PlayerTelekineticBoulder
                        | ProjectileKind::PlayerAstrolabeRazorRing => (0.82, 0.25),
                    };
                    out.push(MeshInstance::new(
                        self.tpl_ids.projectile_mesh,
                        p.pos,
                        time_sec * 6.0,
                        sc,
                        hue,
                    ));
                }
            }
        }

        // Suspended tungsten Chrono-Flechettes hanging poised inside the SUPERHOT Chrono-Shear Dome!
        if chrono_on {
            for (fi, &(fpos, fdir, _)) in self.suspended_flechettes.iter().enumerate() {
                let fyaw = fdir.x.atan2(fdir.z) + (fi as f32) * 0.2;
                out.push(MeshInstance::new(
                    self.tpl_ids.projectile_mesh,
                    fpos,
                    fyaw + time_sec * 1.2,
                    0.20,
                    0.95,
                ));
            }
        }

        // Held Telekinetic Monolith Slab hovering in front of Turyn's Left Somatic Spellhand!
        if let (Some(slab), Some((eye, yaw, fwd, right, up))) = (self.held_tk_slab, player_basis) {
            let bob = (time_sec * 4.2 + slab.spin_phase).sin() * 0.045;
            let hold_pos = eye - right * 0.64 + up * (0.14 + bob) + fwd * 1.65;
            out.push(MeshInstance::new(
                self.tpl_ids.tk_boulder_mesh,
                hold_pos,
                yaw + time_sec * (if slab.supercharged { 5.4 } else { 2.4 }),
                0.56,
                if slab.supercharged { 0.94 } else { 0.28 },
            ));
        }

        for wt in &self.ward_turrets {
            let bob = (time_sec * 3.8 + wt.spin_phase).sin() * 0.14;
            out.push(MeshInstance::new(
                self.tpl_ids.ward_turret_mesh,
                Vec3::new(wt.pos.x, wt.pos.y + bob, wt.pos.z),
                time_sec * 2.9 + wt.spin_phase,
                0.78,
                if wt.zap_cooldown > 0.38 { 0.94 } else { 0.54 },
            ));
        }

        for pk in &self.pickups {
            let bob = (time_sec * 3.5 + pk.spin_phase).sin() * 0.18;
            out.push(MeshInstance::new(
                self.tpl_ids.pickup_mesh,
                Vec3::new(pk.pos.x, pk.pos.y + 0.45 + bob, pk.pos.z),
                time_sec * 2.8 + pk.spin_phase,
                0.55,
                0.38,
            ));
        }
    }

    /// Milestone v1.2 Left-Hand Somatic Spell #1 (`X` Key / Xbox `LB`):
    /// - If not holding a boulder: Plucks an incoming enemy plasma/mortar projectile out of midair
    ///   (supercharging it!), OR carves a real `1.45m` CSG subtraction crater out of any SDF wall/floor
    ///   within `34m` and pulls a jagged `TK-MONOLITH-SLAB.OBJ` boulder into hovering telekinetic grip!
    /// - If already holding a boulder: Hurls `PlayerTelekineticBoulder` at `46 m/s`!
    pub fn cast_telekinetic_rip_or_throw(
        &mut self,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        _static_meshes: &MeshWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if self.tk_cooldown > 0.0 {
            return false;
        }
        let eye = player.eye_pos(cfg);
        let (cam_fwd, cam_right, cam_up) = player.camera_basis();

        if let Some(slab) = self.held_tk_slab.take() {
            self.tk_cooldown = 0.20;
            player.weapon_recoil = player.weapon_recoil.max(0.58);
            let launch_origin = eye - cam_right * 0.34 - cam_up * 0.10 + cam_fwd * 1.25;
            let aim_pt = eye + cam_fwd * 16.0;
            let launch_dir = (aim_pt - launch_origin).normalized_or(cam_fwd);
            let dmg = if slab.supercharged { 235.0 } else { 185.0 };
            self.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerTelekineticBoulder,
                pos: launch_origin,
                vel: launch_dir * 46.0 + player.grav_up * 0.45,
                ttl: 3.4,
                bounces_left: 0,
                damage: dmg,
            });
            sfx_out.push(SfxEvent::local(SfxKind::TelekineticThrow));
            self.push_rumble(0.60, 0.80, 0.13);
            return true;
        }

        // 1. Check for midair Enemy Projectile Pluck (extra generous 10.5m reach inside Chrono-Shear!)
        let pluck_range = if self.chrono_timer > 0.0 { 10.5 } else { 7.5 };
        let mut best_pluck: Option<(usize, f32)> = None;
        for (pi, p) in self.projectiles.iter().enumerate() {
            if p.kind == ProjectileKind::EnemyPlasmaBolt || p.kind == ProjectileKind::EnemyMortarOrb {
                let to_p = p.pos - eye;
                let dist = to_p.len();
                if dist > 0.3 && dist <= pluck_range {
                    let align = (to_p * (1.0 / dist)).dot(cam_fwd);
                    if align > 0.84 && best_pluck.map(|(_, bd)| dist < bd).unwrap_or(true) {
                        best_pluck = Some((pi, dist));
                    }
                }
            }
        }
        if let Some((p_idx, _)) = best_pluck {
            let snatched = self.projectiles.swap_remove(p_idx);
            self.held_tk_slab = Some(HeldTkSlab {
                supercharged: true,
                spin_phase: 0.4,
            });
            self.tk_cooldown = 0.14;
            self.score += 75;
            sfx_out.push(SfxEvent::at(SfxKind::TelekineticRip, snatched.pos));
            self.push_rumble(0.50, 0.85, 0.12);
            return true;
        }

        // 2. Raycast against 3D SDF world up to 34.0m -> Carve live 1.45m CSG crater & rip slab!
        let rip_ray = Ray3::new(eye, cam_fwd);
        if let Some(hit) = world.raycast(rip_ray, 34.0) {
            world.push_combat_subtract_sphere(hit.point, 1.45);
            self.held_tk_slab = Some(HeldTkSlab {
                supercharged: false,
                spin_phase: hit.dist * 0.3,
            });
            self.tk_cooldown = 0.16;
            sfx_out.push(SfxEvent::at(SfxKind::TelekineticRip, hit.point));
            self.push_rumble(0.68, 0.55, 0.14);
            return true;
        }

        // 3. Open-sky fallback: condense an Astral Reality Slab from ambient dimensional faultlines!
        self.held_tk_slab = Some(HeldTkSlab {
            supercharged: false,
            spin_phase: 0.0,
        });
        self.tk_cooldown = 0.22;
        sfx_out.push(SfxEvent::local(SfxKind::TelekineticRip));
        self.push_rumble(0.40, 0.45, 0.10);
        true
    }

    /// Packs active GPU particles, scorch decals, flash lights & live flying projectile lights into Row 2!
    pub fn pack_fx_row2(&self, row2_out: &mut [[f32; 4]; crate::sdf_csg_world::MAX_CSG_BRUSHES]) {
        let mut proj_lights: [(Vec3, [f32; 3], f32); 8] = [(Vec3::ZERO, [0.0; 3], 0.0); 8];
        let mut pl_cnt = 0usize;
        for p in &self.projectiles {
            if pl_cnt >= 8 {
                break;
            }
            let (col, rng) = match p.kind {
                ProjectileKind::PlayerBouncingCsgBomb => ([0.35, 2.20, 1.45], 5.5),
                ProjectileKind::EnemyPlasmaBolt => ([1.95, 0.45, 2.25], 4.2),
                ProjectileKind::EnemyMortarOrb => ([2.35, 1.05, 0.25], 6.0),
                ProjectileKind::PlayerTelekineticBoulder => ([0.45, 2.35, 1.85], 6.5),
                ProjectileKind::PlayerAstrolabeRazorRing => ([1.75, 2.35, 0.75], 5.4),
            };
            proj_lights[pl_cnt] = (p.pos, col, rng);
            pl_cnt += 1;
        }
        self.fx_ring.pack_gpu_row2_into(&proj_lights[..pl_cnt], row2_out);
    }

    fn spawn_armor_shatter_debris(&mut self, center: Vec3, hit_radius: f32, count: usize) {
        for k in 0..count {
            if self.armor_debris.len() >= 48 {
                self.armor_debris.remove(0);
            }
            let ang = (k as f32) * std::f32::consts::TAU / (count.max(1) as f32)
                + self.next_rand01() * 0.45;
            let (s, c) = ang.sin_cos();
            let out_dir = Vec3::new(c, 0.35 + self.next_rand01() * 0.55, s).normalized();
            let spd = 6.5 + self.next_rand01() * 6.5;
            let spin_r = (self.next_rand01() - 0.5) * 16.0;
            let ttl_v = 2.3 + self.next_rand01() * 0.9;
            self.armor_debris.push(ArmorDebrisShard {
                pos: center + out_dir * (hit_radius * 0.55),
                vel: out_dir * spd,
                yaw: ang,
                spin_rate: spin_r,
                scale: (hit_radius * 0.34).clamp(0.26, 0.72),
                ttl: ttl_v,
                hue: if (k & 1) == 0 { 0.14 } else { 0.90 },
            });
        }
    }

    /// Milestone v1.4 *Ghostwire: Tokyo* Left-Hand Somatic Finisher (`K` / Contextual `F` / `Xbox R3` / `LT+LB`):
    /// Projects braided Astral Spectral Threads onto an anomaly whose outer Geodesic Steel Cage is shattered
    /// (`is_core_exposed()`), yanking and crushing its pulsing inner singularity core to restore `+45 HP`,
    /// `2.0` Directional Dash Charges, `+50%` Chrono-Shear Energy, and `+250` Style Score!
    pub fn cast_astral_core_extraction(
        &mut self,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        let eye = player.eye_pos(cfg);
        let (cam_fwd, cam_right, cam_up) = player.camera_basis();
        let hand_pos = eye - cam_right * 0.25 - cam_up * 0.13 + cam_fwd * 0.58;

        let mut best_target: Option<(usize, f32)> = None;
        for (idx, e) in self.enemies.iter().enumerate() {
            if !e.is_core_exposed() && e.hp > 48.0 {
                continue;
            }
            let core_pt = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.55, 0.0);
            let to_c = core_pt - eye;
            let dist = to_c.len();
            if !(0.6..=24.5).contains(&dist) {
                continue;
            }
            let align = (to_c * (1.0 / dist)).dot(cam_fwd);
            if align >= 0.70 {
                let metric = align * 28.0 - dist * 0.45;
                if best_target.map(|(_, bm)| metric > bm).unwrap_or(true) {
                    best_target = Some((idx, metric));
                }
            }
        }

        let t_idx = match best_target {
            Some((i, _)) => i,
            None => return false,
        };

        if t_idx < self.enemy_anim.len() {
            self.enemy_anim.swap_remove(t_idx);
        }
        let extracted = self.enemies.swap_remove(t_idx);
        let core_pos = extracted.pos + Vec3::new(0.0, extracted.kind.hit_radius() * 0.55, 0.0);
        self.kills += 1;
        self.astral_extractions += 1;
        self.synergy_count += 1;
        self.synergy_flash_timer = 0.42;
        self.kill_flash_timer = 0.30;
        self.hitmarker_timer = 0.24;
        self.score += extracted.kind.score_value() + 250;
        self.player_hp = (self.player_hp + 45.0).min(150.0);
        player.dash_charges = 2.0;
        player.weapon_recoil = player.weapon_recoil.max(0.48);
        if self.chrono_timer <= 0.0 {
            self.chrono_energy = (self.chrono_energy + 0.50).min(1.0);
        }

        // Emit 3 braided spectral tether strands + dedicated volumetric Astral Tether visual!
        self.astral_tether_visual = Some((hand_pos, core_pos, 0.40));
        for offset in [-0.16f32, 0.0, 0.16] {
            self.tracer_beams.push(RailBeamVisual {
                start: hand_pos + cam_right * (offset * 0.35),
                end: core_pos + cam_right * offset + cam_up * (offset * 0.5),
                timer: 0.34,
            });
        }
        self.spawn_armor_shatter_debris(core_pos, extracted.kind.hit_radius(), 6);
        self.fx_ring.emit_astral_extraction_burst(core_pos, hand_pos);
        self.pickups.push(ArenaPickup {
            pos: Vec3::new(extracted.pos.x, extracted.pos.y.max(0.25), extracted.pos.z),
            hp_bonus: 30.0,
            spin_phase: extracted.phase_seed,
            ttl: 18.0,
        });
        sfx_out.push(SfxEvent::at(SfxKind::AstralCoreExtract, core_pos));
        self.push_rumble(0.85, 1.00, 0.22);
        self.pending_combat_logs.push(format!(
            "ASTRAL CORE PULLED: {} (+45HP +2DSH +250)",
            extracted.kind.short_label()
        ));
        true
    }

    /// Milestone v1.2 Left-Hand Somatic Spell #2 (`T` Key / Xbox `X` Button):
    /// Deploys or snap-collapses a `12.5m` *SUPERHOT* Chrono-Shear Time-Dilation Dome (`15%` enemy/bolt dt)!
    pub fn toggle_chrono_shear(
        &mut self,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if self.chrono_timer > 0.0 {
            let refund = (self.chrono_timer / 5.0).clamp(0.0, 1.0) * 0.25;
            self.chrono_timer = 0.0;
            self.chrono_energy = (self.chrono_energy + refund).min(1.0);
            self.release_suspended_flechettes(sfx_out);
            sfx_out.push(SfxEvent::at(SfxKind::ChronoShearPulse, self.chrono_center));
            self.push_rumble(0.55, 0.85, 0.12);
            return false;
        }
        if self.chrono_energy < 0.35 {
            return false;
        }
        let eye = player.eye_pos(cfg);
        let (cam_fwd, _, _) = player.camera_basis();
        self.chrono_center = eye + cam_fwd * 3.5;
        self.chrono_radius = 12.5;
        self.chrono_timer = 5.0 * self.chrono_energy.clamp(0.4, 1.0);
        self.chrono_energy = 0.0;
        self.suspended_flechettes.clear();
        sfx_out.push(SfxEvent::at(SfxKind::ChronoShearPulse, self.chrono_center));
        self.push_rumble(0.45, 0.90, 0.15);
        true
    }

    fn release_suspended_flechettes(&mut self, sfx_out: &mut Vec<SfxEvent>) {
        if self.suspended_flechettes.is_empty() {
            return;
        }
        let shards: Vec<(Vec3, Vec3, f32)> = self.suspended_flechettes.drain(..).collect();
        if self.enemies.is_empty() {
            return;
        }
        let mut triggered_synergy = false;
        for (s_pos, s_dir, s_dmg) in shards {
            // Find nearest anomaly inside (or near) the collapsing Chrono-Shear dome!
            let mut best_e: Option<(usize, f32)> = None;
            for (ei, e) in self.enemies.iter().enumerate() {
                let d_dome = (e.pos - self.chrono_center).len();
                if d_dome <= self.chrono_radius + 3.5 {
                    let d_s = (e.pos - s_pos).len();
                    if best_e.map(|(_, bd)| d_s < bd).unwrap_or(true) {
                        best_e = Some((ei, d_s));
                    }
                }
            }
            if let Some((e_idx, _)) = best_e {
                let target_pt = self.enemies[e_idx].pos
                    + Vec3::new(0.0, self.enemies[e_idx].kind.hit_radius() * 0.5, 0.0);
                let dir = (target_pt - s_pos).normalized_or(s_dir);
                self.tracer_beams.push(RailBeamVisual {
                    start: s_pos,
                    end: target_pt,
                    timer: 0.24,
                });
                self.damage_enemy(e_idx, s_dmg, dir * 5.0, sfx_out);
                triggered_synergy = true;
            }
        }
        if triggered_synergy {
            self.synergy_count += 1;
            self.synergy_flash_timer = 0.35;
            self.score += 200;
            self.push_rumble(0.85, 0.95, 0.18);
        }
    }

    /// Cross-Hand Somatic Synergy #1 (`Slab-Shrapnel Rail Detonation`):
    /// Shooting your own airborne `PlayerTelekineticBoulder` detonates an `8.5m` supersonic shrapnel burst!
    fn detonate_synergy_slab_shrapnel(
        &mut self,
        boulder_pt: Vec3,
        world: &mut SdfCsgWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        world.push_combat_subtract_sphere(boulder_pt, 2.35);
        self.fx_ring.emit_csg_explosion_fx(boulder_pt, 2.35);
        self.pending_combat_logs
            .push("SOMATIC SYNERGY: SLAB-SHRAPNEL RAIL DETONATION (+300 SCR)".to_string());
        self.synergy_count += 1;
        self.synergy_flash_timer = 0.38;
        self.score += 300;
        sfx_out.push(SfxEvent::at(SfxKind::CsgCarveBlast, boulder_pt));
        sfx_out.push(SfxEvent::at(SfxKind::ChronoShearPulse, boulder_pt));
        self.push_rumble(0.95, 1.00, 0.22);

        // Emit 8 radial supersonic tungsten-slag shrapnel tracer beams!
        for k in 0..8 {
            let ang = (k as f32) * std::f32::consts::TAU / 8.0;
            let (s, c) = ang.sin_cos();
            let dir = Vec3::new(c, 0.18 * ((k & 1) as f32 * 2.0 - 1.0), s).normalized();
            self.tracer_beams.push(RailBeamVisual {
                start: boulder_pt,
                end: boulder_pt + dir * 7.2,
                timer: 0.26,
            });
        }

        for idx in (0..self.enemies.len()).rev() {
            let to_e = self.enemies[idx].pos - boulder_pt;
            let de = to_e.len();
            if de <= 8.5 {
                let falloff = (1.0 - de / 9.8).clamp(0.42, 1.0);
                let kb = to_e.normalized_or(Vec3::UP) * (19.0 * falloff) + Vec3::new(0.0, 6.5, 0.0);
                self.damage_enemy(idx, 260.0 * falloff, kb, sfx_out);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn handle_player_weapons(
        &mut self,
        fire_primary: bool,
        fire_quick_csg: bool,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        static_meshes: &MeshWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let eye = player.eye_pos(cfg);
        let (cam_fwd, cam_right, cam_up) = player.camera_basis();
        let muzzle = eye + cam_right * 0.25 - cam_up * 0.16 + cam_fwd * 0.65;

        let recalled_discs = if fire_quick_csg
            && self.active_weapon == WeaponSlot::EscherAstrolabeRings
        {
            self.recall_active_astrolabe_discs(player, cfg, sfx_out)
        } else {
            0
        };
        if recalled_discs > 0 {
            player.csg_cooldown = 0.20;
        }
        let wants_csg_bomb = (fire_quick_csg && recalled_discs == 0)
            || (fire_primary && self.active_weapon == WeaponSlot::CsgCraterLauncher);
        if wants_csg_bomb && player.csg_cooldown <= 0.0 {
            player.csg_cooldown = 0.28;
            player.weapon_recoil = 0.92;
            let aim_ray = Ray3::new(eye, cam_fwd);
            let close_hit = hybrid_raycast(world, static_meshes, aim_ray, 2.85);
            if let Some(ch) = close_hit {
                self.detonate_csg_bomb(ch.point, 125.0, player, cfg, world, sfx_out);
            } else {
                let launch_vel = cam_fwd * 36.0 + player.grav_up * 2.4;
                self.projectiles.push(Projectile {
                    kind: ProjectileKind::PlayerBouncingCsgBomb,
                    pos: eye + cam_fwd * 0.75,
                    vel: launch_vel,
                    ttl: 3.6,
                    bounces_left: 1,
                    damage: 125.0,
                });
                sfx_out.push(SfxEvent::local(SfxKind::GrenadeLaunch));
                self.push_rumble(0.35, 0.50, 0.10);
            }
            if fire_primary && self.active_weapon == WeaponSlot::CsgCraterLauncher {
                player.rail_cooldown = 0.28;
                return;
            }
        }

        if !fire_primary || player.rail_cooldown > 0.0 {
            return;
        }

        match self.active_weapon {
            WeaponSlot::PlasmaRailgun => {
                player.rail_cooldown = 0.28;
                player.weapon_recoil = 1.0;
                let ray = Ray3::new(eye, cam_fwd);
                let (world_hit, portal_hop) =
                    hybrid_raycast_portal_aware(world, static_meshes, ray, 90.0);
                let raw_max_t = if let Some((_, _, tp)) = portal_hop {
                    tp
                } else {
                    world_hit.map(|h| h.dist).unwrap_or(88.0)
                };

                // Cross-Hand Somatic Synergy #1: Shoot your own flying Telekinetic Monolith Boulder midair!
                let mut hit_boulder_idx: Option<(usize, Vec3)> = None;
                for (pi, p) in self.projectiles.iter().enumerate() {
                    if p.kind == ProjectileKind::PlayerTelekineticBoulder {
                        if ray_sphere_hit(&ray, p.pos, 1.35, raw_max_t).is_some() {
                            hit_boulder_idx = Some((pi, p.pos));
                            break;
                        }
                    }
                }
                if let Some((b_idx, b_pos)) = hit_boulder_idx {
                    self.projectiles.swap_remove(b_idx);
                    let beam = RailBeamVisual {
                        start: muzzle,
                        end: b_pos,
                        timer: 0.26,
                    };
                    player.rail_beam = Some(beam);
                    self.tracer_beams.push(beam);
                    sfx_out.push(SfxEvent::local(SfxKind::RailgunFire));
                    self.detonate_synergy_slab_shrapnel(b_pos, world, sfx_out);
                    return;
                }

                // Diegetic F3 Cognitive Visor Scope: Phase-pierces thin cover (<= 4.5m thick) for 125.0 core crit!
                let mut eff_max_t = raw_max_t;
                let mut rail_dmg = 95.0;
                if self.visor_active {
                    rail_dmg = 125.0;
                    if let Some(wh) = world_hit {
                        // Probe behind the first wall hit: if exit air exists within 4.5m, pierce straight through!
                        for step_m in [1.5f32, 2.8, 4.2] {
                            let probe_p = wh.point + cam_fwd * step_m;
                            if world.eval_sdf(probe_p) > 0.12
                                && static_meshes.collide_sphere(probe_p, 0.12).is_none()
                            {
                                eff_max_t = 88.0;
                                break;
                            }
                        }
                    }
                }

                let mut hit_any_enemy = false;
                let mut hit_pts = Vec::new();
                for idx in (0..self.enemies.len()).rev() {
                    if let Some(t_e) = ray_sphere_hit(
                        &ray,
                        self.enemies[idx].pos
                            + Vec3::new(0.0, self.enemies[idx].kind.hit_radius() * 0.5, 0.0),
                        self.enemies[idx].kind.hit_radius(),
                        eff_max_t,
                    ) {
                        hit_any_enemy = true;
                        let hp_hit = ray.at(t_e);
                        hit_pts.push(hp_hit);
                        let eff_dmg = if self.enemies[idx].is_core_exposed() {
                            rail_dmg * 1.50
                        } else {
                            rail_dmg
                        };
                        self.fx_ring.emit_spark_burst(
                            hp_hit,
                            -cam_fwd,
                            8,
                            10.0,
                            0.14,
                            [2.25, 0.75, 2.45],
                            0.42,
                        );
                        self.damage_enemy(idx, eff_dmg, cam_fwd * 9.0, sfx_out);
                    }
                }
                // Milestone v1.3: If the Gauss rail entered a Non-Euclidean Escher Portal,
                // trace the teleported exit segment to snipe enemies on the far side!
                if let Some((p_entry, exit_ray, t_before)) = portal_hop {
                    let far_max = world_hit
                        .map(|h| (h.dist - t_before).max(0.5))
                        .unwrap_or((88.0 - t_before).max(1.0));
                    let mut far_end = world_hit
                        .map(|h| h.point)
                        .unwrap_or_else(|| exit_ray.at(far_max));
                    for idx in (0..self.enemies.len()).rev() {
                        if let Some(t_far) = ray_sphere_hit(
                            &exit_ray,
                            self.enemies[idx].pos
                                + Vec3::new(0.0, self.enemies[idx].kind.hit_radius() * 0.5, 0.0),
                            self.enemies[idx].kind.hit_radius() * 1.08,
                            far_max,
                        ) {
                            hit_any_enemy = true;
                            far_end = exit_ray.at(t_far);
                            self.score += 150; // Non-Euclidean Portal Snipe bonus!
                            self.damage_enemy(idx, rail_dmg, exit_ray.dir * 10.0, sfx_out);
                        }
                    }
                    self.tracer_beams.push(RailBeamVisual {
                        start: exit_ray.origin,
                        end: far_end,
                        timer: 0.24,
                    });
                    let _ = p_entry;
                }

                let end_pt = if let Some((p_entry, _, _)) = portal_hop {
                    p_entry
                } else if eff_max_t > raw_max_t && !hit_pts.is_empty() {
                    hit_pts[0]
                } else if let Some(wh) = world_hit {
                    sfx_out.push(SfxEvent::at(SfxKind::RailgunImpact, wh.point));
                    wh.point
                } else if let Some(&ep) = hit_pts.first() {
                    ep
                } else {
                    ray.at(85.0)
                };
                let beam = RailBeamVisual {
                    start: muzzle,
                    end: end_pt,
                    timer: 0.22,
                };
                player.rail_beam = Some(beam);
                self.tracer_beams.push(beam);
                let hit_n = if portal_hop.is_none() {
                    world_hit.map(|wh| wh.normal)
                } else {
                    None
                };
                self.fx_ring.emit_rail_plasma_ribbon(
                    muzzle,
                    end_pt,
                    hit_n,
                    self.visor_active || portal_hop.is_some(),
                );
                sfx_out.push(SfxEvent::local(SfxKind::RailgunFire));
                self.push_rumble(
                    if hit_any_enemy { 0.70 } else { 0.45 },
                    0.85,
                    0.14,
                );
            }
            WeaponSlot::PulseShotgun => {
                player.rail_cooldown = 0.36;
                player.weapon_recoil = 0.95;
                let offsets = [
                    (0.0, 0.0),
                    (0.048, 0.0),
                    (-0.048, 0.0),
                    (0.0, 0.038),
                    (0.0, -0.038),
                    (0.036, 0.030),
                    (-0.036, -0.030),
                ];
                let chrono_trap_on = self.chrono_timer > 0.0;
                let mut main_beam = None;
                for (k, &(ox, oy)) in offsets.iter().enumerate() {
                    let p_dir = (cam_fwd + cam_right * ox + cam_up * oy).normalized();
                    let ray = Ray3::new(eye, p_dir);
                    let world_hit = hybrid_raycast(world, static_meshes, ray, 46.0);
                    let mut best_t = world_hit.map(|h| h.dist).unwrap_or(44.0);
                    let mut hit_idx: Option<usize> = None;
                    for (idx, e) in self.enemies.iter().enumerate() {
                        let center = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
                        if let Some(te) = ray_sphere_hit(&ray, center, e.kind.hit_radius() * 1.08, best_t) {
                            best_t = te;
                            hit_idx = Some(idx);
                        }
                    }
                    if let Some(eidx) = hit_idx {
                        self.fx_ring.emit_spark_burst(
                            ray.at(best_t),
                            -p_dir,
                            3,
                            8.5,
                            0.11,
                            [2.35, 1.55, 0.35],
                            0.32,
                        );
                        self.damage_enemy(eidx, 20.0, p_dir * 4.5, sfx_out);
                    } else if let Some(wh) = world_hit {
                        if (k & 1) == 0 {
                            self.fx_ring.stamp_scorch_decal(
                                wh.point,
                                wh.normal,
                                0.36,
                                DecalKind::TungstenScorch,
                                14.0,
                            );
                            self.fx_ring.emit_spark_burst(
                                wh.point,
                                wh.normal,
                                2,
                                7.0,
                                0.09,
                                [2.25, 1.45, 0.30],
                                0.28,
                            );
                        }
                    }
                    let end_pt = ray.at(best_t);
                    // Cross-Hand Somatic Synergy #2: Suspend poised Chrono-Flechette Shards inside active dome!
                    if chrono_trap_on && self.suspended_flechettes.len() < 35 {
                        let shard_pt = eye + p_dir * best_t.min(6.0).max(2.0);
                        if (shard_pt - self.chrono_center).len() <= self.chrono_radius {
                            self.suspended_flechettes.push((shard_pt, p_dir, 18.0));
                        }
                    }
                    let tb = RailBeamVisual {
                        start: muzzle,
                        end: end_pt,
                        timer: 0.13,
                    };
                    if k == 0 {
                        main_beam = Some(tb);
                    }
                    self.tracer_beams.push(tb);
                }
                player.rail_beam = main_beam;
                self.fx_ring
                    .push_flash_light(muzzle, 5.2, [2.25, 1.45, 0.35], 1.65, 0.12);
                sfx_out.push(SfxEvent::local(SfxKind::ShotgunFire));
                self.push_rumble(0.80, 0.65, 0.13);
            }
            WeaponSlot::CsgCraterLauncher => {}
            WeaponSlot::OcularReliquaryGaze => {
                // Slot 4 (`4:GAZE` — Ocular Reliquary Gaze): Rapid continuous Sentient Amber
                // Monolith Petrification Beam + 6.5m Brittle Limestone Shatter Pulse!
                player.rail_cooldown = 0.11;
                player.weapon_recoil = 0.34;
                let ray = Ray3::new(eye, cam_fwd);
                let world_hit = hybrid_raycast(world, static_meshes, ray, 82.0);
                let max_t = if self.visor_active {
                    80.0
                } else {
                    world_hit.map(|h| h.dist).unwrap_or(80.0)
                };
                let mut best_t = max_t;
                let mut hit_idx: Option<usize> = None;
                for (idx, e) in self.enemies.iter().enumerate() {
                    let ec = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
                    if let Some(te) = ray_sphere_hit(&ray, ec, e.kind.hit_radius() * 1.12, best_t) {
                        best_t = te;
                        hit_idx = Some(idx);
                    }
                }
                let end_pt = if let Some(eidx) = hit_idx {
                    let hp_pt = ray.at(best_t);
                    if self.enemies[eidx].phase_seed == 0.0 {
                        self.enemies[eidx].phase_seed =
                            0.0173 * ((eidx + 1) as f32) + self.next_rand01() * 0.01;
                    }
                    let key_bits = self.enemies[eidx].phase_seed.to_bits();
                    // Calcify & stall enemy velocity + weapon fire!
                    self.enemies[eidx].vel = self.enemies[eidx].vel * 0.24;
                    self.enemies[eidx].fire_cooldown =
                        (self.enemies[eidx].fire_cooldown + 0.22).min(2.6);

                    let mut new_charge = 0.38f32;
                    let mut found_entry = false;
                    for entry in &mut self.petrify_ledger {
                        if entry.0 == key_bits {
                            entry.1 += 0.38;
                            entry.2 = 4.5;
                            new_charge = entry.1;
                            found_entry = true;
                            break;
                        }
                    }
                    if !found_entry {
                        self.petrify_ledger.push((key_bits, new_charge, 4.5));
                    }

                    let tick_dmg = if self.visor_active { 46.0 } else { 34.0 };
                    self.fx_ring.emit_spark_burst(
                        hp_pt,
                        -cam_fwd,
                        5,
                        7.5,
                        0.12,
                        [2.45, 1.65, 0.22],
                        0.32,
                    );
                    let shatter_center =
                        self.enemies[eidx].pos + Vec3::new(0.0, self.enemies[eidx].kind.hit_radius() * 0.5, 0.0);
                    self.damage_enemy(eidx, tick_dmg, cam_fwd * 1.8, sfx_out);

                    if new_charge >= 1.0 {
                        self.petrify_ledger.retain(|e| e.0 != key_bits);
                        self.petrify_shatters += 1;
                        self.armor_shatters += 1;
                        self.score += 180;
                        self.spawn_armor_shatter_debris(shatter_center, 1.35, 8);
                        self.fx_ring.emit_armor_shatter_burst(shatter_center, 1.85);
                        self.fx_ring.push_flash_light(
                            shatter_center,
                            7.5,
                            [2.45, 1.65, 0.25],
                            2.2,
                            0.24,
                        );
                        sfx_out.push(SfxEvent::at(SfxKind::PetrifyShatterNova, shatter_center));
                        self.pending_combat_logs.push(
                            "PETRIFIED ANOMALY SHATTERED! (+6.5M STONE NOVA)".to_string(),
                        );
                        for n_i in (0..self.enemies.len()).rev() {
                            let d_n = (self.enemies[n_i].pos - shatter_center).len();
                            if d_n <= 6.5 {
                                let fall = (1.0 - d_n / 7.5).clamp(0.45, 1.0);
                                let kb = (self.enemies[n_i].pos - shatter_center)
                                    .normalized_or(Vec3::UP)
                                    * (11.0 * fall);
                                self.damage_enemy(n_i, 130.0 * fall, kb, sfx_out);
                            }
                        }
                    }
                    hp_pt
                } else if let Some(wh) = world_hit {
                    self.fx_ring.stamp_scorch_decal(
                        wh.point,
                        wh.normal,
                        0.32,
                        DecalKind::TungstenScorch,
                        10.0,
                    );
                    wh.point
                } else {
                    ray.at(80.0)
                };
                let beam = RailBeamVisual {
                    start: muzzle,
                    end: end_pt,
                    timer: 0.13,
                };
                player.rail_beam = Some(beam);
                self.tracer_beams.push(beam);
                self.fx_ring
                    .push_flash_light(muzzle, 4.4, [2.40, 1.55, 0.20], 1.35, 0.09);
                sfx_out.push(SfxEvent::local(SfxKind::OcularGazeBeam));
                self.push_rumble(0.32, 0.55, 0.08);
            }
            WeaponSlot::IcosahedralWardCenser => {
                // Slot 5 (`5:WARD` — Icosahedral Ward Censer): Snapping Geodesic Chain-Lightning
                // Arc across up to 3 clustered anomalies + Autonomous Floating 20-Face Ward Turret!
                player.rail_cooldown = 0.30;
                player.weapon_recoil = 0.68;
                let ray = Ray3::new(eye, cam_fwd);
                let world_hit = hybrid_raycast(world, static_meshes, ray, 56.0);
                let mut best_t = world_hit.map(|h| h.dist).unwrap_or(54.0);
                let mut primary_idx: Option<usize> = None;
                for (idx, e) in self.enemies.iter().enumerate() {
                    let ec = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
                    if let Some(te) = ray_sphere_hit(&ray, ec, e.kind.hit_radius() * 1.25, best_t) {
                        best_t = te;
                        primary_idx = Some(idx);
                    }
                }

                if let Some(p_idx) = primary_idx {
                    let p_center = self.enemies[p_idx].pos
                        + Vec3::new(0.0, self.enemies[p_idx].kind.hit_radius() * 0.5, 0.0);
                    let main_b = RailBeamVisual {
                        start: muzzle,
                        end: p_center,
                        timer: 0.20,
                    };
                    player.rail_beam = Some(main_b);
                    self.tracer_beams.push(main_b);

                    // Discover up to 2 nearby chain-lightning jump targets within 11.5m BEFORE swap_remove!
                    let mut chain_targets: Vec<(Vec3, Vec3, f32)> = Vec::with_capacity(2);
                    let mut used_first: Option<usize> = None;
                    let mut prev_pt = p_center;
                    for hop in 0..2 {
                        let mut best_hop: Option<(usize, f32, Vec3)> = None;
                        for (ci, ce) in self.enemies.iter().enumerate() {
                            if ci == p_idx || Some(ci) == used_first {
                                continue;
                            }
                            let cc = ce.pos + Vec3::new(0.0, ce.kind.hit_radius() * 0.5, 0.0);
                            let dc = (cc - prev_pt).len();
                            if dc <= 11.5 && best_hop.map(|(_, bd, _)| dc < bd).unwrap_or(true) {
                                best_hop = Some((ci, dc, cc));
                            }
                        }
                        if let Some((h_idx, _, h_pt)) = best_hop {
                            if hop == 0 {
                                used_first = Some(h_idx);
                            }
                            let hop_dmg = if hop == 0 { 48.0 } else { 34.0 };
                            chain_targets.push((prev_pt, h_pt, hop_dmg));
                            prev_pt = h_pt;
                        } else {
                            break;
                        }
                    }

                    self.fx_ring.emit_spark_burst(
                        p_center,
                        Vec3::UP,
                        7,
                        9.5,
                        0.13,
                        [0.25, 2.25, 2.15],
                        0.36,
                    );
                    self.damage_enemy(p_idx, 70.0, cam_fwd * 4.5, sfx_out);

                    for (a_pt, b_pt, h_dmg) in chain_targets {
                        self.emit_geodesic_arc_ribbon(a_pt, b_pt);
                        self.tracer_beams.push(RailBeamVisual {
                            start: a_pt,
                            end: b_pt,
                            timer: 0.22,
                        });
                        self.ward_chain_zaps += 1;
                        // Locate closest surviving enemy to `b_pt` after potential `swap_remove`
                        let mut match_e: Option<(usize, f32)> = None;
                        for (ei, en) in self.enemies.iter().enumerate() {
                            let ec = en.pos + Vec3::new(0.0, en.kind.hit_radius() * 0.5, 0.0);
                            let d = (ec - b_pt).len();
                            if d <= 2.4 && match_e.map(|(_, bd)| d < bd).unwrap_or(true) {
                                match_e = Some((ei, d));
                            }
                        }
                        if let Some((ei, _)) = match_e {
                            self.fx_ring.emit_spark_burst(
                                b_pt,
                                Vec3::UP,
                                5,
                                8.0,
                                0.11,
                                [0.28, 2.35, 1.85],
                                0.30,
                            );
                            let arc_dir = (b_pt - a_pt).normalized_or(Vec3::UP);
                            self.damage_enemy(ei, h_dmg, arc_dir * 3.5, sfx_out);
                        }
                    }

                    // Ensure at least 1 floating Geodesic Ward Turret hovers near Turyn in combat!
                    if self.ward_turrets.is_empty() {
                        let deploy_p = eye + cam_fwd * 2.8 + Vec3::new(0.0, 0.35, 0.0);
                        self.deploy_ward_turret_at(deploy_p);
                        sfx_out.push(SfxEvent::at(SfxKind::WardTurretDeploy, deploy_p));
                    }
                } else {
                    // Surface or open-air cast -> Deploy floating 20-Face Polyhedral Ward Turret!
                    let (end_pt, dep_pt) = if let Some(wh) = world_hit {
                        let hover_pt = wh.point + wh.normal * 1.25;
                        self.deploy_ward_turret_at(hover_pt);
                        (wh.point, hover_pt)
                    } else {
                        let hover_pt = eye + cam_fwd * 4.2;
                        self.deploy_ward_turret_at(hover_pt);
                        (hover_pt, hover_pt)
                    };
                    sfx_out.push(SfxEvent::at(SfxKind::WardTurretDeploy, dep_pt));
                    let beam = RailBeamVisual {
                        start: muzzle,
                        end: end_pt,
                        timer: 0.18,
                    };
                    player.rail_beam = Some(beam);
                    self.tracer_beams.push(beam);
                }
                self.fx_ring
                    .push_flash_light(muzzle, 4.8, [0.25, 2.20, 2.05], 1.55, 0.11);
                sfx_out.push(SfxEvent::local(SfxKind::WardChainLightning));
                self.push_rumble(0.48, 0.72, 0.11);
            }
            WeaponSlot::EscherAstrolabeRings => {
                // Slot 6 (`6:ASTR` — The Escher Astrolabe): Launches high-velocity spinning Brass-and-Iridescent
                // Razor Chakram Rings (`44.0 m/s`) that ricochet `3 + extra_astrolabe_bounces` times off walls/floors!
                let cd_scale = (1.0 - (self.weapon_damage_mult - 1.0) * 0.35).clamp(0.70, 1.0);
                player.rail_cooldown = 0.24 * cd_scale;
                player.weapon_recoil = 0.62;
                let launch_p = eye + cam_right * 0.16 - cam_up * 0.10 + cam_fwd * 0.72;
                let aim_pt = eye + cam_fwd * 24.0;
                let dir_r = (aim_pt - launch_p).normalized_or(cam_fwd);
                self.recalled_hit_mask = 0;
                self.projectiles.push(Projectile {
                    kind: ProjectileKind::PlayerAstrolabeRazorRing,
                    pos: launch_p,
                    vel: dir_r * 44.0,
                    ttl: 3.6,
                    bounces_left: (3 + self.extra_astrolabe_bounces).min(8),
                    damage: 84.0 * self.weapon_damage_mult,
                });
                let beam = RailBeamVisual {
                    start: muzzle,
                    end: launch_p + dir_r * 4.5,
                    timer: 0.11,
                };
                player.rail_beam = Some(beam);
                self.tracer_beams.push(beam);
                self.fx_ring
                    .push_flash_light(muzzle, 4.8, [1.85, 2.25, 0.65], 1.45, 0.10);
                sfx_out.push(SfxEvent::local(SfxKind::AstrolabeDiscLaunch));
                self.push_rumble(0.42, 0.74, 0.10);
            }
        }
    }


    /// Milestone v2.3 Somatic Combo #2: Magnetized `6:ASTR` Boomerang Disc Recall!
    /// Reverses & accelerates (`52 m/s`) all airborne Astrolabe Razor Rings back toward Turyn's
    /// right hand, piercing enemies on the return flight for `1.45x` Backstab Critical Damage!
    pub fn recall_active_astrolabe_discs(
        &mut self,
        player: &PlayerState,
        cfg: &BoomerMoveConfig,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> usize {
        let hand = player.eye_pos(cfg);
        let mut recalled = 0usize;
        for p in &mut self.projectiles {
            if p.kind == ProjectileKind::PlayerAstrolabeRazorRing && (p.bounces_left & 0x80) == 0 {
                p.bounces_left |= 0x80;
                p.ttl = p.ttl.max(1.8);
                let dir = (hand - p.pos).normalized_or(Vec3::UP);
                p.vel = dir * 52.0;
                recalled += 1;
            }
        }
        if recalled > 0 {
            self.recalled_hit_mask = 0;
            self.boomerang_recalls += recalled as u32;
            self.synergy_count += 1;
            self.synergy_flash_timer = 0.35;
            sfx_out.push(SfxEvent::local(SfxKind::AstrolabeBoomerangRecall));
            self.push_rumble(0.38, 0.72, 0.11);
        }
        recalled
    }

    /// Milestone v2.3 Somatic Combo #1: `ASTROLABE SINGULARITY WHIP`!
    /// When Turyn fires Left Grapple (`RMB / E / Xbox LT`) toward his own airborne `3:CSG` Crater
    /// Bomb or `6:ASTR` Razor Chakram (`<= 38m`, `28 deg` aim cone), his left-palm Astral Tether
    /// snaps onto the projectile and implodes it into a gravitational singularity (`8.5..13.0m` radius)
    /// that violently yanks nearby enemies inward, strips Armor Cages/Cores, and slingshots Turyn!
    pub fn try_cast_astrolabe_singularity_whip(
        &mut self,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        let eye = player.eye_pos(cfg);
        let (cam_fwd, cam_right, cam_up) = player.camera_basis();
        let mut best_proj: Option<(usize, f32)> = None;
        for (pi, p) in self.projectiles.iter().enumerate() {
            if p.kind != ProjectileKind::PlayerBouncingCsgBomb
                && p.kind != ProjectileKind::PlayerAstrolabeRazorRing
            {
                continue;
            }
            let to_p = p.pos - eye;
            let dist = to_p.len();
            if !(0.6..=38.0).contains(&dist) {
                continue;
            }
            let align = (to_p * (1.0 / dist)).dot(cam_fwd);
            if align >= 0.88 && best_proj.map(|(_, ba)| align > ba).unwrap_or(true) {
                best_proj = Some((pi, align));
            }
        }
        let (pidx, _) = match best_proj {
            Some(v) => v,
            None => return false,
        };
        let proj = self.projectiles.swap_remove(pidx);
        let focal = proj.pos;
        let relic_bonus = self.extra_astrolabe_bounces as f32;
        let pull_radius = 8.5 + 1.5 * relic_bonus;
        let whip_dmg = (96.0 + 24.0 * relic_bonus) * self.weapon_damage_mult;

        // Visual tether from Left Spellhand crystal to singularity focal point + CSG scorch!
        let left_hand = eye - cam_right * 0.24 - cam_up * 0.14 + cam_fwd * 0.48;
        self.astral_tether_visual = Some((left_hand, focal, 0.34));
        self.emit_geodesic_arc_ribbon(left_hand, focal);
        self.fx_ring.push_flash_light(focal, pull_radius * 1.4, [1.45, 0.55, 2.45], 2.35, 0.26);
        self.fx_ring.emit_spark_burst(focal, Vec3::UP, 16, 13.5, 0.18, [0.45, 2.35, 1.95], 0.52);
        self.fx_ring.stamp_scorch_decal(focal, Vec3::UP, 1.35, DecalKind::CsgRealityBleed, 16.0);
        if proj.kind == ProjectileKind::PlayerBouncingCsgBomb {
            world.push_subtract_sphere(focal, 1.85);
        }

        // Pull all nearby anomalies inward toward `focal` and deal Singularity Whip damage!
        let mut hit_indices = Vec::new();
        for (ei, en) in self.enemies.iter_mut().enumerate() {
            let ec = en.pos + Vec3::new(0.0, en.kind.hit_radius() * 0.5, 0.0);
            let to_f = focal - ec;
            let d = to_f.len();
            if d <= pull_radius {
                let pull_dir = if d > 0.15 { to_f * (1.0 / d) } else { Vec3::UP };
                let step_in = (d * 0.55).min(4.8);
                en.pos += pull_dir * step_in;
                en.vel = pull_dir * 14.5 + Vec3::new(0.0, 3.6, 0.0);
                hit_indices.push((ei, pull_dir, ec));
            }
        }
        for (_, _, ec) in &hit_indices {
            self.emit_geodesic_arc_ribbon(focal, *ec);
        }
        // Damage in reverse index order so `swap_remove` on lethal hits never invalidates lower indices!
        hit_indices.sort_by(|a, b| b.0.cmp(&a.0));
        for (ei, pull_dir, _) in hit_indices {
            if ei < self.enemies.len() {
                self.damage_enemy(ei, whip_dmg, pull_dir * 12.0, sfx_out);
            }
        }

        // Forward grapple kinetic slingshot for Turyn!
        let lunge_dir = (focal - eye).normalized_or(cam_fwd);
        player.vel += lunge_dir * 7.5 + player.grav_up * 2.2;
        self.singularity_whips += 1;
        self.synergy_count += 1;
        self.synergy_flash_timer = 0.45;
        self.score += 220;
        self.pending_combat_logs
            .push("ASTROLABE SINGULARITY WHIP! (+220)".to_string());
        sfx_out.push(SfxEvent::at(SfxKind::SingularityWhipImplode, focal));
        self.push_rumble(0.72, 0.92, 0.18);
        true
    }

    pub fn emit_geodesic_arc_ribbon(&mut self, a: Vec3, b: Vec3) {
        let seg = b - a;
        let ortho = seg.cross(Vec3::UP).normalized_or(Vec3::new(1.0, 0.0, 0.0));
        for step in 1..=6 {
            let f = (step as f32) / 7.0;
            let zig = if (step & 1) == 0 { 0.16 } else { -0.16 };
            let pt = a + seg * f + ortho * zig + Vec3::new(0.0, (f * 3.14).sin() * 0.12, 0.0);
            self.fx_ring.emit_spark_burst(
                pt,
                Vec3::UP,
                1,
                0.4,
                0.15,
                [0.24, 2.30, 2.15],
                0.22,
            );
        }
    }

    pub fn deploy_ward_turret_at(&mut self, pos: Vec3) {
        for wt in &mut self.ward_turrets {
            if (wt.pos - pos).len() <= 2.4 {
                wt.pos = pos;
                wt.ttl = 14.0;
                return;
            }
        }
        if self.ward_turrets.len() >= 2 {
            self.ward_turrets.remove(0);
        }
        let seed = self.next_rand01() * std::f32::consts::TAU;
        self.ward_turrets.push(DeployedWardTurret {
            pos,
            ttl: 14.0,
            zap_cooldown: 0.18,
            spin_phase: seed,
        });
        if self.ward_log_cooldown <= 0.0 {
            self.ward_log_cooldown = 4.5;
            self.pending_combat_logs
                .push("DEPLOYED 20-FACE GEODESIC WARD TURRET (14S AURA + AUTO-ARC)".to_string());
        }
    }

    fn damage_enemy(
        &mut self,
        idx: usize,
        dmg: f32,
        knockback: Vec3,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        if idx >= self.enemies.len() {
            return;
        }
        self.sync_enemy_anim_len();
        let was_armored = !self.enemies[idx].is_core_exposed();
        self.enemies[idx].hp -= dmg;
        self.enemies[idx].vel += knockback;
        self.enemies[idx].hurt_flash = 0.16;
        if dmg >= 24.0 {
            self.enemy_anim[idx].hurt_stagger = (self.enemy_anim[idx].hurt_stagger + 0.30).min(0.48);
            self.enemy_anim[idx].lunge_timer = 0.0;
            self.enemies[idx].fire_cooldown = self.enemies[idx].fire_cooldown.max(0.22);
        }
        self.hitmarker_timer = 0.18;
        sfx_out.push(SfxEvent::local(SfxKind::EnemyHit));

        // Milestone v1.6 Cognitive Phase Weaver (`VoidWraith`) Reactive Phase-Blink:
        // Teleports 4.6m laterally when struck while its Escher mantle is intact — UNLESS pinned
        // inside Turyn's `T` / `Xbox X` Chrono-Shear Time-Dilation Dome!
        if self.enemies[idx].kind == EnemyKind::VoidWraith
            && self.enemies[idx].hp > 0.0
            && !self.enemies[idx].is_core_exposed()
        {
            let old_p = self.enemies[idx].pos;
            let pinned_by_chrono = self.chrono_timer > 0.0
                && (old_p - self.chrono_center).len() <= self.chrono_radius;
            if !pinned_by_chrono {
                let side_sign = if (self.rng_state & 1) == 0 { 1.0f32 } else { -1.0f32 };
                let _ = self.next_rand01();
                let (sy, cy) = self.enemies[idx].yaw.sin_cos();
                let lat = Vec3::new(cy * side_sign, 0.0, -sy * side_sign);
                let blink_dest = old_p + lat * 4.4 + Vec3::new(0.0, 0.35, 0.0);
                self.fx_ring.emit_spark_burst(
                    old_p + Vec3::new(0.0, 1.1, 0.0),
                    Vec3::UP,
                    7,
                    9.5,
                    0.15,
                    [1.65, 0.55, 2.45],
                    0.42,
                );
                self.enemies[idx].pos = blink_dest;
                self.pending_combat_logs
                    .push("WRAITH PHASE-BLINKED! (PIN WITH T/X CHRONO-SHEAR!)".to_string());
            }
        }

        // Milestone v1.4 Outer Geodesic Steel Cage Shatter -> Exposes Pulsing Ossuary/Sinew Core!
        if was_armored && self.enemies[idx].is_core_exposed() && self.enemies[idx].hp > 0.0 {
            let kind = self.enemies[idx].kind;
            let c_pos = self.enemies[idx].pos + Vec3::new(0.0, kind.hit_radius() * 0.55, 0.0);
            self.armor_shatters += 1;
            self.score += 50;
            self.spawn_armor_shatter_debris(c_pos, kind.hit_radius(), 7);
            self.fx_ring.emit_armor_shatter_burst(c_pos, kind.hit_radius());
            sfx_out.push(SfxEvent::at(SfxKind::ArmorCageShatter, c_pos));
            self.push_rumble(0.68, 0.92, 0.15);
            self.pending_combat_logs.push(format!(
                "CAGE SHATTERED: {} FLESH CORE EXPOSED!",
                kind.short_label()
            ));
        }

        if self.enemies[idx].hp <= 0.0 {
            if idx < self.enemy_anim.len() {
                self.enemy_anim.swap_remove(idx);
            }
            let dead = self.enemies.swap_remove(idx);
            let d_center = dead.pos + Vec3::new(0.0, dead.kind.hit_radius() * 0.5, 0.0);
            if was_armored {
                self.armor_shatters += 1;
                self.spawn_armor_shatter_debris(d_center, dead.kind.hit_radius(), 5);
            }
            self.fx_ring
                .emit_armor_shatter_burst(d_center, dead.kind.hit_radius());
            self.kills += 1;
            self.score += dead.kind.score_value();
            if self.chrono_timer <= 0.0 {
                self.chrono_energy = (self.chrono_energy + 0.35).min(1.0);
            }
            self.kill_flash_timer = 0.24;
            sfx_out.push(SfxEvent::at(SfxKind::EnemyExplode, dead.pos));
            self.push_rumble(0.75, 0.90, 0.16);
            self.pickups.push(ArenaPickup {
                pos: Vec3::new(dead.pos.x, dead.pos.y.max(0.2), dead.pos.z),
                hp_bonus: if dead.kind == EnemyKind::OmegaOverlord {
                    65.0
                } else {
                    30.0
                },
                spin_phase: dead.phase_seed,
                ttl: 18.0,
            });
        }
    }

    pub fn sync_enemy_anim_len(&mut self) {
        if self.enemy_anim.len() < self.enemies.len() {
            self.enemy_anim
                .resize(self.enemies.len(), EnemyLocomotionAnim::default());
        } else if self.enemy_anim.len() > self.enemies.len() {
            self.enemy_anim.truncate(self.enemies.len());
        }
    }

    /// Spawns physical 3D `.OBJ` Reinforced Concrete & Rebar Rubble Chunks (`MASONRY-CHUNK.OBJ`).
    pub fn spawn_masonry_rubble_burst(
        &mut self,
        origin: Vec3,
        eject_dir: Vec3,
        count: usize,
        speed: f32,
        lethal_shrapnel: bool,
    ) {
        let base_dir = eject_dir.normalized_or(Vec3::UP);
        for k in 0..count {
            let r0 = self.next_rand01() - 0.5;
            let r1 = self.next_rand01() - 0.35;
            let r2 = self.next_rand01() - 0.5;
            let spread = Vec3::new(r0 * 1.25, r1 * 0.95 + 0.28, r2 * 1.25);
            let dir = (base_dir + spread).normalized_or(Vec3::UP);
            let vel = dir * (speed * (0.72 + 0.55 * self.next_rand01()));
            let r_yaw = self.next_rand01() * std::f32::consts::TAU;
            let r_spin = (self.next_rand01() - 0.5) * 16.0;
            let r_sc = 0.34 + 0.24 * self.next_rand01();
            let r_ttl = 2.6 + 0.9 * self.next_rand01();
            self.masonry_rubble.push(MasonryRubbleChunk {
                pos: origin + dir * (0.28 + 0.12 * (k as f32)),
                vel,
                yaw: r_yaw,
                spin_rate: r_spin,
                scale: r_sc,
                ttl: r_ttl,
                lethal_shrapnel,
            });
        }
        if self.masonry_rubble.len() > 32 {
            let excess = self.masonry_rubble.len() - 32;
            self.masonry_rubble.drain(0..excess);
        }
    }

    fn detonate_csg_bomb(
        &mut self,
        blast_pt: Vec3,
        base_dmg: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let (cam_fwd, _, _) = player.camera_basis();
        self.detonate_csg_blast_directional(
            blast_pt,
            Some(cam_fwd),
            base_dmg,
            1.95,
            player,
            cfg,
            world,
            sfx_out,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn detonate_csg_blast_with_radius(
        &mut self,
        blast_pt: Vec3,
        base_dmg: f32,
        crater_radius: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        self.detonate_csg_blast_directional(
            blast_pt,
            None,
            base_dmg,
            crater_radius,
            player,
            cfg,
            world,
            sfx_out,
        );
    }

    /// Milestone v1.8 Directional Shaped-Charge CSG Breach Bore + Back-Face Wall Spalling!
    #[allow(clippy::too_many_arguments)]
    pub fn detonate_csg_blast_directional(
        &mut self,
        blast_pt: Vec3,
        impact_dir: Option<Vec3>,
        base_dmg: f32,
        crater_radius: f32,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) {
        let surf_n = world.estimate_normal(blast_pt);
        let near_solid = world.eval_base_arena(blast_pt).0 < 0.75;
        let is_wall_hit = near_solid && surf_n.y.abs() < 0.74;
        let spall_exit = if let Some(idir) = impact_dir {
            if is_wall_hit {
                let bore_d = (idir.normalized_or(-surf_n) - surf_n * 0.45).normalized_or(idir);
                world.carve_directional_breach_bore(blast_pt, bore_d, crater_radius)
            } else {
                world.push_combat_subtract_sphere(blast_pt, crater_radius);
                None
            }
        } else {
            world.push_combat_subtract_sphere(blast_pt, crater_radius);
            None
        };

        if near_solid {
            self.structural_breaches += 1;
            self.spawn_masonry_rubble_burst(blast_pt + surf_n * 0.25, surf_n, 4, 11.5, true);
        }

        // Back-Face Wall Spalling when a Shaped-Charge Breach punches completely through cover!
        if let Some(exit_pt) = spall_exit {
            let spall_dir = (exit_pt - blast_pt).normalized_or(-surf_n);
            self.wall_spall_breaches += 1;
            self.score += 120;
            self.spawn_masonry_rubble_burst(exit_pt, spall_dir, 5, 16.5, true);
            self.fx_ring
                .emit_spark_burst(exit_pt, spall_dir, 8, 12.0, 0.14, [2.35, 1.35, 0.32], 0.40);
            self.pending_combat_logs.push(
                "SHAPED-CHARGE WALL BREACH + BACK-FACE SPALL CONCUSSION! (+120)".to_string(),
            );
            for idx in (0..self.enemies.len()).rev() {
                let rel_spall = self.enemies[idx].pos - exit_pt;
                let ds = rel_spall.len();
                if ds <= 6.2 && rel_spall.normalized_or(spall_dir).dot(spall_dir) > -0.25 {
                    let fall = (1.0 - ds / 6.8).clamp(0.40, 1.0);
                    self.damage_enemy(
                        idx,
                        95.0 * fall,
                        spall_dir * (15.0 * fall) + Vec3::new(0.0, 4.0, 0.0),
                        sfx_out,
                    );
                }
            }
        }

        self.fx_ring.emit_csg_explosion_fx(blast_pt, crater_radius);
        sfx_out.push(SfxEvent::at(SfxKind::CsgCarveBlast, blast_pt));

        let eye = player.eye_pos(cfg);
        let to_p = eye - blast_pt;
        let dp = to_p.len();
        if dp < 5.4 && dp > 1e-3 {
            if to_p.y > 0.25 {
                player.vel.y = player.vel.y.max(0.0);
            }
            let imp = (1.0 - dp / 5.4) * 18.0;
            player.vel += to_p.normalized() * imp;
            player.grounded = false;
            self.push_rumble(0.90, 0.75, 0.18);
        } else {
            self.push_rumble(0.45, 0.40, 0.12);
        }

        for idx in (0..self.enemies.len()).rev() {
            let to_e = self.enemies[idx].pos - blast_pt;
            let de = to_e.len();
            if de < 5.8 {
                let falloff = (1.0 - de / 6.4).clamp(0.25, 1.0);
                let kb = to_e.normalized_or(Vec3::UP) * (14.0 * falloff) + Vec3::new(0.0, 5.0, 0.0);
                self.damage_enemy(idx, base_dmg * falloff, kb, sfx_out);
            }
        }
    }

    pub fn step_combat_120hz(
        &mut self,
        player: &mut PlayerState,
        cfg: &BoomerMoveConfig,
        world: &mut SdfCsgWorld,
        static_meshes: &MeshWorld,
        sfx_out: &mut Vec<SfxEvent>,
        dt: f32,
    ) {
        self.hitmarker_timer = (self.hitmarker_timer - dt).max(0.0);
        self.kill_flash_timer = (self.kill_flash_timer - dt).max(0.0);
        self.hurt_flash_timer = (self.hurt_flash_timer - dt).max(0.0);
        self.tk_cooldown = (self.tk_cooldown - dt).max(0.0);
        self.synergy_flash_timer = (self.synergy_flash_timer - dt).max(0.0);
        self.ward_log_cooldown = (self.ward_log_cooldown - dt).max(0.0);
        self.last_player_y = player.pos.y;
        self.current_biome = world.biome;
        self.ai_tick_counter = self.ai_tick_counter.wrapping_add(1);

        if self.chrono_timer > 0.0 {
            self.chrono_timer = (self.chrono_timer - dt).max(0.0);
            if self.chrono_timer <= 0.0 {
                self.release_suspended_flechettes(sfx_out);
                sfx_out.push(SfxEvent::at(SfxKind::ChronoShearPulse, self.chrono_center));
            }
        } else {
            self.chrono_energy = (self.chrono_energy + dt * 0.15).min(1.0);
        }

        // Diegetic Cognitive Gaze Hazard vs F3 Cognitive Filter Visor Shield!
        let p_eye_gaze = player.eye_pos(cfg);
        let (g_fwd, g_right, g_up) = player.camera_basis();
        if self.visor_active {
            self.gaze_distortion = (self.gaze_distortion - dt * 0.90).max(0.0);
        } else {
            let mut exposed_gaze = 0.0f32;
            for e in &self.enemies {
                if matches!(
                    e.kind,
                    EnemyKind::OmegaOverlord | EnemyKind::CyberDrone | EnemyKind::VoidWraith
                ) {
                    let to_e = e.pos - p_eye_gaze;
                    let d_e = to_e.len();
                    if d_e > 0.5 && d_e < 32.0 {
                        let look_dot = (to_e * (1.0 / d_e)).dot(g_fwd);
                        if look_dot > 0.80 {
                            let weight = match e.kind {
                                EnemyKind::OmegaOverlord => 0.44,
                                EnemyKind::VoidWraith => 0.28,
                                _ => 0.16,
                            };
                            exposed_gaze += weight * ((look_dot - 0.80) / 0.20);
                        }
                    }
                }
            }
            if exposed_gaze > 0.0 {
                self.gaze_distortion = (self.gaze_distortion + exposed_gaze * dt).min(1.0);
                if self.gaze_distortion >= 0.99 {
                    self.player_hp = (self.player_hp - 4.0 * dt).max(1.0);
                }
            } else {
                self.gaze_distortion = (self.gaze_distortion - dt * 0.42).max(0.0);
            }
        }

        for tb in &mut self.tracer_beams {
            tb.timer -= dt;
        }
        self.tracer_beams.retain(|b| b.timer > 0.0);

        if let Some((_, _, ref mut at_t)) = self.astral_tether_visual {
            *at_t -= dt;
            if *at_t <= 0.0 {
                self.astral_tether_visual = None;
            }
        }

        // Step `4:GAZE` Petrification Ledger & `5:WARD` Autonomous Floating Geodesic Ward Turrets!
        let mut pl_i = 0usize;
        while pl_i < self.petrify_ledger.len() {
            self.petrify_ledger[pl_i].2 -= dt;
            if self.petrify_ledger[pl_i].2 <= 0.0 {
                self.petrify_ledger.swap_remove(pl_i);
            } else {
                pl_i += 1;
            }
        }

        let mut wt_zaps: Vec<(Vec3, usize)> = Vec::new();
        let mut wt_i = 0usize;
        while wt_i < self.ward_turrets.len() {
            self.ward_turrets[wt_i].ttl -= dt;
            if self.ward_turrets[wt_i].ttl <= 0.0 {
                self.ward_turrets.swap_remove(wt_i);
                continue;
            }
            let t_pos = self.ward_turrets[wt_i].pos;
            // Cognitive Ward Sanctuary Aura cleanses Ocular Gaze Distortion within 9.5m!
            if (player.pos - t_pos).len() <= 9.5 && self.gaze_distortion > 0.0 {
                self.gaze_distortion = (self.gaze_distortion - dt * 0.65).max(0.0);
            }
            self.ward_turrets[wt_i].zap_cooldown -= dt;
            if self.ward_turrets[wt_i].zap_cooldown <= 0.0 {
                let mut nearest: Option<(usize, f32)> = None;
                for (ei, en) in self.enemies.iter().enumerate() {
                    let d = (en.pos - t_pos).len();
                    if d <= 16.5 && nearest.map(|(_, bd)| d < bd).unwrap_or(true) {
                        nearest = Some((ei, d));
                    }
                }
                if let Some((target_ei, _)) = nearest {
                    self.ward_turrets[wt_i].zap_cooldown = 0.55;
                    wt_zaps.push((t_pos, target_ei));
                } else {
                    self.ward_turrets[wt_i].zap_cooldown = 0.15;
                }
            }
            wt_i += 1;
        }
        for (turret_p, target_ei) in wt_zaps {
            if target_ei < self.enemies.len() {
                let ec = self.enemies[target_ei].pos
                    + Vec3::new(0.0, self.enemies[target_ei].kind.hit_radius() * 0.5, 0.0);
                self.emit_geodesic_arc_ribbon(turret_p, ec);
                self.tracer_beams.push(RailBeamVisual {
                    start: turret_p,
                    end: ec,
                    timer: 0.16,
                });
                self.fx_ring
                    .push_flash_light(turret_p, 5.0, [0.25, 2.25, 2.05], 1.4, 0.10);
                self.ward_chain_zaps += 1;
                let zdir = (ec - turret_p).normalized_or(Vec3::UP);
                self.damage_enemy(target_ei, 38.0, zdir * 2.4, sfx_out);
            }
        }

        // Endurance cap: bound live flying `.OBJ` armor shards to 36 so Wave 5+ vertex upload stays tight!
        if self.armor_debris.len() > 36 {
            let excess = self.armor_debris.len() - 36;
            self.armor_debris.drain(0..excess);
        }

        // Step physical flying `.OBJ` Geodesic Armor Shards + Zero-Alloc GPU FX Ring Buffer!
        let mut s_i = 0usize;
        while s_i < self.armor_debris.len() {
            self.armor_debris[s_i].ttl -= dt;
            if self.armor_debris[s_i].ttl <= 0.0 {
                self.armor_debris.swap_remove(s_i);
                continue;
            }
            self.armor_debris[s_i].vel.y -= 17.5 * dt;
            self.armor_debris[s_i].yaw += self.armor_debris[s_i].spin_rate * dt;
            let next_p = self.armor_debris[s_i].pos + self.armor_debris[s_i].vel * dt;
            if world.eval_sdf(next_p) < 0.14 {
                let n = world.estimate_normal(next_p);
                let vn = self.armor_debris[s_i].vel.dot(n);
                if vn < 0.0 {
                    self.armor_debris[s_i].vel -= n * (1.45 * vn);
                    self.armor_debris[s_i].vel = self.armor_debris[s_i].vel * 0.62;
                    self.armor_debris[s_i].spin_rate *= 0.72;
                }
                self.armor_debris[s_i].pos += n * 0.14;
            } else {
                self.armor_debris[s_i].pos = next_p;
            }
            s_i += 1;
        }
        // Step physical flying 3D `.OBJ` Concrete/Masonry Rubble Chunks + Kinetic Shrapnel Hits!
        let mut r_i = 0usize;
        while r_i < self.masonry_rubble.len() {
            self.masonry_rubble[r_i].ttl -= dt;
            if self.masonry_rubble[r_i].ttl <= 0.0 {
                self.masonry_rubble.swap_remove(r_i);
                continue;
            }
            self.masonry_rubble[r_i].vel.y -= 19.5 * dt;
            self.masonry_rubble[r_i].yaw += self.masonry_rubble[r_i].spin_rate * dt;
            let next_p = self.masonry_rubble[r_i].pos + self.masonry_rubble[r_i].vel * dt;
            let mut hit_shrapnel_enemy: Option<(usize, Vec3)> = None;
            if self.masonry_rubble[r_i].lethal_shrapnel && self.masonry_rubble[r_i].vel.len_sq() > 28.0 {
                for (ei, en) in self.enemies.iter().enumerate() {
                    let ec = en.pos + Vec3::new(0.0, en.kind.hit_radius() * 0.55, 0.0);
                    if (next_p - ec).len() <= en.kind.hit_radius() + 0.35 {
                        hit_shrapnel_enemy = Some((ei, self.masonry_rubble[r_i].vel.normalized_or(Vec3::UP)));
                        break;
                    }
                }
            }
            if let Some((hit_ei, s_dir)) = hit_shrapnel_enemy {
                self.masonry_rubble[r_i].lethal_shrapnel = false;
                self.masonry_rubble[r_i].vel = -self.masonry_rubble[r_i].vel * 0.35;
                self.damage_enemy(hit_ei, 45.0, s_dir * 6.5, sfx_out);
                r_i += 1;
                continue;
            }
            if world.eval_sdf(next_p) < 0.16 {
                let n = world.estimate_normal(next_p);
                let vn = self.masonry_rubble[r_i].vel.dot(n);
                if vn < 0.0 {
                    self.masonry_rubble[r_i].vel -= n * (1.38 * vn);
                    self.masonry_rubble[r_i].vel = self.masonry_rubble[r_i].vel * 0.55;
                    self.masonry_rubble[r_i].spin_rate *= 0.65;
                }
                if n.y > 0.65 && self.masonry_rubble[r_i].vel.len_sq() < 4.0 {
                    self.masonry_rubble[r_i].lethal_shrapnel = false;
                }
                self.masonry_rubble[r_i].pos += n * 0.15;
            } else {
                self.masonry_rubble[r_i].pos = next_p;
            }
            r_i += 1;
        }
        self.fx_ring.step_fx_120hz(dt, world);

        let player_center = player.pos + player.grav_up * 0.95;
        let slab_shield_pos = if self.held_tk_slab.is_some() {
            Some(p_eye_gaze - g_right * 0.64 + g_up * 0.14 + g_fwd * 1.65)
        } else {
            None
        };
        let chrono_on = self.chrono_timer > 0.0;
        let mut detonations: Vec<(Vec3, Option<Vec3>, f32, f32)> = Vec::new(); // (pt, dir, dmg, crater_radius)
        let mut idx = 0usize;
        while idx < self.projectiles.len() {
            let kind = self.projectiles[idx].kind;
            let is_enemy_proj =
                kind == ProjectileKind::EnemyPlasmaBolt || kind == ProjectileKind::EnemyMortarOrb;
            let p_dt = if is_enemy_proj
                && chrono_on
                && (self.projectiles[idx].pos - self.chrono_center).len() <= self.chrono_radius
            {
                dt * 0.15
            } else {
                dt
            };

            self.projectiles[idx].ttl -= p_dt;
            if self.projectiles[idx].ttl <= 0.0 {
                let expired = self.projectiles.swap_remove(idx);
                if expired.kind == ProjectileKind::PlayerBouncingCsgBomb {
                    detonations.push((expired.pos, Some(expired.vel), expired.damage, 1.95));
                } else if expired.kind == ProjectileKind::PlayerTelekineticBoulder {
                    detonations.push((expired.pos, Some(expired.vel), expired.damage, 1.65));
                }
                continue;
            }

            let grav = match kind {
                ProjectileKind::PlayerBouncingCsgBomb => 11.5,
                ProjectileKind::PlayerTelekineticBoulder => 3.2,
                ProjectileKind::EnemyPlasmaBolt | ProjectileKind::PlayerAstrolabeRazorRing => 0.0,
                ProjectileKind::EnemyMortarOrb => 13.0,
            };
            self.projectiles[idx].vel.y -= grav * p_dt;

            let old_pos = self.projectiles[idx].pos;
            let step_vec = self.projectiles[idx].vel * p_dt;
            let step_len = step_vec.len();
            let new_pos = old_pos + step_vec;

            if kind == ProjectileKind::PlayerAstrolabeRazorRing {
                let is_recalling = (self.projectiles[idx].bounces_left & 0x80) != 0;
                if is_recalling {
                    // Magnetized Boomerang Return Flight: steers continuously toward Turyn's right hand & pierces enemies!
                    let catch_target = player.pos + player.grav_up * 1.25;
                    let to_hand = catch_target - new_pos;
                    let hand_dist = to_hand.len();
                    if hand_dist <= 1.85 {
                        let _ = self.projectiles.swap_remove(idx);
                        player.rail_cooldown = 0.0;
                        self.player_hp = (self.player_hp + 12.0).min(self.max_hp_ceiling);
                        sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                        continue;
                    }
                    let steer_dir = (to_hand * (1.0 / hand_dist)).normalized_or(Vec3::UP);
                    self.projectiles[idx].vel = steer_dir * 52.0;

                    let mut pierced_eidx: Option<usize> = None;
                    for (ei, e) in self.enemies.iter().enumerate() {
                        let e_bit = 1u32 << (ei.min(30));
                        if (self.recalled_hit_mask & e_bit) != 0 {
                            continue;
                        }
                        let ec = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
                        if (new_pos - ec).len() <= e.kind.hit_radius() + 0.72 {
                            pierced_eidx = Some(ei);
                            self.recalled_hit_mask |= e_bit;
                            break;
                        }
                    }
                    if let Some(ei) = pierced_eidx {
                        let backstab_dmg = self.projectiles[idx].damage * 1.45;
                        self.score += 180;
                        self.pending_combat_logs.push(
                            "ASTROLABE BOOMERANG BACKSTAB! (+180)".to_string(),
                        );
                        self.fx_ring.emit_spark_burst(
                            new_pos,
                            -steer_dir,
                            9,
                            12.0,
                            0.15,
                            [0.45, 2.45, 1.95],
                            0.42,
                        );
                        self.damage_enemy(ei, backstab_dmg, steer_dir * 11.5, sfx_out);
                    }
                    self.projectiles[idx].pos = new_pos;
                    idx += 1;
                    continue;
                }

                let mut hit_eidx: Option<usize> = None;
                for (ei, e) in self.enemies.iter().enumerate() {
                    let ec = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
                    if (new_pos - ec).len() <= e.kind.hit_radius() + 0.48 {
                        hit_eidx = Some(ei);
                        break;
                    }
                }
                if let Some(ei) = hit_eidx {
                    let disc = self.projectiles.swap_remove(idx);
                    let max_b = 3 + self.extra_astrolabe_bounces;
                    let banked = (disc.bounces_left & 0x7F) < max_b;
                    if banked {
                        self.score += 140;
                        self.pending_combat_logs.push(
                            "ASTROLABE BANK-RICOCHET SLASH! (+140)".to_string(),
                        );
                    }
                    let d_norm = disc.vel.normalized_or(Vec3::UP);
                    self.fx_ring.emit_spark_burst(
                        new_pos,
                        -d_norm,
                        7,
                        10.5,
                        0.13,
                        [1.85, 2.35, 0.65],
                        0.36,
                    );
                    self.damage_enemy(ei, disc.damage, d_norm * 8.5, sfx_out);
                    continue;
                }

                let (d_sdf, _) = world.eval_sdf_with_mat(new_pos);
                let obj_col = static_meshes.collide_sphere(new_pos, 0.18);
                if d_sdf < 0.16 || obj_col.is_some() {
                    let n = if let Some((on, _, _)) = obj_col {
                        on
                    } else {
                        world.estimate_normal(new_pos)
                    };
                    if (self.projectiles[idx].bounces_left & 0x7F) > 0 {
                        self.projectiles[idx].bounces_left -= 1;
                        self.projectiles[idx].damage *= 1.30; // +30% bank-ricochet compound bonus!
                        self.astrolabe_ricochets += 1;
                        let spd = self.projectiles[idx].vel.len().max(36.0);
                        let v_in = self.projectiles[idx].vel.normalized_or(Vec3::UP);
                        let mut r_dir = (v_in - n * (2.0 * v_in.dot(n))).normalized_or(n);
                        let bounce_origin = old_pos + n * 0.22;

                        // Smart 24-degree (`cos >= 0.9135`) post-bounce magnetic deflection toward nearby anomalies!
                        let mut best_deflect: Option<(Vec3, f32)> = None;
                        for en in &self.enemies {
                            let ec = en.pos + Vec3::new(0.0, en.kind.hit_radius() * 0.5, 0.0);
                            let to_e = ec - bounce_origin;
                            let de = to_e.len();
                            if (0.5..=34.0).contains(&de) {
                                let td = to_e * (1.0 / de);
                                let align = td.dot(r_dir);
                                if align >= 0.9135
                                    && best_deflect.map(|(_, ba)| align > ba).unwrap_or(true)
                                {
                                    best_deflect = Some((td, align));
                                }
                            }
                        }
                        if let Some((snap_dir, _)) = best_deflect {
                            r_dir = snap_dir;
                        }
                        self.projectiles[idx].vel = r_dir * spd;
                        self.projectiles[idx].pos = bounce_origin;
                        self.fx_ring.stamp_scorch_decal(
                            new_pos,
                            n,
                            0.42,
                            DecalKind::CsgRealityBleed,
                            12.0,
                        );
                        self.fx_ring.emit_spark_burst(
                            bounce_origin,
                            n,
                            6,
                            9.5,
                            0.12,
                            [0.45, 2.35, 1.35],
                            0.32,
                        );
                        let bank_sfx = match self.projectiles[idx].bounces_left {
                            2 => SfxKind::AstrolabeRicochet1,
                            1 => SfxKind::AstrolabeRicochet2,
                            _ => SfxKind::AstrolabeRicochet3,
                        };
                        sfx_out.push(SfxEvent::at(bank_sfx, new_pos));
                        idx += 1;
                        continue;
                    } else {
                        let _ = self.projectiles.swap_remove(idx);
                        self.fx_ring.emit_spark_burst(
                            new_pos,
                            n,
                            6,
                            8.5,
                            0.12,
                            [1.85, 2.35, 0.65],
                            0.30,
                        );
                        continue;
                    }
                }
                self.projectiles[idx].pos = new_pos;
                idx += 1;
                continue;
            } else if kind == ProjectileKind::PlayerTelekineticBoulder {
                let mut hit_enemy = false;
                for e in &self.enemies {
                    let ec = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
                    if (new_pos - ec).len() <= e.kind.hit_radius() + 0.65 {
                        hit_enemy = true;
                        break;
                    }
                }
                if hit_enemy
                    || world.eval_sdf(new_pos) < 0.25
                    || static_meshes.collide_sphere(new_pos, 0.28).is_some()
                {
                    let slab_proj = self.projectiles.swap_remove(idx);
                    let r_b = if slab_proj.damage > 200.0 { 1.85 } else { 1.58 };
                    detonations.push((new_pos, Some(slab_proj.vel), slab_proj.damage, r_b));
                    continue;
                }
            } else if kind == ProjectileKind::PlayerBouncingCsgBomb {
                let mut hit_enemy = false;
                for e in &self.enemies {
                    let ec = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.5, 0.0);
                    if (new_pos - ec).len() <= e.kind.hit_radius() + 0.35 {
                        hit_enemy = true;
                        break;
                    }
                }
                if hit_enemy {
                    let bomb = self.projectiles.swap_remove(idx);
                    detonations.push((bomb.pos, Some(bomb.vel), bomb.damage, 1.95));
                    continue;
                }

                let (d_sdf, _) = world.eval_sdf_with_mat(new_pos);
                let obj_col = static_meshes.collide_sphere(new_pos, 0.22);
                if d_sdf < 0.18 || obj_col.is_some() {
                    let n = if let Some((on, _, _)) = obj_col {
                        on
                    } else {
                        world.estimate_normal(new_pos)
                    };
                    if self.projectiles[idx].bounces_left > 0 && n.y > 0.45 {
                        self.projectiles[idx].bounces_left -= 1;
                        let vn = self.projectiles[idx].vel.dot(n);
                        if vn < 0.0 {
                            self.projectiles[idx].vel -= n * (1.68 * vn);
                            self.projectiles[idx].vel = self.projectiles[idx].vel * 0.78;
                        }
                        self.projectiles[idx].pos = old_pos + n * 0.22;
                        sfx_out.push(SfxEvent::at(SfxKind::Land, new_pos));
                        idx += 1;
                        continue;
                    } else {
                        let bomb = self.projectiles.swap_remove(idx);
                        detonations.push((new_pos, Some(bomb.vel), bomb.damage, 1.95));
                        continue;
                    }
                }
            } else {
                // Milestone v2.4 Multi-Faction Skirmish Crossfire:
                // Faction-tagged `EnemyPlasmaBolt` (`0x40` Blacksite Wardens vs `0x80` Ossuary Swarm)
                // damages rival-faction enemies, strips geodesic cages, and sparks live crossfire!
                if let Some(src_fac) = EnemyFaction::from_bolt_tag(self.projectiles[idx].bounces_left) {
                    let mut hit_rival: Option<usize> = None;
                    for (ei, e) in self.enemies.iter().enumerate() {
                        if e.kind.faction() != src_fac && e.hp > 0.0 {
                            let ec = e.pos + Vec3::new(0.0, e.kind.hit_radius() * 0.55, 0.0);
                            if (new_pos - ec).len() <= e.kind.hit_radius() + 0.35 {
                                hit_rival = Some(ei);
                                break;
                            }
                        }
                    }
                    if let Some(ei) = hit_rival {
                        let bolt = self.projectiles.swap_remove(idx);
                        let bdir = bolt.vel.normalized_or(Vec3::UP);
                        self.faction_skirmish_hits = self.faction_skirmish_hits.wrapping_add(1);
                        self.fx_ring.emit_spark_burst(
                            new_pos,
                            -bdir,
                            6,
                            9.5,
                            0.12,
                            [2.25, 1.35, 0.35],
                            0.30,
                        );
                        self.damage_enemy(ei, (bolt.damage * 2.1).max(22.0), bdir * 4.5, sfx_out);
                        continue;
                    }
                }
                // Hovering Telekinetic Monolith Slab absorbs frontal enemy bolts & supercharges!
                if let Some(sh_pos) = slab_shield_pos {
                    if (new_pos - sh_pos).len() < 0.98 {
                        self.projectiles.swap_remove(idx);
                        if let Some(ref mut sl) = self.held_tk_slab {
                            sl.supercharged = true;
                        }
                        sfx_out.push(SfxEvent::at(SfxKind::TelekineticRip, sh_pos));
                        self.push_rumble(0.30, 0.55, 0.08);
                        continue;
                    }
                }
                if (new_pos - player_center).len() < 0.78 {
                    let bolt = self.projectiles.swap_remove(idx);
                    self.player_hp -= bolt.damage;
                    self.hurt_flash_timer = 0.28;
                    sfx_out.push(SfxEvent::local(SfxKind::PlayerHurt));
                    self.push_rumble(0.85, 0.70, 0.18);
                    if self.player_hp <= 0.0 {
                        self.player_hp = 100.0;
                        let (sp, syaw) = self.custom_spawn.unwrap_or_else(|| world.biome.spawn_point());
                        *player = PlayerState::spawn_at(sp, syaw);
                        sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
                    }
                    continue;
                }
                if step_len > 1e-4 {
                    if world.eval_sdf(new_pos) < 0.12
                        || static_meshes.collide_sphere(new_pos, 0.15).is_some()
                    {
                        self.projectiles.swap_remove(idx);
                        continue;
                    }
                }
            }

            self.projectiles[idx].pos = new_pos;
            idx += 1;
        }

        for (bpt, bdir, bdmg, brad) in detonations {
            self.detonate_csg_blast_directional(bpt, bdir, bdmg, brad, player, cfg, world, sfx_out);
        }

        let mut p_i = 0usize;
        while p_i < self.pickups.len() {
            if self.pickups[p_i].ttl < 9000.0 {
                self.pickups[p_i].ttl -= dt;
            }
            if self.pickups[p_i].ttl <= 0.0 {
                self.pickups.swap_remove(p_i);
                continue;
            }
            let to_pl = player_center - self.pickups[p_i].pos;
            let d = to_pl.len();
            if d < 1.55 {
                let pk = self.pickups.swap_remove(p_i);
                self.player_hp = (self.player_hp + pk.hp_bonus).min(self.max_hp_ceiling.max(150.0));
                player.dash_charges = (player.dash_charges + 1.0).min(2.0);
                if self.chrono_timer <= 0.0 {
                    self.chrono_energy = (self.chrono_energy + 0.40).min(1.0);
                }
                self.score += 25;
                sfx_out.push(SfxEvent::local(SfxKind::PickupChime));
                self.push_rumble(0.20, 0.45, 0.08);
                continue;
            } else if d < 4.2 && d > 1e-3 {
                self.pickups[p_i].pos += to_pl.normalized() * (11.5 * dt);
            }
            p_i += 1;
        }

        if !self.ai_enabled {
            return;
        }

        if self.enemies.is_empty() {
            self.wave_intermission += dt;
            if self.wave_intermission >= 1.8 {
                self.wave_intermission = 0.0;
                self.spawn_next_wave(world.biome);
                sfx_out.push(SfxEvent::local(SfxKind::ArenaSwitch));
            }
            return;
        }

        self.sync_enemy_anim_len();
        let p_eye = player.eye_pos(cfg);
        let (p_fwd, _, _) = player.camera_basis();
        let mut spawned_bolts: Vec<Projectile> = Vec::new();
        let n_enemies = self.enemies.len();

        for i in 0..n_enemies {
            let in_chrono = chrono_on
                && (self.enemies[i].pos - self.chrono_center).len() <= self.chrono_radius;
            let dt = if in_chrono { dt * 0.15 } else { dt };
            self.enemies[i].hurt_flash = (self.enemies[i].hurt_flash - dt).max(0.0);
            self.enemies[i].fire_cooldown -= dt;
            self.enemies[i].phase_seed += dt * 2.2;
            self.enemy_anim[i].hurt_stagger = (self.enemy_anim[i].hurt_stagger - dt).max(0.0);
            self.enemy_anim[i].lunge_timer = (self.enemy_anim[i].lunge_timer - dt).max(0.0);

            // Telegraphed pre-attack windup flare (`0.30s -> 0.0s` before firing)
            let fc = self.enemies[i].fire_cooldown;
            self.enemy_anim[i].attack_windup = if fc > 0.0 && fc <= 0.30 {
                (0.30 - fc) / 0.30
            } else {
                (self.enemy_anim[i].attack_windup - dt * 5.0).max(0.0)
            };

            let e_pos = self.enemies[i].pos;
            let raw_to_player = p_eye - e_pos;
            let player_dist = raw_to_player.len().max(0.1);
            if world.biome == ArenaBiome::NavierFallsCity && player_dist > 88.0 {
                self.enemies[i].vel.x *= 0.88;
                self.enemies[i].vel.z *= 0.88;
                continue;
            }
            let far_throttle_skip = player_dist > 48.0 && ((self.ai_tick_counter as usize + i) % 12 != 0);
            let my_fac = self.enemies[i].kind.faction();
            let mut target_eye = p_eye;
            let mut bolt_fac_tag = 0u8;
            if player_dist > 15.5 && (!far_throttle_skip || self.enemies[i].fire_cooldown <= 0.02) {
                let mut best_rd = (player_dist * 0.85).min(28.0);
                for j in 0..n_enemies {
                    if i != j && self.enemies[j].hp > 0.0 && self.enemies[j].kind.faction() != my_fac {
                        let r_pt = self.enemies[j].pos + Vec3::new(0.0, self.enemies[j].kind.hit_radius() * 0.55, 0.0);
                        let rd_j = (r_pt - e_pos).len();
                        if rd_j < best_rd && (r_pt.y - e_pos.y).abs() < 9.5 {
                            best_rd = rd_j;
                            target_eye = r_pt;
                            bolt_fac_tag = my_fac.bolt_tag_byte();
                        }
                    }
                }
            }
            let p_eye = target_eye;
            let to_player = p_eye - e_pos;
            let dist = to_player.len().max(0.1);
            let dir_to_p = to_player * (1.0 / dist);
            let target_yaw = dir_to_p.x.atan2(dir_to_p.z);
            // Smooth angular yaw tracking so enemies turn naturally rather than snapping 180-deg in 1 tick!
            let mut dyaw = target_yaw - self.enemies[i].yaw;
            while dyaw > std::f32::consts::PI {
                dyaw -= std::f32::consts::TAU;
            }
            while dyaw < -std::f32::consts::PI {
                dyaw += std::f32::consts::TAU;
            }
            self.enemies[i].yaw += dyaw * (11.5 * dt).min(1.0);
            let strafe_right = Vec3::new(dir_to_p.z, 0.0, -dir_to_p.x).normalized_or(Vec3::new(1.0, 0.0, 0.0));

            // Pairwise Tactical Squad Separation & Flanking Vector (prevents enemy clumping in city lanes!)
            let mut sep_xz = Vec3::ZERO;
            for j in 0..n_enemies {
                if i == j {
                    continue;
                }
                let diff = Vec3::new(e_pos.x - self.enemies[j].pos.x, 0.0, e_pos.z - self.enemies[j].pos.z);
                let d2 = diff.len_sq();
                if d2 > 1e-4 && d2 < 2.25 * 2.25 {
                    let d_j = d2.sqrt();
                    sep_xz += diff * ((2.25 - d_j) / (d_j * 2.25));
                }
            }

            let stagger_damp = if self.enemy_anim[i].hurt_stagger > 0.05 { 0.38 } else { 1.0 };
            let exposed = self.enemies[i].is_core_exposed();

            match self.enemies[i].kind {
                EnemyKind::CyberDrone => {
                    let weave = self.enemies[i].phase_seed.sin();
                    // Evasive barrel-jink when Turyn aims directly at the Drone!
                    let aim_cos = (-dir_to_p).dot(p_fwd);
                    let jink = if aim_cos > 0.965 {
                        if (i & 1) == 0 { 1.35 } else { -1.35 }
                    } else {
                        0.0
                    };
                    let desired_d = 12.0f32;
                    let radial = if dist > desired_d + 2.0 {
                        1.0
                    } else if dist < desired_d - 3.0 {
                        -0.8
                    } else {
                        0.0
                    };
                    let target_y = if e_pos.y < -3.8 {
                        (p_eye.y + 0.45).clamp(-6.9, -4.75)
                    } else {
                        (p_eye.y + 2.8 + (self.enemies[i].phase_seed * 0.7).cos() * 1.4).max(2.6)
                    };
                    let raw_horiz = (Vec3::new(dir_to_p.x, 0.0, dir_to_p.z) * (radial * 8.5)
                        + strafe_right * ((weave + jink) * 7.5)
                        + sep_xz * 4.5)
                        * stagger_damp;
                    let steered_h = if far_throttle_skip {
                        raw_horiz
                    } else {
                        steer_whiskers_3d(world, e_pos, raw_horiz, 1.85, false)
                    };
                    let wish_v = Vec3::new(steered_h.x, (target_y - e_pos.y).clamp(-4.5, 4.5), steered_h.z);
                    self.enemies[i].vel = self.enemies[i].vel.lerp(wish_v, (5.5 * dt).min(1.0));
                    let lat_spd = self.enemies[i].vel.dot(strafe_right);
                    self.enemy_anim[i].bank_roll = self.enemy_anim[i].bank_roll * 0.86 + (lat_spd * 0.09).clamp(-0.85, 0.85) * 0.14;

                    { let step_e = self.enemies[i].vel * dt; self.enemies[i].pos += step_e; }
                    let d_w = world.eval_sdf(self.enemies[i].pos);
                    if d_w < 1.1 {
                        let n = world.estimate_normal(self.enemies[i].pos);
                        self.enemies[i].pos += n * (1.1 - d_w);
                    }
                    if self.enemies[i].fire_cooldown <= 0.0 && dist < 44.0 {
                        self.enemies[i].fire_cooldown = 1.45;
                        spawned_bolts.push(Projectile {
                            kind: ProjectileKind::EnemyPlasmaBolt,
                            pos: self.enemies[i].pos + dir_to_p * 1.1,
                            vel: dir_to_p * 22.0,
                            ttl: 3.2,
                            bounces_left: bolt_fac_tag,
                            damage: 11.0,
                        });
                    }
                }
                EnemyKind::StrikerMech => {
                    let flat_dir = Vec3::new(dir_to_p.x, 0.0, dir_to_p.z).normalized_or(Vec3::new(0.0, 0.0, 1.0));
                    let flank_sign = if (i & 1) == 0 { 1.0 } else { -1.0 };
                    let flank = (self.enemies[i].phase_seed * 0.65).sin() * 0.38 * flank_sign;
                    let base_spd = if exposed { 10.6 } else { 8.7 };
                    let lunge_mult = if self.enemy_anim[i].lunge_timer > 0.0 { 1.68 } else { 1.0 };
                    let raw_dir = (flat_dir + strafe_right * flank + sep_xz * 0.65).normalized_or(flat_dir);
                    let wish_s = raw_dir * (base_spd * lunge_mult * stagger_damp);
                    let steered = if far_throttle_skip {
                        wish_s
                    } else {
                        steer_whiskers_3d(world, e_pos + Vec3::new(0.0, 0.95, 0.0), wish_s, 1.75, true)
                    };
                    self.enemies[i].vel.x = self.enemies[i].vel.x * 0.80 + steered.x * 0.20;
                    self.enemies[i].vel.z = self.enemies[i].vel.z * 0.80 + steered.z * 0.20;
                    self.enemies[i].vel.y -= 22.0 * dt;
                    { let step_e = self.enemies[i].vel * dt; self.enemies[i].pos += step_e; }

                    let pre_vy = self.enemies[i].vel.y;
                    let foot_probe = self.enemies[i].pos + Vec3::new(0.0, 0.55, 0.0);
                    let d_f = world.eval_sdf(foot_probe);
                    let mut landed_n_y = 0.0f32;
                    if d_f < 0.55 {
                        let n = world.estimate_normal(foot_probe);
                        self.enemies[i].pos += n * (0.55 - d_f);
                        landed_n_y = landed_n_y.max(n.y);
                    } else if pre_vy <= 1.0 {
                        if let Some((mn, mpen, _)) = static_meshes.collide_sphere(foot_probe, 0.55) {
                            if mn.y > 0.35 {
                                self.enemies[i].pos += mn * mpen;
                                landed_n_y = landed_n_y.max(mn.y);
                            }
                        }
                    }
                    if landed_n_y > 0.55 {
                        if pre_vy < -17.5 {
                            let fall_dmg = ((-pre_vy - 16.0) * 24.0).clamp(95.0, 380.0);
                            self.enemies[i].hp -= fall_dmg;
                            self.enemies[i].hurt_flash = 0.25;
                            self.enemy_anim[i].hurt_stagger = 0.45;
                            if self.enemies[i].hp <= 0.0 {
                                self.skyline_ringouts += 1;
                                self.score += 260;
                                self.pending_combat_logs.push(
                                    "SKYLINE RING-OUT: STRIKER SHATTERED FROM ROOFTOP FALL! (+260)".to_string(),
                                );
                            }
                        }
                        {
                            self.enemies[i].vel.y = self.enemies[i].vel.y.max(0.0);
                            // Trigger Scythe Dash-Lunge or Obstacle Vault!
                            let blocked_ahead = world.eval_sdf(self.enemies[i].pos + Vec3::new(0.0, 0.9, 0.0) + flat_dir * 1.3) < 0.45;
                            if (dist < 14.5 && self.enemies[i].phase_seed.sin() > 0.93 && self.enemy_anim[i].hurt_stagger <= 0.0)
                                || (blocked_ahead && player.pos.y > self.enemies[i].pos.y + 1.2)
                            {
                                self.enemies[i].vel.y = 8.8;
                                self.enemies[i].vel += flat_dir * 4.5;
                                self.enemy_anim[i].lunge_timer = 0.42;
                            }
                        }
                    }
                    let h_spd = Vec3::new(self.enemies[i].vel.x, 0.0, self.enemies[i].vel.z).len();
                    self.enemy_anim[i].stride_phase += h_spd * dt * (if exposed { 3.2 } else { 2.55 });

                    if self.enemies[i].fire_cooldown <= 0.0 && dist < 34.0 {
                        self.enemies[i].fire_cooldown = 1.65;
                        let muzzle_e = self.enemies[i].pos + Vec3::new(0.0, 1.35, 0.0) + dir_to_p * 0.9;
                        let aim_d = (p_eye - muzzle_e).normalized_or(dir_to_p);
                        spawned_bolts.push(Projectile {
                            kind: ProjectileKind::EnemyPlasmaBolt,
                            pos: muzzle_e,
                            vel: aim_d * 20.0,
                            ttl: 3.0,
                            bounces_left: bolt_fac_tag,
                            damage: 13.0,
                        });
                    }
                }
                EnemyKind::ArtilleryTurret => {
                    self.enemies[i].vel.y -= 20.0 * dt;
                    self.enemies[i].vel.x *= 0.90;
                    self.enemies[i].vel.z *= 0.90;
                    { let step_e = self.enemies[i].vel * dt; self.enemies[i].pos += step_e; }
                    let pre_vy = self.enemies[i].vel.y;
                    let probe = self.enemies[i].pos + Vec3::new(0.0, 0.6, 0.0);
                    let df = world.eval_sdf(probe);
                    let mut landed_ny = 0.0f32;
                    if df < 0.6 {
                        let n = world.estimate_normal(probe);
                        self.enemies[i].pos += n * (0.6 - df);
                        landed_ny = landed_ny.max(n.y);
                    } else if let Some((mn, mpen, _)) = static_meshes.collide_sphere(probe, 0.6) {
                        self.enemies[i].pos += mn * mpen;
                        landed_ny = landed_ny.max(mn.y);
                    }
                    if landed_ny > 0.5 {
                        if pre_vy < -17.5 {
                            self.enemies[i].hp -= ((-pre_vy - 15.5) * 26.0).clamp(110.0, 420.0);
                            if self.enemies[i].hp <= 0.0 {
                                self.skyline_ringouts += 1;
                                self.score += 260;
                                self.pending_combat_logs.push(
                                    "SKYLINE RING-OUT: SENTINEL SHATTERED FROM ROOFTOP FALL! (+260)".to_string(),
                                );
                            }
                        }
                        self.enemies[i].vel.y = 0.0;
                    }
                    if self.enemies[i].fire_cooldown <= 0.0 && dist < 48.0 {
                        self.enemies[i].fire_cooldown = 2.25;
                        self.enemy_anim[i].hurt_stagger = 0.14; // Upward mortar recoil kick!
                        let muzzle_e = self.enemies[i].pos + Vec3::new(0.0, 1.8, 0.0);
                        let flight_t = (dist / 21.0).clamp(0.35, 2.0);
                        let v_xz = Vec3::new(p_eye.x - muzzle_e.x, 0.0, p_eye.z - muzzle_e.z) * (1.0 / flight_t);
                        let vy = (p_eye.y - muzzle_e.y) / flight_t + 0.5 * 13.0 * flight_t;
                        spawned_bolts.push(Projectile {
                            kind: ProjectileKind::EnemyMortarOrb,
                            pos: muzzle_e,
                            vel: Vec3::new(v_xz.x, vy, v_xz.z),
                            ttl: 3.6,
                            bounces_left: 0,
                            damage: 18.0,
                        });
                    }
                }
                EnemyKind::OmegaOverlord => {
                    let orbit = self.enemies[i].phase_seed * 0.55;
                    let raw_h = (strafe_right * (orbit.cos() * 6.5)
                        + Vec3::new(dir_to_p.x, 0.0, dir_to_p.z) * (if dist > 15.0 { 4.5 } else { -2.0 })
                        + sep_xz * 3.0)
                        * stagger_damp;
                    let steered_h = steer_whiskers_3d(world, e_pos, raw_h, 2.4, false);
                    let target_y = if e_pos.y < -3.8 {
                        (p_eye.y + 0.35).clamp(-6.8, -4.9)
                    } else {
                        (p_eye.y + 1.8 + orbit.sin() * 1.1).max(2.2)
                    };
                    self.enemies[i].vel = self.enemies[i].vel.lerp(
                        Vec3::new(steered_h.x, (target_y - e_pos.y) * 2.0, steered_h.z),
                        (4.0 * dt).min(1.0),
                    );
                    let lat_spd = self.enemies[i].vel.dot(strafe_right);
                    self.enemy_anim[i].bank_roll = self.enemy_anim[i].bank_roll * 0.88 + (lat_spd * 0.06).clamp(-0.5, 0.5) * 0.12;
                    { let step_e = self.enemies[i].vel * dt; self.enemies[i].pos += step_e; }
                    let dw = world.eval_sdf(self.enemies[i].pos);
                    if dw < 1.8 {
                        let push_n = world.estimate_normal(self.enemies[i].pos);
                        self.enemies[i].pos += push_n * (1.8 - dw);
                    }
                    if self.enemies[i].fire_cooldown <= 0.0 && dist < 50.0 {
                        self.enemies[i].fire_cooldown = 1.35 + self.next_rand01() * 0.25;
                        let muzzle_e = self.enemies[i].pos + Vec3::new(0.0, 1.4, 0.0);
                        let base_d = (p_eye - muzzle_e).normalized_or(dir_to_p);
                        for s in [-0.14f32, 0.0, 0.14] {
                            let d = (base_d + strafe_right * s).normalized();
                            spawned_bolts.push(Projectile {
                                kind: ProjectileKind::EnemyPlasmaBolt,
                                pos: muzzle_e + d * 1.4,
                                vel: d * 24.0,
                                ttl: 3.5,
                                bounces_left: bolt_fac_tag,
                                damage: 14.0,
                            });
                        }
                    }
                }
                EnemyKind::SkitterSpider => {
                    // Arachne Rebar Weaver: 3+3 Tripod Skitter + Obstacle Steering + Vertical Facade Wall-Vaulting!
                    let flat_dir = Vec3::new(dir_to_p.x, 0.0, dir_to_p.z).normalized_or(Vec3::new(0.0, 0.0, 1.0));
                    let zig = (self.enemies[i].phase_seed * 2.35).sin() * 0.82;
                    let skitter_spd = (if exposed { 13.4 } else { 11.4 }) * stagger_damp;
                    let raw_v = (flat_dir + strafe_right * zig + sep_xz * 0.55).normalized_or(flat_dir) * skitter_spd;
                    let steered = steer_whiskers_3d(world, e_pos + Vec3::new(0.0, 0.55, 0.0), raw_v, 1.55, true);
                    self.enemies[i].vel.x = self.enemies[i].vel.x * 0.76 + steered.x * 0.24;
                    self.enemies[i].vel.z = self.enemies[i].vel.z * 0.76 + steered.z * 0.24;
                    self.enemies[i].vel.y -= 24.0 * dt;
                    { let step_e = self.enemies[i].vel * dt; self.enemies[i].pos += step_e; }

                    let wall_ahead = world.eval_sdf(self.enemies[i].pos + Vec3::new(0.0, 0.65, 0.0) + flat_dir * 0.95);
                    if wall_ahead < 0.38 && player.pos.y > self.enemies[i].pos.y + 1.4 {
                        // Arachne Vertical Facade Scramble: Vaults straight up urban ledges & overpasses!
                        self.enemies[i].vel.y = self.enemies[i].vel.y.max(10.6);
                        self.enemy_anim[i].lunge_timer = 0.35;
                    }

                    let pre_vy = self.enemies[i].vel.y;
                    let foot_probe = self.enemies[i].pos + Vec3::new(0.0, 0.42, 0.0);
                    let d_f = world.eval_sdf(foot_probe);
                    let mut landed_ny = 0.0f32;
                    if d_f < 0.44 {
                        let n = world.estimate_normal(foot_probe);
                        self.enemies[i].pos += n * (0.44 - d_f);
                        landed_ny = landed_ny.max(n.y);
                    } else if pre_vy <= 1.0 {
                        if let Some((mn, mpen, _)) = static_meshes.collide_sphere(foot_probe, 0.44) {
                            if mn.y > 0.35 {
                                self.enemies[i].pos += mn * mpen;
                                landed_ny = landed_ny.max(mn.y);
                            }
                        }
                    }
                    if landed_ny > 0.50 {
                        if pre_vy < -18.5 {
                            self.enemies[i].hp -= ((-pre_vy - 17.0) * 22.0).clamp(85.0, 320.0);
                            if self.enemies[i].hp <= 0.0 {
                                self.skyline_ringouts += 1;
                                self.score += 260;
                                self.pending_combat_logs.push(
                                    "SKYLINE RING-OUT: ARACHNE SHATTERED FROM ROOFTOP FALL! (+260)".to_string(),
                                );
                            }
                        }
                        {
                            self.enemies[i].vel.y = self.enemies[i].vel.y.max(0.0);
                            if dist < 15.5 && (self.enemies[i].phase_seed * 2.4).sin() > 0.85 {
                                self.enemies[i].vel.y = 9.4;
                                self.enemies[i].vel += (flat_dir + strafe_right * (zig * 0.5)).normalized() * 5.2;
                                self.enemy_anim[i].lunge_timer = 0.38;
                            }
                        }
                    }
                    let h_spd = Vec3::new(self.enemies[i].vel.x, 0.0, self.enemies[i].vel.z).len();
                    self.enemy_anim[i].stride_phase += h_spd * dt * (if exposed { 3.8 } else { 3.1 });

                    if self.enemies[i].fire_cooldown <= 0.0 && dist < 32.0 {
                        self.enemies[i].fire_cooldown = 1.18;
                        let muzzle_e = self.enemies[i].pos + Vec3::new(0.0, 0.78, 0.0) + flat_dir * 0.85;
                        let base_d = (p_eye - muzzle_e).normalized_or(dir_to_p);
                        for sp in [-0.055f32, 0.055f32] {
                            let d = (base_d + strafe_right * sp).normalized();
                            spawned_bolts.push(Projectile {
                                kind: ProjectileKind::EnemyPlasmaBolt,
                                pos: muzzle_e,
                                vel: d * 25.0,
                                ttl: 2.8,
                                bounces_left: bolt_fac_tag,
                                damage: 8.5,
                            });
                        }
                    }
                }
                EnemyKind::VoidWraith => {
                    let phase = self.enemies[i].phase_seed * 0.85;
                    let desired_d = 13.5f32;
                    let radial = if dist > desired_d + 2.5 {
                        5.8
                    } else if dist < desired_d - 2.5 {
                        -4.4
                    } else {
                        0.0
                    };
                    let target_y = if e_pos.y < -3.8 {
                        (p_eye.y + 0.30).clamp(-6.9, -4.85)
                    } else {
                        (p_eye.y + 0.55 + (phase * 1.4).sin() * 0.95).max(1.35)
                    };
                    let raw_h = (Vec3::new(dir_to_p.x, 0.0, dir_to_p.z) * radial
                        + strafe_right * (phase.cos() * 8.2)
                        + sep_xz * 3.5)
                        * stagger_damp;
                    let steered_h = steer_whiskers_3d(world, e_pos + Vec3::new(0.0, 1.0, 0.0), raw_h, 1.8, false);
                    let wish = Vec3::new(steered_h.x, (target_y - e_pos.y).clamp(-4.5, 4.5) * 2.1, steered_h.z);
                    self.enemies[i].vel = self.enemies[i].vel.lerp(wish, (4.8 * dt).min(1.0));
                    let lat_spd = self.enemies[i].vel.dot(strafe_right);
                    self.enemy_anim[i].bank_roll = self.enemy_anim[i].bank_roll * 0.86 + (lat_spd * 0.08).clamp(-0.7, 0.7) * 0.14;
                    { let step_e = self.enemies[i].vel * dt; self.enemies[i].pos += step_e; }
                    let dw = world.eval_sdf(self.enemies[i].pos + Vec3::new(0.0, 1.0, 0.0));
                    if dw < 1.15 {
                        let push_n = world.estimate_normal(self.enemies[i].pos + Vec3::new(0.0, 1.0, 0.0));
                        self.enemies[i].pos += push_n * (1.15 - dw);
                    }
                    if self.enemies[i].fire_cooldown <= 0.0 && dist < 46.0 {
                        self.enemies[i].fire_cooldown = 1.55;
                        let muzzle_e = self.enemies[i].pos + Vec3::new(0.0, 1.48, 0.0);
                        for side in [-0.52f32, 0.52f32] {
                            let origin_s = muzzle_e + strafe_right * side;
                            let aim_s = (p_eye - origin_s).normalized_or(dir_to_p);
                            spawned_bolts.push(Projectile {
                                kind: ProjectileKind::EnemyPlasmaBolt,
                                pos: origin_s + aim_s * 0.55,
                                vel: aim_s * 23.5,
                                ttl: 3.4,
                                bounces_left: bolt_fac_tag,
                                damage: 11.5,
                            });
                        }
                    }
                }
            }
        }
        // Milestone v1.9 Post-Step Skyline Ring-Out & Navier Hydro-Gorge Turbine Sweep!
        let is_navier = world.biome == ArenaBiome::NavierFallsCity;
        let is_abyss = world.biome == ArenaBiome::EventInfinityAbyss;
        let mut ei_sw = 0usize;
        while ei_sw < self.enemies.len() {
            let ep = self.enemies[ei_sw].pos;
            let in_sump_dry = is_navier && ep.y < -3.85 && ep.y > -7.90 && ep.z.abs() <= 30.0;
            let gorge_plunge = (is_navier && !in_sump_dry && ep.y < -2.25 && (ep.x.abs() < 4.45 || ep.z < -41.5))
                || (is_navier && ep.y <= -7.92)
                || (is_abyss && ep.y < -3.6);
            if gorge_plunge && self.enemies[ei_sw].hp > 0.0 {
                self.enemies[ei_sw].hp = 0.0;
                self.skyline_ringouts += 1;
                self.score += 260;
                let ringout_msg = if is_abyss {
                    format!(
                        "ABYSS RING-OUT: {} CONSUMED BY SINGULARITY CHASM! (+260)",
                        self.enemies[ei_sw].kind.short_label()
                    )
                } else {
                    format!(
                        "SKYLINE RING-OUT: {} SWEPT INTO NAVIER HYDRO-GORGE! (+260)",
                        self.enemies[ei_sw].kind.short_label()
                    )
                };
                self.pending_combat_logs.push(ringout_msg);
            }
            if self.enemies[ei_sw].hp <= 0.0 {
                if ei_sw < self.enemy_anim.len() {
                    self.enemy_anim.swap_remove(ei_sw);
                }
                let dead = self.enemies.swap_remove(ei_sw);
                let dc = dead.pos + Vec3::new(0.0, dead.kind.hit_radius() * 0.5, 0.0);
                self.armor_shatters += 1;
                self.spawn_armor_shatter_debris(dc, dead.kind.hit_radius(), 6);
                self.fx_ring.emit_armor_shatter_burst(dc, dead.kind.hit_radius() * 1.2);
                self.kills += 1;
                self.score += dead.kind.score_value();
                self.kill_flash_timer = 0.24;
                sfx_out.push(SfxEvent::at(SfxKind::EnemyExplode, dead.pos));
                self.push_rumble(0.78, 0.92, 0.16);
                continue;
            }
            ei_sw += 1;
        }
        self.projectiles.extend(spawned_bolts);
    }
}

/// Milestone v1.8 3D SDF Whisker Obstacle-Avoidance & Gorge Drop-Off Steering:
/// Probes forward (`probe_dist`) and `±38°` left/right whiskers so ground & low-flying enemies
/// steer cleanly around skyscraper corners, colonnade pillars, and Navier Falls gorge drop-offs!
#[inline]
fn steer_whiskers_3d(
    world: &SdfCsgWorld,
    probe_origin: Vec3,
    wish_horiz: Vec3,
    probe_dist: f32,
    avoid_cliff_drop: bool,
) -> Vec3 {
    let spd = Vec3::new(wish_horiz.x, 0.0, wish_horiz.z).len();
    if spd < 0.25 {
        return wish_horiz;
    }
    let fwd = Vec3::new(wish_horiz.x, 0.0, wish_horiz.z) * (1.0 / spd);
    let right = Vec3::new(fwd.z, 0.0, -fwd.x);
    let d_c = world.eval_sdf(probe_origin + fwd * probe_dist);
    let cliff_ahead = avoid_cliff_drop
        && world.eval_sdf(Vec3::new(
            probe_origin.x + fwd.x * 1.65,
            probe_origin.y - 2.35,
            probe_origin.z + fwd.z * 1.65,
        )) > 1.25;
    if d_c >= 0.72 && !cliff_ahead {
        return wish_horiz;
    }
    // 38-deg whisker probes (`cos 38° = 0.788, sin 38° = 0.616`)
    let wl = fwd * 0.788 - right * 0.616;
    let wr = fwd * 0.788 + right * 0.616;
    let mut score_l = world.eval_sdf(probe_origin + wl * probe_dist);
    let mut score_r = world.eval_sdf(probe_origin + wr * probe_dist);
    if avoid_cliff_drop {
        let drop_l = world.eval_sdf(Vec3::new(
            probe_origin.x + wl.x * 1.65,
            probe_origin.y - 2.35,
            probe_origin.z + wl.z * 1.65,
        ));
        let drop_r = world.eval_sdf(Vec3::new(
            probe_origin.x + wr.x * 1.65,
            probe_origin.y - 2.35,
            probe_origin.z + wr.z * 1.65,
        ));
        if drop_l > 1.25 {
            score_l -= 2.0;
        }
        if drop_r > 1.25 {
            score_r -= 2.0;
        }
    }
    let chosen = if score_l >= score_r { wl } else { wr };
    chosen * spd
}

#[inline]
fn ray_sphere_hit(ray: &Ray3, center: Vec3, radius: f32, max_t: f32) -> Option<f32> {
    let oc = ray.origin - center;
    let b = oc.dot(ray.dir);
    let c = oc.len_sq() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    let t0 = -b - s;
    if t0 > 0.05 && t0 < max_t {
        return Some(t0);
    }
    let t1 = -b + s;
    if t1 > 0.05 && t1 < max_t {
        Some(t1)
    } else {
        None
    }
}

// =============================================================================
// Volumetric Closed 3D Multi-Material Wavefront .OBJ Enemy AI, Projectile & Pickups
// =============================================================================

fn register_combat_obj_templates(meshes: &mut MeshWorld) -> CombatTemplateIds {
    let user_prop_count = meshes.templates.len();
    let drone_mesh = meshes.templates.len();
    meshes.templates.push(build_drone_enemy_obj());
    let striker_mesh = meshes.templates.len();
    meshes.templates.push(build_striker_enemy_obj());
    let turret_mesh = meshes.templates.len();
    meshes.templates.push(build_turret_enemy_obj());
    let overlord_mesh = meshes.templates.len();
    meshes.templates.push(build_overlord_boss_obj());
    let spider_mesh = meshes.templates.len();
    meshes.templates.push(build_skitter_spider_enemy_obj());
    let wraith_mesh = meshes.templates.len();
    meshes.templates.push(build_void_wraith_enemy_obj());

    let drone_core_mesh = meshes.templates.len();
    meshes.templates.push(build_drone_exposed_core_obj());
    let striker_core_mesh = meshes.templates.len();
    meshes.templates.push(build_striker_exposed_core_obj());
    let turret_core_mesh = meshes.templates.len();
    meshes.templates.push(build_turret_exposed_core_obj());
    let overlord_core_mesh = meshes.templates.len();
    meshes.templates.push(build_overlord_exposed_core_obj());
    let spider_core_mesh = meshes.templates.len();
    meshes.templates.push(build_skitter_spider_core_obj());
    let wraith_core_mesh = meshes.templates.len();
    meshes.templates.push(build_void_wraith_core_obj());

    let drone_wing_mesh = meshes.templates.len();
    meshes.templates.push(build_drone_articulated_wings_obj());
    let striker_scythe_mesh = meshes.templates.len();
    meshes.templates.push(build_striker_bipedal_side_obj(-1.0, "AI-STRIKER-LIMB-L.OBJ"));
    let striker_limb_b_mesh = meshes.templates.len();
    meshes.templates.push(build_striker_bipedal_side_obj(1.0, "AI-STRIKER-LIMB-R.OBJ"));
    let turret_gimbal_mesh = meshes.templates.len();
    meshes.templates.push(build_turret_articulated_gimbal_obj());
    let overlord_halo_mesh = meshes.templates.len();
    meshes.templates.push(build_overlord_articulated_halo_obj());
    let spider_legs_mesh = meshes.templates.len();
    meshes.templates.push(build_skitter_spider_tripod_obj(0, "AI-SPIDER-TRIPOD-A.OBJ"));
    let spider_legs_b_mesh = meshes.templates.len();
    meshes.templates.push(build_skitter_spider_tripod_obj(1, "AI-SPIDER-TRIPOD-B.OBJ"));
    let wraith_mantle_mesh = meshes.templates.len();
    meshes.templates.push(build_void_wraith_mantle_obj());

    let armor_shard_mesh = meshes.templates.len();
    meshes.templates.push(build_geodesic_armor_shard_obj());
    let masonry_rubble_mesh = meshes.templates.len();
    meshes.templates.push(build_masonry_rubble_chunk_obj());

    let projectile_mesh = meshes.templates.len();
    meshes.templates.push(build_octa_crystal_obj("PLASMA-ORB.OBJ", 0.55, 0.55, false));
    let pickup_mesh = meshes.templates.len();
    meshes.templates.push(build_octa_crystal_obj("HP-CRYSTAL.OBJ", 0.52, 0.92, true));
    let tk_boulder_mesh = meshes.templates.len();
    meshes.templates.push(build_tk_monolith_slab_obj());
    let ward_turret_mesh = meshes.templates.len();
    meshes.templates.push(build_ward_turret_obj());
    let astrolabe_ring_proj_mesh = meshes.templates.len();
    meshes.templates.push(build_astrolabe_razor_ring_proj_obj());

    CombatTemplateIds {
        drone_mesh,
        striker_mesh,
        turret_mesh,
        overlord_mesh,
        spider_mesh,
        wraith_mesh,
        drone_core_mesh,
        striker_core_mesh,
        turret_core_mesh,
        overlord_core_mesh,
        spider_core_mesh,
        wraith_core_mesh,
        drone_wing_mesh,
        striker_scythe_mesh,
        striker_limb_b_mesh,
        turret_gimbal_mesh,
        overlord_halo_mesh,
        spider_legs_mesh,
        spider_legs_b_mesh,
        wraith_mantle_mesh,
        armor_shard_mesh,
        masonry_rubble_mesh,
        projectile_mesh,
        pickup_mesh,
        tk_boulder_mesh,
        ward_turret_mesh,
        astrolabe_ring_proj_mesh,
        user_prop_count,
    }
}

// -----------------------------------------------------------------------------
// 1. CYBER DRONE ("OCULAR SERAPH INTERCEPTOR") — Outer Geodesic Cage, Wings & Core
// -----------------------------------------------------------------------------
fn build_drone_enemy_obj() -> ObjMesh {
    let mut s = String::with_capacity(14336);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Central faceted iridescent polyhedral shell + geodesic top/bottom containment caps
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.62, 0.0),
        Vec3::new(0.50, 0.44, 0.48),
        0.0,
        PBR_IRIDESCENT_CHROME,
        1.2,
    );
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.94, 1.12, 0.34, 0.14, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.14, 0.30, 0.14, 0.32, 6, PBR_TITAN_GEODESIC_STEEL);
    // Inclined 3D Torus containment gyro-collar
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.62, 0.0),
        Vec3::new(0.18, 1.0, 0.24),
        0.64,
        0.055,
        12,
        5,
        PBR_TITAN_GEODESIC_STEEL,
    );
    // Armored bronze-basalt ocular bezel + staring radial-iris golden eye!
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.44), 0.46, 0.78, 0.28, 0.28, 6, PBR_LEY_BASALT);
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.62, 0.53),
        Vec3::new(0.24, 0.17, 0.07),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    // Twin underslung plasma lance barrels + dorsal bone antenna spurs
    for sx in [-1.0f32, 1.0f32] {
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.28, 0.34, -0.10),
            Vec3::new(sx * 0.32, 0.30, 0.68),
            0.065,
            0.042,
            5,
            PBR_LEY_BASALT,
        );
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.20, 0.96, -0.08),
            Vec3::new(sx * 0.42, 1.32, -0.34),
            0.055,
            0.018,
            5,
            PBR_OSSUARY_BONE,
        );
    }
    ObjMesh::parse_obj("AI-DRONE.OBJ", &s).expect("valid drone obj")
}

fn build_drone_articulated_wings_obj() -> ObjMesh {
    // 120 Hz Banking Seraphim Pinion Blade-Wings (4 swept primary & secondary feathers per side!)
    let mut s = String::with_capacity(12288);
    let mut vb = 1usize;
    let mut tb = 1usize;
    for sx in [-1.0f32, 1.0f32] {
        let root = Vec3::new(sx * 0.52, 0.64, -0.02);
        let elbow = Vec3::new(sx * 1.12, 0.84, -0.14);
        let tip = Vec3::new(sx * 1.66, 0.66, -0.36);
        push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, root, elbow, 0.085, 0.065, 5, PBR_TITAN_GEODESIC_STEEL);
        push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, elbow, tip, 0.065, 0.024, 5, PBR_IRIDESCENT_CHROME);
        // Three razor primary feather-blades fanning downward from wing spar!
        for (fi, &(fx, fy, fz)) in [
            (0.95f32, 0.38f32, -0.24f32),
            (1.26, 0.30, -0.34),
            (1.52, 0.28, -0.46),
        ]
        .iter()
        .enumerate()
        {
            let anchor = root.lerp(tip, 0.32 + (fi as f32) * 0.28);
            let feather_tip = Vec3::new(sx * fx, fy, fz);
            let mat = if fi == 1 { PBR_CHRONO_CRYSTAL } else { PBR_IRIDESCENT_CHROME };
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, anchor, feather_tip, 0.052, 0.014, 4, mat);
        }
    }
    ObjMesh::parse_obj("AI-DRONE-WINGS.OBJ", &s).expect("valid drone wings obj")
}

fn build_drone_exposed_core_obj() -> ObjMesh {
    let mut s = String::with_capacity(10240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.62, 0.0),
        Vec3::new(0.38, 0.36, 0.38),
        0.35,
        PBR_BIOLUM_SINEW,
        1.4,
    );
    for sx in [-1.0f32, 1.0f32] {
        for &(ry, rz) in &[(0.74f32, 0.08f32), (0.48, -0.06)] {
            push_obj_tube_ab_mtl(
                &mut s,
                &mut vb,
                &mut tb,
                Vec3::new(sx * 0.14, ry, -0.20),
                Vec3::new(sx * 0.68, ry - 0.06, rz + 0.18),
                0.062,
                0.022,
                5,
                PBR_OSSUARY_BONE,
            );
        }
    }
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.62, 0.39),
        Vec3::new(0.24, 0.16, 0.09),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("AI-DRONE-CORE.OBJ", &s).expect("valid drone core obj")
}

// -----------------------------------------------------------------------------
// 2. STRIKER MECH ("OSSUARY MANTIS STALKER") — Digitigrade Chassis, Scythes & Core
// -----------------------------------------------------------------------------
fn build_striker_enemy_obj() -> ObjMesh {
    let mut s = String::with_capacity(18432);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Armored pelvic hip-ball sockets anchoring the Left/Right counter-oscillating bipedal stride rigs!
    for sx in [-1.0f32, 1.0f32] {
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.34, 1.14, -0.02),
            Vec3::new(0.18, 0.18, 0.20),
            0.0,
            PBR_HAZARD_STEEL,
            1.0,
        );
    }
    // Tapered geodesic V-torso cuirass + pelvis + glowing bioluminescent sternum slit
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 1.08, 1.48, 0.36, 0.54, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.04), 1.48, 2.06, 0.54, 0.68, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.72, 0.58),
        Vec3::new(0.26, 0.22, 0.08),
        PBR_BIOLUM_SINEW,
        1.2,
    );
    // Angled hazard-steel pauldrons + dorsal bone spine horns
    for sx in [-1.0f32, 1.0f32] {
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.78, 1.98, 0.02),
            Vec3::new(0.32, 0.24, 0.38),
            sx * 0.28,
            PBR_HAZARD_STEEL,
            1.0,
        );
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.18, 1.92, -0.36),
            Vec3::new(sx * 0.36, 2.52, -0.68),
            0.075,
            0.020,
            5,
            PBR_OSSUARY_BONE,
        );
    }
    // Horned polyhedral Mantis skull + staring ocular visor
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.34, 0.14),
        Vec3::new(0.34, 0.28, 0.36),
        0.0,
        PBR_TITAN_GEODESIC_STEEL,
        1.1,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.34, 0.44),
        Vec3::new(0.24, 0.10, 0.07),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("AI-STRIKER.OBJ", &s).expect("valid striker obj")
}

/// Milestone v1.8 Paired Counter-Stride Bipedal Rig (`sx = -1.0` Left / `sx = +1.0` Right):
/// Combines the reverse-joint digitigrade leg AND opposite-phase counter-slashing Mantis Scythe-Arm
/// so Left & Right limbs swing in true alternating bipedal locomotion!
fn build_striker_bipedal_side_obj(sx: f32, name: &str) -> ObjMesh {
    let mut s = String::with_capacity(12288);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // 1. Reverse-joint digitigrade leg for side `sx` (hip -> knee + bone spur -> hock -> talon foot)
    let hip = Vec3::new(sx * 0.36, 1.16, -0.04);
    let knee = Vec3::new(sx * 0.44, 0.78, 0.28);
    let hock = Vec3::new(sx * 0.40, 0.36, -0.22);
    let foot = Vec3::new(sx * 0.42, 0.05, 0.20);
    push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, hip, knee, 0.145, 0.115, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, knee, hock, 0.11, 0.09, 6, PBR_OSSUARY_BONE);
    push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, hock, foot, 0.095, 0.125, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        knee,
        knee + Vec3::new(sx * 0.05, 0.16, 0.24),
        0.06,
        0.015,
        4,
        PBR_OSSUARY_BONE,
    );

    // 2. Opposite-arm biomechanical counter-swing (`arm_sx = -sx`) for natural predatory stride!
    let arm_sx = -sx;
    let shoulder = Vec3::new(arm_sx * 0.74, 1.88, 0.06);
    let elbow = Vec3::new(arm_sx * 0.92, 1.44, 0.36);
    let wrist = Vec3::new(arm_sx * 0.74, 1.56, 0.92);
    let blade_mid = Vec3::new(arm_sx * 0.46, 1.18, 1.22);
    let blade_tip = Vec3::new(arm_sx * 0.22, 0.68, 0.88);
    push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, shoulder, elbow, 0.10, 0.085, 5, PBR_TITAN_GEODESIC_STEEL);
    push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, elbow, wrist, 0.085, 0.075, 5, PBR_BIOLUM_SINEW);
    push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, wrist, blade_mid, 0.095, 0.062, 4, PBR_OSSUARY_BONE);
    push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, blade_mid, blade_tip, 0.062, 0.014, 4, PBR_IRIDESCENT_CHROME);
    ObjMesh::parse_obj(name, &s).expect("valid striker bipedal side obj")
}

fn build_striker_exposed_core_obj() -> ObjMesh {
    let mut s = String::with_capacity(12288);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Calcified pelvic sacrum bone anchoring the persistent frenzied bipedal stride legs!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.08, -0.04),
        Vec3::new(0.36, 0.20, 0.24),
        0.0,
        PBR_OSSUARY_BONE,
        1.0,
    );
    // Pulsing sinew spinal column & glowing heart organ wrapped in 4 pairs of curved ossuary ribs!
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.02, -0.06),
        Vec3::new(0.0, 2.14, 0.04),
        0.24,
        0.28,
        6,
        PBR_BIOLUM_SINEW,
    );
    for ry in [1.22f32, 1.46, 1.70, 1.94] {
        for sx in [-1.0f32, 1.0f32] {
            let sp = Vec3::new(0.0, ry, -0.22);
            let lat = Vec3::new(sx * 0.48, ry - 0.03, 0.06);
            let st = Vec3::new(sx * 0.14, ry - 0.08, 0.34);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, sp, lat, 0.055, 0.045, 5, PBR_OSSUARY_BONE);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, lat, st, 0.045, 0.026, 5, PBR_OSSUARY_BONE);
        }
    }
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.30, 0.12),
        Vec3::new(0.26, 0.24, 0.28),
        0.0,
        PBR_OSSUARY_BONE,
        1.3,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.30, 0.34),
        Vec3::new(0.20, 0.12, 0.08),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("AI-STRIKER-CORE.OBJ", &s).expect("valid striker core obj")
}

// -----------------------------------------------------------------------------
// 3. ARTILLERY TURRET ("ESCHER OPHANIM RELIQUARY") — Pedestal, Torus Gimbal & Core
// -----------------------------------------------------------------------------
fn build_turret_enemy_obj() -> ObjMesh {
    let mut s = String::with_capacity(14336);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Stepped Escher rune-limestone & obsidian-stair octagonal ziggurat base
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.0, 0.42, 1.08, 0.92, 8, PBR_ESCHER_LIMESTONE);
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.42, 0.88, 0.86, 0.62, 8, PBR_STAIR_OBSIDIAN);
    for k in 0..4 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_2 + 0.785;
        let (sa, ca) = ang.sin_cos();
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(ca * 0.98, 0.10, sa * 0.98),
            Vec3::new(ca * 0.52, 1.18, sa * 0.52),
            0.10,
            0.07,
            5,
            PBR_TITAN_GEODESIC_STEEL,
        );
    }
    // Armored hazard-steel gun breech + elevated twin-rail singularity mortar cannon + Cyclopean eye!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.46, 0.0),
        Vec3::new(0.58, 0.48, 0.58),
        0.0,
        PBR_HAZARD_STEEL,
        1.0,
    );
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.56, 0.18),
        Vec3::new(0.0, 1.98, 1.16),
        0.22,
        0.18,
        8,
        PBR_SINGULARITY_HORIZON,
    );
    for sx in [-0.24f32, 0.24f32] {
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx, 1.54, 0.20),
            Vec3::new(sx, 1.98, 1.24),
            0.065,
            0.050,
            5,
            PBR_TITAN_GEODESIC_STEEL,
        );
    }
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.34, 0.58),
        Vec3::new(0.30, 0.16, 0.07),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("AI-TURRET.OBJ", &s).expect("valid turret obj")
}

fn build_turret_articulated_gimbal_obj() -> ObjMesh {
    // Revolving 3D Intersecting Ophanim Astrolabe Torus Gimbal Rings around the Reliquary!
    let mut s = String::with_capacity(14336);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.48, 0.0),
        Vec3::new(0.65, 0.76, 0.0),
        0.96,
        0.055,
        14,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.48, 0.0),
        Vec3::new(-0.65, 0.76, 0.22),
        0.84,
        0.048,
        12,
        5,
        PBR_TITAN_GEODESIC_STEEL,
    );
    for k in 0..4 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_2;
        let (sa, ca) = ang.sin_cos();
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(ca * 0.96, 1.48, sa * 0.96),
            Vec3::new(0.11, 0.14, 0.11),
            ang,
            PBR_SENTIENT_OCULAR,
            0.5,
        );
    }
    ObjMesh::parse_obj("AI-TURRET-GIMBAL.OBJ", &s).expect("valid turret gimbal obj")
}

fn build_turret_exposed_core_obj() -> ObjMesh {
    let mut s = String::with_capacity(10240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.0, 0.72, 0.84, 0.48, 7, PBR_OSSUARY_BONE);
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.65, 0.0),
        Vec3::new(0.0, 1.72, 0.06),
        0.34,
        0.28,
        7,
        PBR_BIOLUM_SINEW,
    );
    for k in 0..4 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_2 + 0.4;
        let (sa, ca) = ang.sin_cos();
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(ca * 0.56, 0.58, sa * 0.56),
            Vec3::new(ca * 0.36, 1.54, sa * 0.36),
            0.07,
            0.025,
            5,
            PBR_OSSUARY_BONE,
        );
    }
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.58, 0.14),
        Vec3::new(0.36, 0.36, 0.36),
        0.0,
        PBR_SINGULARITY_HORIZON,
        1.2,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.52, 0.46),
        Vec3::new(0.26, 0.16, 0.08),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("AI-TURRET-CORE.OBJ", &s).expect("valid turret core obj")
}

// -----------------------------------------------------------------------------
// 4. OMEGA OVERLORD ("POLYHEDRAL ARCHON PRAETORIAN") — Fortress, Star-Halo & Core
// -----------------------------------------------------------------------------
fn build_overlord_boss_obj() -> ObjMesh {
    let mut s = crate::obj_mesh_bvh::build_procedural_sentinel_mech_obj().export_obj();
    let cur_verts = s.lines().filter(|l| l.starts_with("v ")).count();
    let cur_vts = s.lines().filter(|l| l.starts_with("vt ")).count();
    let mut vb = cur_verts + 1;
    let mut tb = cur_vts + 1;

    // 4 Sweeping Dorsal Archon Seraphim Bone-and-Sinew Wings + Geodesic Icosa Crown!
    for sx in [-1.0f32, 1.0f32] {
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.72, 2.85, -0.22),
            Vec3::new(sx * 1.95, 3.85, -0.58),
            0.14,
            0.05,
            6,
            PBR_OSSUARY_BONE,
        );
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.78, 2.48, -0.20),
            Vec3::new(sx * 1.78, 2.05, -0.52),
            0.13,
            0.045,
            6,
            PBR_BIOLUM_SINEW,
        );
        // Forearm heavy Gauss barrels
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 1.14, 2.52, 0.52),
            Vec3::new(sx * 1.14, 2.42, 1.54),
            0.13,
            0.09,
            6,
            PBR_IRIDESCENT_CHROME,
        );
    }
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 3.62, 0.04),
        Vec3::new(0.50, 0.46, 0.48),
        0.4,
        PBR_TITAN_GEODESIC_STEEL,
        1.1,
    );
    ObjMesh::parse_obj("AI-OVERLORD.OBJ", &s).expect("valid overlord boss obj")
}

fn build_overlord_articulated_halo_obj() -> ObjMesh {
    // 120 Hz Counter-Rotating 3D Torus + 6 Chrono-Crystal Star-Lances Floating Above the Archon!
    let mut s = String::with_capacity(14336);
    let mut vb = 1usize;
    let mut tb = 1usize;
    let hc = Vec3::new(0.0, 3.55, -0.28);
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        hc,
        Vec3::new(0.0, 0.42, 0.91),
        1.28,
        0.065,
        16,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    for k in 0..6 {
        let ang = (k as f32) * std::f32::consts::TAU / 6.0;
        let (sa, ca) = ang.sin_cos();
        let dir = Vec3::new(ca, sa * 0.91, -sa * 0.42);
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            hc + dir * 1.24,
            hc + dir * 1.78,
            0.085,
            0.018,
            4,
            PBR_CHRONO_CRYSTAL,
        );
    }
    ObjMesh::parse_obj("AI-OVERLORD-HALO.OBJ", &s).expect("valid overlord halo obj")
}

fn build_overlord_exposed_core_obj() -> ObjMesh {
    let mut s = String::with_capacity(16384);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Exposed wet bioluminescent sinew torso + 5 curved ossuary rib-arches + singularity heart!
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.35, -0.08),
        Vec3::new(0.0, 3.05, 0.05),
        0.48,
        0.44,
        7,
        PBR_BIOLUM_SINEW,
    );
    for tier in 0..5 {
        let ry = 0.88 + (tier as f32) * 0.44;
        let rw = 0.72 + ((tier % 3) as f32) * 0.14;
        for sx in [-1.0f32, 1.0f32] {
            let back = Vec3::new(0.0, ry, -0.38);
            let side = Vec3::new(sx * rw, ry - 0.04, 0.08);
            let front = Vec3::new(sx * 0.22, ry - 0.10, 0.56);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, back, side, 0.085, 0.072, 5, PBR_OSSUARY_BONE);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, side, front, 0.072, 0.040, 5, PBR_OSSUARY_BONE);
        }
    }
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.95, 0.24),
        Vec3::new(0.46, 0.56, 0.44),
        0.0,
        PBR_SINGULARITY_HORIZON,
        1.2,
    );
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 3.38, 0.16),
        Vec3::new(0.38, 0.34, 0.36),
        0.0,
        PBR_OSSUARY_BONE,
        1.2,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 3.38, 0.48),
        Vec3::new(0.28, 0.16, 0.09),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("AI-OVERLORD-CORE.OBJ", &s).expect("valid overlord core obj")
}

// -----------------------------------------------------------------------------
// 5. SKITTER SPIDER ("ARACHNE REBAR WEAVER") — NEW v1.6.0 Metal-and-Flesh Arachnid!
// -----------------------------------------------------------------------------
fn build_skitter_spider_enemy_obj() -> ObjMesh {
    let mut s = String::with_capacity(14336);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Armored geodesic cephalothorax + swollen rebar-caged bioluminescent venom abdomen!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.62, 0.24),
        Vec3::new(0.46, 0.28, 0.48),
        0.0,
        PBR_TITAN_GEODESIC_STEEL,
        1.1,
    );
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.84, -0.58),
        Vec3::new(0.62, 0.46, 0.72),
        0.0,
        PBR_TITAN_GEODESIC_STEEL,
        1.0,
    );
    // Dorsal rebar spine cage ribs over abdomen + glowing venom vents
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.84, -0.58),
        Vec3::new(0.0, 0.35, 0.94),
        0.56,
        0.055,
        10,
        4,
        PBR_HAZARD_STEEL,
    );
    // Twin curved ossuary bone chelicerae fangs + 3 staring golden eyes!
    for sx in [-1.0f32, 1.0f32] {
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.22, 0.56, 0.62),
            Vec3::new(sx * 0.10, 0.28, 1.04),
            0.075,
            0.018,
            5,
            PBR_OSSUARY_BONE,
        );
    }
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.68, 0.68),
        Vec3::new(0.28, 0.11, 0.06),
        PBR_SENTIENT_OCULAR,
        0.8,
    );
    ObjMesh::parse_obj("AI-SPIDER.OBJ", &s).expect("valid skitter spider obj")
}

/// Milestone v1.8 3+3 Hexapod Alternating Tripod Gait Sub-Mesh:
/// `parity == 0` builds Tripod A (`L0 + R1 + L2`); `parity == 1` builds Tripod B (`R0 + L1 + R2`)!
fn build_skitter_spider_tripod_obj(parity: usize, name: &str) -> ObjMesh {
    let mut s = String::with_capacity(10240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    let z_rows = [(0.40f32, 0.52f32), (0.04, 0.02), (-0.34, -0.48)];
    for (row_idx, &(z_root, z_tip)) in z_rows.iter().enumerate() {
        for (side_idx, sx) in [-1.0f32, 1.0f32].iter().copied().enumerate() {
            if ((row_idx + side_idx) & 1) != (parity & 1) {
                continue;
            }
            let coxa = Vec3::new(sx * 0.36, 0.58, z_root);
            let knee = Vec3::new(sx * 0.96, 1.12, (z_root + z_tip) * 0.5);
            let ankle = Vec3::new(sx * 1.34, 0.46, z_tip);
            let foot = Vec3::new(sx * 1.18, 0.03, z_tip * 1.06);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, coxa, knee, 0.082, 0.068, 5, PBR_TITAN_GEODESIC_STEEL);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, knee, ankle, 0.068, 0.048, 5, PBR_OSSUARY_BONE);
            push_obj_tube_ab_mtl(&mut s, &mut vb, &mut tb, ankle, foot, 0.048, 0.016, 4, PBR_IRIDESCENT_CHROME);
        }
    }
    ObjMesh::parse_obj(name, &s).expect("valid spider tripod legs obj")
}

fn build_skitter_spider_core_obj() -> ObjMesh {
    let mut s = String::with_capacity(12288);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Exposed glistening crimson-cyan venom abdomen sac + calcified spider rib-arches!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.80, -0.52),
        Vec3::new(0.54, 0.42, 0.64),
        0.0,
        PBR_BIOLUM_SINEW,
        1.3,
    );
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.62, -0.20),
        Vec3::new(0.0, 0.58, 0.56),
        0.28,
        0.22,
        6,
        PBR_BIOLUM_SINEW,
    );
    for rz in [-0.72f32, -0.42, -0.12] {
        for sx in [-1.0f32, 1.0f32] {
            push_obj_tube_ab_mtl(
                &mut s,
                &mut vb,
                &mut tb,
                Vec3::new(0.0, 1.12, rz),
                Vec3::new(sx * 0.56, 0.64, rz + 0.08),
                0.055,
                0.024,
                5,
                PBR_OSSUARY_BONE,
            );
        }
    }
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.64, 0.62),
        Vec3::new(0.24, 0.12, 0.08),
        PBR_SENTIENT_OCULAR,
        0.8,
    );
    ObjMesh::parse_obj("AI-SPIDER-CORE.OBJ", &s).expect("valid spider core obj")
}

// -----------------------------------------------------------------------------
// 6. VOID WRAITH ("COGNITIVE PHASE WEAVER") — NEW v1.6.0 Escher Stair-Specter!
// -----------------------------------------------------------------------------
fn build_void_wraith_enemy_obj() -> ObjMesh {
    let mut s = String::with_capacity(16384);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Impossible inverted obsidian stair-monolith cloak shrouding a singularity void & fractured bone mask!
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), 0.18, 1.18, 0.16, 0.56, 6, PBR_STAIR_OBSIDIAN);
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.54, 0.0),
        Vec3::new(0.52, 0.62, 0.42),
        0.0,
        PBR_SINGULARITY_HORIZON,
        1.2,
    );
    // Twin draped Escher obsidian wing-pillars + clawed bone casting hands
    for sx in [-1.0f32, 1.0f32] {
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.56, 2.02, -0.06),
            Vec3::new(sx * 0.88, 0.42, -0.22),
            0.16,
            0.05,
            5,
            PBR_STAIR_OBSIDIAN,
        );
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.52, 1.66, 0.08),
            Vec3::new(sx * 0.64, 1.36, 0.72),
            0.075,
            0.032,
            5,
            PBR_OSSUARY_BONE,
        );
    }
    // Fractured bleached ossuary death-mask + vertical Sentient Ocular third-eye + obsidian crown!
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.34, 0.10),
        Vec3::new(0.30, 0.36, 0.28),
        0.0,
        PBR_OSSUARY_BONE,
        1.2,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.34, 0.35),
        Vec3::new(0.14, 0.20, 0.06),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.56, 0.02),
        Vec3::new(0.0, 0.92, -0.38),
        0.48,
        0.045,
        12,
        4,
        PBR_IRIDESCENT_CHROME,
    );
    ObjMesh::parse_obj("AI-WRAITH.OBJ", &s).expect("valid void wraith obj")
}

fn build_void_wraith_mantle_obj() -> ObjMesh {
    // 120 Hz Orbiting Ring of 4 Escher Obsidian Stair-Monoliths + Singularity Gimbal Torus!
    let mut s = String::with_capacity(12288);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.52, 0.0),
        Vec3::new(0.32, 0.95, 0.0),
        1.02,
        0.048,
        14,
        4,
        PBR_IRIDESCENT_CHROME,
    );
    for k in 0..4 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_2;
        let (sa, ca) = ang.sin_cos();
        let mat = if (k & 1) == 0 { PBR_STAIR_OBSIDIAN } else { PBR_CHRONO_CRYSTAL };
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(ca * 1.04, 1.52 + ((k & 1) as f32 - 0.5) * 0.24, sa * 1.04),
            Vec3::new(0.14, 0.34, 0.14),
            ang,
            mat,
            1.1,
        );
    }
    ObjMesh::parse_obj("AI-WRAITH-MANTLE.OBJ", &s).expect("valid wraith mantle obj")
}

fn build_void_wraith_core_obj() -> ObjMesh {
    let mut s = String::with_capacity(12288);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Exposed naked singularity vortex + splayed bone rib-wings + weeping sinew tendrils!
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.28, 0.0),
        Vec3::new(0.0, 2.18, 0.04),
        0.14,
        0.28,
        6,
        PBR_BIOLUM_SINEW,
    );
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 1.54, 0.08),
        Vec3::new(0.42, 0.50, 0.38),
        0.4,
        PBR_SINGULARITY_HORIZON,
        1.3,
    );
    for sx in [-1.0f32, 1.0f32] {
        for &(ry, span) in &[(1.82f32, 0.86f32), (1.52, 0.72), (1.22, 0.54)] {
            push_obj_tube_ab_mtl(
                &mut s,
                &mut vb,
                &mut tb,
                Vec3::new(0.0, ry, -0.14),
                Vec3::new(sx * span, ry + 0.12, -0.26),
                0.055,
                0.018,
                5,
                PBR_OSSUARY_BONE,
            );
        }
    }
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 2.28, 0.28),
        Vec3::new(0.18, 0.20, 0.08),
        PBR_SENTIENT_OCULAR,
        0.5,
    );
    ObjMesh::parse_obj("AI-WRAITH-CORE.OBJ", &s).expect("valid wraith core obj")
}

/// Milestone v1.8 Closed 3D `.OBJ` Reinforced Concrete & Protruding Twisted Rebar Chunk (`MASONRY-CHUNK.OBJ`)!
fn build_masonry_rubble_chunk_obj() -> ObjMesh {
    let mut s = String::with_capacity(6144);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), -0.24, 0.24, 0.42, 0.32, 6, PBR_REBAR_SPALL);
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.06, 0.04, -0.04),
        Vec3::new(0.28, 0.22, 0.26),
        PBR_CONCRETE_FORMWORK,
        1.2,
    );
    // Protruding sheared steel rebar rods
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-0.48, 0.04, 0.02),
        Vec3::new(0.56, -0.05, -0.04),
        0.036,
        0.032,
        4,
        PBR_HAZARD_STEEL,
    );
    push_obj_tube_ab_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.02, -0.08, -0.44),
        Vec3::new(-0.04, 0.12, 0.52),
        0.032,
        0.028,
        4,
        PBR_TRUSS_GRATING,
    );
    ObjMesh::parse_obj("MASONRY-CHUNK.OBJ", &s).expect("valid masonry rubble chunk obj")
}

fn build_geodesic_armor_shard_obj() -> ObjMesh {
    let mut s = String::with_capacity(4096);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), -0.09, 0.09, 0.56, 0.42, 5, PBR_TITAN_GEODESIC_STEEL);
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.06, 0.03, -0.04),
        Vec3::new(0.32, 0.09, 0.18),
        0.4,
        PBR_CHRONO_CRYSTAL,
        1.4,
    );
    ObjMesh::parse_obj("GEODESIC-SHARD.OBJ", &s).expect("valid geodesic armor shard obj")
}

fn build_octa_crystal_obj(name: &str, rxz: f32, ry: f32, is_pickup: bool) -> ObjMesh {
    let mtl = if is_pickup {
        "usemtl shatter_crystal\n"
    } else {
        "usemtl singularity_core\n"
    };
    let txt = format!(
        "o {}\n{}\
         v  0.000  {:.4}  0.000\n\
         v  {:.4}  0.000  0.000\n\
         v  0.000  0.000  {:.4}\n\
         v -{:.4}  0.000  0.000\n\
         v  0.000  0.000 -{:.4}\n\
         v  0.000 -{:.4}  0.000\n\
         vt 0.50 1.00\nvt 0.00 0.50\nvt 1.00 0.50\n\
         f 1/1 2/2 3/3\nf 1/1 3/2 4/3\nf 1/1 4/2 5/3\nf 1/1 5/2 2/3\n\
         f 6/1 3/2 2/3\nf 6/1 4/2 3/3\nf 6/1 5/2 4/3\nf 6/1 2/2 5/3\n",
        name, mtl, ry, rxz, rxz, rxz, rxz, ry
    );
    ObjMesh::parse_obj(name, &txt).expect("valid octa crystal obj")
}

fn build_tk_monolith_slab_obj() -> ObjMesh {
    let mut s = String::with_capacity(6144);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), -0.34, 0.34, 0.58, 0.46, 7, PBR_REBAR_SPALL);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.04, 0.02, -0.03), Vec3::new(0.42, 0.38, 0.36), PBR_CSG_REALITY_BLEED, 1.4);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.08, 0.0), Vec3::new(0.76, 0.045, 0.045), PBR_TRUSS_GRATING, 2.2);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, -0.08, 0.0), Vec3::new(0.045, 0.045, 0.74), PBR_TRUSS_GRATING, 2.2);
    ObjMesh::parse_obj("TK-MONOLITH-SLAB.OBJ", &s).expect("valid tk monolith slab obj")
}

fn build_ward_turret_obj() -> ObjMesh {
    let mut s = String::with_capacity(10240);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.42, 0.56, 0.42),
        0.0,
        PBR_SINGULARITY_HORIZON,
        1.2,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.45, 0.89, 0.0),
        0.72,
        0.055,
        14,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(-0.45, 0.89, 0.25),
        0.64,
        0.048,
        12,
        5,
        PBR_ESCHER_LIMESTONE,
    );
    for k in 0..4 {
        let ang = (k as f32) * std::f32::consts::FRAC_PI_2;
        let (sa, ca) = ang.sin_cos();
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(ca * 0.72, 0.0, sa * 0.72),
            Vec3::new(0.11, 0.16, 0.11),
            ang,
            PBR_SENTIENT_OCULAR,
            0.6,
        );
    }
    ObjMesh::parse_obj("WARD-TURRET.OBJ", &s).expect("valid ward turret obj")
}


fn build_astrolabe_razor_ring_proj_obj() -> ObjMesh {
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::UP,
        0.52,
        0.065,
        16,
        5,
        PBR_IRIDESCENT_CHROME,
    );
    push_obj_ring_torus_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.0, 0.94, 0.34),
        0.34,
        0.045,
        12,
        4,
        PBR_ESCHER_LIMESTONE,
    );
    push_obj_octa_jewel_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::ZERO,
        Vec3::new(0.18, 0.12, 0.18),
        0.0,
        PBR_CHRONO_CRYSTAL,
        1.0,
    );
    ObjMesh::parse_obj("ASTROLABE-RAZOR-RING.OBJ", &s).expect("valid astrolabe razor ring obj")
}


/// Milestone v2.5 Navier Falls Skyscraper-Corridor & Subterranean Sump `.OBJ` Mesh Occlusion Culler:
#[inline]
pub fn is_enemy_occluded_in_navier(peye: Vec3, epos: Vec3) -> bool {
    let dx = epos.x - peye.x;
    let dz = epos.z - peye.z;
    let horiz_d2 = dx * dx + dz * dz;
    if ((peye.y > -2.0 && epos.y < -4.35) || (peye.y < -4.35 && epos.y > -2.0))
        && horiz_d2 > 22.0 * 22.0
    {
        return true;
    }
    if horiz_d2 < 52.0 * 52.0 || peye.y > 11.2 || epos.y > 11.2 {
        return false;
    }
    for wall_x in [-23.4f32, 23.4f32] {
        if (peye.x - wall_x) * (epos.x - wall_x) < -16.0 && dx.abs() > 12.0 {
            let t = ((wall_x - peye.x) / dx).clamp(0.0, 1.0);
            let z_cross = peye.z + dz * t;
            if z_cross.abs() <= 41.0 {
                let blk_i = (z_cross / 18.0).round().clamp(-2.0, 2.0);
                let qz = (z_cross - 18.0 * blk_i).abs();
                if qz > 1.85 && qz < 6.1 {
                    return true;
                }
            }
        }
    }
    if (peye.z + 40.5) * (epos.z + 40.5) < -25.0 && dz.abs() > 14.0 {
        let t = ((-40.5 - peye.z) / dz).clamp(0.0, 1.0);
        let x_cross = peye.x + dx * t;
        if x_cross.abs() > 8.2 && x_cross.abs() < 74.0 {
            return true;
        }
    }
    false
}
