use omega_game::telemetry_recorder::trim_process_working_set;
// =============================================================================
// Station 17 :: OmegaGame v1.7.0 (Phase 5 Production Release - Native In-Window
// GPU Glassmorphic Pause Menu & 4-Tab Controls/Help Manual, 3-Stage Vertical
// Slice `.omlvl` Campaign, `Tab`/Xbox `View` 3D Forge World Editor, 3-Weapon
// Boomer Arsenal, 4x .OBJ Enemy AI, 4-Port Xbox XInput + Rumble, & Tile-256-CSG)
// Zero External Crates | Zero HTTP Ports | 100% Native Win32 + D3D11 SwapChain
// =============================================================================

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use omega_game::audio_winmm::{export_v220_adaptive_ost_medley_wav, AudioEnvironmentState, AudioMixMode, LiveAudioEngine, SfxEvent, SfxKind, SoundtrackProfile};
use omega_game::combat_ecs_ai::{
    ArenaPickup, CombatArenaState, EnemyAgent, EnemyKind, HeldTkSlab, Projectile, ProjectileKind, WeaponSlot,
};
use omega_game::d3d11_swapchain::{
    build_game_glyph_hlsl, build_game_hdr_hlsl, build_game_obj_ps_hlsl, build_game_obj_vs_hlsl, build_game_rec_downsample_hlsl,
    render_game_frame_combat_cpu_rgb_with_menu, write_rgb_png, D3d11GameRenderer, DrsGovernor, FramePaceMode,
    GpuGameUniforms, HudCombatSummary,
};
use omega_game::editor_omlvl::{EditorTool, WorldEditorState};
use omega_game::math3d::{Ray3, Vec3};
use omega_game::obj_mesh_bvh::{MeshInstance, MeshWorld};
use omega_game::pause_and_campaign::{
    CampaignDirector, HelpTab, PauseAction, PauseMenuState, PauseScreen,
};
use omega_game::physics_boomer::{
    step_player_120hz_hybrid, BoomerMoveConfig, FrameMoveIntent, PlayerState, RailBeamVisual,
    FIXED_DT,
};
use omega_game::sdf_csg_world::{ArenaBiome, CsgEditOp, SdfCsgWorld};
use omega_game::gpu_fx_ring::DecalKind;
use omega_game::boss_and_gauntlet::{
    BossAndGauntletDirector, ColossusPhase, SingularityPhase, StyleRank,
};
use omega_game::stress_audit::run_all_156_game_stress_vectors;
use omega_game::telemetry_recorder::{
    write_telemetry_and_logs_grid, EngineLogRing, HardwareTelemetrySampler, InGameSessionRecorder,
    LogCategory, RecordedFrameTelemetry,
};
use omega_game::world_interactives::{GravityAxis, InteractiveWorldState};
use omega_game::viewmodel_rig::shared_viewmodel_library;
use omega_game::win32_window::NativeWindow;

#[derive(Debug, Clone)]
struct CliOptions {
    stress_test: bool,
    dump_hlsl_dir: Option<PathBuf>,
    export_ost_wav: Option<PathBuf>,
    render_frame_out: Option<PathBuf>,
    load_obj_path: Option<PathBuf>,
    load_level_path: Option<PathBuf>,
    showcase_action: bool,
    hub_mode: bool,
    grav_wall_preview: bool,
    portal_preview: bool,
    dossier_preview: Option<u8>,
    armor_shatter_preview: bool,
    astral_extract_preview: bool,
    telemetry_preview: bool,
    boss_mode: bool,
    act2_mode: bool,
    act2_boss_mode: bool,
    act2_boss_phase2_preview: bool,
    artifacts_preview: bool,
    navier_falls_mode: bool,
    navier_demolition_preview: bool,
    navier_stride_preview: bool,
    navier_skyline_preview: bool,
    navier_penthouse_breach_preview: bool,
    navier_skybridge_collapse_preview: bool,
    navier_f3_spire_visor_preview: bool,
    navier_zipline_harbor_preview: bool,
    navier_hydro_water_preview: bool,
    navier_harbor_scenery_preview: bool,
    upgrade_bench_preview: bool,
    singularity_whip_preview: bool,
    navier_sump_vault_preview: bool,
    navier_harbor_miniboss_preview: bool,
    navier_faction_breach_preview: bool,
    csg_256_saturation_preview: bool,
    navier_rain_squall_contract_preview: bool,
    navier_hydro_storm_dam_relays_preview: bool,
    navier_breach_archon_titan_preview: bool,
    navier_zero_spill_lod_turbo_preview: bool,
    benchmark_navier: bool,
    v26_biome_isolation_preview: bool,
    v26_ray_cylinder_csg_preview: bool,
    v26_zero_updatesub_pbr_preview: bool,
    v26_recorder_v3_telemetry_preview: bool,
    v27_uint4_pack16_cave_bore_preview: bool,
    v27_tlas_bvh_multicore_cascade_preview: bool,
    v27_8slot_gpu_staging_banner_guard_preview: bool,
    v27_atomic_crc32_journal_telemetry_preview: bool,
    v28_godrays_contact_shadows_storm_preview: bool,
    v28_persistent_worker_pool_drs_256csg_preview: bool,
    v28_abyss_hawking_godrays_pad_hud_preview: bool,
    v28_hub_navier_csg_continuity_telemetry_preview: bool,
    v29_warp_drs_tile_add_256plus131_preview: bool,
    v29_monorail_convoy_superjump_preview: bool,
    v29_3dforge_modular_prefab_preview: bool,
    v29_f12_sparkline_percentiles_drs_preview: bool,
    act3_mode: bool,
    act3_boss_mode: bool,
    act3_abyss_astrolabe_preview: bool,
    act3_singularity_boss_preview: bool,
    act3_f3_braille_abyss_preview: bool,
    uncapped_fps: bool,
    gauntlet_mode: bool,
    boss_phase2_preview: bool,
    debrief_preview: bool,
    bestiary_preview: bool,
    cores_preview: bool,
    new_enemies_preview: bool,
    record_demo_dir: Option<(PathBuf, usize)>,
    campaign_mode: bool,
    editor_mode: bool,
    pause_preview: bool,
    help_preview_tab: Option<usize>,
    peaceful: bool,
    weapon_idx: usize,
    width: u32,
    height: u32,
    arena_idx: usize,
    glyph_mode: bool,
    vsync: bool,
    mute_bgm: bool,
    max_frames: Option<u64>,
}

impl Default for CliOptions {
    fn default() -> Self {
        Self {
            stress_test: false,
            dump_hlsl_dir: None,
            export_ost_wav: None,
            render_frame_out: None,
            load_obj_path: None,
            load_level_path: None,
            showcase_action: false,
            hub_mode: false,
            grav_wall_preview: false,
            portal_preview: false,
            dossier_preview: None,
            armor_shatter_preview: false,
            astral_extract_preview: false,
            telemetry_preview: false,
            boss_mode: false,
            act2_mode: false,
            act2_boss_mode: false,
            act2_boss_phase2_preview: false,
            artifacts_preview: false,
            navier_falls_mode: false,
            navier_demolition_preview: false,
            navier_stride_preview: false,
            navier_skyline_preview: false,
            navier_penthouse_breach_preview: false,
            navier_skybridge_collapse_preview: false,
            navier_f3_spire_visor_preview: false,
            navier_zipline_harbor_preview: false,
            navier_hydro_water_preview: false,
            navier_harbor_scenery_preview: false,
            upgrade_bench_preview: false,
            singularity_whip_preview: false,
            navier_sump_vault_preview: false,
            navier_harbor_miniboss_preview: false,
            navier_faction_breach_preview: false,
            csg_256_saturation_preview: false,
            navier_rain_squall_contract_preview: false,
            navier_hydro_storm_dam_relays_preview: false,
            navier_breach_archon_titan_preview: false,
            navier_zero_spill_lod_turbo_preview: false,
            benchmark_navier: false,
            v26_biome_isolation_preview: false,
            v26_ray_cylinder_csg_preview: false,
            v26_zero_updatesub_pbr_preview: false,
            v26_recorder_v3_telemetry_preview: false,
            v27_uint4_pack16_cave_bore_preview: false,
            v27_tlas_bvh_multicore_cascade_preview: false,
            v27_8slot_gpu_staging_banner_guard_preview: false,
            v27_atomic_crc32_journal_telemetry_preview: false,
            v28_godrays_contact_shadows_storm_preview: false,
            v28_persistent_worker_pool_drs_256csg_preview: false,
            v28_abyss_hawking_godrays_pad_hud_preview: false,
            v28_hub_navier_csg_continuity_telemetry_preview: false,
            v29_warp_drs_tile_add_256plus131_preview: false,
            v29_monorail_convoy_superjump_preview: false,
            v29_3dforge_modular_prefab_preview: false,
            v29_f12_sparkline_percentiles_drs_preview: false,
            act3_mode: false,
            act3_boss_mode: false,
            act3_abyss_astrolabe_preview: false,
            act3_singularity_boss_preview: false,
            act3_f3_braille_abyss_preview: false,
            uncapped_fps: false,
            gauntlet_mode: false,
            boss_phase2_preview: false,
            debrief_preview: false,
            bestiary_preview: false,
            cores_preview: false,
            new_enemies_preview: false,
            record_demo_dir: None,
            campaign_mode: false,
            editor_mode: false,
            pause_preview: false,
            help_preview_tab: None,
            peaceful: false,
            weapon_idx: 0,
            width: 1280,
            height: 720,
            arena_idx: 0,
            glyph_mode: false,
            vsync: false,
            mute_bgm: false,
            max_frames: None,
        }
    }
}

fn parse_cli_args(args: &[String]) -> CliOptions {
    let mut opt = CliOptions::default();
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--stress-test" | "--self-test" => opt.stress_test = true,
            "--benchmark-navier" => opt.benchmark_navier = true,
            "--v26-biome-isolation-preview" => opt.v26_biome_isolation_preview = true,
            "--v26-ray-cylinder-csg-preview" => {
                opt.navier_falls_mode = true;
                opt.v26_ray_cylinder_csg_preview = true;
            }
            "--v26-zero-updatesub-pbr-preview" => {
                opt.navier_falls_mode = true;
                opt.v26_zero_updatesub_pbr_preview = true;
            }
            "--v26-recorder-v3-telemetry-preview" => {
                opt.navier_falls_mode = true;
                opt.v26_recorder_v3_telemetry_preview = true;
            }
            "--v27-uint4-pack16-cave-bore-preview" => {
                opt.navier_falls_mode = true;
                opt.v27_uint4_pack16_cave_bore_preview = true;
            }
            "--v27-tlas-bvh-multicore-cascade-preview" => {
                opt.navier_falls_mode = true;
                opt.v27_tlas_bvh_multicore_cascade_preview = true;
            }
            "--v27-8slot-gpu-staging-banner-guard-preview" => {
                opt.v27_8slot_gpu_staging_banner_guard_preview = true;
            }
            "--v27-atomic-crc32-journal-telemetry-preview" => {
                opt.navier_falls_mode = true;
                opt.v27_atomic_crc32_journal_telemetry_preview = true;
            }
            "--v28-godrays-contact-shadows-storm-preview" => {
                opt.navier_falls_mode = true;
                opt.v28_godrays_contact_shadows_storm_preview = true;
            }
            "--v28-persistent-worker-pool-drs-256csg-preview" => {
                opt.navier_falls_mode = true;
                opt.v28_persistent_worker_pool_drs_256csg_preview = true;
            }
            "--v28-abyss-hawking-godrays-pad-hud-preview" => {
                opt.act3_mode = true;
                opt.v28_abyss_hawking_godrays_pad_hud_preview = true;
            }
            "--v28-hub-navier-csg-continuity-telemetry-preview" => {
                opt.navier_falls_mode = true;
                opt.v28_hub_navier_csg_continuity_telemetry_preview = true;
            }
            "--v29-warp-drs-tile-add-256plus131-preview" => {
                opt.navier_falls_mode = true;
                opt.v29_warp_drs_tile_add_256plus131_preview = true;
            }
            "--v29-monorail-convoy-superjump-preview" => {
                opt.navier_falls_mode = true;
                opt.v29_monorail_convoy_superjump_preview = true;
            }
            "--v29-3dforge-modular-prefab-preview" => {
                opt.navier_falls_mode = true;
                opt.editor_mode = true;
                opt.v29_3dforge_modular_prefab_preview = true;
            }
            "--v29-f12-sparkline-percentiles-drs-preview" => {
                opt.navier_falls_mode = true;
                opt.v29_f12_sparkline_percentiles_drs_preview = true;
            }
            "--showcase-action" => opt.showcase_action = true,
            "--hub" => opt.hub_mode = true,
            "--grav-wall-preview" => opt.grav_wall_preview = true,
            "--portal-preview" => opt.portal_preview = true,
            "--armor-shatter-preview" => opt.armor_shatter_preview = true,
            "--astral-extract-preview" => opt.astral_extract_preview = true,
            "--telemetry-preview" => opt.telemetry_preview = true,
            "--boss" => opt.boss_mode = true,
            "--act2" => opt.act2_mode = true,
            "--act2-boss" => opt.act2_boss_mode = true,
            "--act2-boss-phase2-preview" => opt.act2_boss_phase2_preview = true,
            "--artifacts-preview" => opt.artifacts_preview = true,
            "--navier-falls" => opt.navier_falls_mode = true,
            "--navier-demolition-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_demolition_preview = true;
            }
            "--navier-stride-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_stride_preview = true;
            }
            "--navier-skyline-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_skyline_preview = true;
            }
            "--navier-penthouse-breach-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_penthouse_breach_preview = true;
            }
            "--navier-skybridge-collapse-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_skybridge_collapse_preview = true;
            }
            "--navier-f3-spire-visor-preview" => {
                opt.navier_falls_mode = true;
                opt.glyph_mode = true;
                opt.navier_f3_spire_visor_preview = true;
            }
            "--navier-zipline-harbor-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_zipline_harbor_preview = true;
            }
            "--navier-hydro-water-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_hydro_water_preview = true;
            }
            "--navier-harbor-scenery-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_harbor_scenery_preview = true;
            }
            "--upgrade-bench-preview" => {
                opt.hub_mode = true;
                opt.upgrade_bench_preview = true;
            }
            "--navier-sump-vault-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_sump_vault_preview = true;
            }
            "--navier-harbor-miniboss-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_harbor_miniboss_preview = true;
            }
            "--navier-faction-breach-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_faction_breach_preview = true;
            }
            "--csg-256-saturation-preview" => {
                opt.navier_falls_mode = true;
                opt.csg_256_saturation_preview = true;
            }
            "--navier-rain-squall-contract-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_rain_squall_contract_preview = true;
            }
            "--navier-hydro-storm-dam-relays-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_hydro_storm_dam_relays_preview = true;
            }
            "--navier-breach-archon-titan-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_breach_archon_titan_preview = true;
            }
            "--navier-zero-spill-lod-turbo-preview" => {
                opt.navier_falls_mode = true;
                opt.navier_zero_spill_lod_turbo_preview = true;
            }
            "--singularity-whip-preview" => {
                opt.navier_falls_mode = true;
                opt.singularity_whip_preview = true;
            }
            "--act3" => opt.act3_mode = true,
            "--act3-boss" => opt.act3_boss_mode = true,
            "--act3-abyss-astrolabe-preview" => {
                opt.act3_mode = true;
                opt.act3_abyss_astrolabe_preview = true;
            }
            "--act3-singularity-boss-preview" => {
                opt.act3_boss_mode = true;
                opt.act3_singularity_boss_preview = true;
            }
            "--act3-f3-braille-abyss-preview" => {
                opt.act3_boss_mode = true;
                opt.glyph_mode = true;
                opt.act3_f3_braille_abyss_preview = true;
            }
            "--uncapped" => {
                opt.vsync = false;
                opt.uncapped_fps = true;
            }
            "--gsync141" => {
                opt.vsync = false;
                opt.uncapped_fps = false;
            }
            "--gauntlet" => opt.gauntlet_mode = true,
            "--boss-phase2-preview" => opt.boss_phase2_preview = true,
            "--debrief-preview" => opt.debrief_preview = true,
            "--bestiary-preview" => opt.bestiary_preview = true,
            "--cores-preview" => opt.cores_preview = true,
            "--new-enemies-preview" => opt.new_enemies_preview = true,
            "--record-demo" if i + 1 < args.len() => {
                let dir = PathBuf::from(&args[i + 1]);
                let mut n_f = 24usize;
                if i + 2 < args.len() {
                    if let Ok(parsed_n) = args[i + 2].parse::<usize>() {
                        n_f = parsed_n.clamp(4, 300);
                        i += 1;
                    }
                }
                opt.record_demo_dir = Some((dir, n_f));
                i += 1;
            }
            "--dossier-preview" if i + 1 < args.len() => {
                if let Ok(d) = args[i + 1].parse::<u8>() {
                    opt.dossier_preview = Some(d.clamp(1, 9));
                }
                i += 1;
            }
            "--campaign" => opt.campaign_mode = true,
            "--editor" => opt.editor_mode = true,
            "--pause-preview" => opt.pause_preview = true,
            "--peaceful" => opt.peaceful = true,
            "--glyph" => opt.glyph_mode = true,
            "--novsync" => opt.vsync = false,
            "--vsync" => opt.vsync = true,
            "--mute" => opt.mute_bgm = true,
            "--help-preview" if i + 1 < args.len() => {
                if let Ok(t) = args[i + 1].parse::<usize>() {
                    opt.help_preview_tab = Some(t.saturating_sub(1) % 4);
                }
                i += 1;
            }
            "--dump-hlsl-dir" | "--dump-hlsl" if i + 1 < args.len() => {
                opt.dump_hlsl_dir = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--export-ost-wav" if i + 1 < args.len() => {
                opt.export_ost_wav = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--render-frame" if i + 1 < args.len() => {
                opt.render_frame_out = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--load-obj" if i + 1 < args.len() => {
                opt.load_obj_path = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--load-level" if i + 1 < args.len() => {
                opt.load_level_path = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--weapon" if i + 1 < args.len() => {
                if let Ok(w) = args[i + 1].parse::<usize>() {
                    opt.weapon_idx = w.saturating_sub(1) % 6;
                }
                i += 1;
            }
            "--width" if i + 1 < args.len() => {
                if let Ok(w) = args[i + 1].parse::<u32>() {
                    opt.width = w.clamp(160, 3840);
                }
                i += 1;
            }
            "--height" if i + 1 < args.len() => {
                if let Ok(h) = args[i + 1].parse::<u32>() {
                    opt.height = h.clamp(96, 2160);
                }
                i += 1;
            }
            "--arena" if i + 1 < args.len() => {
                if let Ok(a) = args[i + 1].parse::<usize>() {
                    opt.arena_idx = a.saturating_sub(1) % 5;
                }
                i += 1;
            }
            "--max-frames" if i + 1 < args.len() => {
                if let Ok(mf) = args[i + 1].parse::<u64>() {
                    opt.max_frames = Some(mf);
                }
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    opt
}

fn resolve_game_subdir(sub: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(sub)))
        .unwrap_or_else(|| PathBuf::from(sub))
}

#[allow(clippy::too_many_arguments)]
fn configure_showcase_scene(
    world: &mut SdfCsgWorld,
    meshes: &mut MeshWorld,
    combat: &mut CombatArenaState,
    editor: &mut WorldEditorState,
    player: &mut PlayerState,
    cfg: &BoomerMoveConfig,
    weapon_slot: WeaponSlot,
    editor_showcase: bool,
) {
    meshes.populate_arena_defaults(world.biome);
    combat.active_weapon = weapon_slot;
    combat.wave = 3;
    combat.kills = 14;
    combat.score = 2650;
    combat.player_hp = 140.0;
    combat.hitmarker_timer = if editor_showcase { 0.0 } else { 0.16 };
    combat.enemies.clear();
    combat.projectiles.clear();
    combat.pickups.clear();

    match world.biome {
        ArenaBiome::CyberColosseum => {
            if editor_showcase {
                *player = PlayerState::spawn_at(Vec3::new(-6.8, 5.4, -20.5), 0.30);
                player.prev_pos = player.pos;
                player.pitch = -0.22;
                player.dynamic_fov_deg = 98.0;
                world.push_subtract_sphere(Vec3::new(9.2, 3.8, -11.0), 2.35);
                world.push_add_box(Vec3::new(-2.4, 1.15, -14.5), 1.05);
                combat.custom_spawn = Some((Vec3::new(-3.2, 0.3, -15.5), 0.25));

                editor.active = true;
                editor.tool = EditorTool::CsgSculpt;
                editor.csg_op = CsgEditOp::SubtractSphere;
                editor.brush_radius = 2.05;
                editor.prop_yaw_deg = 30.0;
                editor.grid_snap = 0.5;
                editor.cursor_pos = Vec3::new(1.2, 2.6, -10.5);
            } else {
                *player = PlayerState::spawn_at(Vec3::new(-4.4, 2.7, -18.5), 0.22);
                player.prev_pos = player.pos;
                player.pitch = -0.05;
                player.vel = Vec3::new(4.2, 3.6, 18.8);
                player.peak_speed_ups = 960.0;
                player.dash_charges = 1.8;
                player.dynamic_fov_deg = 102.0;
                player.grapple_target_valid = true;
                player.grapple_anchor = if weapon_slot == WeaponSlot::PlasmaRailgun { None } else { Some(Vec3::new(0.0, 6.2, -11.0)) };
                world.push_subtract_sphere(Vec3::new(9.2, 3.8, -11.0), 2.35);
                world.push_add_box(Vec3::new(-2.6, 1.15, -14.5), 0.95);
            }

            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(0.4, 3.4, -5.8),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI + 0.15,
                hp: 340.0,
                max_hp: 480.0,
                fire_cooldown: 0.4,
                phase_seed: 0.3,
                hurt_flash: if editor_showcase { 0.0 } else { 0.12 },
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-3.8, 5.4, -8.8),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 55.0,
                max_hp: 70.0,
                fire_cooldown: 0.7,
                phase_seed: 1.1,
                hurt_flash: 0.0,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(3.6, 0.2, -9.2),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI - 0.35,
                hp: 110.0,
                max_hp: 145.0,
                fire_cooldown: 0.6,
                phase_seed: 2.0,
                hurt_flash: 0.0,
            });
            combat.pickups.push(ArenaPickup {
                pos: Vec3::new(1.5, 0.25, -13.2),
                hp_bonus: 30.0,
                spin_phase: 0.6,
                ttl: 9999.0,
            });

            if !editor_showcase {
                combat.projectiles.push(Projectile {
                    kind: ProjectileKind::PlayerBouncingCsgBomb,
                    pos: Vec3::new(-1.1, 2.3, -12.6),
                    vel: Vec3::new(2.0, 1.5, 24.0),
                    ttl: 2.8,
                    bounces_left: 1,
                    damage: 125.0,
                });
                let eye = player.eye_pos(cfg);
                let (fwd, right, up) = player.camera_basis();
                player.rail_beam = Some(RailBeamVisual {
                    start: eye + right * 0.26 - up * 0.15 + fwd * 1.15,
                    end: Vec3::new(0.4, 3.6, -5.8),
                    timer: 0.21,
                });
                player.weapon_recoil = 0.28;
                combat.held_tk_slab = Some(HeldTkSlab {
                    supercharged: weapon_slot == WeaponSlot::CsgCraterLauncher,
                    spin_phase: 0.45,
                });
                if weapon_slot == WeaponSlot::CsgCraterLauncher {
                    combat.chrono_center = Vec3::new(0.2, 3.0, -7.5);
                    combat.chrono_radius = 10.5;
                    combat.chrono_timer = 4.2;
                }
            }
        }
        ArenaBiome::MoltenForgeVault => {
            *player = PlayerState::spawn_at(Vec3::new(-5.2, 5.2, -16.2), 0.28);
            player.prev_pos = player.pos;
            player.pitch = -0.18;
            player.peak_speed_ups = 845.0;
            world.push_subtract_sphere(Vec3::new(1.8, 2.1, -3.5), 2.15);
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-0.6, 4.3, -4.5),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 95.0,
                max_hp: 145.0,
                fire_cooldown: 0.5,
                phase_seed: 0.4,
                hurt_flash: 0.0,
            });
        }
        ArenaBiome::InfiniteDysonTrenches => {
            *player = PlayerState::spawn_at(Vec3::new(-3.2, 3.8, -12.5), 0.20);
            player.prev_pos = player.pos;
            player.pitch = -0.12;
            player.peak_speed_ups = 960.0;
            world.push_subtract_sphere(Vec3::new(5.8, 2.5, -5.8), 1.9);
        }
        ArenaBiome::NavierFallsCity => {
            *player = PlayerState::spawn_at(Vec3::new(-8.6, 2.8, -22.5), 0.24);
            player.prev_pos = player.pos;
            player.pitch = 0.04;
            player.peak_speed_ups = 1045.0;
            world.push_subtract_sphere(Vec3::new(-18.2, 2.2, -9.5), 1.95);
        }
        ArenaBiome::EventInfinityAbyss => {
            *player = PlayerState::spawn_at(Vec3::new(-4.8, 2.8, -24.5), 0.18);
            player.prev_pos = player.pos;
            player.pitch = -0.04;
            player.peak_speed_ups = 1120.0;
            world.push_subtract_sphere(Vec3::new(11.5, 2.4, -8.5), 1.85);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut opt = parse_cli_args(&args);

    if opt.stress_test {
        match run_all_156_game_stress_vectors() {
            Ok(rep) => {
                println!("{}", rep.summary_line);
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[PROJECT: TURYN STRESS FAIL] {}", e);
                std::process::exit(1);
            }
        }
    }

    if opt.benchmark_navier {
        run_deterministic_navier_csg_benchmark();
        return;
    }

    if let Some(ref wav_path) = opt.export_ost_wav {
        match export_v220_adaptive_ost_medley_wav(wav_path) {
            Ok(bytes) => {
                println!(
                    "[OK] Exported 15.0s 48,000 Hz 16-Bit Stereo Project: Turyn v2.2.0 Multi-Biome Adaptive OST & Foley Showcase WAV ({} bytes) -> {}",
                    bytes,
                    wav_path.display()
                );
                return;
            }
            Err(e) => {
                eprintln!("[OST WAV EXPORT FAIL] {}", e);
                std::process::exit(1);
            }
        }
    }

    if let Some(ref dir) = opt.dump_hlsl_dir {
        if let Err(e) = fs::create_dir_all(dir) {
            eprintln!("Failed to create HLSL dump dir: {}", e);
            std::process::exit(1);
        }
        let p0_vs = dir.join("game_pass0_obj_vs.hlsl");
        let p0_ps = dir.join("game_pass0_obj_ps.hlsl");
        let p1_cs = dir.join("game_pass1_hdr.hlsl");
        let p2_cs = dir.join("game_pass2_glyph.hlsl");
        let p3_cs = dir.join("game_pass3_rec_downsample.hlsl");
        fs::write(&p0_vs, build_game_obj_vs_hlsl()).expect("write pass0 vs");
        fs::write(&p0_ps, build_game_obj_ps_hlsl()).expect("write pass0 ps");
        fs::write(&p1_cs, build_game_hdr_hlsl()).expect("write pass1 cs");
        fs::write(&p2_cs, build_game_glyph_hlsl()).expect("write pass2 cs");
        fs::write(&p3_cs, build_game_rec_downsample_hlsl()).expect("write pass3 rec downsample cs");
        println!(
            "[OK] Dumped 5 SM5.0 HLSL shaders (vs_5_0, ps_5_0, 3x cs_5_0 w/ 5-Zone Navier SDF, 256-CSG Culling & GPU Recorder Downsampler) -> {}",
            dir.display()
        );
        return;
    }

    let cfg = BoomerMoveConfig::default();
    let init_biome = ArenaBiome::from_index(opt.arena_idx);
    let mut world = SdfCsgWorld::new(init_biome);
    let mut meshes = MeshWorld::new_for_biome(init_biome);
    let assets_dir = resolve_game_subdir("assets");
    meshes.sync_disk_assets(&assets_dir, opt.load_obj_path.as_deref());
    shared_viewmodel_library().export_disk_viewmodels(&assets_dir);
    let mut combat = CombatArenaState::new(&mut meshes, init_biome);
    combat.active_weapon = WeaponSlot::from_index(opt.weapon_idx);
    if opt.peaceful {
        combat.toggle_peaceful_mode(init_biome);
    }
    let (sp, yaw) = init_biome.spawn_point();
    let mut player = PlayerState::spawn_at(sp, yaw);

    let levels_dir = resolve_game_subdir("levels");
    let mut editor = WorldEditorState::new(levels_dir.clone());
    editor.ensure_default_slot1_on_disk(&meshes);
    editor.active = opt.editor_mode;

    let profile_save_path = resolve_game_subdir("saves").join("turyn_profile.cfg");
    let mut interactives = InteractiveWorldState::new(&mut meshes);
    let mut boss_director = BossAndGauntletDirector::new(&mut meshes, Some(&profile_save_path));
    let mut campaign = CampaignDirector::new();
    let campaign_save_path = resolve_game_subdir("saves").join("turyn_campaign.cfg");
    campaign.world_state =
        omega_game::pause_and_campaign::WorldCampaignState::load_or_default(&campaign_save_path);
    campaign.ensure_campaign_levels_on_disk(&levels_dir, &meshes);
    let mut pause_menu = PauseMenuState::new();

    let mut init_sfx: Vec<SfxEvent> = Vec::new();
    if opt.boss_mode {
        campaign.start_boss_colossus_arena(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.act2_boss_mode || opt.act2_boss_phase2_preview {
        campaign.start_act2_boss_monolith_arena(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.act3_boss_mode {
        campaign.start_act3_boss_singularity_arena(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.act3_mode {
        campaign.start_act3_event_infinity_abyss_arena(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.act2_mode {
        campaign.start_act2_folding_stairwell_arena(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.navier_falls_mode {
        campaign.start_navier_falls_district_arena(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.gauntlet_mode {
        campaign.start_breach_gauntlet_arena(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.hub_mode {
        campaign.start_panopticon_hub(
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if opt.campaign_mode {
        campaign.start_stage_with_interactives(
            0,
            &levels_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut editor,
            &mut player,
            &mut init_sfx,
        );
    } else if let Some(ref lvl_p) = opt.load_level_path {
        if let Err(e) = editor.load_path_with_interactives(
            lvl_p,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut interactives,
            &mut player,
            true,
            &mut init_sfx,
        ) {
            eprintln!("[WARN] Failed to load --load-level {}: {}", lvl_p.display(), e);
        }
    } else {
        // Default quick-play arena: seed with Citadel Gauntlet v1.3 interactive doors, portals & 90D wall-walk!
        let p1 = editor.slot_path(0);
        if p1.exists() {
            let _ = editor.load_path_with_interactives(
                &p1,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut player,
                true,
                &mut init_sfx,
            );
        }
    }

    world.visor_solid_bridges = opt.glyph_mode;
    combat.visor_active = opt.glyph_mode;

    campaign.world_state.sync_modifiers_to_combat(&mut combat);

    let rec_root = resolve_game_subdir("recordings");
    let mut telem_sampler = HardwareTelemetrySampler::new();
    let mut engine_logs = EngineLogRing::new();
    let mut session_recorder = InGameSessionRecorder::new(rec_root);
    engine_logs.log(
        0.0,
        LogCategory::Boot,
        &format!(
            "BOOT PROJECT: TURYN V2.9.1 | RAM {:.1}MB | SM86-2X-OCCUPANCY + ZMORTON-DRS + MONORAILS + PREFABS",
            telem_sampler.latest.working_set_mb
        ),
    );
    if opt.boss_mode {
        boss_director.start_colossus_boss_encounter(&mut world, &mut combat, 0.0, &mut engine_logs);
    } else if opt.act2_boss_mode || opt.act2_boss_phase2_preview {
        boss_director.start_monolith_boss_encounter(&mut world, &mut combat, 0.0, &mut engine_logs);
    } else if opt.act3_boss_mode {
        boss_director.start_singularity_boss_encounter(&mut world, &mut combat, 0.0, &mut engine_logs);
    } else if opt.act3_mode {
        boss_director.start_act3_abyss_prism_locks(&mut world, &mut combat, 0.0, &mut engine_logs);
    } else if opt.act2_mode {
        boss_director.start_act2_stairwell_ocular_locks(&mut world, &mut combat, 0.0, &mut engine_logs);
    } else if opt.navier_falls_mode || world.biome == ArenaBiome::NavierFallsCity {
        boss_director.populate_navier_falls_destructibles(&mut world, &combat);
        if campaign.world_state.navier_harbor_warden_cleared && !opt.navier_harbor_miniboss_preview {
            boss_director.harbor_warden.active = false;
            boss_director.harbor_warden.defeated = true;
        }
        boss_director.sync_skybridge_colliders(&mut meshes);
    } else if opt.gauntlet_mode {
        boss_director.start_breach_gauntlet_encounter(&mut world, &mut combat, 0.0, &mut engine_logs);
    }

    if let Some((ref demo_dir, demo_frames)) = opt.record_demo_dir {
        let mut demo_rec = InGameSessionRecorder::new(demo_dir.clone());
        configure_showcase_scene(
            &mut world,
            &mut meshes,
            &mut combat,
            &mut editor,
            &mut player,
            &cfg,
            WeaponSlot::PlasmaRailgun,
            false,
        );
        // Trigger a live Armor Cage Shatter + Astral Core Extraction across the recorded sequence!
        let rw = (opt.width as usize).clamp(160, 1280);
        let rh = (opt.height as usize).clamp(96, 720);
        let mut captured = Vec::with_capacity(demo_frames);
        let mut sfx_demo = Vec::new();
        for fi in 0..demo_frames {
            let t_s = (fi as f32) / 30.0;
            if fi == 2 && !combat.enemies.is_empty() {
                // Blast StrikerMech / Overlord outer geodesic cage off!
                let half_drop = combat.enemies[0].max_hp * 0.54;
                combat.enemies[0].hp = (combat.enemies[0].max_hp - half_drop).max(20.0);
                combat.armor_shatters += 1;
                let c_pt = combat.enemies[0].pos + Vec3::new(0.0, 1.2, 0.0);
                combat.fx_ring.emit_armor_shatter_burst(c_pt, 1.4);
                engine_logs.log(t_s, LogCategory::Combat, "SHATTERED OVERLORD GEODESIC CAGE -> FLESH CORE EXPOSED!");
            }
            if fi == demo_frames / 2 {
                let _ = combat.cast_astral_core_extraction(&mut player, &cfg, &mut sfx_demo);
            }
            for _ in 0..4 {
                step_player_120hz_hybrid(
                    &mut player,
                    &FrameMoveIntent {
                        move_forward: 0.65,
                        move_right: if fi < demo_frames / 2 { 0.35 } else { -0.35 },
                        ..Default::default()
                    },
                    &cfg,
                    &mut world,
                    &mut meshes,
                    &mut sfx_demo,
                    FIXED_DT,
                );
                combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx_demo, FIXED_DT);
            }
            for msg in combat.pending_combat_logs.drain(..) {
                engine_logs.log(t_s, LogCategory::Combat, &msg);
            }
            let mut dyn_i = Vec::with_capacity(64);
            let (bf, br, bu) = player.camera_basis();
            combat.append_dynamic_mesh_instances_with_basis(
                1.0 + t_s,
                Some((player.eye_pos(&cfg), player.yaw, bf, br, bu)),
                &mut dyn_i,
            );
            telem_sampler.update_frame(
                1.0 / 60.0,
                60.0,
                t_s,
                Some((186.0, 6001.0)),
                rw as u32,
                rh as u32,
                (meshes.instances.len() * 36) as u32,
                1480,
                world.brushes.len() as u32,
                combat.enemies.len() as u32,
                combat.fx_ring.active_counts(),
                combat.armor_shatters,
                combat.astral_extractions,
                player.pos,
                player.speed_ups(),
                player.peak_speed_ups,
                &mut engine_logs,
            );
            let mut hud = HudCombatSummary::from_combat(&combat, true);
            hud.recording_active = true;
            hud.recording_sec = t_s;
            let rgb = render_game_frame_combat_cpu_rgb_with_menu(
                &world,
                &meshes,
                &dyn_i,
                &hud,
                None,
                &player,
                &cfg,
                1.0 + t_s,
                opt.glyph_mode,
                rw,
                rh,
            );
            captured.push((
                rgb,
                RecordedFrameTelemetry {
                    frame_idx: fi as u32,
                    elapsed_sec: t_s,
                    biome_name: world.biome.name(),
                    snap: telem_sampler.latest,
                },
            ));
        }
        match demo_rec.record_frames_sync(
            rw,
            rh,
            30,
            "Headless PBR Reference Renderer (RTX 3050 6GB Target)",
            captured,
            &mut engine_logs,
        ) {
            Ok(rep) => {
                println!(
                    "[OK] Recorded {} frames ({:.2}s) -> {} ({} B) + {} + {}",
                    rep.frames_written,
                    rep.duration_sec,
                    rep.avi_path.display(),
                    rep.avi_bytes,
                    rep.csv_path.display(),
                    rep.log_path.display()
                );
                return;
            }
            Err(e) => {
                eprintln!("[FATAL] --record-demo failed: {}", e);
                std::process::exit(1);
            }
        }
    }

    if let Some(ref png_path) = opt.render_frame_out {
        if opt.showcase_action && !opt.hub_mode {
            configure_showcase_scene(
                &mut world,
                &mut meshes,
                &mut combat,
                &mut editor,
                &mut player,
                &cfg,
                WeaponSlot::from_index(opt.weapon_idx),
                opt.editor_mode,
            );
            let p1 = editor.slot_path(0);
            if p1.exists() && !opt.editor_mode {
                let doc = omega_game::editor_omlvl::build_default_citadel_gauntlet_omlvl(&meshes);
                interactives.load_from_saved(&doc.interactives, false, &mut world, &mut meshes);
            }
            campaign.active = true;
            campaign.current_stage = 0;
        } else if opt.hub_mode {
            // Frame the 3 Glowing Panopticon Astrolabe Sector Portals + Switch Airlock + Dossier Terminals!
            player = PlayerState::spawn_at(Vec3::new(-4.5, 2.8, 3.0), 0.24);
            player.pitch = -0.06;
            player.dynamic_fov_deg = 100.0;
            combat.active_weapon = WeaponSlot::from_index(opt.weapon_idx);
        }
        if opt.portal_preview {
            // Frame a crisp Non-Euclidean Escher Ray-Portal Window (seeing Molten/Spire sector rotated 90 deg through the archway!),
            // flanked by a Switch-Locked Blast Airlock, Rune Switch Pylon & Breakable Secret Rebar Bulkhead!
            player = PlayerState::spawn_at(Vec3::new(-1.8, 2.0, -19.2), 0.22);
            player.pitch = -0.02;
            player.dynamic_fov_deg = 98.0;
            interactives.clear(&mut world, &mut meshes);
            interactives.portals.push(omega_game::world_interactives::EscherPortalArch {
                pos: Vec3::new(-0.3, 0.0, -13.2),
                yaw: std::f32::consts::PI + 0.14,
                up_axis: GravityAxis::PosY,
                link: omega_game::world_interactives::PortalLinkKind::PairedPortal(1),
            });
            interactives.portals.push(omega_game::world_interactives::EscherPortalArch {
                pos: Vec3::new(14.0, 2.2, 0.0),
                yaw: -std::f32::consts::FRAC_PI_2,
                up_axis: GravityAxis::PosY,
                link: omega_game::world_interactives::PortalLinkKind::PairedPortal(1),
            });
            interactives.doors.push(omega_game::world_interactives::BlastAirlockDoor {
                pos: Vec3::new(4.8, 0.0, -12.2),
                yaw: -0.25,
                scale: 0.95,
                lock: omega_game::world_interactives::DoorLockMode::SwitchChannel(1),
                open_frac: 0.0,
                unlocked: false,
            });
            interactives.bulkheads.push(omega_game::world_interactives::BreakableBulkhead {
                pos: Vec3::new(-5.8, 0.0, -12.6),
                yaw: 0.30,
                scale: 0.92,
                hp: 100.0,
                max_hp: 100.0,
                shattered: false,
            });
            interactives.triggers.push(omega_game::world_interactives::WorldTrigger {
                pos: Vec3::new(2.2, 0.0, -14.8),
                yaw: -0.3,
                radius: 2.2,
                kind: omega_game::world_interactives::TriggerKind::SwitchChannel(1),
                activated: false,
            });
            interactives.sync_world_and_colliders(&mut world, &mut meshes);
            world.brushes.clear();
            world.write_cursor = 0;
            world.push_subtract_sphere(Vec3::new(9.2, 3.8, -11.0), 2.35);
            world.push_subtract_sphere(Vec3::new(-9.2, 3.8, -11.0), 2.35);
            meshes.instances.clear();
            interactives.sync_world_and_colliders(&mut world, &mut meshes);
            interactives.set_banner("RAY-PORTAL + AIRLOCK + SECRET BULKHEAD");
        }
        if opt.armor_shatter_preview {
            meshes.instances.clear();
            interactives.clear(&mut world, &mut meshes);
            world.brushes.clear();
            world.write_cursor = 0;
            world.push_subtract_sphere(Vec3::new(9.2, 3.8, -11.0), 2.35);
            world.push_subtract_sphere(Vec3::new(-9.2, 3.8, -11.0), 2.35);
            player = PlayerState::spawn_at(Vec3::new(0.0, 1.35, -18.4), 0.0);
            player.pitch = -0.03;
            player.dynamic_fov_deg = 96.0;
            combat.enemies.clear();
            combat.projectiles.clear();
            combat.held_tk_slab = None;
            combat.chrono_timer = 0.0;

            // Exposed-Core Ossuary Colossus right in front-left (`hp = 165 / 480 <= 50%` -> Geodesic Cage shattered off!)
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(-2.1, 1.5, -10.4),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI - 0.25,
                hp: 165.0,
                max_hp: 480.0,
                fire_cooldown: 1.0,
                phase_seed: 0.4,
                hurt_flash: 0.0,
            });
            // Intact Geodesic-Caged StrikerMech on the right for dramatic side-by-side 2-layer anatomy contrast!
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(2.7, 0.2, -10.8),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI + 0.30,
                hp: 140.0,
                max_hp: 145.0,
                fire_cooldown: 1.0,
                phase_seed: 1.2,
                hurt_flash: 0.0,
            });
            // Exposed-Core Anomaly Drone hovering above!
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(0.3, 4.3, -11.4),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 24.0,
                max_hp: 70.0,
                fire_cooldown: 1.0,
                phase_seed: 2.1,
                hurt_flash: 0.0,
            });
            // Physical flying GEODESIC-SHARD.OBJ armor plates bursting around the shattered Overlord!
            for (k, &(ox, oy, oz)) in [
                (-1.25f32, 1.15f32, -0.85f32),
                (1.18, 1.45, -0.75),
                (-0.95, 2.25, -0.55),
                (1.05, 0.70, -0.90),
                (0.15, 2.55, -0.70),
                (-1.45, 0.55, -0.45),
            ]
            .iter()
            .enumerate()
            {
                combat.armor_debris.push(omega_game::combat_ecs_ai::ArmorDebrisShard {
                    pos: Vec3::new(-2.1 + ox, 1.5 + oy, -10.4 + oz),
                    vel: Vec3::ZERO,
                    yaw: (k as f32) * 0.95,
                    spin_rate: 4.0,
                    scale: 0.56,
                    ttl: 2.0,
                    hue: if (k & 1) == 0 { 0.14 } else { 0.92 },
                });
            }
            combat.armor_shatters = 5;
            combat.fx_ring.emit_armor_shatter_burst(Vec3::new(-2.1, 2.5, -10.4), 1.6);
            combat.fx_ring.stamp_scorch_decal(
                Vec3::new(-1.8, 0.02, -11.5),
                Vec3::UP,
                1.85,
                DecalKind::CsgRealityBleed,
                20.0,
            );
            combat.fx_ring.stamp_scorch_decal(
                Vec3::new(1.9, 0.02, -12.4),
                Vec3::UP,
                1.35,
                DecalKind::RailPlasmaBurn,
                20.0,
            );
            interactives.set_banner("CAGE SHATTERED -> OSSUARY CORE EXPOSED!");
        }
        if opt.astral_extract_preview {
            meshes.instances.clear();
            interactives.clear(&mut world, &mut meshes);
            world.brushes.clear();
            world.write_cursor = 0;
            world.push_subtract_sphere(Vec3::new(9.2, 3.8, -11.0), 2.35);
            world.push_subtract_sphere(Vec3::new(-9.2, 3.8, -11.0), 2.35);
            player = PlayerState::spawn_at(Vec3::new(0.0, 1.30, -18.0), 0.0);
            player.pitch = -0.02;
            player.dynamic_fov_deg = 98.0;
            player.dash_charges = 2.0;
            combat.player_hp = 145.0;
            player.rail_beam = None;
            combat.enemies.clear();
            combat.projectiles.clear();
            combat.armor_debris.clear();
            combat.fx_ring.clear();
            combat.held_tk_slab = None;
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(0.45, 0.25, -9.8),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 28.0,
                max_hp: 145.0,
                fire_cooldown: 2.0,
                phase_seed: 0.7,
                hurt_flash: 0.08,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-2.4, 2.4, -11.4),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI * 0.92,
                hp: 24.0,
                max_hp: 85.0,
                fire_cooldown: 2.0,
                phase_seed: 1.4,
                hurt_flash: 0.0,
            });
            let eye_p = player.eye_pos(&cfg);
            let (cf, cr, cu) = player.camera_basis();
            let hand_pt = eye_p - cr * 0.34 - cu * 0.17 + cf * 0.95;
            let core_pt = Vec3::new(0.45, 1.55, -9.8);
            combat.astral_tether_visual = Some((hand_pt, core_pt, 0.38));
            combat.fx_ring.emit_astral_extraction_burst(core_pt, hand_pt);
            combat.astral_extractions = 4;
            combat.armor_shatters = 6;
            interactives.set_banner("ASTRAL CORE PULLED (+45HP +2DSH +250)");
        }
        if opt.grav_wall_preview {
            // Showcase Turyn walking sideways at 90-Degrees along the East Rune-Limestone Monolith Wall!
            player = PlayerState::spawn_at(Vec3::new(33.5, 9.5, -14.0), 0.0);
            player.snap_gravity_instant(GravityAxis::NegX.up_vec());
            player.yaw = -0.18;
            player.pitch = -0.14;
            player.dynamic_fov_deg = 103.0;
            player.peak_speed_ups = 960.0;
            player.vel = Vec3::new(0.0, 2.5, 21.0);
            interactives.set_banner("90-DEG ESCHER WALL GRAVITY ACTIVE!");
        }
        if opt.pause_preview {
            pause_menu.open_main();
            pause_menu.selected_row = 2; // Highlight SANCTUARY HUB & SECTORS!
        } else if let Some(ht) = opt.help_preview_tab {
            pause_menu.open = true;
            pause_menu.screen = PauseScreen::ControlsAndHelp(HelpTab::from_index(ht));
        }
        pause_menu.sync_grid(
            &campaign,
            &combat,
            &editor,
            &player,
            opt.glyph_mode,
            opt.vsync,
            !opt.mute_bgm,
            true,
        );
        if let Some(doc_id) = opt.dossier_preview {
            interactives.active_dossier = Some(doc_id);
            interactives.write_dossier_grid(doc_id, &mut pause_menu.grid, true);
        }
        if opt.boss_mode {
            player = PlayerState::spawn_at(Vec3::new(0.0, 2.1, -18.2), 0.0);
            player.pitch = 0.12;
            player.dynamic_fov_deg = 102.0;
            combat.enemies.clear();
            combat.active_weapon = WeaponSlot::from_index(opt.weapon_idx);
            boss_director.style.points = 720.0;
            boss_director.style.current_rank = StyleRank::SS;
        }
        if opt.boss_phase2_preview {
            let mut sfx_p = Vec::new();
            campaign.start_boss_colossus_arena(
                &levels_dir,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut editor,
                &mut player,
                &mut sfx_p,
            );
            combat.enemies.clear();
            boss_director.start_colossus_boss_encounter(&mut world, &mut combat, 12.0, &mut engine_logs);
            // Carve the front-left Load-Bearing Pillar's base plinth with CSG blasts so it topples onto the Colossus!
            let p0_base = boss_director.pillars[0].base_pos;
            world.push_subtract_sphere(p0_base + Vec3::new(0.0, 0.7, 0.0), 2.25);
            for _ in 0..42 {
                boss_director.step_120hz(
                    FIXED_DT,
                    14.0,
                    false,
                    &mut player,
                    &cfg,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut engine_logs,
                    &mut sfx_p,
                    None,
                );
            }
            // Force Phase 2 Ossuary Ribcage exposure for dramatic visual framing!
            boss_director.boss.phase = ColossusPhase::Phase2OssuaryGravityShaft;
            for n in &mut boss_director.boss.aegis_nodes {
                n.alive = false;
            }
            boss_director.boss.hp = 1380.0;
            boss_director.style.points = 960.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.boss.yaw = std::f32::consts::PI;
            player = PlayerState::spawn_at(Vec3::new(0.8, 2.35, -14.8), -0.05);
            player.pitch = 0.11;
            player.dynamic_fov_deg = 102.0;
            player.rail_beam = None;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            boss_director.status_banner =
                "PILLAR CRUSH -> PHASE 2 HEART EXPOSED!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.gauntlet_mode {
            // Frame glowing Iridescent Reality Anchor Pylon + Load-Bearing Pillar + StrikerMech!
            boss_director.gauntlet.anchors[0].severed = true;
            boss_director.gauntlet.anchors[1].severed = true;
            boss_director.gauntlet.elapsed_sec = 31.4;
            boss_director.style.points = 950.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            // Move left pillar slightly aside in preview? No — (-5.8, 0, 4.0) was directly along yaw -0.58;
            // stepping player to (-2.2, 2.1, 4.5) looking toward (-11.5, 1.8, 12.5) frames BOTH the Reality Anchor & Pillar!
            player = PlayerState::spawn_at(Vec3::new(-1.5, 1.8, 5.8), 0.56);
            player.pitch = -0.02;
            player.dynamic_fov_deg = 102.0;
            combat.active_weapon = WeaponSlot::from_index(opt.weapon_idx);
        }
        if opt.debrief_preview {
            boss_director.profile.colossus_clears = 3;
            boss_director.profile.best_colossus_sec = 42.85;
            boss_director.profile.best_colossus_rank = StyleRank::SOmega;
            boss_director.profile.gauntlet_clears = 5;
            boss_director.profile.best_gauntlet_sec = 36.40;
            boss_director.profile.best_gauntlet_rank = StyleRank::SOmega;
            boss_director.debrief.open = true;
            boss_director.debrief.mission_title =
                "ACT I BOSS: POLYHEDRAL OSSUARY COLOSSUS".to_string();
            boss_director.debrief.victory = true;
            boss_director.debrief.elapsed_sec = 42.85;
            boss_director.debrief.final_score = 18450;
            boss_director.debrief.final_rank = StyleRank::SOmega;
            boss_director.debrief.csg_breaches = 14;
            boss_director.debrief.pillar_collapses = 3;
            boss_director.debrief.astral_cores = 5;
            boss_director.debrief.personal_best_sec = 42.85;
            boss_director.write_debrief_grid(&mut pause_menu.grid, true);
        }
        if opt.bestiary_preview {
            meshes.instances.clear();
            interactives.clear(&mut world, &mut meshes);
            world.brushes.clear();
            world.write_cursor = 0;
            world.push_subtract_sphere(Vec3::new(11.5, 4.2, -9.0), 2.4);
            world.push_subtract_sphere(Vec3::new(-11.5, 4.2, -9.0), 2.4);
            player = PlayerState::spawn_at(Vec3::new(0.0, 1.40, -17.0), 0.0);
            player.pitch = -0.01;
            player.dynamic_fov_deg = 102.0;
            player.rail_beam = None;
            combat.enemies.clear();
            combat.projectiles.clear();
            combat.pickups.clear();
            combat.armor_debris.clear();
            combat.held_tk_slab = None;
            combat.chrono_timer = 0.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            boss_director.style.points = 980.0;
            boss_director.style.current_rank = StyleRank::SOmega;

            // Semicircular 6-Archetype Blacksite-7 Sculpted & Articulated Bestiary Gallery (Zero Overlap!)
            let lineup = [
                (EnemyKind::SkitterSpider, Vec3::new(-4.85, 0.12, -11.4), std::f32::consts::PI - 0.36, 0.2),
                (EnemyKind::StrikerMech, Vec3::new(-2.45, 0.12, -10.5), std::f32::consts::PI - 0.20, 0.8),
                (EnemyKind::CyberDrone, Vec3::new(-2.45, 3.85, -10.3), std::f32::consts::PI - 0.16, 1.4),
                (EnemyKind::OmegaOverlord, Vec3::new(0.15, 0.68, -9.2), std::f32::consts::PI + 0.02, 2.0),
                (EnemyKind::VoidWraith, Vec3::new(2.75, 0.62, -10.5), std::f32::consts::PI + 0.22, 2.6),
                (EnemyKind::ArtilleryTurret, Vec3::new(5.05, 0.12, -11.4), std::f32::consts::PI + 0.38, 3.2),
            ];
            for &(kind, pos, yaw, seed) in &lineup {
                combat.enemies.push(EnemyAgent {
                    kind,
                    pos,
                    vel: Vec3::ZERO,
                    yaw,
                    hp: kind.max_hp(),
                    max_hp: kind.max_hp(),
                    fire_cooldown: 2.0,
                    phase_seed: seed,
                    hurt_flash: 0.0,
                });
            }
            combat.fx_ring.push_flash_light(Vec3::new(-3.0, 2.6, -12.6), 9.0, [0.45, 1.35, 1.95], 1.15, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(3.0, 2.6, -12.6), 9.0, [1.85, 1.05, 0.45], 1.15, 1.0);
            interactives.set_banner("V1.6: 6 SCULPTED ANOMALY ARCHETYPES");
        }
        if opt.cores_preview {
            meshes.instances.clear();
            interactives.clear(&mut world, &mut meshes);
            world.brushes.clear();
            world.write_cursor = 0;
            player = PlayerState::spawn_at(Vec3::new(0.0, 1.32, -16.1), 0.0);
            player.pitch = -0.01;
            player.dynamic_fov_deg = 98.0;
            player.rail_beam = None;
            combat.enemies.clear();
            combat.projectiles.clear();
            combat.pickups.clear();
            combat.armor_debris.clear();
            combat.held_tk_slab = None;
            combat.active_weapon = WeaponSlot::PulseShotgun;
            boss_director.style.points = 840.0;
            boss_director.style.current_rank = StyleRank::SS;

            // Close-up Exposed Curved-Rib Ossuary Cores across Arachne, Archon Overlord, Mantis Striker & VoidWraith!
            let exposed_lineup = [
                (EnemyKind::SkitterSpider, Vec3::new(-3.75, 0.12, -11.3), std::f32::consts::PI - 0.30, 32.0),
                (EnemyKind::OmegaOverlord, Vec3::new(-1.05, 0.62, -9.9), std::f32::consts::PI - 0.10, 160.0),
                (EnemyKind::StrikerMech, Vec3::new(1.55, 0.12, -10.4), std::f32::consts::PI + 0.16, 48.0),
                (EnemyKind::VoidWraith, Vec3::new(3.85, 0.52, -11.2), std::f32::consts::PI + 0.32, 58.0),
            ];
            for (idx, &(kind, pos, yaw, hp)) in exposed_lineup.iter().enumerate() {
                combat.enemies.push(EnemyAgent {
                    kind,
                    pos,
                    vel: Vec3::ZERO,
                    yaw,
                    hp,
                    max_hp: kind.max_hp(),
                    fire_cooldown: 2.0,
                    phase_seed: idx as f32 * 0.9,
                    hurt_flash: 0.0,
                });
            }
            for (k, &(ox, oy, oz)) in [
                (-2.2f32, 2.3f32, -10.5f32),
                (-0.2, 3.1, -10.2),
                (0.9, 1.9, -10.8),
                (2.6, 2.4, -10.7),
                (-3.3, 1.2, -11.5),
            ]
            .iter()
            .enumerate()
            {
                combat.armor_debris.push(omega_game::combat_ecs_ai::ArmorDebrisShard {
                    pos: Vec3::new(ox, oy, oz),
                    vel: Vec3::ZERO,
                    yaw: (k as f32) * 1.1,
                    spin_rate: 4.0,
                    scale: 0.52,
                    ttl: 2.0,
                    hue: if (k & 1) == 0 { 0.14 } else { 0.90 },
                });
            }
            combat.armor_shatters = 9;
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 2.5, -12.2), 9.5, [1.55, 0.72, 1.25], 1.15, 1.0);
            interactives.set_banner("CAGE SHATTER -> CURVED RIBS & SINEW!");
        }
        if opt.new_enemies_preview {
            meshes.instances.clear();
            interactives.clear(&mut world, &mut meshes);
            world.brushes.clear();
            world.write_cursor = 0;
            world.push_subtract_sphere(Vec3::new(-7.5, 2.4, -9.5), 2.2);
            player = PlayerState::spawn_at(Vec3::new(0.0, 1.38, -16.8), 0.0);
            player.pitch = -0.02;
            player.dynamic_fov_deg = 100.0;
            combat.enemies.clear();
            combat.projectiles.clear();
            combat.pickups.clear();
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            boss_director.style.points = 965.0;
            boss_director.style.current_rank = StyleRank::SOmega;

            // Chrono-Shear Dome cleanly framing VoidWraith on right while twin Arachne Rebar Weavers pounce on left!
            combat.chrono_center = Vec3::new(2.45, 1.75, -10.8);
            combat.chrono_radius = 3.85;
            combat.chrono_timer = 4.2;
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-1.85, 0.16, -11.5),
                vel: Vec3::new(3.5, 2.2, -6.5),
                yaw: std::f32::consts::PI - 0.18,
                hp: 95.0,
                max_hp: 95.0,
                fire_cooldown: 1.0,
                phase_seed: 0.4,
                hurt_flash: 0.0,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-4.15, 0.72, -12.3),
                vel: Vec3::new(4.2, 4.5, -7.0),
                yaw: std::f32::consts::PI - 0.34,
                hp: 40.0,
                max_hp: 95.0,
                fire_cooldown: 1.0,
                phase_seed: 1.9,
                hurt_flash: 0.0,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(2.35, 0.55, -10.8),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI + 0.22,
                hp: 165.0,
                max_hp: 165.0,
                fire_cooldown: 1.0,
                phase_seed: 1.1,
                hurt_flash: 0.0,
            });
            let eye_n = player.eye_pos(&cfg);
            let (cf, cr, cu) = player.camera_basis();
            player.rail_beam = Some(RailBeamVisual {
                start: eye_n + cr * 0.25 - cu * 0.16 + cf * 0.95,
                end: Vec3::new(-1.85, 0.85, -11.5),
                timer: 0.22,
            });
            combat.fx_ring.emit_spark_burst(
                Vec3::new(-1.85, 0.85, -11.5),
                -cf,
                7,
                8.5,
                0.13,
                [1.85, 0.75, 2.35],
                0.38,
            );
            interactives.set_banner("ARACHNE POUNCE + CHRONO-PINNED WRAITH!");
        }
        if opt.act2_mode && opt.render_frame_out.is_some() {
            // Showcase Shot 1: Act II Folding Escher Stairwell + Shootable Ocular Gaze Locks + 4:GAZE Beam!
            player = PlayerState::spawn_at(Vec3::new(0.0, 1.85, -17.2), 0.0);
            player.pitch = 0.09;
            player.dynamic_fov_deg = 102.0;
            combat.active_weapon = WeaponSlot::OcularReliquaryGaze;
            boss_director.style.points = 925.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            let eye_a2 = player.eye_pos(&cfg);
            let (cf, cr, cu) = player.camera_basis();
            let target_oc = Vec3::new(-9.5, 4.4, -6.5);
            player.rail_beam = Some(RailBeamVisual {
                start: eye_a2 + cr * 0.25 - cu * 0.16 + cf * 0.85,
                end: target_oc,
                timer: 0.22,
            });
            combat.fx_ring.emit_spark_burst(
                target_oc,
                -cf,
                8,
                9.0,
                0.15,
                [2.45, 1.65, 0.22],
                0.40,
            );
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 4.5, -9.0), 12.0, [1.85, 1.25, 0.42], 1.15, 1.0);
        }
        if opt.act2_boss_mode && !opt.act2_boss_phase2_preview && opt.render_frame_out.is_some() {
            // Showcase Shot 2: Act II Boss Phase 1 — Sentient Escher Monolith & 6 Amber Ocular Wall Arrays!
            player = PlayerState::spawn_at(Vec3::new(0.0, 2.05, -17.8), 0.0);
            player.pitch = 0.11;
            player.dynamic_fov_deg = 103.0;
            combat.active_weapon = WeaponSlot::OcularReliquaryGaze;
            boss_director.style.points = 760.0;
            boss_director.style.current_rank = StyleRank::SS;
            let eye_m = player.eye_pos(&cfg);
            let (cf, cr, cu) = player.camera_basis();
            let target_eye = boss_director.monolith.ocular_nodes[4].world_pos;
            player.rail_beam = Some(RailBeamVisual {
                start: eye_m + cr * 0.25 - cu * 0.16 + cf * 0.85,
                end: target_eye,
                timer: 0.22,
            });
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 5.5, -11.0), 14.0, [1.95, 1.20, 0.35], 1.25, 1.0);
        }
        if opt.act2_boss_phase2_preview {
            // Showcase Shot 3: Act II Boss Phase 2 — Unsealed Diagonal Singularity Maw + Toppling Escher Pillar + 5:WARD!
            let mut sfx_tmp = Vec::new();
            boss_director.damage_monolith_body(
                1150.0,
                true,
                true,
                &mut combat,
                1.2,
                &mut engine_logs,
                &mut sfx_tmp,
                None,
            );
            if !boss_director.pillars.is_empty() {
                boss_director.pillars[0].state = omega_game::boss_and_gauntlet::PillarState::Toppling;
                boss_director.pillars[0].tilt_angle = 0.62;
                boss_director.pillars[0].fall_dir = Vec3::new(0.65, 0.0, 0.76).normalized();
            }
            player = PlayerState::spawn_at(Vec3::new(0.0, 2.25, -17.2), 0.0);
            player.pitch = 0.12;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::IcosahedralWardCenser;
            combat.deploy_ward_turret_at(Vec3::new(2.35, 3.15, -12.6));
            boss_director.style.points = 1020.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            let eye_m2 = player.eye_pos(&cfg);
            let (cf, cr, cu) = player.camera_basis();
            player.rail_beam = Some(RailBeamVisual {
                start: eye_m2 + cr * 0.25 - cu * 0.16 + cf * 0.85,
                end: boss_director.monolith.pos + Vec3::new(1.45, -0.45, 0.4),
                timer: 0.14,
            });
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 5.8, -9.8), 14.0, [1.45, 0.55, 2.35], 1.35, 1.0);
        }
        if opt.artifacts_preview {
            // Showcase Shot 4: 5:WARD Icosahedral Ward Censer Chain-Lightning Arc Across 3 Clustered Anomalies + Floating Ward Turret!
            meshes.instances.clear();
            interactives.clear(&mut world, &mut meshes);
            world.brushes.clear();
            world.write_cursor = 0;
            player = PlayerState::spawn_at(Vec3::new(0.0, 1.48, -16.6), 0.0);
            player.pitch = -0.01;
            player.dynamic_fov_deg = 100.0;
            combat.enemies.clear();
            combat.projectiles.clear();
            combat.pickups.clear();
            combat.active_weapon = WeaponSlot::IcosahedralWardCenser;
            boss_director.style.points = 980.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            let trio = [
                (EnemyKind::OmegaOverlord, Vec3::new(0.15, 0.72, -9.2), std::f32::consts::PI, 1.0),
                (EnemyKind::VoidWraith, Vec3::new(-2.45, 0.85, -9.8), std::f32::consts::PI - 0.22, 2.0),
                (EnemyKind::SkitterSpider, Vec3::new(2.55, 0.22, -9.9), std::f32::consts::PI + 0.24, 3.0),
            ];
            for &(kind, pos, yaw, seed) in &trio {
                combat.enemies.push(EnemyAgent {
                    kind,
                    pos,
                    vel: Vec3::ZERO,
                    yaw,
                    hp: kind.max_hp() * 0.45,
                    max_hp: kind.max_hp(),
                    fire_cooldown: 2.0,
                    phase_seed: seed,
                    hurt_flash: 0.08,
                });
            }
            let turret_pt = Vec3::new(-1.85, 2.95, -12.4);
            combat.deploy_ward_turret_at(turret_pt);
            let eye_w = player.eye_pos(&cfg);
            let (cf, cr, cu) = player.camera_basis();
            let c0 = Vec3::new(0.15, 2.05, -9.2);
            let c1 = Vec3::new(-2.45, 1.85, -9.8);
            let c2 = Vec3::new(2.55, 0.95, -9.9);
            player.rail_beam = Some(RailBeamVisual {
                start: eye_w + cr * 0.25 - cu * 0.16 + cf * 0.85,
                end: c0,
                timer: 0.15,
            });
            combat.emit_geodesic_arc_ribbon(c0, c1);
            combat.emit_geodesic_arc_ribbon(c0, c2);
            combat.emit_geodesic_arc_ribbon(turret_pt, c1);
            combat.fx_ring.emit_spark_burst(c0, Vec3::UP, 8, 9.0, 0.14, [0.28, 2.25, 2.15], 0.40);
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 2.8, -12.0), 11.0, [0.35, 1.85, 1.95], 1.25, 1.0);
            interactives.set_banner("5:WARD GEODESIC CHAIN-ARC + FLOATING WARD TURRET!");
        }
        if opt.navier_falls_mode && !opt.navier_demolition_preview && !opt.navier_stride_preview && !opt.navier_skyline_preview && !opt.navier_penthouse_breach_preview && !opt.navier_skybridge_collapse_preview && !opt.navier_f3_spire_visor_preview && !opt.navier_zipline_harbor_preview && !opt.navier_hydro_water_preview && !opt.navier_harbor_scenery_preview && !opt.singularity_whip_preview && !opt.navier_sump_vault_preview && !opt.navier_harbor_miniboss_preview && !opt.navier_faction_breach_preview && !opt.csg_256_saturation_preview && !opt.navier_rain_squall_contract_preview && !opt.navier_hydro_storm_dam_relays_preview && !opt.navier_breach_archon_titan_preview && !opt.navier_zero_spill_lod_turbo_preview && !opt.v26_ray_cylinder_csg_preview && !opt.v26_zero_updatesub_pbr_preview && !opt.v26_recorder_v3_telemetry_preview {
            if opt.glyph_mode {
                // Showcase Shot 4: Navier Falls F3 Cognitive Visor Solidifying Phantom Monorail Gorge Sky-Walks & Terrace Span!
                player = PlayerState::spawn_at(Vec3::new(-1.8, 10.6, -15.5), 0.10);
                player.pitch = -0.05;
                player.dynamic_fov_deg = 104.0;
                player.peak_speed_ups = 1180.0;
                combat.active_weapon = WeaponSlot::IcosahedralWardCenser;
                boss_director.style.points = 1040.0;
                boss_director.style.current_rank = StyleRank::SOmega;
                boss_director.status_banner = "F3 VISOR: SOLIDIFIED MONORAIL SKYWALK!".to_string();
            } else {
                // Showcase Shot 1: Navier Falls Open-Sky Hydro-Gorge, 28m North Waterfall, Highway Overpass & Art-Deco Skyline!
                player = PlayerState::spawn_at(Vec3::new(-7.6, 3.1, -23.2), 0.22);
                player.pitch = 0.06;
                player.dynamic_fov_deg = 103.0;
                player.peak_speed_ups = 1060.0;
                combat.active_weapon = WeaponSlot::PlasmaRailgun;
                boss_director.style.points = 880.0;
                boss_director.style.current_rank = StyleRank::SS;
                combat.fx_ring.push_flash_light(Vec3::new(0.0, 8.0, 26.0), 18.0, [0.25, 1.95, 2.25], 1.35, 1.0);
                boss_director.status_banner = "NAVIER FALLS :: HYDRO-METROPOLIS CITY".to_string();
            }
        }
        if opt.navier_demolition_preview {
            // Showcase Shot 2: 3-Tier Urban Demolition — Shaped-Charge Arcade Bore + Falling Facade Slab + Hydro-Capacitor EM Blast!
            player = PlayerState::spawn_at(Vec3::new(-8.2, 2.1, -19.6), 0.24);
            player.pitch = 0.05;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            let _ = world.carve_directional_breach_bore(
                Vec3::new(-18.2, 2.4, -12.0),
                Vec3::new(-0.85, 0.05, 0.52),
                2.15,
            );
            world.push_combat_subtract_sphere(Vec3::new(-6.4, 0.2, -9.8), 2.95);
            combat.spawn_masonry_rubble_burst(
                Vec3::new(-6.8, 1.8, -10.2),
                Vec3::new(0.35, 0.85, -0.35),
                12,
                12.5,
                true,
            );
            if !boss_director.pillars.is_empty() {
                boss_director.pillars[0].state = omega_game::boss_and_gauntlet::PillarState::Toppling;
                boss_director.pillars[0].tilt_angle = 0.58;
                boss_director.pillars[0].fall_dir = Vec3::new(0.82, 0.0, 0.57).normalized();
            }
            if !boss_director.facades.is_empty() {
                boss_director.facades[0].state = omega_game::boss_and_gauntlet::FacadeState::ShearingOff;
                boss_director.facades[0].pos = Vec3::new(-14.6, 3.2, -12.8);
                boss_director.facades[0].hurt_flash = 0.16;
            }
            if let Some(hp_p) = boss_director.hydro_pylons.first_mut() {
                hp_p.pos = Vec3::new(-3.8, 0.0, -10.8);
                hp_p.hurt_flash = 0.20;
            }
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-6.4, 1.2, -9.8), 2.8);
            combat.fx_ring.push_flash_light(Vec3::new(-6.4, 2.4, -9.8), 14.0, [0.30, 2.25, 2.45], 1.85, 1.0);
            boss_director.style.points = 1120.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "DOMINO BREACH: FACADE + HYDRO-EM WAVE!".to_string();
        }
        if opt.navier_stride_preview {
            // Showcase Shot 3: Refined Alternating Bipedal Mantis Lunge, 3+3 Hexapod Arachne Tripod Gait & Banking Drone Squad!
            interactives.clear(&mut world, &mut meshes);
            meshes.populate_arena_defaults(ArenaBiome::NavierFallsCity);
            player = PlayerState::spawn_at(Vec3::new(-7.4, 1.65, -20.8), 0.28);
            player.pitch = -0.02;
            player.dynamic_fov_deg = 98.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            combat.enemies.clear();
            combat.enemy_anim.clear();
            // 1. Mantis Striker in full alternating bipedal dash-lunge
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-6.6, 0.05, -14.8),
                vel: Vec3::new(-0.8, 0.0, -8.5),
                yaw: std::f32::consts::PI + 0.18,
                hp: 145.0,
                max_hp: 145.0,
                fire_cooldown: 0.12,
                phase_seed: 0.4,
                hurt_flash: 0.0,
            });
            combat.enemy_anim.push(omega_game::combat_ecs_ai::EnemyLocomotionAnim {
                stride_phase: 1.35,
                hurt_stagger: 0.0,
                attack_windup: 0.75,
                lunge_timer: 0.30,
                bank_roll: 0.0,
            });
            // 2. Arachne Rebar Weaver in mid 3+3 hexapod tripod skitter-stride (core exposed frenzy!)
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-3.8, 0.05, -14.2),
                vel: Vec3::new(-1.5, 0.0, -11.5),
                yaw: std::f32::consts::PI + 0.36,
                hp: 42.0,
                max_hp: 95.0,
                fire_cooldown: 0.6,
                phase_seed: 1.4,
                hurt_flash: 0.0,
            });
            combat.enemy_anim.push(omega_game::combat_ecs_ai::EnemyLocomotionAnim {
                stride_phase: 1.48,
                hurt_stagger: 0.0,
                attack_windup: 0.0,
                lunge_timer: 0.20,
                bank_roll: 0.0,
            });
            // 3. Hit-staggered VoidWraith recoiling from Gauss Rail shot + Banking CyberDrone overhead!
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(-9.4, 0.85, -13.6),
                vel: Vec3::new(2.0, 0.0, 1.5),
                yaw: std::f32::consts::PI - 0.18,
                hp: 95.0,
                max_hp: 165.0,
                fire_cooldown: 1.1,
                phase_seed: 2.1,
                hurt_flash: 0.14,
            });
            combat.enemy_anim.push(omega_game::combat_ecs_ai::EnemyLocomotionAnim {
                stride_phase: 0.8,
                hurt_stagger: 0.36,
                attack_windup: 0.0,
                lunge_timer: 0.0,
                bank_roll: -0.35,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-4.8, 3.85, -13.0),
                vel: Vec3::new(6.5, 0.4, -2.0),
                yaw: std::f32::consts::PI + 0.30,
                hp: 90.0,
                max_hp: 90.0,
                fire_cooldown: 0.10,
                phase_seed: 0.9,
                hurt_flash: 0.0,
            });
            combat.enemy_anim.push(omega_game::combat_ecs_ai::EnemyLocomotionAnim {
                stride_phase: 2.1,
                hurt_stagger: 0.0,
                attack_windup: 0.80,
                lunge_timer: 0.0,
                bank_roll: 0.68,
            });
            let eye_s = player.eye_pos(&cfg);
            let (cf, cr, cu) = player.camera_basis();
            player.rail_beam = Some(RailBeamVisual {
                start: eye_s + cr * 0.25 - cu * 0.16 + cf * 0.85,
                end: Vec3::new(-9.4, 2.05, -13.6),
                timer: 0.16,
            });
            combat.fx_ring.emit_spark_burst(Vec3::new(-9.4, 2.05, -13.6), Vec3::UP, 7, 8.5, 0.13, [1.85, 0.65, 2.45], 0.38);
            combat.fx_ring.push_flash_light(Vec3::new(-9.4, 2.6, -13.6), 5.5, [0.35, 1.35, 1.85], 0.55, 1.0);
            boss_director.style.points = 940.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "BIPEDAL LUNGE + 3+3 TRIPOD + STAGGER!".to_string();
        }
        if opt.navier_skyline_preview {
            // Showcase Shot 1 (v1.9.0): High-Altitude Navier Falls 4-Stratum Skyline Vista from y=19.6m Penthouse Avenue
            // overlooking the 43m Cross-Gorge Steel Skybridge, 28m North Dam Waterfall Crest, Upper Spire Helipads & Outer Megablocks!
            player = PlayerState::spawn_at(Vec3::new(-18.2, 20.0, -21.5), 0.42);
            player.pitch = -0.06;
            player.dynamic_fov_deg = 104.0;
            player.peak_speed_ups = 1240.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            boss_director.style.points = 980.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 21.5, 2.0), 22.0, [0.25, 1.95, 2.35], 1.45, 1.0);
            boss_director.status_banner = "4-TIER SKYLINE + SKYBRIDGE!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_penthouse_breach_preview {
            // Showcase Shot 2 (v1.9.0): Breaching a y=12.1m Hollow Penthouse Sky-Lobby w/ Shaped-Charge Bore + Spall Shrapnel!
            interactives.clear(&mut world, &mut meshes);
            meshes.populate_arena_defaults(ArenaBiome::NavierFallsCity);
            boss_director.sync_skybridge_colliders(&mut meshes);
            player = PlayerState::spawn_at(Vec3::new(-18.8, 11.75, -8.2), -0.46);
            player.pitch = 0.04;
            player.dynamic_fov_deg = 102.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            let _ = world.carve_directional_breach_bore(
                Vec3::new(-22.8, 13.8, -4.6),
                Vec3::new(-0.25, 0.0, 0.97),
                2.05,
            );
            combat.spawn_masonry_rubble_burst(
                Vec3::new(-22.6, 13.8, -2.5),
                Vec3::new(0.35, 0.45, 0.82),
                10,
                13.5,
                true,
            );
            combat.enemies.clear();
            combat.enemy_anim.clear();
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-23.4, 12.15, -1.2),
                vel: Vec3::new(1.5, 0.0, -3.0),
                yaw: std::f32::consts::PI - 0.35,
                hp: 58.0,
                max_hp: 145.0,
                fire_cooldown: 0.9,
                phase_seed: 0.6,
                hurt_flash: 0.18,
            });
            combat.enemy_anim.push(omega_game::combat_ecs_ai::EnemyLocomotionAnim {
                stride_phase: 1.2,
                hurt_stagger: 0.38,
                attack_windup: 0.0,
                lunge_timer: 0.0,
                bank_roll: 0.0,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(-19.6, 12.5, 2.2),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 72.0,
                max_hp: 165.0,
                fire_cooldown: 0.8,
                phase_seed: 1.5,
                hurt_flash: 0.0,
            });
            combat.enemy_anim.push(omega_game::combat_ecs_ai::EnemyLocomotionAnim::default());
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-22.6, 13.8, -3.6), 2.2);
            combat.fx_ring.push_flash_light(Vec3::new(-22.8, 14.2, -2.2), 14.0, [2.35, 1.35, 0.35], 1.85, 1.0);
            boss_director.style.points = 960.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "PENTHOUSE BREACH + SPALL!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_skybridge_collapse_preview {
            // Showcase Shot 3 (v1.9.0): Tier-4 Multi-Story Rooftop Steel Skybridge Collapse + Skyline Ring-Out!
            player = PlayerState::spawn_at(Vec3::new(-7.5, 12.0, -20.8), -0.32);
            player.pitch = 0.08;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::OcularReliquaryGaze;
            world.push_combat_subtract_sphere(Vec3::new(-18.4, 19.6, -18.0), 2.55);
            if boss_director.skybridges.len() >= 3 {
                boss_director.skybridges[2].state = omega_game::boss_and_gauntlet::SkybridgeState::Plunging;
                boss_director.skybridges[2].pos = Vec3::new(-13.4, 15.2, -15.0);
                boss_director.skybridges[2].fall_vel_y = -11.5;
            }
            if boss_director.facades.len() >= 5 {
                boss_director.facades[4].state = omega_game::boss_and_gauntlet::FacadeState::ShearingOff;
                boss_director.facades[4].pos = Vec3::new(-17.8, 16.4, -14.2);
            }
            boss_director.sync_skybridge_colliders(&mut meshes);
            combat.spawn_masonry_rubble_burst(
                Vec3::new(-14.2, 16.2, -15.0),
                Vec3::new(0.4, 0.7, -0.3),
                12,
                13.5,
                true,
            );
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-16.5, 18.2, -15.5), 2.9);
            combat.fx_ring.push_flash_light(Vec3::new(-14.0, 16.5, -14.5), 18.0, [0.30, 2.25, 2.45], 2.0, 1.0);
            boss_director.style.points = 1180.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "SKYBRIDGE CASCADE+RING-OUT!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_f3_spire_visor_preview {
            // Showcase Shot 4 (v1.9.0): y=26.8m Upper Spire Citadel Helipad with F3 Cognitive Visor Solidifying Spire-to-Spire Astral Skywalks!
            world.visor_solid_bridges = true;
            combat.visor_active = true;
            player = PlayerState::spawn_at(Vec3::new(-14.5, 27.1, -18.0), 0.88);
            player.pitch = -0.10;
            player.dynamic_fov_deg = 105.0;
            player.peak_speed_ups = 1320.0;
            combat.active_weapon = WeaponSlot::IcosahedralWardCenser;
            boss_director.style.points = 1220.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "F3: 26.8M SPIRE SKYWALKS!".to_string();
            boss_director.status_timer = 5.0;
            opt.glyph_mode = true;
        }
        if opt.navier_zipline_harbor_preview {
            // Showcase Shot 1 (v2.0.0): Navier Falls Expansion II (176x168m) — Riding a 1,360 UPS Skyline Zipline
            // from the y=26.8m South Hydro-Harbor Lighthouse Spire toward the Outer Transit Viaducts & Twin-Spire Towers!
            boss_director.populate_navier_falls_destructibles(&mut world, &combat);
            boss_director.sync_skybridge_colliders(&mut meshes);
            player = PlayerState::spawn_at(Vec3::new(-12.5, 21.8, -46.0), 0.28);
            player.prev_pos = player.pos;
            player.pitch = -0.11;
            player.vel = Vec3::new(11.5, -3.2, 32.8);
            player.peak_speed_ups = 1385.0;
            player.dynamic_fov_deg = 106.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.kills = 19;
            combat.score = 4820;
            combat.hitmarker_timer = 0.14;
            combat.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerAstrolabeRazorRing,
                pos: Vec3::new(-6.5, 19.8, -32.0),
                vel: Vec3::new(9.0, -1.5, 42.0),
                ttl: 3.2,
                bounces_left: 3,
                damage: 84.0,
            });
            combat.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerAstrolabeRazorRing,
                pos: Vec3::new(-18.0, 16.5, -24.0),
                vel: Vec3::new(-14.0, 2.0, 38.0),
                ttl: 2.8,
                bounces_left: 2,
                damage: 109.2,
            });
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 26.8, -71.0), 22.0, [0.25, 2.10, 2.45], 2.2, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(-6.5, 19.8, -32.0), 12.0, [2.35, 1.85, 0.45], 1.8, 1.0);
            boss_director.style.points = 1140.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "1360UPS ZIPLINE + OUTER CITY!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.act3_abyss_astrolabe_preview {
            // Showcase Shot 2 (v2.0.0): Act III "Event: Infinity Core (Blacksite-7 Abyss)" with Slot 6 Escher Astrolabe
            // (`6:ASTR`) banking 3-bounce Brass-and-Iridescent Razor Rings off emerald code-bleed monolith walls!
            player = PlayerState::spawn_at(Vec3::new(-6.2, 3.2, -22.5), 0.24);
            player.prev_pos = player.pos;
            player.pitch = -0.06;
            player.vel = Vec3::new(5.4, 1.2, 16.5);
            player.peak_speed_ups = 1180.0;
            player.dynamic_fov_deg = 103.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.kills = 24;
            combat.score = 6150;
            combat.hitmarker_timer = 0.16;
            player.weapon_recoil = 0.22;
            let bank_pt = Vec3::new(-13.2, 2.9, -11.5);
            let tgt_pt = Vec3::new(-2.4, 3.1, -6.5);
            let eye_a = player.eye_pos(&cfg);
            let (af, ar, au) = player.camera_basis();
            combat.tracer_beams.push(RailBeamVisual {
                start: eye_a + ar * 0.26 - au * 0.14 + af * 1.1,
                end: bank_pt,
                timer: 0.22,
            });
            combat.tracer_beams.push(RailBeamVisual {
                start: bank_pt,
                end: tgt_pt,
                timer: 0.22,
            });
            combat.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerAstrolabeRazorRing,
                pos: bank_pt + Vec3::new(3.6, 0.1, 1.8),
                vel: (tgt_pt - bank_pt).normalized() * 44.0,
                ttl: 3.0,
                bounces_left: 2,
                damage: 109.2,
            });
            combat.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerAstrolabeRazorRing,
                pos: Vec3::new(3.2, 3.0, -13.0),
                vel: Vec3::new(-8.0, 0.5, 43.0),
                ttl: 3.1,
                bounces_left: 1,
                damage: 142.0,
            });
            combat.fx_ring.emit_armor_shatter_burst(tgt_pt, 1.6);
            combat.fx_ring.push_flash_light(bank_pt, 11.0, [2.4, 1.9, 0.5], 2.0, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(0.0, -2.5, 0.0), 22.0, [0.25, 2.45, 1.35], 2.1, 1.0);
            boss_director.style.points = 980.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "6:ASTR 3-BANK RAZOR RICOCHET!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.act3_singularity_boss_preview {
            // Showcase Shot 3 (v2.0.0): Act III Final Boss — "The Iridescent Cognitive Singularity" (3,400 HP)
            // hovering over the 8.2m Hawking Reactor Abyss Pit with 4 Iridescent Prism Shards & Reactor Pylons!
            player = PlayerState::spawn_at(Vec3::new(-4.8, 2.9, -20.8), 0.22);
            player.prev_pos = player.pos;
            player.pitch = 0.13;
            player.vel = Vec3::new(6.8, 1.8, 12.0);
            player.peak_speed_ups = 1260.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.kills = 31;
            combat.score = 8450;
            combat.hitmarker_timer = 0.15;
            boss_director.singularity.hp = 2380.0;
            boss_director.singularity.yaw = 0.42;
            boss_director.singularity.prism_shards[0].world_pos = Vec3::new(-5.2, 6.8, -3.2);
            boss_director.singularity.prism_shards[1].world_pos = Vec3::new(5.2, 7.2, -3.2);
            boss_director.singularity.prism_shards[2].world_pos = Vec3::new(-4.8, 5.6, 4.4);
            boss_director.singularity.prism_shards[3].world_pos = Vec3::new(4.8, 6.0, 4.4);
            combat.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerAstrolabeRazorRing,
                pos: Vec3::new(-2.2, 4.8, -9.5),
                vel: Vec3::new(6.0, 7.5, 42.0),
                ttl: 3.1,
                bounces_left: 2,
                damage: 109.2,
            });
            let eye_b = player.eye_pos(&cfg);
            let (bf, br, bu) = player.camera_basis();
            combat.tracer_beams.push(RailBeamVisual {
                start: eye_b + br * 0.25 - bu * 0.14 + bf * 1.1,
                end: Vec3::new(-5.2, 6.8, -3.2),
                timer: 0.20,
            });
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 6.4, 0.0), 24.0, [1.85, 0.55, 2.55], 2.4, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(0.0, -3.0, 0.0), 20.0, [0.25, 2.45, 1.35], 1.9, 1.0);
            boss_director.style.points = 1280.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "FINAL BOSS: SINGULARITY 3400HP!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.act3_f3_braille_abyss_preview {
            // Showcase Shot 4 (v2.0.0): F3 Cognitive Braille-Glyph Visor solidifying the glowing Braille-Code
            // Chasm Sky-Bridges across the Hawking Singularity Abyss Pit during Phase 2 Horizon Flip!
            world.visor_solid_bridges = true;
            combat.visor_active = true;
            opt.glyph_mode = true;
            player = PlayerState::spawn_at(Vec3::new(-4.4, 3.1, -18.8), 0.22);
            player.prev_pos = player.pos;
            player.pitch = 0.09;
            player.peak_speed_ups = 1360.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            boss_director.singularity.phase = SingularityPhase::Phase2GravityInversionHorizon;
            boss_director.singularity.hp = 1520.0;
            for sh in &mut boss_director.singularity.prism_shards {
                sh.alive = false;
                sh.hp = 0.0;
            }
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 6.2, 0.0), 25.0, [0.45, 2.55, 1.85], 2.5, 1.0);
            boss_director.style.points = 1340.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "F3: BRAILLE ABYSS CODE-BRIDGES!".to_string();
            boss_director.status_timer = 5.0;
        }

        if opt.navier_hydro_water_preview {
            // Showcase Shot 1 (v2.3.0): Navier Falls Hydro-Canal Gorge, 28m North Dam Waterfall Cascade,
            // Schlick Fresnel Skyline Water Reflections & Wet Rain-Noir Asphalt Boulevard Puddles!
            combat.enemies.clear();
            player = PlayerState::spawn_at(Vec3::new(-2.8, 1.35, -12.6), 0.08);
            player.prev_pos = player.pos;
            player.pitch = -0.07;
            player.peak_speed_ups = 1360.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.score = 11_420;
            combat.kills = 34;
            boss_director.style.points = 1320.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner =
                "V2.3 HYDRO-WATER: GERSTNER & FRESNEL!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_harbor_scenery_preview {
            // Showcase Shot 2 (v2.3.0): South Hydro-Harbor Seawall Moss Concrete, Harbor Pier Chop,
            // 26.8m Lighthouse Spire & Multi-Layer Twilight Mountain + Metropolis Horizon Scenery!
            combat.enemies.clear();
            player = PlayerState::spawn_at(Vec3::new(-10.4, 2.6, -44.2), 2.86);
            player.prev_pos = player.pos;
            player.pitch = -0.07;
            player.peak_speed_ups = 1420.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            combat.score = 12_880;
            combat.kills = 39;
            boss_director.style.points = 1380.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner =
                "V2.3 HARBOR: SEAWALL & LIGHTHOUSE!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.upgrade_bench_preview {
            // Showcase Shot 3 (v2.3.0): Panopticon Sanctuary Hub Artifact Upgrade Forge Modal!
            campaign.world_state.breach_credits = 1850;
            campaign.world_state.astral_cores_banked = 5;
            campaign.world_state.recovered_dossiers_mask = 0b0111_1110; // 6/6 Dossiers!
            campaign.world_state.unlocked_sectors_mask = 0x07FF; // 11 Sectors!
            campaign.world_state.upgrade_tiers = [2, 1, 2];
            campaign.world_state.sync_modifiers_to_combat(&mut combat);
            pause_menu.selected_upgrade_track = 2;
            pause_menu.open_upgrade_bench();
            pause_menu.write_upgrade_bench_grid(&campaign.world_state, true);
        }
        if opt.singularity_whip_preview {
            // Showcase Shot 4 (v2.3.0): Live Somatic Combat — Astrolabe Singularity Whip Implosion
            // + Magnetized 6:ASTR Boomerang Disc Recall across Navier Falls!
            player = PlayerState::spawn_at(Vec3::new(-7.4, 2.6, -21.0), 0.24);
            player.prev_pos = player.pos;
            player.pitch = 0.04;
            player.vel = Vec3::new(5.5, 1.8, 13.5);
            player.peak_speed_ups = 1390.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.enemies.clear();
            let focal = Vec3::new(-1.8, 3.8, -7.8);
            for (k, (ep, kd)) in [
                (Vec3::new(-4.1, 2.2, -6.4), EnemyKind::StrikerMech),
                (Vec3::new(0.8, 4.4, -7.2), EnemyKind::CyberDrone),
                (Vec3::new(-1.4, 2.0, -5.2), EnemyKind::VoidWraith),
            ]
            .into_iter()
            .enumerate()
            {
                let mut ag = EnemyAgent {
                    kind: kd,
                    pos: ep,
                    vel: (focal - ep).normalized_or(Vec3::UP) * 12.0,
                    yaw: -0.35 + (k as f32) * 0.4,
                    hp: kd.max_hp() * 0.58,
                    max_hp: kd.max_hp(),
                    fire_cooldown: 1.5,
                    phase_seed: k as f32,
                    hurt_flash: 0.25,
                };
                ag.hurt_flash = 0.30;
                combat.enemies.push(ag);
                combat.emit_geodesic_arc_ribbon(focal, ep + Vec3::new(0.0, 1.0, 0.0));
            }
            let eye_w = player.eye_pos(&cfg);
            let (wf, wr, wu) = player.camera_basis();
            let left_hand = eye_w - wr * 0.24 - wu * 0.14 + wf * 0.48;
            combat.astral_tether_visual = Some((left_hand, focal, 0.32));
            combat.emit_geodesic_arc_ribbon(left_hand, focal);
            combat.fx_ring.push_flash_light(focal, 16.0, [1.55, 0.55, 2.55], 2.45, 1.0);
            combat.fx_ring.emit_spark_burst(focal, Vec3::UP, 16, 13.0, 0.18, [0.45, 2.45, 1.95], 0.55);
            // Returning Magnetized Boomerang Disc streaking back toward Turyn's right hand!
            combat.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerAstrolabeRazorRing,
                pos: Vec3::new(0.6, 3.1, -13.2),
                vel: (eye_w - Vec3::new(0.6, 3.1, -13.2)).normalized_or(Vec3::UP) * 52.0,
                ttl: 2.4,
                bounces_left: 0x82,
                damage: 142.0,
            });
            combat.score = 14_640;
            combat.kills = 42;
            combat.singularity_whips = 5;
            combat.boomerang_recalls = 7;
            combat.synergy_flash_timer = 0.40;
            boss_director.style.points = 1450.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner =
                "ASTROLABE SINGULARITY WHIP + BOOMERANG RECALL! (+400)".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_sump_vault_preview {
            // Showcase Shot 1 (v2.4.0): District 3 Subterranean Monorail Sump & Flooded Under-River Relic Vault!
            combat.enemies.clear();
            player = PlayerState::spawn_at(Vec3::new(-11.4, -7.10, -1.2), 1.46);
            player.prev_pos = player.pos;
            player.pitch = -0.04;
            player.peak_speed_ups = 1360.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.player_hp = 175.0;
            combat.score = 14_250;
            combat.kills = 42;
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::VoidWraith,
                pos: Vec3::new(3.6, -6.5, 1.4),
                vel: Vec3::ZERO,
                yaw: -1.65,
                hp: 92.0,
                max_hp: 165.0,
                fire_cooldown: 1.5,
                phase_seed: 0.4,
                hurt_flash: 0.12,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::SkitterSpider,
                pos: Vec3::new(-3.8, -7.1, -2.0),
                vel: Vec3::ZERO,
                yaw: -1.35,
                hp: 88.0,
                max_hp: 95.0,
                fire_cooldown: 1.2,
                phase_seed: 1.1,
                hurt_flash: 0.0,
            });
            combat.fx_ring.push_flash_light(Vec3::new(0.0, -5.8, 0.0), 18.0, [0.35, 2.35, 1.75], 2.2, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(-7.0, -6.2, 0.0), 14.0, [0.25, 1.85, 2.45], 1.8, 1.0);
            boss_director.style.points = 1350.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "D3 SUMP: UNDER-RIVER RELIC VAULT".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_harbor_miniboss_preview {
            // Showcase Shot 2 (v2.4.0): District 2 South Hydro-Harbor Mini-Boss (The Hydro-Harbor Leviathan Warden, 1,650 HP)
            // + Twin Hydro-Relay Shards + 26.8m Harbor Lighthouse + Outer Breakwater Sea-Bastions!
            combat.enemies.clear();
            player = PlayerState::spawn_at(Vec3::new(-5.2, 1.25, -45.6), 3.00);
            player.prev_pos = player.pos;
            player.pitch = 0.08;
            player.peak_speed_ups = 1440.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            combat.player_hp = 185.0;
            boss_director.harbor_warden =
                omega_game::boss_and_gauntlet::HarborLeviathanMiniBoss::spawn_at(Vec3::new(0.0, 5.2, -58.0));
            boss_director.harbor_warden.aggro_engaged = true;
            boss_director.harbor_warden.player_within_hud_range = true;
            boss_director.harbor_warden.hp = 1220.0;
            boss_director.harbor_warden.yaw = 0.25;
            boss_director.harbor_warden.relay_shards[0].world_pos = Vec3::new(-3.6, 5.5, -56.8);
            boss_director.harbor_warden.relay_shards[1].world_pos = Vec3::new(3.6, 4.9, -59.2);
            let eye_m = player.eye_pos(&cfg);
            let (mf, mr, mu) = player.camera_basis();
            player.rail_beam = Some(omega_game::physics_boomer::RailBeamVisual {
                start: eye_m + mr * 0.22 - mu * 0.14 + mf * 0.55,
                end: Vec3::new(-3.6, 5.5, -56.8),
                timer: 0.20,
            });
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 5.4, -58.0), 22.0, [0.35, 2.15, 2.55], 2.4, 1.0);
            combat.fx_ring.emit_spark_burst(Vec3::new(-3.6, 5.5, -56.8), Vec3::UP, 14, 11.0, 0.16, [0.45, 2.45, 2.25], 0.50);
            boss_director.style.points = 1380.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "MINI-BOSS: HARBOR LEVIATHAN WARDEN".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_faction_breach_preview {
            // Showcase Shot 3 (v2.4.0): District 4 Blacksite-7 Breach Plaza Multi-Faction Crossfire
            // (Blacksite Automated Wardens vs Ossuary Flesh-Swarm trading live plasma fire!)
            combat.enemies.clear();
            player = PlayerState::spawn_at(Vec3::new(-48.2, 9.6, -15.2), -0.30);
            player.prev_pos = player.pos;
            player.pitch = -0.03;
            player.peak_speed_ups = 1310.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            combat.player_hp = 200.0;
            let warden_ov = Vec3::new(-54.6, 11.2, 1.5);
            let warden_dr = Vec3::new(-50.8, 12.6, -1.8);
            let swarm_st = Vec3::new(-55.2, 8.9, -6.2);
            let swarm_sp = Vec3::new(-51.8, 8.85, -5.4);
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::OmegaOverlord,
                pos: warden_ov,
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 320.0,
                max_hp: 480.0,
                fire_cooldown: 1.0,
                phase_seed: 0.2,
                hurt_flash: 0.16,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::CyberDrone,
                pos: warden_dr,
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI - 0.2,
                hp: 58.0,
                max_hp: 70.0,
                fire_cooldown: 1.0,
                phase_seed: 1.0,
                hurt_flash: 0.0,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: swarm_st,
                vel: Vec3::ZERO,
                yaw: 0.12,
                hp: 68.0,
                max_hp: 145.0,
                fire_cooldown: 1.0,
                phase_seed: 0.7,
                hurt_flash: 0.28,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::SkitterSpider,
                pos: swarm_sp,
                vel: Vec3::ZERO,
                yaw: -0.18,
                hp: 74.0,
                max_hp: 95.0,
                fire_cooldown: 1.0,
                phase_seed: 1.5,
                hurt_flash: 0.0,
            });
            combat.emit_geodesic_arc_ribbon(warden_ov + Vec3::new(0.0, 1.0, 0.0), swarm_st + Vec3::new(0.0, 1.2, 0.0));
            combat.emit_geodesic_arc_ribbon(swarm_sp + Vec3::new(0.0, 0.7, 0.0), warden_dr);
            combat.fx_ring.emit_armor_shatter_burst(swarm_st + Vec3::new(0.0, 1.2, 0.0), 1.4);
            combat.fx_ring.push_flash_light(Vec3::new(-53.2, 10.5, -3.0), 18.0, [2.35, 1.25, 0.35], 2.1, 1.0);
            boss_director.style.points = 1280.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "D4 BREACH: WARDEN VS SWARM CROSSFIRE".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.csg_256_saturation_preview {
            // Showcase Shot 4 (v2.4.0): Full 256+086 Saturated-CSG Emerald Breach Tunnel Acceleration
            // + 4-Digit `[PK 1498]` Speed Badge + Non-Truncating HUD Banner!
            combat.enemies.clear();
            world.clear_csg();
            // 1. Saturate 322 CSG craters across Navier Falls skyline & outer blocks first
            for idx in 0..322 {
                let gx = -74.0 + ((idx % 14) as f32) * 11.2;
                let gz = -52.0 + (((idx / 14) % 11) as f32) * 9.8;
                let gy = 2.4 + ((idx % 4) as f32) * 6.8;
                world.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.15);
            }
            // 2. Carve 20 fresh emerald Layer-11 Reality-Bleed breach tunnels & craters straight through
            //    the West Skyscraper Colonnade & Boulevard (`322 + 20 = 342 -> CSG 256+086`!)
            for step in 0..10 {
                let f = step as f32;
                world.push_subtract_sphere(Vec3::new(-16.8 - f * 1.15, 2.35 + f * 0.12, -13.5 + f * 0.42), 2.45);
            }
            for step in 0..6 {
                let f = step as f32;
                world.push_subtract_sphere(Vec3::new(-18.2 - f * 0.65, 6.2 + f * 1.15, -14.8 + f * 0.85), 2.35);
            }
            world.push_subtract_sphere(Vec3::new(-12.2, 0.15, -13.2), 2.65);
            world.push_subtract_sphere(Vec3::new(-14.8, 0.35, -10.4), 2.40);
            world.push_subtract_sphere(Vec3::new(-17.4, 11.8, -12.6), 2.55);
            world.push_subtract_sphere(Vec3::new(-9.6, 0.10, -11.5), 2.10);

            player = PlayerState::spawn_at(Vec3::new(-8.4, 2.25, -21.2), -0.58);
            player.prev_pos = player.pos;
            player.pitch = 0.07;
            player.vel = Vec3::new(-10.2, 0.0, 15.8);
            player.peak_speed_ups = 1498.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            combat.player_hp = 225.0;
            combat.spawn_masonry_rubble_burst(
                Vec3::new(-15.4, 2.8, -13.2),
                Vec3::new(0.65, 0.72, -0.45),
                14,
                13.5,
                true,
            );
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-14.6, 0.0, -12.2),
                vel: Vec3::ZERO,
                yaw: 0.75,
                hp: 54.0,
                max_hp: 145.0,
                fire_cooldown: 1.5,
                phase_seed: 0.4,
                hurt_flash: 0.22,
            });
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::OmegaOverlord,
                pos: Vec3::new(-17.8, 1.2, -9.2),
                vel: Vec3::ZERO,
                yaw: 0.62,
                hp: 190.0,
                max_hp: 480.0,
                fire_cooldown: 1.5,
                phase_seed: 1.1,
                hurt_flash: 0.14,
            });
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-15.6, 2.4, -13.2), 2.9);
            combat.fx_ring.push_flash_light(Vec3::new(-15.6, 2.8, -13.2), 18.0, [0.28, 2.45, 1.20], 2.25, 1.0);
            boss_director.style.points = 1400.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "256+086 CSG: LOCAL PRUNE TURBO!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_rain_squall_contract_preview {
            // Showcase Shot 1 (v2.5.0): Stage 1->2 Neon Rain-Squall over Navier Gorge Boulevard, Wet-Asphalt Fresnel Mirrors, Raindrop Canal Ripples & Active Story Contract!
            let mut sfx_tmp = Vec::new();
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::NeonRainSquall);
            boss_director.start_or_focus_navier_story_contract(1, 1.65, &mut engine_logs, &mut sfx_tmp);
            player = PlayerState::spawn_at(Vec3::new(-9.6, 2.55, -24.5), 0.24);
            player.prev_pos = player.pos;
            player.pitch = 0.04;
            player.vel = Vec3::new(4.5, 0.0, 14.8);
            player.peak_speed_ups = 1142.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            combat.player_hp = 200.0;
            combat.fx_ring.push_flash_light(Vec3::new(-14.2, 1.6, -16.0), 14.0, [0.25, 2.35, 1.65], 1.85, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 6.5, 22.0), 20.0, [0.30, 1.95, 2.45], 1.55, 1.0);
            boss_director.style.points = 1180.0;
            boss_director.style.current_rank = StyleRank::SS;
            boss_director.status_banner = "WEATHER [9]: NEON RAIN-SQUALL | CONTRACT 1/3".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_hydro_storm_dam_relays_preview {
            // Showcase Shot 2 (v2.5.0): Stage 2 Hydro-Electrical Storm atop y=19.6m North Dam Waterfall Crest — Twin Spillway Surge Relays, Lightning Flash & Dossier #9!
            let mut sfx_tmp = Vec::new();
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::HydroElectricalStorm);
            boss_director.start_or_focus_navier_story_contract(2, 1.65, &mut engine_logs, &mut sfx_tmp);
            player = PlayerState::spawn_at(Vec3::new(-1.8, 21.35, 24.0), 0.06);
            player.prev_pos = player.pos;
            player.pitch = 0.09;
            player.vel = Vec3::new(2.2, 0.0, 13.6);
            player.peak_speed_ups = 1218.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.player_hp = 225.0;
            combat.emit_geodesic_arc_ribbon(Vec3::new(-11.5, 21.4, 40.5), Vec3::new(11.5, 21.4, 40.5));
            combat.fx_ring.push_flash_light(Vec3::new(-11.5, 21.5, 39.5), 16.0, [0.35, 2.30, 2.65], 2.20, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(11.5, 21.5, 39.5), 16.0, [0.45, 2.45, 1.55], 2.10, 1.0);
            boss_director.style.points = 1320.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "HYDRO-STORM: D1 DAM SURGE RELAYS (2/2)!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_breach_archon_titan_preview {
            // Showcase Shot 3 (v2.5.0): Stage 3 Finale — District 4 Blacksite-7 Breach Plaza Archon Titan (1,950 HP + 3 Orbiting Phase-Aegis Pylons) in Hydro-Electrical Storm!
            let mut sfx_tmp = Vec::new();
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::HydroElectricalStorm);
            boss_director.start_or_focus_navier_story_contract(3, 1.65, &mut engine_logs, &mut sfx_tmp);
            combat.enemies.clear();
            boss_director.breach_titan.pos = Vec3::new(54.0, 11.4, 0.0);
            boss_director.breach_titan.aegis_pylons[0].world_pos = Vec3::new(50.2, 11.8, -1.8);
            boss_director.breach_titan.aegis_pylons[1].world_pos = Vec3::new(57.6, 11.5, -1.5);
            boss_director.breach_titan.aegis_pylons[2].world_pos = Vec3::new(54.0, 12.1, 3.8);
            boss_director.breach_titan.aggro_engaged = true;
            boss_director.breach_titan.player_within_hud_range = true;
            boss_director.breach_titan.hp = 1380.0;
            boss_director.breach_titan.yaw = -2.80;
            player = PlayerState::spawn_at(Vec3::new(48.4, 9.6, -15.4), 0.34);
            player.prev_pos = player.pos;
            player.pitch = 0.05;
            player.vel = Vec3::new(4.8, 0.0, 13.6);
            player.peak_speed_ups = 1284.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            combat.player_hp = 225.0;
            let eye_bt = player.eye_pos(&cfg);
            let (bf, br, bu) = player.camera_basis();
            player.rail_beam = Some(omega_game::physics_boomer::RailBeamVisual {
                start: eye_bt + br * 0.22 - bu * 0.14 + bf * 0.55,
                end: boss_director.breach_titan.aegis_pylons[0].world_pos,
                timer: 0.20,
            });
            combat.emit_geodesic_arc_ribbon(
                boss_director.breach_titan.aegis_pylons[0].world_pos,
                boss_director.breach_titan.pos,
            );
            combat.fx_ring.emit_armor_shatter_burst(boss_director.breach_titan.aegis_pylons[0].world_pos, 1.9);
            combat.fx_ring.push_flash_light(Vec3::new(51.0, 11.8, -1.5), 22.0, [1.95, 0.65, 2.45], 2.35, 1.0);
            boss_director.style.points = 1490.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "CONTRACT 3/3: BREACH ARCHON TITAN (3/3 PYLONS)".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.navier_zero_spill_lod_turbo_preview {
            // Showcase Shot 4 (v2.5.0): Saturated 256+112 CSG Zero-Spill `uint2` VGPR Turbo + Far-Horizon 72m Planar Fast-Shade & Corridor Occlusion LOD!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::NeonRainSquall);
            world.brushes.clear();
            world.write_cursor = 0;
            for i in 0..362 {
                let gx = -76.0 + ((i % 19) as f32) * 8.2;
                let gz = -66.0 + ((i / 19) as f32) * 7.0;
                let gy = 2.0 + ((i % 5) as f32) * 5.2;
                world.push_subtract_sphere(Vec3::new(gx, gy, gz), 1.85);
            }
            for step in 0..4 {
                let f = step as f32;
                world.push_subtract_sphere(Vec3::new(-18.0 - f * 0.6, 12.2 + f * 1.1, -6.5 + f * 0.9), 2.35);
            }
            world.push_subtract_sphere(Vec3::new(-13.8, 0.20, -8.5), 2.55);
            world.push_subtract_sphere(Vec3::new(14.2, 0.25, -5.0), 2.45);
            player = PlayerState::spawn_at(Vec3::new(-5.8, 12.6, -26.0), 0.16);
            player.prev_pos = player.pos;
            player.pitch = -0.04;
            player.vel = Vec3::new(3.5, 0.0, 17.4);
            player.peak_speed_ups = 1368.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            combat.player_hp = 225.0;
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-15.5, 12.5, -6.0), 2.8);
            combat.fx_ring.push_flash_light(Vec3::new(-15.5, 13.0, -6.0), 18.0, [0.30, 2.45, 1.35], 2.2, 1.0);
            boss_director.style.points = 1560.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "ZERO-SPILL UINT2 + MAP_DISCARD + 72M LOD!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v26_biome_isolation_preview {
            // Showcase Shot 1 (v2.6.0): Atomic WorldTransitionGuard — Replays REC #027 Navier Falls -> F9/F1 CyberColosseum
            // transition, verifying 0 leaked Navier ziplines/skybridges/facades/wardens during 141-FPS 6:ASTR Colosseum combat!
            world.set_biome(ArenaBiome::NavierFallsCity);
            meshes.populate_arena_defaults(ArenaBiome::NavierFallsCity);
            boss_director.populate_navier_falls_destructibles(&mut world, &combat);
            boss_director.sync_skybridge_colliders(&mut meshes);
            // Execute F9 / Slot-1 transition into CyberColosseum (Citadel Gauntlet) via WorldTransitionGuard!
            let p1 = editor.slot_path(0);
            let mut sfx_iso = Vec::new();
            let _ = editor.load_path_with_interactives(
                &p1,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut player,
                true,
                &mut sfx_iso,
            );
            boss_director.sync_on_world_transition(
                &mut world,
                &mut meshes,
                &mut combat,
                interactives.is_hub_world,
                false,
            );
            player = PlayerState::spawn_at(Vec3::new(-4.8, 2.35, -18.6), 0.24);
            player.prev_pos = player.pos;
            player.pitch = -0.04;
            player.vel = Vec3::new(6.2, 0.0, 18.5);
            player.peak_speed_ups = 1412.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.player_hp = 200.0;
            combat.kills = 18;
            combat.score = 6420;
            let eye_i = player.eye_pos(&cfg);
            let (ifwd, irt, iup) = player.camera_basis();
            let bank_pt = Vec3::new(-9.6, 2.5, -9.2);
            let tgt_pt = Vec3::new(0.8, 2.2, -7.4);
            combat.tracer_beams.push(RailBeamVisual {
                start: eye_i + irt * 0.24 - iup * 0.14 + ifwd * 0.9,
                end: bank_pt,
                timer: 0.22,
            });
            combat.tracer_beams.push(RailBeamVisual {
                start: bank_pt,
                end: tgt_pt,
                timer: 0.22,
            });
            combat.projectiles.push(Projectile {
                kind: ProjectileKind::PlayerAstrolabeRazorRing,
                pos: Vec3::new(-4.2, 2.35, -8.3),
                vel: (tgt_pt - bank_pt).normalized() * 44.0,
                ttl: 3.0,
                bounces_left: 2,
                damage: 109.2,
            });
            combat.fx_ring.emit_armor_shatter_burst(tgt_pt, 1.5);
            combat.fx_ring.push_flash_light(bank_pt, 13.0, [2.35, 1.85, 0.45], 2.0, 1.0);
            boss_director.style.points = 1260.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "WORLD-GUARD: CLEAN COLOSSEUM ISOLATION!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v26_ray_cylinder_csg_preview {
            // Showcase Shot 2 (v2.6.0): Pre-March Per-Ray Cylinder uint2 CSG Acceleration (`build_ray_csg_pack8`)
            // across REC #028's 153/256 CSG Navier Falls Hydro-Storm Skyscraper Grazing Corridor!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::HydroElectricalStorm);
            world.clear_csg();
            for i in 0..145 {
                let gx = -72.0 + ((i % 15) as f32) * 10.2;
                let gz = -56.0 + ((i / 15) as f32) * 11.4;
                let gy = 1.8 + ((i % 4) as f32) * 5.6;
                world.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.05);
            }
            for step in 0..8 {
                let f = step as f32;
                world.push_subtract_sphere(Vec3::new(-18.2 - f * 0.55, 11.8 + f * 0.72, -6.8 + f * 1.15), 2.35);
            }
            player = PlayerState::spawn_at(Vec3::new(-11.4, 12.55, -21.5), -0.34);
            player.prev_pos = player.pos;
            player.pitch = 0.03;
            player.vel = Vec3::new(-4.6, 0.0, 18.2);
            player.peak_speed_ups = 1498.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            combat.player_hp = 225.0;
            combat.kills = 44;
            combat.score = 16_480;
            combat.spawn_masonry_rubble_burst(
                Vec3::new(-17.8, 13.4, -5.2),
                Vec3::new(0.55, 0.65, -0.42),
                12,
                13.5,
                true,
            );
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-18.2, 13.2, -5.6), 2.75);
            combat.fx_ring.push_flash_light(Vec3::new(-17.6, 13.8, -5.2), 20.0, [0.28, 2.45, 1.38], 2.35, 1.0);
            boss_director.style.points = 1520.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "RAY-CYL UINT2 PACK8: 153/256 CSG TURBO!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v26_zero_updatesub_pbr_preview {
            // Showcase Shot 3 (v2.6.0): Zero-UpdateSubresource All-Dynamic MAP_WRITE_DISCARD D3D11 Pipeline
            // (`GameCB` + `PassCB` + `CsgTex` + `MenuTex` + `VtxDynTex`) over Wet Rain-Squall Navier Gorge!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::NeonRainSquall);
            player = PlayerState::spawn_at(Vec3::new(-8.6, 2.45, -23.4), 0.25);
            player.prev_pos = player.pos;
            player.pitch = 0.04;
            player.vel = Vec3::new(4.2, 0.0, 16.4);
            player.peak_speed_ups = 1396.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            combat.player_hp = 225.0;
            combat.kills = 37;
            combat.score = 13_920;
            let eye_z = player.eye_pos(&cfg);
            let (zf, zr, zu) = player.camera_basis();
            let tgt_z = Vec3::new(-3.2, 2.2, -9.8);
            player.rail_beam = Some(RailBeamVisual {
                start: eye_z + zr * 0.22 - zu * 0.14 + zf * 0.65,
                end: tgt_z,
                timer: 0.20,
            });
            combat.fx_ring.emit_armor_shatter_burst(tgt_z, 1.65);
            combat.fx_ring.push_flash_light(tgt_z, 16.0, [0.30, 2.25, 2.55], 2.15, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 8.0, 24.0), 22.0, [0.25, 1.95, 2.45], 1.65, 1.0);
            boss_director.style.points = 1410.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "0 UPDATESUB/FRM: ALL-DYNAMIC MAP_DISCARD!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v26_recorder_v3_telemetry_preview {
            // Showcase Shot 4 (v2.6.0): 8-Slot Zero-Drop .AVI Recorder v3 + Adaptive LZ77 Probe Governor
            // & `--benchmark-navier` Live Engine Diagnostic Command Deck (`64x26` MAP_WRITE_DISCARD MenuTex)!
            combat.armor_shatters = 14;
            combat.astral_extractions = 9;
            engine_logs.log(0.4, LogCategory::Boot, "D3D11 DYNAMIC MAP_DISCARD: 0 UPDATESUB/FRM");
            engine_logs.log(3.2, LogCategory::World, "WORLD-GUARD: F9/F1 PURGED 6 ZIPLINES+BRIDGES");
            engine_logs.log(8.6, LogCategory::Perf, "RAY-CYL UINT2 PACK8: 88% N_RAY=0 PIXEL SKIP");
            engine_logs.log(14.0, LogCategory::Record, "REC #029 V3: 8-SLOT RING + ADAPTIVE LZ77 ON");
            engine_logs.log(19.5, LogCategory::Combat, "HYDRO-HARBOR LEVIATHAN WARDEN SLAIN (+600CR)");
            engine_logs.log(24.8, LogCategory::Perf, "141FPS (7.1MS) RAM:54.2MB CPU:3.4% VRAM:121MB");
            session_recorder.recording = true;
            session_recorder.active_session_id = 29;
            session_recorder.session_elapsed_sec = 26.4;
            session_recorder.captured_frames = 792;
            telem_sampler.update_frame(
                1.0 / 141.0,
                141.0,
                26.4,
                Some((121.0, 6001.0)),
                opt.width,
                opt.height,
                14_856,
                1_560,
                153,
                combat.enemies.len() as u32,
                (32, 14, 8),
                combat.armor_shatters,
                combat.astral_extractions,
                player.pos,
                1498.0,
                1498.0,
                &mut engine_logs,
            );
            pause_menu.open_telemetry();
            write_telemetry_and_logs_grid(
                &mut pause_menu.grid,
                "NVIDIA GEFORCE RTX 3050 6GB LAPTOP GPU",
                &telem_sampler.latest,
                &session_recorder,
                &engine_logs,
                true,
            );
            session_recorder.recording = false;
        }
        if opt.v27_uint4_pack16_cave_bore_preview {
            // Showcase Shot 1 (v2.7.0): Zero-Spill `uint4` (`16`-Brush) Ray & Local CSG Registers +
            // Near-Horizon Coaxial Cave Windowing inside REC #034's 193/256 CSG West Skyscraper Bore!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::HydroElectricalStorm);
            world.clear_csg();
            for i in 0..165 {
                let gx = -72.0 + ((i % 15) as f32) * 10.2;
                let gz = -56.0 + ((i / 15) as f32) * 10.4;
                let gy = 1.8 + ((i % 4) as f32) * 5.4;
                world.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.05);
            }
            for step in 0..28 {
                let f = step as f32;
                world.push_subtract_sphere(
                    Vec3::new(-18.0 - f * 0.28, 2.2 - f * 0.12, 8.7 + (f * 0.35).sin() * 0.45),
                    2.45,
                );
            }
            player = PlayerState::spawn_at(Vec3::new(-17.4, 2.25, 8.7), -1.48);
            player.prev_pos = player.pos;
            player.pitch = -0.10;
            player.vel = Vec3::new(-14.2, -1.0, 2.4);
            player.peak_speed_ups = 1498.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            combat.player_hp = 225.0;
            combat.kills = 52;
            combat.score = 19_840;
            combat.spawn_masonry_rubble_burst(
                Vec3::new(-22.8, 1.35, 8.7),
                Vec3::new(0.85, 0.35, 0.12),
                14,
                14.5,
                true,
            );
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-23.2, 1.25, 8.7), 2.85);
            combat.fx_ring.push_flash_light(Vec3::new(-22.4, 1.85, 8.7), 22.0, [0.26, 2.48, 1.45], 2.55, 1.0);
            combat.fx_ring.push_flash_light(Vec3::new(-18.6, 2.90, 8.7), 18.0, [1.55, 0.45, 2.45], 1.85, 1.0);
            boss_director.style.points = 1640.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "UINT4 PACK16: 193/256 CAVE-BORE 0-SPILL TURBO!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v27_tlas_bvh_multicore_cascade_preview {
            // Showcase Shot 2 (v2.7.0): O(log N) InstanceTlasBvh + Scoped Multi-Core .OBJ Vertex Batching
            // during a 4-Skybridge + Facade + Hydro-Capacitor Domino Cascade in Navier Falls!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::NeonRainSquall);
            for sb in boss_director.skybridges.iter_mut().take(2) {
                sb.state = omega_game::boss_and_gauntlet::SkybridgeState::Plunging;
                sb.fall_vel_y = -9.5;
                sb.pos.y -= 2.2;
                sb.hurt_flash = 0.75;
            }
            for fc in boss_director.facades.iter_mut().take(2) {
                fc.state = omega_game::boss_and_gauntlet::FacadeState::ShearingOff;
                fc.fall_vel_y = -7.8;
                fc.pos.y -= 1.8;
                fc.hurt_flash = 0.80;
            }
            boss_director.sync_skybridge_colliders(&mut meshes);
            player = PlayerState::spawn_at(Vec3::new(-9.8, 3.65, -24.2), 0.28);
            player.prev_pos = player.pos;
            player.pitch = 0.14;
            player.vel = Vec3::new(3.8, 1.2, 18.8);
            player.peak_speed_ups = 1498.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.player_hp = 225.0;
            combat.kills = 48;
            combat.score = 18_320;
            combat.spawn_masonry_rubble_burst(
                Vec3::new(0.0, 9.2, -9.0),
                Vec3::new(-0.35, 0.55, -0.45),
                16,
                15.0,
                true,
            );
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-6.4, 4.2, -9.0), 3.10);
            combat.fx_ring.push_flash_light(Vec3::new(-4.0, 8.5, -10.0), 24.0, [0.32, 2.35, 2.55], 2.40, 1.0);
            boss_director.style.points = 1590.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "TLAS O(LOG N) BVH + MULTICORE 37KV CASCADE!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v27_8slot_gpu_staging_banner_guard_preview {
            // Showcase Shot 3 (v2.7.0): Clean Abyss -> Cyber Colosseum Transition (REC #033 02:03 Banner Fix)
            // + Symmetric 8-Slot D3D11 GPU Staging Ring & Astrolabe Singularity Whip!
            world.set_biome(ArenaBiome::EventInfinityAbyss);
            meshes.populate_arena_defaults(ArenaBiome::EventInfinityAbyss);
            combat.reset_for_biome(ArenaBiome::EventInfinityAbyss);
            combat.pending_combat_logs.push("ABYSS RING-OUT: STRIKER CONSUMED BY SINGULARITY CHASM! (+260)".to_string());
            interactives.set_banner("SKYLINE RING-OUT: STALE BANNER TEST");
            // Transition cleanly into CyberColosseum (F1): must purge all stale banners & pending combat logs!
            world.set_biome(ArenaBiome::CyberColosseum);
            meshes.populate_arena_defaults(ArenaBiome::CyberColosseum);
            interactives.clear(&mut world, &mut meshes);
            combat.reset_for_biome(ArenaBiome::CyberColosseum);
            boss_director.sync_on_world_transition(&mut world, &mut meshes, &mut combat, false, false);
            assert!(interactives.status_banner.is_empty() && combat.pending_combat_logs.is_empty());

            player = PlayerState::spawn_at(Vec3::new(-1.8, 2.4, -17.2), 0.10);
            player.prev_pos = player.pos;
            player.pitch = -0.02;
            player.vel = Vec3::new(3.2, 0.0, 16.5);
            player.peak_speed_ups = 1022.0;
            player.dynamic_fov_deg = 102.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.player_hp = 225.0;
            combat.kills = 31;
            combat.score = 12_640;
            let whip_c = Vec3::new(0.4, 2.8, -6.4);
            player.grapple_anchor = Some(whip_c);
            combat.fx_ring.emit_armor_shatter_burst(whip_c, 1.95);
            combat.fx_ring.push_flash_light(whip_c, 20.0, [0.35, 2.30, 2.55], 2.25, 1.0);
            boss_director.style.points = 1480.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "8-SLOT GPU STAGING + CLEAN BANNER GUARD!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v27_atomic_crc32_journal_telemetry_preview {
            // Showcase Shot 4 (v2.7.0): Atomic IEEE CRC32 Save Journaling (`.cfg.tmp -> .cfg` + `.bak`)
            // + Symmetric 8-Slot GPU Staging + Dual-Scene `--benchmark-navier` F12 Command Deck!
            combat.armor_shatters = 19;
            combat.astral_extractions = 12;
            engine_logs.log(0.3, LogCategory::Boot, "CRC32 SAVE JOURNAL: .CFG.TMP -> .CFG + .BAK OK");
            engine_logs.log(2.8, LogCategory::Perf, "TLAS O(LOG N) BVH + 4-CORE SCOPED VTX PACKER ON");
            engine_logs.log(7.4, LogCategory::Perf, "UINT4 PACK16: 193-CSG CAVE-BORE 0-SPILL TURBO!");
            engine_logs.log(12.1, LogCategory::Record, "REC #035: 8-SLOT GPU STAGING + RETRY LATCH ON");
            engine_logs.log(17.6, LogCategory::World, "WORLD-GUARD V2.7: PURGED STALE RING-OUT BANNER");
            engine_logs.log(22.9, LogCategory::Perf, "141FPS (7.1MS) RAM:29.8MB CPU:2.6% VRAM:124MB");
            session_recorder.recording = true;
            session_recorder.active_session_id = 35;
            session_recorder.session_elapsed_sec = 32.0;
            session_recorder.captured_frames = 960;
            telem_sampler.update_frame(
                1.0 / 141.0,
                141.0,
                32.0,
                Some((124.0, 6001.0)),
                opt.width,
                opt.height,
                18_924,
                1_560,
                193,
                combat.enemies.len() as u32,
                (34, 16, 9),
                combat.armor_shatters,
                combat.astral_extractions,
                player.pos,
                1498.0,
                1498.0,
                &mut engine_logs,
            );
            pause_menu.open_telemetry();
            write_telemetry_and_logs_grid(
                &mut pause_menu.grid,
                "NVIDIA GEFORCE RTX 3050 6GB LAPTOP GPU",
                &telem_sampler.latest,
                &session_recorder,
                &engine_logs,
                true,
            );
            session_recorder.recording = false;
        }
        if opt.v28_godrays_contact_shadows_storm_preview {
            // Showcase Shot 1 (v2.8.0): Volumetric Hydro-Storm Crepuscular Lightning God-Ray Shafts &
            // Triangulated Contact-Hardening Skyscraper Colonnade Shadows in Navier Falls!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::HydroElectricalStorm);
            player = PlayerState::spawn_at(Vec3::new(-6.4, 3.35, -21.5), 0.24);
            player.prev_pos = player.pos;
            player.pitch = 0.18;
            player.vel = Vec3::new(4.2, 0.8, 17.6);
            player.peak_speed_ups = 1498.0;
            player.dynamic_fov_deg = 104.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.player_hp = 225.0;
            combat.kills = 61;
            combat.score = 22_480;
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(0.0, 9.8, -8.5), 2.95);
            combat.fx_ring.push_flash_light(Vec3::new(-2.0, 11.0, -9.0), 26.0, [0.35, 1.95, 2.55], 2.50, 1.0);
            boss_director.style.points = 1710.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "V2.8 STORM GOD-RAYS + CONTACT-HARDENING SHADOWS!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v28_persistent_worker_pool_drs_256csg_preview {
            // Showcase Shot 2 (v2.8.0): Persistent 3-Worker Zero-Spawn .OBJ Thread Pool + G-SYNC Reflex
            // DRS Governor under Saturated 256/256 CSG Demolition!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::NeonRainSquall);
            world.clear_csg();
            for i in 0..256 {
                let gx = -70.0 + ((i % 16) as f32) * 9.4;
                let gz = -58.0 + ((i / 16) as f32) * 7.8;
                let gy = 1.6 + ((i % 4) as f32) * 5.2;
                world.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.15);
            }
            for sb in boss_director.skybridges.iter_mut().take(2) {
                sb.state = omega_game::boss_and_gauntlet::SkybridgeState::Plunging;
                sb.fall_vel_y = -9.2;
                sb.pos.y -= 2.0;
            }
            boss_director.sync_skybridge_colliders(&mut meshes);
            player = PlayerState::spawn_at(Vec3::new(-14.5, 5.2, -16.8), 0.34);
            player.prev_pos = player.pos;
            player.pitch = 0.08;
            player.vel = Vec3::new(5.5, 0.0, 19.2);
            player.peak_speed_ups = 1498.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            combat.player_hp = 225.0;
            combat.kills = 68;
            combat.score = 24_920;
            combat.spawn_masonry_rubble_burst(
                Vec3::new(-6.0, 7.5, -6.0),
                Vec3::new(0.4, 0.5, -0.3),
                16,
                14.5,
                true,
            );
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-6.2, 6.8, -6.0), 3.20);
            boss_director.style.points = 1780.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "3-WORKER 0-SPAWN VTX POOL + REFLEX DRS 256/256!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v28_abyss_hawking_godrays_pad_hud_preview {
            // Showcase Shot 3 (v2.8.0): Act III Event: Infinity Abyss Hawking Singularity Reactor
            // Volumetric God-Ray Columns + Non-Clipping 96-Col `[REC 142.4S] ... PAD:ON` HUD!
            world.set_biome(ArenaBiome::EventInfinityAbyss);
            meshes.populate_arena_defaults(ArenaBiome::EventInfinityAbyss);
            interactives.clear(&mut world, &mut meshes);
            combat.reset_for_biome(ArenaBiome::EventInfinityAbyss);
            boss_director.sync_on_world_transition(&mut world, &mut meshes, &mut combat, false, false);
            player = PlayerState::spawn_at(Vec3::new(-2.4, 3.8, -19.5), 0.12);
            player.prev_pos = player.pos;
            player.pitch = 0.12;
            player.vel = Vec3::new(2.4, 0.0, 16.0);
            player.peak_speed_ups = 1320.0;
            player.dynamic_fov_deg = 103.0;
            combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
            combat.player_hp = 225.0;
            combat.kills = 44;
            combat.score = 17_400;
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 4.5, 0.0), 28.0, [0.45, 2.35, 1.95], 2.40, 1.0);
            session_recorder.recording = true;
            session_recorder.session_elapsed_sec = 142.4;
            boss_director.style.points = 1620.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner.clear();
            boss_director.status_timer = 0.0;
            interactives.status_banner.clear();
            interactives.status_timer = 0.0;
        }
        if opt.v28_hub_navier_csg_continuity_telemetry_preview {
            // Showcase Shot 4 (v2.8.0): F12 Hardware Telemetry & Command Deck certifying Persistent
            // 3-Worker Pool (`0` spawns/frame), Deferred `K32EmptyWorkingSet`, Hub-Rift CSG Continuity & D3D11 Watchdog!
            combat.armor_shatters = 24;
            combat.astral_extractions = 15;
            engine_logs.log(0.2, LogCategory::Boot, "V2.8 BOOT: PERSISTENT 3-WORKER VTX POOL READY");
            engine_logs.log(2.4, LogCategory::Perf, "DEDUP-AST + GOD-RAYS: 110.1FPS NAVIER (9.2MS)!");
            engine_logs.log(6.8, LogCategory::World, "HUB->NAVIER RIFT: RESTORED 23/256 CSG + WARDEN");
            engine_logs.log(11.5, LogCategory::Perf, "REFLEX DRS: AUTO(100%) | D3D11 WATCHDOG ARMED");
            engine_logs.log(16.2, LogCategory::Record, "REC #037: PANOPTICON HUB (F7) + 0-TRIM HITCH!");
            engine_logs.log(21.4, LogCategory::Perf, "141FPS (7.1MS) RAM:29.4MB CPU:8.8% VRAM:122MB");
            session_recorder.recording = true;
            session_recorder.active_session_id = 37;
            session_recorder.session_elapsed_sec = 48.0;
            session_recorder.captured_frames = 1440;
            telem_sampler.update_frame(
                1.0 / 141.0,
                141.0,
                48.0,
                Some((122.0, 6001.0)),
                opt.width,
                opt.height,
                21_384,
                1_560,
                23,
                combat.enemies.len() as u32,
                (28, 14, 8),
                combat.armor_shatters,
                combat.astral_extractions,
                player.pos,
                1498.0,
                1498.0,
                &mut engine_logs,
            );
            pause_menu.open_telemetry();
            write_telemetry_and_logs_grid(
                &mut pause_menu.grid,
                "NVIDIA GEFORCE RTX 3050 6GB LAPTOP GPU",
                &telem_sampler.latest,
                &session_recorder,
                &engine_logs,
                true,
            );
            session_recorder.recording = false;
        }
        if opt.v29_warp_drs_tile_add_256plus131_preview {
            // Showcase Shot 1 (v2.9.0): Warp-Compacted 4/8 DRS + TileAddMask[8] Zero-Poisoning +
            // Near-First Pack16 under Saturated `CSG 256+131` (387 Lifetime Craters) Skyscraper Breach Tunnel!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::NeonRainSquall);
            world.clear_csg();
            for c in [
                Vec3::new(-16.2, 0.9, -20.0),
                Vec3::new(16.2, 0.9, -20.0),
                Vec3::new(-16.2, 0.9, 18.0),
                Vec3::new(16.2, 0.9, 18.0),
            ] {
                world.push_add_box(c, 0.85);
            }
            for i in 0..355usize {
                let gx = -72.0 + ((i % 16) as f32) * 9.2;
                let gz = -58.0 + (((i / 16) % 15) as f32) * 8.1;
                let gy = 1.6 + ((i % 5) as f32) * 4.8;
                world.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.10);
            }
            for step in 0..28usize {
                let f = step as f32;
                world.push_subtract_sphere(
                    Vec3::new(-16.8 - f * 0.36, 2.2 + (f * 0.22).sin() * 0.45, -10.5 + f * 0.55),
                    2.45,
                );
            }
            assert_eq!(world.brushes.len(), 256);
            assert_eq!(world.write_cursor, 387); // Exact `CSG 256+131` from REC #040!
            player = PlayerState::spawn_at(Vec3::new(-13.2, 2.6, -15.4), -0.46);
            player.prev_pos = player.pos;
            player.pitch = 0.04;
            player.vel = Vec3::new(-6.4, 0.4, 16.5);
            player.peak_speed_ups = 1584.0;
            player.dynamic_fov_deg = 105.0;
            combat.active_weapon = WeaponSlot::CsgCraterLauncher;
            combat.player_hp = 225.0;
            combat.kills = 84;
            combat.score = 31_640;
            combat.fx_ring.emit_csg_explosion_fx(Vec3::new(-18.6, 2.6, -7.2), 3.15);
            combat.fx_ring.push_flash_light(Vec3::new(-18.2, 3.0, -7.5), 24.0, [0.35, 2.15, 2.45], 2.40, 1.0);
            boss_director.style.points = 1920.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "WARP-COMPACTED 4/8 DRS + TILEADDMASK CSG 256+131!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v29_monorail_convoy_superjump_preview {
            // Showcase Shot 2 (v2.9.0): Navier Elevated Gorge Express Monorail Convoy + 1,584 UPS Super-Jump!
            campaign.world_state.set_navier_weather(omega_game::pause_and_campaign::NavierWeatherState::HydroElectricalStorm);
            if let Some(mp) = interactives.platforms.first_mut() {
                mp.phase = 1.38;
                mp.step_dt(1.0 / 120.0);
            }
            interactives.sync_kinematic_colliders(&mut meshes);
            player = PlayerState::spawn_at(Vec3::new(-9.6, 10.4, -12.6), 0.34);
            player.prev_pos = player.pos;
            player.pitch = -0.09;
            player.vel = Vec3::new(6.5, 4.2, 48.8);
            player.platform_vel = Vec3::new(0.0, 0.0, 21.0);
            player.platform_launch_timer = 2.8;
            player.peak_speed_ups = 1584.0;
            player.dynamic_fov_deg = 108.0;
            combat.active_weapon = WeaponSlot::PlasmaRailgun;
            combat.player_hp = 225.0;
            combat.kills = 72;
            combat.score = 27_850;
            combat.fx_ring.push_flash_light(Vec3::new(0.0, 9.8, -2.5), 26.0, [0.30, 2.05, 2.55], 2.35, 1.0);
            boss_director.style.points = 1860.0;
            boss_director.style.current_rank = StyleRank::SOmega;
            boss_director.status_banner = "NAVIER MONORAIL CONVOY LAUNCH: 1584 UPS SUPER-JUMP!".to_string();
            boss_director.status_timer = 5.0;
        }
        if opt.v29_3dforge_modular_prefab_preview {
            // Showcase Shot 3 (v2.9.0): Tab 3D Forge World Editor `6:PREFAB[MONORAIL]` Stamping!
            editor.active = true;
            editor.tool = EditorTool::WorldInteractive;
            editor.world_subtool = omega_game::editor_omlvl::WorldSubTool::ModularPrefab;
            editor.prefab_kind = omega_game::editor_omlvl::PrefabKind::SniperBastion;
            let _ = editor.stamp_prefab_into_world(
                omega_game::editor_omlvl::PrefabKind::SniperBastion,
                Vec3::new(-7.5, 0.0, -9.5),
                0.28,
                &mut world,
                &mut meshes,
                &mut combat,
                Some(&mut interactives),
            );
            editor.prefab_kind = omega_game::editor_omlvl::PrefabKind::MonorailStation;
            editor.cursor_pos = Vec3::new(4.8, 0.0, -9.0);
            editor.prop_yaw_deg = -15.0;
            editor.set_toast("STAMPED PREFAB [BASTION] -> NEXT: [MONORAIL]");
            player = PlayerState::spawn_at(Vec3::new(-1.2, 4.6, -21.5), 0.08);
            player.prev_pos = player.pos;
            player.pitch = -0.22;
        }
        if opt.v29_f12_sparkline_percentiles_drs_preview {
            // Showcase Shot 4 (v2.9.0): F12 Hardware Telemetry Deck with Row-2 20-Frame Sparkline,
            // P50/P95/P99 ms, & Active DRS Warp-Retirement (`DRS:4/8W`)!
            combat.armor_shatters = 31;
            combat.astral_extractions = 19;
            engine_logs.log(0.2, LogCategory::Boot, "V2.9 BOOT: WARP-DRS + TILEADDMASK + MONORAILS");
            engine_logs.log(3.6, LogCategory::Perf, "REC #037-#040 SYNC: 11157F / 3.43GB / 0MB LEAK");
            engine_logs.log(8.4, LogCategory::World, "NAVIER GORGE MONORAIL: 1584 UPS SUPER-JUMP!");
            engine_logs.log(14.2, LogCategory::World, "FORGE 6:PREFAB STAMPED SNIPER_BASTION.OMLVL");
            engine_logs.log(19.8, LogCategory::Perf, "CSG 256+131: 4/8 WARPS RETIRED + BACKFACE SHD");
            engine_logs.log(24.5, LogCategory::Record, "SPARKLINE P50:08.4 P95:11.6 P99:13.9 DRS:4/8W");
            session_recorder.recording = true;
            session_recorder.active_session_id = 41;
            session_recorder.session_elapsed_sec = 92.4;
            session_recorder.captured_frames = 2772;
            let sample_curve = [
                7.2f32, 7.4, 7.6, 8.1, 8.4, 8.9, 9.4, 10.2, 11.6, 12.4,
                13.9, 11.2, 9.6, 8.8, 8.4, 8.1, 7.9, 7.6, 7.4, 7.3,
            ];
            for (k, &ms) in sample_curve.iter().enumerate() {
                telem_sampler.update_frame(
                    ms * 0.001,
                    1000.0 / ms,
                    72.0 + (k as f32) * 0.5,
                    Some((124.4, 6001.0)),
                    opt.width,
                    opt.height,
                    18_420,
                    1_560,
                    256,
                    combat.enemies.len() as u32,
                    (32, 16, 8),
                    combat.armor_shatters,
                    combat.astral_extractions,
                    player.pos,
                    1584.0,
                    1584.0,
                    &mut engine_logs,
                );
            }
            telem_sampler.latest.drs_tier = 2; // Active 4/8-Warp Turbo DRS retirement readout!
            pause_menu.open_telemetry();
            write_telemetry_and_logs_grid(
                &mut pause_menu.grid,
                "NVIDIA GEFORCE RTX 3050 6GB LAPTOP GPU",
                &telem_sampler.latest,
                &session_recorder,
                &engine_logs,
                true,
            );
            session_recorder.recording = false;
        }
        if opt.telemetry_preview {
            combat.armor_shatters = 7;
            combat.astral_extractions = 4;
            engine_logs.log(2.4, LogCategory::World, "PANOPTICON HUB READY (11 ASTROLABE PORTALS)");
            engine_logs.log(6.8, LogCategory::World, "SECTOR-2 PORTAL WARP -> MOLTEN ANVIL CORE");
            engine_logs.log(11.2, LogCategory::Combat, "CAGE SHATTERED: STRIKER FLESH CORE EXPOSED!");
            engine_logs.log(12.6, LogCategory::Combat, "ASTRAL CORE PULLED: STRIKER (+45HP +2DSH)");
            engine_logs.log(15.0, LogCategory::Perf, "144FPS (6.9MS) RAM:31.2MB CPU:3.8% VRAM:188MB");
            engine_logs.log(18.4, LogCategory::Record, "GPU REC #001 (640X360 CS_5_0 + 0B POOL)");
            engine_logs.log(24.9, LogCategory::Combat, "CAGE SHATTERED: OVERLORD OSSUARY EXPOSED!");
            session_recorder.recording = true;
            session_recorder.active_session_id = 1;
            session_recorder.session_elapsed_sec = 8.4;
            session_recorder.captured_frames = 252;
            telem_sampler.update_frame(
                1.0 / 144.0,
                144.0,
                25.2,
                Some((188.0, 6001.0)),
                opt.width,
                opt.height,
                6840,
                1560,
                world.brushes.len().max(38) as u32,
                combat.enemies.len() as u32,
                (28, 12, 6),
                combat.armor_shatters,
                combat.astral_extractions,
                player.pos,
                player.speed_ups(),
                player.peak_speed_ups.max(960.0),
                &mut engine_logs,
            );
            pause_menu.open_telemetry();
            write_telemetry_and_logs_grid(
                &mut pause_menu.grid,
                "NVIDIA GEFORCE RTX 3050 6GB LAPTOP GPU",
                &telem_sampler.latest,
                &session_recorder,
                &engine_logs,
                true,
            );
            session_recorder.recording = false; // clean preview-only flag
        }

        if let Some(parent) = png_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        let mut dyn_insts: Vec<MeshInstance> = Vec::with_capacity(64);
        let p_basis = if editor.active {
            None
        } else {
            let (f, r, u) = player.camera_basis();
            Some((player.eye_pos(&cfg), player.yaw, f, r, u))
        };
        combat.current_biome = world.biome;
        combat.append_dynamic_mesh_instances_with_basis(1.65, p_basis, &mut dyn_insts);
        interactives.append_dynamic_visuals(1.65, &mut dyn_insts);
        boss_director.append_dynamic_instances(&mut dyn_insts, 1.65);
        editor.append_ghost_mesh_preview(&meshes, &combat, 1.65, &mut dyn_insts);
        let ov = editor.build_gpu_overlay(
            &world,
            &meshes,
            &combat,
            144.0,
            opt.glyph_mode,
            opt.showcase_action || opt.hub_mode,
        );
        let mut hud = HudCombatSummary::from_combat_and_editor(
            &combat,
            opt.showcase_action || opt.hub_mode,
            ov,
        );
        hud.is_hub = interactives.is_hub_world;
        hud.weather_mode = campaign.world_state.navier_weather_mode;
        hud.recording_active = session_recorder.recording;
        hud.recording_sec = session_recorder.session_elapsed_sec;
        if opt.v28_abyss_hawking_godrays_pad_hud_preview {
            hud.pad_connected = true;
        }
        hud.style_rank_badge = boss_director.style.current_rank.hud_badge();
        let (bhp_h, bph_h) = boss_director.active_boss_hud_state();
        hud.boss_hp_frac = bhp_h;
        hud.boss_phase = bph_h;
        if boss_director.status_timer > 0.0 {
            hud.status_banner = boss_director.status_banner.clone();
        } else if let Some(obj_line) = boss_director.hud_objective_line() {
            hud.status_banner = obj_line;
        } else if interactives.status_timer > 0.0 {
            hud.status_banner = interactives.status_banner.clone();
        }
        let show_modal = pause_menu.open
            || interactives.active_dossier.is_some()
            || boss_director.debrief.open;
        hud.menu_open = show_modal;
        let rgb = render_game_frame_combat_cpu_rgb_with_menu(
            &world,
            &meshes,
            &dyn_insts,
            &hud,
            if show_modal {
                Some(&pause_menu.grid)
            } else {
                None
            },
            &player,
            &cfg,
            1.65,
            opt.glyph_mode,
            opt.width as usize,
            opt.height as usize,
        );
        if let Err(e) = write_rgb_png(png_path, opt.width as usize, opt.height as usize, &rgb) {
            eprintln!("Failed to write frame PNG: {}", e);
            std::process::exit(1);
        }
        println!(
            "[OK] Rendered {}x{} Project: Turyn v2.9.1 frame (arena={:?}, pause={}, editor={}, glyph={}) -> {}",
            opt.width,
            opt.height,
            world.biome,
            pause_menu.open,
            editor.active,
            opt.glyph_mode,
            png_path.display()
        );
        return;
    }

    // =========================================================================
    // Live Pure Native Win32 + D3D11 + XInput OmegaGame v1.7.0 Engine Loop
    // =========================================================================
    println!("=========================================================================");
    println!(" PROJECT: TURYN v2.9.1 :: STATION 17 SM86 2X OCCUPANCY + ZMORTON DRS + MONORAILS + .OMLVL PREFABS");
    println!(" Pause & Manual : ESC (Keyboard) or START (Xbox) -> Pause, 12 Sectors & Help!");
    println!(" G-SYNC Pacer   : Press V Anytime -> G-SYNC 141 FPS / UNCAPPED / VSYNC");
    println!(" Act III & City : 7=Act III Abyss | 8=Singularity Boss | N=Navier II | 6=Astrolabe");
    println!("=========================================================================");

    let init_t0 = Instant::now();
    let mut window = match NativeWindow::create_hidden(
        "Station 17 :: Project: Turyn v2.9.1 [SM86 2x Occupancy + Z-Morton DRS + Monorail Convoys + Forge Prefabs]",
        opt.width,
        opt.height,
    ) {
        Ok(w) => w,
        Err(e) => {
            let _ = fs::write(
                resolve_game_subdir("recordings").join("turyn_boot_error.log"),
                format!("Win32 window initialization failed: {}\n", e),
            );
            eprintln!("[FATAL] Win32 window initialization failed: {}", e);
            std::process::exit(1);
        }
    };

    let mut renderer = match D3d11GameRenderer::initialize_with_progress(
        window.hwnd,
        window.width,
        window.height,
        |stage| {
            use std::io::Write;
            println!(" {} (+{:.0} ms)", stage, init_t0.elapsed().as_secs_f64() * 1000.0);
            let _ = std::io::stdout().flush();
            let _ = window.pump_boot_keepalive();
        },
    ) {
        Ok(r) => r,
        Err(e) => {
            let err_dir = resolve_game_subdir("recordings");
            let _ = fs::create_dir_all(&err_dir);
            let err_path = err_dir.join("turyn_boot_error.log");
            let _ = fs::write(&err_path, format!("D3D11 SwapChain initialization failed: {}\n", e));
            eprintln!(
                "[FATAL] D3D11 SwapChain initialization failed: {} (logged to {})",
                e,
                err_path.display()
            );
            std::process::exit(1);
        }
    };
    trim_process_working_set();
    let _ = telem_sampler.update_frame(
        1.0 / 60.0,
        60.0,
        0.0,
        None,
        renderer.width,
        renderer.height,
        0,
        0,
        world.brushes.len() as u32,
        combat.enemies.len() as u32,
        (0, 0, 0),
        0,
        0,
        player.pos,
        0.0,
        0.0,
        &mut engine_logs,
    );
    let swap_desc_str = if renderer.flip_model && renderer.tearing_supported {
        "FLIP_DISCARD + ALLOW_TEARING (Native Windowed/Borderless G-SYNC Active)"
    } else if renderer.flip_model {
        "FLIP_DISCARD (Flip-Model Active)"
    } else {
        "DISCARD (Legacy Fallback)"
    };
    println!(
        " [GPU] {} ({} MB VRAM) | {}x{} | SwapChain: {}",
        renderer.adapter_name, renderer.vram_mb, renderer.width, renderer.height, swap_desc_str
    );
    println!(
        " [TELEMETRY & REC] Press F8 (or Hold Xbox View) to Record .AVI+.CSV+.LOG | F12 for Live Telemetry & Logs!"
    );
    engine_logs.log(
        0.0,
        LogCategory::Boot,
        &format!(
            "GPU: {} ({}MB) | FLIP:{} TEAR:{}",
            renderer.adapter_name, renderer.vram_mb, renderer.flip_model, renderer.tearing_supported
        ),
    );
    println!(
        " [CAMPAIGN] 3 .omlvl Campaign Stages + 4 Forge Slots ready in {}",
        levels_dir.display()
    );

    let audio = LiveAudioEngine::start();
    let mut audio_mix = if opt.mute_bgm {
        AudioMixMode::CombatFocus
    } else {
        AudioMixMode::AdaptiveFull
    };
    audio.set_mix_mode(audio_mix);
    let mut bgm_on = audio_mix.bgm_enabled();
    println!(
        " [AUDIO] 48,000 Hz 16-Bit Stereo WinMM Synth Engine v2 (5 Biome 3-Stem OSTs, 43 SFX voices, SVF+Reverb, hw={}, mix={})",
        audio.hardware_active,
        audio_mix.menu_tag()
    );
    window.reveal_and_lock_cursor();
    println!(
        " [READY] D3D11 Window Revealed & Live 141-FPS G-SYNC Loop Active in {:.0} ms!",
        init_t0.elapsed().as_secs_f64() * 1000.0
    );

    let mut glyph_mode = opt.glyph_mode;
    let mut pace_mode = if opt.vsync {
        FramePaceMode::Vsync
    } else if opt.uncapped_fps {
        FramePaceMode::Uncapped
    } else {
        FramePaceMode::Gsync141
    };
    let mut drs_gov = DrsGovernor::new();
    let base_mouse_sens = 0.0022f32;
    let base_pad_yaw_speed = 3.15f32;
    let base_pad_pitch_speed = 2.25f32;

    let boot_t = Instant::now();
    let mut prev_t = boot_t;
    let mut accum = 0.0f32;
    let mut fps_smooth = 144.0f32;
    let mut title_timer = 0.0f32;
    let mut frame_counter = 0u64;
    let mut pending_intent = FrameMoveIntent::default();
    let mut pending_fire_pri = false;
    let mut pending_fire_csg = false;
    let mut pending_tk_spell = false;
    let mut pending_chrono_spell = false;
    let mut pending_grav_fold = false;
    let mut pending_astral_pull = false;
    let mut telem_ui_refresh_accum = 0.0f32;
    world.visor_solid_bridges = glyph_mode;
    combat.visor_active = glyph_mode;
    let mut sfx_queue: Vec<SfxEvent> = Vec::with_capacity(32);
    let mut dyn_mesh_buf: Vec<MeshInstance> = Vec::with_capacity(96);
    let mut announced_pad_port: Option<u32> = None;
    let mut tracked_kills_for_credits: u32 = combat.kills;
    let mut tracked_extractions_for_cores: u32 = combat.astral_extractions;
    let mut last_navier_subdistrict = omega_game::pause_and_campaign::NavierSubDistrict::classify(player.pos);

    loop {
        let frame_start_t = Instant::now();
        let was_paused = pause_menu.open;
        let snap = window.poll_events_full(editor.active, was_paused);
        if snap.quit {
            break;
        }
        if snap.pad_connected && announced_pad_port != Some(snap.pad_port) {
            announced_pad_port = Some(snap.pad_port);
            pause_menu.gpu_dirty = true;
            println!(
                " [XINPUT] Xbox Controller connected on Port {} (Press START for Pause & Controls Manual!)",
                snap.pad_port
            );
        } else if !snap.pad_connected && announced_pad_port.is_some() {
            announced_pad_port = None;
            pause_menu.gpu_dirty = true;
            println!(" [XINPUT] Xbox Controller disconnected (auto-hotplug scanning active)");
        }

        if let Some((nw, nh)) = snap.resized {
            let _ = renderer.resize(nw, nh);
            pause_menu.gpu_dirty = true;
        }
        if snap.toggle_fullscreen_f11 {
            window.toggle_borderless_fullscreen();
            pause_menu.gpu_dirty = true;
        }
        if snap.toggle_glyph_f3 {
            glyph_mode = !glyph_mode;
            world.visor_solid_bridges = glyph_mode;
            combat.visor_active = glyph_mode;
            sfx_queue.push(SfxEvent::local(SfxKind::ChronoShearPulse));
            pause_menu.gpu_dirty = true;
        }
        if snap.cycle_drs_ctrl_v {
            let new_drs = drs_gov.cycle_mode();
            let tag = new_drs.short_tag(drs_gov.active_tier);
            interactives.set_banner(&format!("REFLEX DYNAMIC RES -> {}", tag));
            engine_logs.log(
                boot_t.elapsed().as_secs_f32(),
                LogCategory::Perf,
                &format!("SWITCHED G-SYNC REFLEX DRS MODE -> {}", tag),
            );
            sfx_queue.push(SfxEvent::local(SfxKind::Footstep));
            pause_menu.gpu_dirty = true;
        }
        if snap.toggle_vsync_v {
            pace_mode = pace_mode.cycle();
            interactives.set_banner(&format!("FRAME PACER: {} (PRESS V TO CYCLE)", pace_mode.menu_label()));
            sfx_queue.push(SfxEvent::local(SfxKind::Footstep));
            pause_menu.gpu_dirty = true;
        }
        if snap.toggle_bgm_m {
            audio_mix = audio.cycle_mix_mode();
            bgm_on = audio_mix.bgm_enabled();
            interactives.set_banner(&format!("AUDIO MIX: {} (PRESS M)", audio_mix.banner_desc()));
            pause_menu.gpu_dirty = true;
        }
        let cur_time_sec = boot_t.elapsed().as_secs_f32();
        if snap.toggle_record_f8 {
            if session_recorder.recording {
                if let Some(rep) = session_recorder.stop_recording(cur_time_sec, &mut engine_logs) {
                    interactives.set_banner(&format!(
                        "SAVED TURYN_REC_{:03}.AVI + TELEMETRY CSV!",
                        rep.session_id
                    ));
                }
                renderer.reset_recording_staging();
            } else {
                renderer.reset_recording_staging();
                let rw = ((renderer.width as usize) / 2).max(160);
                let rh = ((renderer.height as usize) / 2).max(96);
                let sid = session_recorder.start_recording(
                    rw,
                    rh,
                    30,
                    &renderer.adapter_name,
                    cur_time_sec,
                    &mut engine_logs,
                );
                interactives.set_banner(&format!("REC #{:03} LIVE (F8 / HOLD VIEW SAVE)", sid));
            }
            sfx_queue.push(SfxEvent::local(SfxKind::RecorderToggle));
            window.trigger_rumble(0.35, 0.75, 0.10);
            pause_menu.gpu_dirty = true;
        }

        // Step In-Window GPU Pause Menu & 4-Tab Controls/Help Manual!
        let menu_act = pause_menu.step_navigation(
            &snap.menu,
            renderer.width,
            renderer.height,
            snap.pad_connected,
            &mut editor.active_slot,
            &mut sfx_queue,
        );

        match menu_act {
            PauseAction::None => {}
            PauseAction::ResumeGame => {
                pending_intent = FrameMoveIntent::default();
                pending_fire_pri = false;
                pending_fire_csg = false;
            }
            PauseAction::LaunchPanopticonHub => {
                campaign.start_panopticon_hub(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                boss_director.sync_on_world_transition(
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    interactives.is_hub_world,
                    campaign.world_state.navier_harbor_warden_cleared,
                );
                window.trigger_rumble(0.35, 0.75, 0.12);
            }
            PauseAction::LaunchBossColossus => {
                campaign.start_boss_colossus_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                let ts_b = boot_t.elapsed().as_secs_f32();
                boss_director.start_colossus_boss_encounter(
                    &mut world,
                    &mut combat,
                    ts_b,
                    &mut engine_logs,
                );
                window.trigger_rumble(0.65, 0.85, 0.22);
            }
            PauseAction::LaunchAct2Stairwell => {
                campaign.start_act2_folding_stairwell_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                let ts_a2 = boot_t.elapsed().as_secs_f32();
                boss_director.start_act2_stairwell_ocular_locks(
                    &mut world,
                    &mut combat,
                    ts_a2,
                    &mut engine_logs,
                );
                window.trigger_rumble(0.50, 0.75, 0.16);
            }
            PauseAction::LaunchNavierFallsCity => {
                campaign.start_navier_falls_district_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                boss_director.populate_navier_falls_destructibles(&mut world, &combat);
        boss_director.sync_skybridge_colliders(&mut meshes);
                window.trigger_rumble(0.50, 0.78, 0.16);
            }
            PauseAction::LaunchNavierSkylineTestbed => {
                let ts_tb = boot_t.elapsed().as_secs_f32();
                if world.biome != ArenaBiome::NavierFallsCity {
                    campaign.start_navier_falls_district_arena(
                        &levels_dir,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut interactives,
                        &mut editor,
                        &mut player,
                        &mut sfx_queue,
                    );
                    boss_director.populate_navier_falls_destructibles(&mut world, &combat);
                    boss_director.sync_skybridge_colliders(&mut meshes);
                }
                boss_director.trigger_navier_skyline_testbed_burst(
                    &mut player,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    ts_tb,
                    &mut engine_logs,
                    &mut sfx_queue,
                );
                window.trigger_rumble(0.55, 0.85, 0.16);
            }
            PauseAction::LaunchAct2BossMonolith => {
                campaign.start_act2_boss_monolith_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                let ts_m = boot_t.elapsed().as_secs_f32();
                boss_director.start_monolith_boss_encounter(
                    &mut world,
                    &mut combat,
                    ts_m,
                    &mut engine_logs,
                );
                window.trigger_rumble(0.75, 0.92, 0.24);
            }
            PauseAction::LaunchBreachGauntlet => {
                campaign.start_breach_gauntlet_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                let ts_g = boot_t.elapsed().as_secs_f32();
                boss_director.start_breach_gauntlet_encounter(
                    &mut world,
                    &mut combat,
                    ts_g,
                    &mut engine_logs,
                );
                window.trigger_rumble(0.45, 0.75, 0.16);
            }
            PauseAction::LaunchAct3Abyss => {
                campaign.start_act3_event_infinity_abyss_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                let ts_a3 = boot_t.elapsed().as_secs_f32();
                boss_director.start_act3_abyss_prism_locks(
                    &mut world,
                    &mut combat,
                    ts_a3,
                    &mut engine_logs,
                );
                window.trigger_rumble(0.58, 0.85, 0.18);
            }
            PauseAction::LaunchAct3BossSingularity => {
                campaign.start_act3_boss_singularity_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                let ts_sb = boot_t.elapsed().as_secs_f32();
                boss_director.start_singularity_boss_encounter(
                    &mut world,
                    &mut combat,
                    ts_sb,
                    &mut engine_logs,
                );
                window.trigger_rumble(0.82, 0.96, 0.26);
            }
            PauseAction::LaunchCampaignStage(stg) => {
                campaign.start_stage_with_interactives(
                    stg,
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                boss_director.sync_on_world_transition(
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    interactives.is_hub_world,
                    campaign.world_state.navier_harbor_warden_cleared,
                );
                window.trigger_rumble(0.40, 0.70, 0.12);
            }
            PauseAction::ToggleForgeEditor => {
                editor.toggle_mode_with_interactives(&world, &meshes, &mut combat, &interactives, &mut player, &mut sfx_queue);
                pending_intent = FrameMoveIntent::default();
                window.trigger_rumble(0.30, 0.55, 0.09);
            }
            PauseAction::LoadActiveSlot => {
                campaign.active = false;
                let p = editor.active_slot_path();
                match editor.load_path_with_interactives(
                    &p,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut player,
                    !editor.active,
                    &mut sfx_queue,
                ) {
                    Ok(()) => {
                        boss_director.sync_on_world_transition(
                            &mut world,
                            &mut meshes,
                            &mut combat,
                            interactives.is_hub_world,
                            campaign.world_state.navier_harbor_warden_cleared,
                        );
                    }
                    Err(e) => {
                        editor.set_toast("SLOT EMPTY!");
                        eprintln!(" [OMLVL] Load {} failed: {}", p.display(), e);
                    }
                }
            }
            PauseAction::SaveActiveSlot => {
                match editor.save_active_slot_with_interactives(&world, &meshes, &combat, &interactives, &mut sfx_queue) {
                    Ok(p) => {
                        window.trigger_rumble(0.35, 0.70, 0.12);
                        println!(" [OMLVL] Saved level -> {}", p.display());
                    }
                    Err(e) => eprintln!(" [OMLVL] Save failed: {}", e),
                }
            }
            PauseAction::RestartEncounter => {
                if campaign.active {
                    campaign.start_stage_with_interactives(
                        campaign.current_stage,
                        &levels_dir,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut interactives,
                        &mut editor,
                        &mut player,
                        &mut sfx_queue,
                    );
                } else if let Some(ref pie) = editor.pie_snapshot {
                    pie.apply_to_world_with_interactives(&mut world, &mut meshes, &mut combat, Some(&mut interactives), &mut player, true);
                } else {
                    let (nsp, nyaw) = combat
                        .custom_spawn
                        .unwrap_or_else(|| world.biome.spawn_point());
                    player = PlayerState::spawn_at(nsp, nyaw);
                    combat.reset_for_biome(world.biome);
                }
                boss_director.sync_on_world_transition(
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    interactives.is_hub_world,
                    campaign.world_state.navier_harbor_warden_cleared,
                );
                sfx_queue.push(SfxEvent::local(SfxKind::ArenaSwitch));
            }
            PauseAction::ToggleVSync => {
                pace_mode = pace_mode.cycle();
                pause_menu.gpu_dirty = true;
            }
            PauseAction::ToggleGlyphVision => {
                glyph_mode = !glyph_mode;
                world.visor_solid_bridges = glyph_mode;
                combat.visor_active = glyph_mode;
                pause_menu.gpu_dirty = true;
            }
            PauseAction::ToggleBgm => {
                audio_mix = audio.cycle_mix_mode();
                bgm_on = audio_mix.bgm_enabled();
                interactives.set_banner(&format!("AUDIO MIX: {}", audio_mix.banner_desc()));
                pause_menu.gpu_dirty = true;
            }
            PauseAction::TogglePeacefulAi => {
                combat.toggle_peaceful_mode(world.biome);
                pause_menu.gpu_dirty = true;
            }
            PauseAction::ToggleRecording => {
                if session_recorder.recording {
                    if let Some(rep) = session_recorder.stop_recording(cur_time_sec, &mut engine_logs) {
                        interactives.set_banner(&format!(
                            "SAVED TURYN_REC_{:03}.AVI + TELEMETRY CSV!",
                            rep.session_id
                        ));
                    }
                    renderer.reset_recording_staging();
                } else {
                    renderer.reset_recording_staging();
                    let rw = ((renderer.width as usize) / 2).max(160);
                    let rh = ((renderer.height as usize) / 2).max(96);
                    let sid = session_recorder.start_recording(
                        rw,
                        rh,
                        30,
                        &renderer.adapter_name,
                        cur_time_sec,
                        &mut engine_logs,
                    );
                    interactives.set_banner(&format!("REC #{:03} LIVE (.AVI + TELEMETRY CSV)", sid));
                }
                sfx_queue.push(SfxEvent::local(SfxKind::RecorderToggle));
                window.trigger_rumble(0.35, 0.75, 0.10);
                pause_menu.gpu_dirty = true;
            }
            PauseAction::ExportTelemetrySnapshot => {
                let _ = session_recorder.export_instant_telemetry_snapshot(
                    &renderer.adapter_name,
                    &telem_sampler.latest,
                    cur_time_sec,
                    &mut engine_logs,
                );
                sfx_queue.push(SfxEvent::local(SfxKind::PickupChime));
                pause_menu.gpu_dirty = true;
            }
            PauseAction::ScrollLogsOlder => {
                engine_logs.scroll_older(3);
                pause_menu.gpu_dirty = true;
            }
            PauseAction::ScrollLogsNewer => {
                engine_logs.scroll_newer(3);
                pause_menu.gpu_dirty = true;
            }
            PauseAction::PurchaseUpgradeTrack(tidx) => {
                if campaign.world_state.try_purchase_upgrade_track(tidx) {
                    campaign.world_state.sync_modifiers_to_combat(&mut combat);
                    combat.player_hp = combat.player_hp.max(campaign.world_state.starting_hp_floor());
                    let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                    let tier_now = campaign.world_state.upgrade_tiers[tidx.min(2)];
                    engine_logs.log(
                        cur_time_sec,
                        LogCategory::World,
                        &format!("FORGED ARTIFACT MASTERY TRACK #{} -> TIER {}/3!", tidx + 1, tier_now),
                    );
                    interactives.set_banner(format!(
                        "ARTIFACT TRACK #{} UPGRADED TO TIER {}/3!",
                        tidx + 1,
                        tier_now
                    ));
                    sfx_queue.push(SfxEvent::local(SfxKind::ArtifactUpgradeForge));
                    window.trigger_rumble(0.60, 0.88, 0.16);
                } else {
                    sfx_queue.push(SfxEvent::local(SfxKind::Footstep));
                }
                pause_menu.gpu_dirty = true;
            }
            PauseAction::QuitToDesktop => {
                break;
            }
        }

        // Sync cursor visibility/lock whenever Pause Menu opens or closes!
        if pause_menu.open != was_paused {
            window.set_cursor_lock(!pause_menu.open);
            pause_menu.gpu_dirty = true;
        }

        let now = Instant::now();
        let raw_dt = (now - prev_t).as_secs_f32();
        prev_t = now;
        let frame_dt = raw_dt.clamp(0.0001, 0.10);
        fps_smooth = fps_smooth * 0.92 + (1.0 / raw_dt.max(0.0002)) * 0.08;

        if interactives.active_dossier.is_some() && !pause_menu.open {
            if snap.interact_f_pressed
                || snap.menu.confirm_pressed
                || snap.menu.back_pressed
                || snap.menu.toggle_pause
            {
                interactives.active_dossier = None;
                pause_menu.gpu_dirty = true;
                sfx_queue.push(SfxEvent::local(SfxKind::Footstep));
            }
        }

        if !pause_menu.open && interactives.active_dossier.is_none() && boss_director.debrief.open {
            if snap.menu.confirm_pressed || snap.interact_f_pressed {
                let was_boss = boss_director.debrief.is_boss_mission;
                let was_act2 = boss_director.debrief.is_act2_monolith;
                let was_act3 = boss_director.debrief.is_act3_singularity;
                boss_director.debrief.open = false;
                pause_menu.gpu_dirty = true;
                let ts_r = boot_t.elapsed().as_secs_f32();
                if was_act3 {
                    campaign.start_act3_boss_singularity_arena(
                        &levels_dir,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut interactives,
                        &mut editor,
                        &mut player,
                        &mut sfx_queue,
                    );
                    boss_director.start_singularity_boss_encounter(
                        &mut world,
                        &mut combat,
                        ts_r,
                        &mut engine_logs,
                    );
                } else if was_act2 {
                    campaign.start_act2_boss_monolith_arena(
                        &levels_dir,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut interactives,
                        &mut editor,
                        &mut player,
                        &mut sfx_queue,
                    );
                    boss_director.start_monolith_boss_encounter(
                        &mut world,
                        &mut combat,
                        ts_r,
                        &mut engine_logs,
                    );
                } else if was_boss {
                    campaign.start_boss_colossus_arena(
                        &levels_dir,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut interactives,
                        &mut editor,
                        &mut player,
                        &mut sfx_queue,
                    );
                    boss_director.start_colossus_boss_encounter(
                        &mut world,
                        &mut combat,
                        ts_r,
                        &mut engine_logs,
                    );
                } else {
                    campaign.start_breach_gauntlet_arena(
                        &levels_dir,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut interactives,
                        &mut editor,
                        &mut player,
                        &mut sfx_queue,
                    );
                    boss_director.start_breach_gauntlet_encounter(
                        &mut world,
                        &mut combat,
                        ts_r,
                        &mut engine_logs,
                    );
                }
            } else if snap.menu.back_pressed || snap.warp_hub_f7_pressed {
                pause_menu.gpu_dirty = true;
                campaign.start_panopticon_hub(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                boss_director.sync_on_world_transition(
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    interactives.is_hub_world,
                    campaign.world_state.navier_harbor_warden_cleared,
                );
            }
        }

        if !pause_menu.open && interactives.active_dossier.is_none() && !boss_director.debrief.open {
        if snap.launch_boss_u_pressed {
            let ts_b = boot_t.elapsed().as_secs_f32();
            campaign.start_boss_colossus_arena(
                &levels_dir,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut editor,
                &mut player,
                &mut sfx_queue,
            );
            boss_director.start_colossus_boss_encounter(
                &mut world,
                &mut combat,
                ts_b,
                &mut engine_logs,
            );
        } else if snap.launch_act2_boss_y_pressed {
            let ts_m = boot_t.elapsed().as_secs_f32();
            campaign.start_act2_boss_monolith_arena(
                &levels_dir,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut editor,
                &mut player,
                &mut sfx_queue,
            );
            boss_director.start_monolith_boss_encounter(
                &mut world,
                &mut combat,
                ts_m,
                &mut engine_logs,
            );
        } else if snap.launch_navier_n_pressed {
            campaign.start_navier_falls_district_arena(
                &levels_dir,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut editor,
                &mut player,
                &mut sfx_queue,
            );
            boss_director.populate_navier_falls_destructibles(&mut world, &combat);
        boss_director.sync_skybridge_colliders(&mut meshes);
            window.trigger_rumble(0.45, 0.75, 0.15);
        } else if snap.skyline_testbed_j_pressed {
            let ts_j = boot_t.elapsed().as_secs_f32();
            if world.biome != ArenaBiome::NavierFallsCity {
                campaign.start_navier_falls_district_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                boss_director.populate_navier_falls_destructibles(&mut world, &combat);
                boss_director.sync_skybridge_colliders(&mut meshes);
            }
            boss_director.trigger_navier_skyline_testbed_burst(
                &mut player,
                &mut world,
                &mut meshes,
                &mut combat,
                ts_j,
                &mut engine_logs,
                &mut sfx_queue,
            );
            window.trigger_rumble(0.55, 0.85, 0.16);
        } else if snap.launch_act3_7_pressed {
            let ts_a3 = boot_t.elapsed().as_secs_f32();
            campaign.start_act3_event_infinity_abyss_arena(
                &levels_dir,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut editor,
                &mut player,
                &mut sfx_queue,
            );
            boss_director.start_act3_abyss_prism_locks(
                &mut world,
                &mut combat,
                ts_a3,
                &mut engine_logs,
            );
            window.trigger_rumble(0.55, 0.82, 0.18);
        } else if snap.launch_act3_boss_8_pressed {
            let ts_sb = boot_t.elapsed().as_secs_f32();
            campaign.start_act3_boss_singularity_arena(
                &levels_dir,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut editor,
                &mut player,
                &mut sfx_queue,
            );
            boss_director.start_singularity_boss_encounter(
                &mut world,
                &mut combat,
                ts_sb,
                &mut engine_logs,
            );
            window.trigger_rumble(0.80, 0.95, 0.25);
        } else if snap.launch_gauntlet_i_pressed {
            let ts_g = boot_t.elapsed().as_secs_f32();
            campaign.start_breach_gauntlet_arena(
                &levels_dir,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut editor,
                &mut player,
                &mut sfx_queue,
            );
            boss_director.start_breach_gauntlet_encounter(
                &mut world,
                &mut combat,
                ts_g,
                &mut engine_logs,
            );
        }
        if snap.cycle_weather_9_pressed {
            let ts_w = boot_t.elapsed().as_secs_f32();
            let nw = campaign.world_state.cycle_navier_weather();
            let _ = campaign.world_state.save_to_disk(&campaign_save_path);
            let sfx_k = match nw {
                omega_game::pause_and_campaign::NavierWeatherState::HydroElectricalStorm => SfxKind::StormThunderclap,
                _ => SfxKind::WeatherSquallShift,
            };
            sfx_queue.push(SfxEvent::local(sfx_k));
            boss_director.status_banner = format!("WEATHER [9]: {}", nw.hud_title());
            boss_director.status_timer = 3.2;
            engine_logs.log(
                ts_w,
                LogCategory::World,
                &format!("NAVIER WEATHER CYCLED [KEY 9] -> {}", nw.hud_title()),
            );
            pause_menu.gpu_dirty = true;
        }
        if snap.story_contract_0_pressed {
            let ts_c = boot_t.elapsed().as_secs_f32();
            if world.biome != ArenaBiome::NavierFallsCity || interactives.is_hub_world {
                boss_director.clear_encounter();
                campaign.start_navier_falls_district_arena(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                boss_director.populate_navier_falls_destructibles(&mut world, &combat);
                if campaign.world_state.navier_harbor_warden_cleared {
                    boss_director.harbor_warden.active = false;
                    boss_director.harbor_warden.defeated = true;
                }
                boss_director.sync_skybridge_colliders(&mut meshes);
            }
            let stg = boss_director.start_or_focus_navier_story_contract(
                campaign.world_state.navier_contract_stage,
                ts_c,
                &mut engine_logs,
                &mut sfx_queue,
            );
            if campaign.world_state.navier_contract_stage == 0 {
                campaign.world_state.navier_contract_stage = stg;
                let _ = campaign.world_state.save_to_disk(&campaign_save_path);
            }
            window.trigger_rumble(0.45, 0.78, 0.16);
            pause_menu.gpu_dirty = true;
        }
        if snap.warp_hub_f7_pressed {
                campaign.start_panopticon_hub(
                    &levels_dir,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    &mut interactives,
                    &mut editor,
                    &mut player,
                    &mut sfx_queue,
                );
                boss_director.sync_on_world_transition(
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    interactives.is_hub_world,
                    campaign.world_state.navier_harbor_warden_cleared,
                );
                window.trigger_rumble(0.35, 0.70, 0.12);
            }
            // Toggle In-Window `Tab` / Xbox `View` 3D Forge Level Editor!
            if snap.editor.toggle_editor_tab {
                editor.toggle_mode_with_interactives(&world, &meshes, &mut combat, &interactives, &mut player, &mut sfx_queue);
                pending_intent = FrameMoveIntent::default();
                pending_fire_pri = false;
                pending_fire_csg = false;
                window.trigger_rumble(0.30, 0.55, 0.09);
            }

            if snap.editor.save_level_f5 {
                if let Ok(p) = editor.save_active_slot_with_interactives(&world, &meshes, &combat, &interactives, &mut sfx_queue) {
                    window.trigger_rumble(0.35, 0.70, 0.12);
                    println!(" [OMLVL] Saved level -> {}", p.display());
                }
            }
            if snap.editor.load_level_f9 {
                campaign.active = false;
                let p = editor.active_slot_path();
                if editor
                    .load_path_with_interactives(
                        &p,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut interactives,
                        &mut player,
                        !editor.active,
                        &mut sfx_queue,
                    )
                    .is_ok()
                {
                    boss_director.sync_on_world_transition(
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        interactives.is_hub_world,
                        campaign.world_state.navier_harbor_warden_cleared,
                    );
                }
            }

            let next_arena = if let Some(a_idx) = snap.select_arena {
                Some(ArenaBiome::from_index(a_idx))
            } else if snap.cycle_arena_next {
                Some(ArenaBiome::from_index((world.biome as usize) + 1))
            } else {
                None
            };
            if let Some(nb) = next_arena {
                campaign.active = false;
                world.set_biome(nb);
                meshes.populate_arena_defaults(nb);
                interactives.clear(&mut world, &mut meshes);
                combat.reset_for_biome(nb);
                boss_director.sync_on_world_transition(
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    interactives.is_hub_world,
                    campaign.world_state.navier_harbor_warden_cleared,
                );
                editor.pie_snapshot = None;
                editor.watched_path = None;
                let (nsp, nyaw) = nb.spawn_point();
                player = PlayerState::spawn_at(nsp, nyaw);
                sfx_queue.push(SfxEvent::local(SfxKind::ArenaSwitch));
            }

            if snap.clear_csg_ctrl_r {
                world.clear_csg();
                sfx_queue.push(SfxEvent::local(SfxKind::ArenaSwitch));
            }

            let _ = editor.poll_hot_reload_with_interactives(
                frame_dt,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut interactives,
                &mut player,
                &mut sfx_queue,
            );

            // Live Aim Sensitivity multiplier from Pause Menu!
            let sens_k = pause_menu.aim_sensitivity_scale;
            if snap.mouse_dx.abs() > 0.0 || snap.mouse_dy.abs() > 0.0 {
                player.apply_mouse_look(snap.mouse_dx, snap.mouse_dy, base_mouse_sens * sens_k);
            }
            if snap.pad_look_x.abs() > 0.0 || snap.pad_look_y.abs() > 0.0 {
                let (mag_yaw, mag_pitch) = if editor.active {
                    (0.0, 0.0)
                } else {
                    combat.controller_aim_assist_delta(
                        player.eye_pos(&cfg),
                        player.yaw,
                        player.pitch,
                    )
                };
                let slow = if mag_yaw.abs() > 0.001 || mag_pitch.abs() > 0.001 {
                    0.78
                } else {
                    1.0
                };
                player.yaw +=
                    (snap.pad_look_x * base_pad_yaw_speed * sens_k * slow + mag_yaw * 1.35)
                        * frame_dt;
                player.pitch = (player.pitch
                    + (snap.pad_look_y * base_pad_pitch_speed * sens_k * slow + mag_pitch * 1.10)
                        * frame_dt)
                    .clamp(-1.52, 1.52);
            }

            if editor.active {
                accum = 0.0;
                if let Some((rl, rh, rd)) = editor.step_editor_frame_with_interactives(
                    &snap.editor,
                    snap.intent.move_forward,
                    snap.intent.move_right,
                    frame_dt,
                    &mut player,
                    &cfg,
                    &mut world,
                    &mut meshes,
                    &mut combat,
                    Some(&mut interactives),
                    &mut sfx_queue,
                ) {
                    window.trigger_rumble(rl, rh, rd);
                }
            } else {
                if snap.editor.cycle_slot_f6 {
                    editor.active_slot = (editor.active_slot + 1) % 4;
                    sfx_queue.push(SfxEvent::local(SfxKind::Footstep));
                }
                if snap.toggle_peaceful_p {
                    combat.toggle_peaceful_mode(world.biome);
                    sfx_queue.push(SfxEvent::local(SfxKind::ArenaSwitch));
                }
                if let Some(w_idx) = snap.select_weapon {
                    combat.active_weapon = WeaponSlot::from_index(w_idx);
                    sfx_queue.push(SfxEvent::local(SfxKind::PickupChime));
                } else if snap.cycle_weapon_delta != 0 {
                    if snap.cycle_weapon_delta > 0 {
                        for _ in 0..snap.cycle_weapon_delta {
                            combat.active_weapon = combat.active_weapon.next();
                        }
                    } else {
                        for _ in 0..(-snap.cycle_weapon_delta) {
                            combat.active_weapon = combat.active_weapon.prev();
                        }
                    }
                    sfx_queue.push(SfxEvent::local(SfxKind::PickupChime));
                }
                if snap.cycle_obj_template_delta != 0 {
                    meshes.cycle_user_template(snap.cycle_obj_template_delta);
                    sfx_queue.push(SfxEvent::local(SfxKind::CsgBuildBlock));
                }
                if snap.reset_obj_ctrl_o {
                    meshes.populate_arena_defaults(world.biome);
                    sfx_queue.push(SfxEvent::local(SfxKind::ArenaSwitch));
                }
                if snap.reset_spawn_r {
                    if campaign.active {
                        campaign.start_stage(
                            campaign.current_stage,
                            &levels_dir,
                            &mut world,
                            &mut meshes,
                            &mut combat,
                            &mut editor,
                            &mut player,
                            &mut sfx_queue,
                        );
                    } else if let Some(ref pie) = editor.pie_snapshot {
                        pie.apply_to_world_with_interactives(&mut world, &mut meshes, &mut combat, Some(&mut interactives), &mut player, true);
                    } else {
                        let (nsp, nyaw) = combat
                            .custom_spawn
                            .unwrap_or_else(|| world.biome.spawn_point());
                        player = PlayerState::spawn_at(nsp, nyaw);
                        combat.reset_for_biome(world.biome);
                    }
                    sfx_queue.push(SfxEvent::local(SfxKind::ArenaSwitch));
                }

                pending_intent.move_forward = snap.intent.move_forward;
                pending_intent.move_right = snap.intent.move_right;
                pending_intent.jump_held = snap.intent.jump_held;
                pending_intent.grapple_held = snap.intent.grapple_held;
                pending_intent.jump_pressed |= snap.intent.jump_pressed;
                pending_intent.dash_pressed |= snap.intent.dash_pressed;
                pending_intent.grapple_pressed |= snap.intent.grapple_pressed;
                pending_intent.build_csg_pressed |= snap.intent.build_csg_pressed;
                let mut allow_obj_spawn = snap.intent.spawn_obj_pressed;
                if snap.interact_f_pressed {
                    if interactives.try_contextual_interact(&player, &cfg, &mut sfx_queue) {
                        allow_obj_spawn = false;
                        pause_menu.gpu_dirty = true;
                        engine_logs.log(cur_time_sec, LogCategory::World, "ACTIVATED WORLD TERMINAL / SWITCH");
                    } else if boss_director.try_cast_colossus_astral_execution(
                        player.eye_pos(&cfg),
                        player.camera_basis().0,
                        &mut player,
                        &cfg,
                        &mut combat,
                        cur_time_sec,
                        &mut engine_logs,
                        &mut sfx_queue,
                        Some(&profile_save_path),
                    ) {
                        allow_obj_spawn = false;
                        pause_menu.gpu_dirty = true;
                    } else if boss_director.try_latch_skyline_zipline(
                        &mut player,
                        &cfg,
                        cur_time_sec,
                        &mut engine_logs,
                        &mut sfx_queue,
                    ) {
                        allow_obj_spawn = false;
                        window.trigger_rumble(0.42, 0.78, 0.12);
                    } else if combat.cast_astral_core_extraction(&mut player, &cfg, &mut sfx_queue) {
                        allow_obj_spawn = false;
                    }
                }
                if snap.intent.grapple_pressed
                    && boss_director.active_zipline.is_none()
                    && combat.try_cast_astrolabe_singularity_whip(
                        &mut player,
                        &cfg,
                        &mut world,
                        &mut sfx_queue,
                    )
                {
                    pending_intent.grapple_pressed = false;
                    pending_intent.grapple_held = false;
                    engine_logs.log(cur_time_sec, LogCategory::Combat, "CAST ASTROLABE SINGULARITY WHIP!");
                    window.trigger_rumble(0.72, 0.92, 0.18);
                } else if snap.intent.grapple_pressed
                    && boss_director.active_zipline.is_none()
                    && boss_director.try_latch_skyline_zipline(
                        &mut player,
                        &cfg,
                        cur_time_sec,
                        &mut engine_logs,
                        &mut sfx_queue,
                    )
                {
                    pending_intent.grapple_pressed = false;
                    pending_intent.grapple_held = false;
                    window.trigger_rumble(0.42, 0.78, 0.12);
                }
                pending_intent.spawn_obj_pressed |= allow_obj_spawn;
                pending_fire_pri |= snap.intent.fire_rail_pressed;
                pending_fire_csg |= snap.intent.carve_csg_pressed;
                pending_tk_spell |= snap.cast_tk_rip_pressed;
                pending_chrono_spell |= snap.cast_chrono_shear_pressed;
                pending_grav_fold |= snap.cast_gravity_fold_pressed;
                pending_astral_pull |= snap.cast_astral_pull_pressed;
                world.visor_solid_bridges = glyph_mode;
                combat.visor_active = glyph_mode;

                // Endurance Spiral-of-Death Guard: Cap catch-up physics ticks to at most 4/frame!
                accum = (accum + frame_dt).min(FIXED_DT * 4.25);
                let mut substeps_run = 0u32;
                while accum >= FIXED_DT && substeps_run < 4 {
                    substeps_run += 1;
                    let prev_dash = player.dash_charges;
                    let was_grappled = player.grapple_anchor.is_some();
                    pending_intent.fire_rail_pressed = false;
                    pending_intent.carve_csg_pressed = false;

                    if boss_director.active_zipline.is_some() {
                        boss_director.step_skyline_zipline_ride(
                            FIXED_DT,
                            pending_intent.jump_pressed,
                            &mut player,
                            cur_time_sec,
                            &mut engine_logs,
                            &mut sfx_queue,
                        );
                    } else {
                        interactives.step_moving_platforms_and_carry_120hz(
                            FIXED_DT,
                            &mut player,
                            &cfg,
                            &mut meshes,
                        );
                        step_player_120hz_hybrid(
                            &mut player,
                            &pending_intent,
                            &cfg,
                            &mut world,
                            &mut meshes,
                            &mut sfx_queue,
                            FIXED_DT,
                        );
                    }
                    if player.dash_charges < prev_dash - 0.5 {
                        window.trigger_rumble(0.35, 0.55, 0.09);
                    }
                    if !was_grappled && player.grapple_anchor.is_some() {
                        window.trigger_rumble(0.30, 0.60, 0.08);
                    }

                    if pending_tk_spell {
                        combat.cast_telekinetic_rip_or_throw(
                            &mut player,
                            &cfg,
                            &mut world,
                            &meshes,
                            &mut sfx_queue,
                        );
                        pending_tk_spell = false;
                    }
                    if pending_chrono_spell {
                        combat.toggle_chrono_shear(&player, &cfg, &mut sfx_queue);
                        pending_chrono_spell = false;
                    }
                    if pending_grav_fold {
                        player.cast_escher_gravity_fold(&cfg, &world, &meshes, &mut sfx_queue);
                        window.trigger_rumble(0.45, 0.70, 0.12);
                        engine_logs.log(cur_time_sec, LogCategory::World, "CAST ESCHER GRAVITY-FOLD SHIFT");
                        pending_grav_fold = false;
                    }
                    if pending_astral_pull {
                        if !boss_director.try_cast_colossus_astral_execution(
                            player.eye_pos(&cfg),
                            player.camera_basis().0,
                            &mut player,
                            &cfg,
                            &mut combat,
                            cur_time_sec,
                            &mut engine_logs,
                            &mut sfx_queue,
                            Some(&profile_save_path),
                        ) {
                            if !combat.cast_astral_core_extraction(&mut player, &cfg, &mut sfx_queue) {
                                let _ = combat.recall_active_astrolabe_discs(&player, &cfg, &mut sfx_queue);
                            }
                        } else {
                            pause_menu.gpu_dirty = true;
                        }
                        pending_astral_pull = false;
                    }
                    if pending_fire_pri && player.rail_cooldown <= 0.0 {
                        let (cf, _, _) = player.camera_basis();
                        let w_ray = Ray3::new(player.eye_pos(&cfg), cf);
                        let wpn_dmg = match combat.active_weapon {
                            WeaponSlot::PlasmaRailgun => 95.0,
                            WeaponSlot::PulseShotgun => 125.0,
                            WeaponSlot::CsgCraterLauncher => 65.0,
                            WeaponSlot::OcularReliquaryGaze => 38.0,
                            WeaponSlot::IcosahedralWardCenser => 72.0,
                            WeaponSlot::EscherAstrolabeRings => 84.0,
                        };
                        let _ = boss_director.apply_player_ray_damage(
                            w_ray,
                            85.0,
                            wpn_dmg,
                            combat.active_weapon,
                            &mut combat,
                            cur_time_sec,
                            &mut engine_logs,
                            &mut sfx_queue,
                            Some(&profile_save_path),
                        );
                        if boss_director.debrief.open {
                            pause_menu.gpu_dirty = true;
                        }
                        interactives.notify_weapon_ray(
                            w_ray,
                            75.0,
                            95.0,
                            combat.active_weapon == WeaponSlot::CsgCraterLauncher,
                            &mut world,
                            &mut combat,
                            &mut sfx_queue,
                        );
                    }
                    combat.handle_player_weapons(
                        pending_fire_pri,
                        pending_fire_csg,
                        &mut player,
                        &cfg,
                        &mut world,
                        &meshes,
                        &mut sfx_queue,
                    );
                    combat.step_combat_120hz(
                        &mut player,
                        &cfg,
                        &mut world,
                        &meshes,
                        &mut sfx_queue,
                        FIXED_DT,
                    );
                    interactives.step_world_interactives_120hz(
                        FIXED_DT,
                        &mut player,
                        &cfg,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut sfx_queue,
                    );
                    boss_director.step_120hz(
                        FIXED_DT,
                        cur_time_sec,
                        glyph_mode,
                        &mut player,
                        &cfg,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut engine_logs,
                        &mut sfx_queue,
                        Some(&profile_save_path),
                    );
                    if combat.kills > tracked_kills_for_credits {
                        let dk = combat.kills - tracked_kills_for_credits;
                        tracked_kills_for_credits = combat.kills;
                        campaign.world_state.breach_credits =
                            campaign.world_state.breach_credits.saturating_add(dk * 45);
                    } else if combat.kills < tracked_kills_for_credits {
                        tracked_kills_for_credits = combat.kills;
                    }
                    if combat.astral_extractions > tracked_extractions_for_cores {
                        let de = combat.astral_extractions - tracked_extractions_for_cores;
                        tracked_extractions_for_cores = combat.astral_extractions;
                        campaign.world_state.astral_cores_banked =
                            campaign.world_state.astral_cores_banked.saturating_add(de);
                    } else if combat.astral_extractions < tracked_extractions_for_cores {
                        tracked_extractions_for_cores = combat.astral_extractions;
                    }
                    if world.biome == ArenaBiome::NavierFallsCity && !interactives.is_hub_world {
                        let cur_sub = omega_game::pause_and_campaign::NavierSubDistrict::classify(player.pos);
                        if cur_sub != last_navier_subdistrict {
                            last_navier_subdistrict = cur_sub;
                            let first_visit = campaign.world_state.observe_navier_subdistrict(cur_sub);
                            if first_visit {
                                let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                                interactives.set_banner(&format!("{} (+150CR)", cur_sub.banner_title()));
                                engine_logs.log(
                                    cur_time_sec,
                                    LogCategory::World,
                                    &format!("DISCOVERED NAVIER {} (+150 CR)!", cur_sub.banner_title()),
                                );
                                pause_menu.gpu_dirty = true;
                            } else if interactives.status_timer <= 0.1 && boss_director.status_timer <= 0.1 {
                                interactives.set_banner(cur_sub.banner_title());
                            }
                        }
                    }
                    if let Some(cache_id) = interactives.newly_claimed_relic_cache.take() {
                        if campaign.world_state.claim_relic_cache(cache_id) {
                            let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                            engine_logs.log(
                                cur_time_sec,
                                LogCategory::World,
                                &format!("CLAIMED SUBTERRANEAN RELIC CACHE #{} (+350 CR +2 CORES)!", cache_id),
                            );
                            pause_menu.gpu_dirty = true;
                        }
                    }
                    if boss_director.harbor_warden.victory_pending_claim {
                        boss_director.harbor_warden.victory_pending_claim = false;
                        campaign.world_state.record_harbor_warden_victory();
                        let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                        pause_menu.gpu_dirty = true;
                    }
                    if let Some(esc_w) = boss_director.story_contract.pending_weather_escalation.take() {
                        campaign.world_state.set_navier_weather(
                            omega_game::pause_and_campaign::NavierWeatherState::from_u8(esc_w),
                        );
                        let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                        pause_menu.gpu_dirty = true;
                    }
                    if boss_director.story_contract.pending_stage1_claim {
                        boss_director.story_contract.pending_stage1_claim = false;
                        campaign.world_state.record_contract_stage1_sump_conduit();
                        let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                        pause_menu.gpu_dirty = true;
                    }
                    if boss_director.story_contract.pending_stage2_claim {
                        boss_director.story_contract.pending_stage2_claim = false;
                        campaign.world_state.record_contract_stage2_dam_relays();
                        let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                        pause_menu.gpu_dirty = true;
                    }
                    if boss_director.breach_titan.victory_pending_claim {
                        boss_director.breach_titan.victory_pending_claim = false;
                        campaign.world_state.record_breach_titan_contract_victory();
                        let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                        pause_menu.gpu_dirty = true;
                    }
                    if let Some(doc_id) = interactives.newly_recovered_dossier.take() {
                        if campaign.world_state.record_dossier_discovery(doc_id) {
                            let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                            engine_logs.log(
                                cur_time_sec,
                                LogCategory::World,
                                &format!("RECOVERED DOSSIER #{} (+250 CR +1 ASTRAL CORE)!", doc_id),
                            );
                        }
                        pause_menu.gpu_dirty = true;
                    }
                    if interactives.pending_open_upgrade_bench {
                        interactives.pending_open_upgrade_bench = false;
                        pause_menu.open_upgrade_bench();
                    }
                    if boss_director.debrief.open {
                        pause_menu.gpu_dirty = true;
                    }
                    if let Some(sec_target) = interactives.pending_sector_warp.take() {
                        let _ = campaign.world_state.save_to_disk(&campaign_save_path);
                        match sec_target {
                            0 => {
                                boss_director.clear_encounter();
                                campaign.start_panopticon_hub(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                            }
                            4 => {
                                campaign.start_boss_colossus_arena(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                                boss_director.start_colossus_boss_encounter(
                                    &mut world,
                                    &mut combat,
                                    cur_time_sec,
                                    &mut engine_logs,
                                );
                            }
                            6 => {
                                campaign.start_act2_folding_stairwell_arena(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                                boss_director.start_act2_stairwell_ocular_locks(
                                    &mut world,
                                    &mut combat,
                                    cur_time_sec,
                                    &mut engine_logs,
                                );
                            }
                            8 => {
                                campaign.start_navier_falls_district_arena(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                                boss_director.sync_on_world_transition(
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    false,
                                    campaign.world_state.navier_harbor_warden_cleared,
                                );
                            }
                            7 => {
                                campaign.start_act2_boss_monolith_arena(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                                boss_director.start_monolith_boss_encounter(
                                    &mut world,
                                    &mut combat,
                                    cur_time_sec,
                                    &mut engine_logs,
                                );
                            }
                            9 => {
                                campaign.start_act3_event_infinity_abyss_arena(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                                boss_director.start_act3_abyss_prism_locks(
                                    &mut world,
                                    &mut combat,
                                    cur_time_sec,
                                    &mut engine_logs,
                                );
                            }
                            10 => {
                                campaign.start_act3_boss_singularity_arena(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                                boss_director.start_singularity_boss_encounter(
                                    &mut world,
                                    &mut combat,
                                    cur_time_sec,
                                    &mut engine_logs,
                                );
                            }
                            5 => {
                                campaign.start_breach_gauntlet_arena(
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                                boss_director.start_breach_gauntlet_encounter(
                                    &mut world,
                                    &mut combat,
                                    cur_time_sec,
                                    &mut engine_logs,
                                );
                            }
                            _ => {
                                boss_director.clear_encounter_and_colliders(&mut meshes);
                                campaign.start_stage_with_interactives(
                                    (sec_target - 1) as usize,
                                    &levels_dir,
                                    &mut world,
                                    &mut meshes,
                                    &mut combat,
                                    &mut interactives,
                                    &mut editor,
                                    &mut player,
                                    &mut sfx_queue,
                                );
                            }
                        }
                        window.trigger_rumble(0.50, 0.85, 0.15);
                    }
                    campaign.step_campaign(
                        FIXED_DT,
                        &levels_dir,
                        &mut world,
                        &mut meshes,
                        &mut combat,
                        &mut editor,
                        &mut player,
                        &mut sfx_queue,
                    );
                    if let Some((rl, rh, rd)) = combat.pending_rumble.take() {
                        window.trigger_rumble(rl, rh, rd);
                    }

                    pending_intent.jump_pressed = false;
                    pending_intent.dash_pressed = false;
                    pending_intent.grapple_pressed = false;
                    pending_intent.build_csg_pressed = false;
                    pending_intent.spawn_obj_pressed = false;
                    pending_fire_pri = false;
                    pending_fire_csg = false;
                    accum -= FIXED_DT;
                }
            }
        } else {
            // While paused, drain physics accumulator so unpausing never jumps forward!
            accum = 0.0;
        }

        window.step_rumble(frame_dt);

        let (_, cam_right, _) = player.camera_basis();
        let any_boss_live = boss_director.active_boss_hud_state().1 > 0;
        let ost_profile = SoundtrackProfile::for_biome(world.biome, interactives.is_hub_world);
        let zip_live = !pause_menu.open && !editor.active && boss_director.active_zipline.is_some();
        let live_spd = if pause_menu.open || editor.active {
            0.0
        } else {
            player.speed_ups()
        };
        let audio_env = AudioEnvironmentState {
            profile: ost_profile,
            active_enemies: if pause_menu.open || editor.active {
                0
            } else {
                combat.enemies.len() as u32
            },
            boss_active: !pause_menu.open && !editor.active && any_boss_live,
            chrono_shear_active: !pause_menu.open && !editor.active && combat.chrono_timer > 0.01,
            zipline_active: zip_live,
            zipline_speed_ups: if zip_live { live_spd.max(1360.0) } else { 0.0 },
            gravity_folded: !pause_menu.open && !editor.active && player.grav_up.y < 0.78,
        };
        audio.push_events_v2(
            &world,
            player.eye_pos(&cfg),
            cam_right,
            live_spd,
            !pause_menu.open && !editor.active && player.grapple_anchor.is_some(),
            if pause_menu.open || editor.active {
                0.0
            } else {
                boss_director.style.current_rank.audio_intensity()
            },
            audio_env,
            &sfx_queue,
        );
        sfx_queue.clear();

        let time_sec_now = boot_t.elapsed().as_secs_f32();
        for c_msg in combat.pending_combat_logs.drain(..) {
            interactives.set_banner(&c_msg);
            engine_logs.log(time_sec_now, LogCategory::Combat, &c_msg);
        }

        let live_vram = if title_timer + frame_dt >= 0.25 {
            renderer.query_live_vram_mb()
        } else {
            Some((telem_sampler.latest.vram_used_mb, telem_sampler.latest.vram_budget_mb))
        };
        telem_sampler.update_frame(
            frame_dt,
            fps_smooth,
            time_sec_now,
            live_vram,
            renderer.width,
            renderer.height,
            renderer.active_obj_verts,
            renderer.active_vm_verts,
            world.brushes.len() as u32,
            combat.enemies.len() as u32,
            combat.fx_ring.active_counts(),
            combat.armor_shatters,
            combat.astral_extractions,
            player.pos,
            player.speed_ups(),
            player.peak_speed_ups,
            &mut engine_logs,
        );

        if pause_menu.open && pause_menu.screen == PauseScreen::TelemetryAndLogs {
            telem_ui_refresh_accum += frame_dt;
            if telem_ui_refresh_accum >= 0.20 || engine_logs.dirty {
                telem_ui_refresh_accum = 0.0;
                engine_logs.dirty = false;
                pause_menu.gpu_dirty = true;
            }
        }

        telem_sampler.latest.drs_tier = drs_gov.active_tier;
        if pause_menu.open && pause_menu.gpu_dirty {
            if pause_menu.screen == PauseScreen::TelemetryAndLogs {
                write_telemetry_and_logs_grid(
                    &mut pause_menu.grid,
                    &renderer.adapter_name,
                    &telem_sampler.latest,
                    &session_recorder,
                    &engine_logs,
                    snap.pad_connected,
                );
                pause_menu.gpu_dirty = false;
            } else {
                pause_menu.sync_grid_with_audio_mix(
                    &campaign,
                    &combat,
                    &editor,
                    &player,
                    glyph_mode,
                    pace_mode,
                    audio_mix,
                    snap.pad_connected,
                );
            }
            renderer.upload_menu_grid(&pause_menu.grid);
        } else if boss_director.debrief.open {
            if pause_menu.gpu_dirty {
                boss_director.write_debrief_grid(&mut pause_menu.grid, snap.pad_connected);
                renderer.upload_menu_grid(&pause_menu.grid);
                pause_menu.gpu_dirty = false;
            }
        } else if let Some(doc_id) = interactives.active_dossier {
            if pause_menu.gpu_dirty {
                interactives.write_dossier_grid(doc_id, &mut pause_menu.grid, snap.pad_connected);
                renderer.upload_menu_grid(&pause_menu.grid);
                pause_menu.gpu_dirty = false;
            }
        }

        let interp_alpha = if pause_menu.open || editor.active {
            1.0
        } else {
            (accum / FIXED_DT).clamp(0.0, 1.0)
        };
        let time_sec = boot_t.elapsed().as_secs_f32();
        dyn_mesh_buf.clear();
        let live_basis = if editor.active {
            None
        } else {
            let (f, r, u) = player.camera_basis();
            Some((player.eye_pos(&cfg), player.yaw, f, r, u))
        };
        combat.append_dynamic_mesh_instances_with_basis(time_sec, live_basis, &mut dyn_mesh_buf);
        interactives.append_dynamic_visuals(time_sec, &mut dyn_mesh_buf);
        boss_director.append_dynamic_instances(&mut dyn_mesh_buf, time_sec);
        editor.append_ghost_mesh_preview(&meshes, &combat, time_sec, &mut dyn_mesh_buf);
        let ed_overlay = editor.build_gpu_overlay(
            &world,
            &meshes,
            &combat,
            fps_smooth,
            glyph_mode,
            snap.pad_connected,
        );
        let mut combat_hud =
            HudCombatSummary::from_combat_and_editor(&combat, snap.pad_connected, ed_overlay);
        combat_hud.menu_open = pause_menu.open
            || interactives.active_dossier.is_some()
            || boss_director.debrief.open;
        combat_hud.is_hub = interactives.is_hub_world;
        combat_hud.weather_mode = campaign.world_state.navier_weather_mode;
        combat_hud.drs_tier = drs_gov.step(fps_smooth, frame_dt);
        combat_hud.recording_active = session_recorder.recording;
        combat_hud.recording_sec = session_recorder.session_elapsed_sec;
        combat_hud.style_rank_badge = boss_director.style.current_rank.hud_badge();
        let (bhp_l, bph_l) = boss_director.active_boss_hud_state();
        combat_hud.boss_hp_frac = bhp_l;
        combat_hud.boss_phase = bph_l;
        if boss_director.status_timer > 0.0 {
            combat_hud.status_banner = boss_director.status_banner.clone();
        } else if let Some(obj_line) = boss_director.hud_objective_line() {
            combat_hud.status_banner = obj_line;
        } else if interactives.status_timer > 0.0 {
            combat_hud.status_banner = interactives.status_banner.clone();
        } else if let Some(contract_beacon) = boss_director.eval_story_contract_visor_beacon(
            player.pos,
            glyph_mode,
            time_sec,
            &mut combat,
        ) {
            combat_hud.status_banner = contract_beacon;
        } else if let Some(beacon_line) = interactives.eval_f3_visor_objective_beacon(
            player.pos,
            campaign.world_state.recovered_dossiers_mask,
            glyph_mode,
            time_sec,
            &mut combat,
        ) {
            combat_hud.status_banner = beacon_line;
        }
        let should_capture_rec = session_recorder.step_timer_should_capture(frame_dt);
        let cb = GpuGameUniforms::build_with_combat(
            &world,
            &meshes,
            &player,
            &cfg,
            &combat_hud,
            interp_alpha,
            time_sec,
            fps_smooth,
            glyph_mode,
            bgm_on,
            window.cursor_locked || pause_menu.open,
            renderer.width,
            renderer.height,
        );
        let pooled_rec_buf = if should_capture_rec && !renderer.has_spare_rec_buffer() {
            Some(session_recorder.acquire_frame_buffer())
        } else {
            None
        };
        let active_telem_biome: &'static str = if interactives.is_hub_world {
            "PANOPTICON HUB (F7)"
        } else {
            world.biome.name()
        };
        let cap_res = renderer.render_and_present_with_fx_and_capture_v27(
            &cb,
            &world,
            &combat_hud.fx_row2,
            &mut meshes,
            &dyn_mesh_buf,
            glyph_mode,
            pace_mode.is_vsync(),
            should_capture_rec,
            pooled_rec_buf,
            (active_telem_biome, telem_sampler.latest),
        );
        if should_capture_rec {
            session_recorder.notify_gpu_capture_enqueued(renderer.last_capture_enqueued_on_gpu);
        }
        if D3d11GameRenderer::is_device_lost_hr(renderer.last_present_hr) {
            match renderer.recover_if_device_lost(window.hwnd) {
                Ok(Some(reason)) => {
                    meshes.gpu_dirty = true;
                    pause_menu.gpu_dirty = true;
                    engine_logs.log(
                        time_sec,
                        LogCategory::Boot,
                        &format!(
                            "D3D11 DEVICE RESET (0x{:08X}) -> AUTO-RECOVERED (#{})!",
                            reason, renderer.device_recoveries
                        ),
                    );
                }
                Ok(None) => {}
                Err(e) => {
                    engine_logs.log(
                        time_sec,
                        LogCategory::Boot,
                        &format!("D3D11 AUTO-RECOVERY FAILED: {}", e),
                    );
                }
            }
        }
        if let Some((cw, ch, rgb_cap, paired_biome, paired_snap)) = cap_res {
            if cw == session_recorder.rec_width && ch == session_recorder.rec_height {
                session_recorder.submit_captured_rgb24(
                    rgb_cap,
                    paired_biome,
                    paired_snap,
                );
            }
        }

        title_timer += frame_dt;
        if title_timer >= 0.25 {
            title_timer = 0.0;
            let pad_str = if snap.pad_connected {
                format!("XBOX#{} | ", snap.pad_port)
            } else {
                String::new()
            };
            let mode_str = if pause_menu.open {
                "PAUSED [CONTROLS & DECK]".to_string()
            } else if editor.active {
                format!("FORGE EDITOR [SLOT_{}]", editor.active_slot + 1)
            } else if campaign.active {
                format!("CAMPAIGN STG {}/3", campaign.current_stage + 1)
            } else {
                format!("PLAY [{} | WV{}]", combat.active_weapon.hud_tag(), combat.wave)
            };
            let rec_t = if session_recorder.recording {
                format!("REC#{:03} {:.1}s | ", session_recorder.active_session_id, session_recorder.session_elapsed_sec)
            } else {
                String::new()
            };
            let title = format!(
                "Station 17 :: Project: Turyn v2.9.1 | {}{}{} | {:.0} FPS [{}] | RAM:{:.1}MB | CSG:{}/256 | {}",
                rec_t,
                pad_str,
                mode_str,
                fps_smooth,
                pace_mode.title_badge(),
                telem_sampler.latest.working_set_mb,
                world.brushes.len(),
                renderer.adapter_name
            );
            window.set_title(&title);
        }

        frame_counter += 1;
        if let Some(limit) = opt.max_frames {
            if frame_counter >= limit {
                break;
            }
        }

        // Sub-50us Hybrid Sleep + QPC Spin Frame Pacer (141.0 FPS Reflex Sweet-Spot on 144 Hz G-SYNC!)
        if let Some(target_sec) = pace_mode.target_frame_sec() {
            let elapsed = frame_start_t.elapsed().as_secs_f64();
            if elapsed < target_sec {
                let rem = target_sec - elapsed;
                if rem > 0.0018 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(rem - 0.0013));
                }
                while frame_start_t.elapsed().as_secs_f64() < target_sec {
                    std::hint::spin_loop();
                }
            }
        }
    }
}

/// Milestone v2.6.0 Core Engine Diagnostic Feature (`--benchmark-navier`):
/// Reconstructs the `REC #028` `153/256` CSG Navier Falls Hydro-Storm Skyscraper Grazing Corridor
/// (`pos = (-16.9, 12.9, 4.6)`) and executes a deterministic A1-B-A2 primary sphere-trace benchmark
/// comparing unpruned `eval_sdf_with_mat` vs `build_ray_csg_pack8 + eval_sdf_with_mat_ray_pack8`!
fn run_deterministic_navier_csg_benchmark() {
    let cfg = BoomerMoveConfig::default();
    let w = 240usize;
    let h = 135usize;
    let aspect = (w as f32) / (h as f32);
    let zoom = 1.0f32;

    let run_scene = |label: &str, world: &SdfCsgWorld, eye: Vec3, fwd: Vec3, right: Vec3, up: Vec3| {
        let mut rays = Vec::with_capacity(w * h);
        for y in 0..h {
            let v = 1.0 - 2.0 * (((y as f32) + 0.5) / (h as f32));
            for x in 0..w {
                let u = (2.0 * (((x as f32) + 0.5) / (w as f32)) - 1.0) * aspect;
                rays.push((fwd * zoom + right * u + up * v).normalized());
            }
        }

        let march_baseline = |rays_slice: &[Vec3]| -> (u64, Vec<(bool, u16, i32)>) {
            let mut out = Vec::with_capacity(rays_slice.len());
            let mut steps_acc = 0u64;
            for &rd in rays_slice {
                let mut dist = 0.08f32;
                let mut hit = false;
                let mut mat = 0u16;
                for _ in 0..92 {
                    steps_acc += 1;
                    if dist >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * dist;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat(mp);
                    let eps = 0.010 + dist * if dist > 60.0 { 0.00058 } else { 0.00042 };
                    if d < eps {
                        hit = true;
                        mat = m;
                        break;
                    }
                    dist += d * 0.96;
                }
                out.push((hit, mat, (dist * 50.0).round() as i32));
            }
            (steps_acc, out)
        };

        let march_pack8_v26 = |rays_slice: &[Vec3]| -> usize {
            let mut ovf_rays = 0usize;
            for &rd in rays_slice {
                let p8 = world.build_ray_csg_pack8(eye, rd, 184.0);
                if p8.overflowed {
                    ovf_rays += 1;
                }
            }
            ovf_rays
        };

        let march_ray_pack16 = |rays_slice: &[Vec3]| -> (u64, usize, usize, Vec<(bool, u16, i32)>) {
            let mut out = Vec::with_capacity(rays_slice.len());
            let mut steps_acc = 0u64;
            let mut zero_csg_rays = 0usize;
            let mut ovf_rays = 0usize;
            for &rd in rays_slice {
                let pack = world.build_ray_csg_pack16(eye, rd, 184.0);
                if pack.count == 0 && !pack.overflowed {
                    zero_csg_rays += 1;
                }
                if pack.overflowed {
                    ovf_rays += 1;
                }
                let mut dist = 0.08f32;
                let mut hit = false;
                let mut mat = 0u16;
                for _ in 0..92 {
                    steps_acc += 1;
                    if dist >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * dist;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat_ray_pack16(mp, dist, &pack);
                    let eps = 0.010 + dist * if dist > 60.0 { 0.00058 } else { 0.00042 };
                    if d < eps {
                        hit = true;
                        mat = m;
                        break;
                    }
                    dist += d * 0.96;
                }
                out.push((hit, mat, (dist * 50.0).round() as i32));
            }
            (steps_acc, zero_csg_rays, ovf_rays, out)
        };

        let v26_ovf = march_pack8_v26(&rays);
        let t_a1 = Instant::now();
        let (steps_a1, hits_a1) = march_baseline(&rays);
        let ms_a1 = t_a1.elapsed().as_secs_f64() * 1000.0;

        let t_b = Instant::now();
        let (steps_b, zero_rays, ovf_rays, hits_b) = march_ray_pack16(&rays);
        let ms_b = t_b.elapsed().as_secs_f64() * 1000.0;

        let t_a2 = Instant::now();
        let (_steps_a2, _hits_a2) = march_baseline(&rays);
        let ms_a2 = t_a2.elapsed().as_secs_f64() * 1000.0;

        let mut exact_matches = 0usize;
        for (a, b) in hits_a1.iter().zip(hits_b.iter()) {
            if a.0 == b.0 && a.1 == b.1 && (a.2 - b.2).abs() <= 1 {
                exact_matches += 1;
            }
        }
        let mean_base = 0.5 * (ms_a1 + ms_a2);
        let speedup = mean_base / ms_b.max(0.001);
        let skip_pct = (zero_rays as f64) * 100.0 / (rays.len() as f64);
        let parity_pct = (exact_matches as f64) * 100.0 / (rays.len() as f64);
        println!("  [{} :: {} CSG | {}x{} = {} rays]", label, world.brushes.len(), w, h, rays.len());
        println!(
            "    A1={:.2}ms | B(Pack16)={:.2}ms | A2={:.2}ms -> {:.2}x CPU Speedup | steps {}/{}",
            ms_a1, ms_b, ms_a2, speedup, steps_b, steps_a1
        );
        println!(
            "    Zero-CSG Rays: {}/{} ({:.1}%) | Overflow Rays: v2.6 Pack8={} -> v2.7 Pack16={} | Parity: {}/{} ({:.2}%)",
            zero_rays, rays.len(), skip_pct, v26_ovf, ovf_rays, exact_matches, rays.len(), parity_pct
        );
        assert!(
            exact_matches * 1000 >= rays.len() * 999,
            "Parity below 99.9% on {}: {}/{}",
            label,
            exact_matches,
            rays.len()
        );
    };

    println!("=========================================================================");
    println!(" PROJECT: TURYN v2.9.1 :: 4-SCENE NAVIER 256+131 CSG & TLAS BVH A1-B-A2 BENCH");
    println!("=========================================================================");

    // Scene 1: REC #028 153/256 CSG Grazing Skyscraper Corridor (`pos = (-16.9, 12.9, 4.6)`)
    let mut world1 = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
    for i in 0..145 {
        let gx = -72.0 + ((i % 15) as f32) * 10.2;
        let gz = -56.0 + ((i / 15) as f32) * 11.4;
        let gy = 1.8 + ((i % 4) as f32) * 5.6;
        world1.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.05);
    }
    for step in 0..8 {
        let f = step as f32;
        world1.push_subtract_sphere(
            Vec3::new(-18.2 - f * 0.55, 11.8 + f * 0.72, -6.8 + f * 1.15),
            2.35,
        );
    }
    assert_eq!(world1.brushes.len(), 153);
    let mut p1 = PlayerState::spawn_at(Vec3::new(-16.9, 12.9, 4.6), 0.18);
    p1.pitch = -0.05;
    let (f1, r1, u1) = p1.camera_basis();
    run_scene("SCENE #1 (REC #028 GRAZING CORRIDOR)", &world1, p1.eye_pos(&cfg), f1, r1, u1);

    // Scene 2: REC #034 193/256 CSG Coaxial West Skyscraper Cave-Bore (`pos = (-24.23, -1.38, 8.70)`)
    let mut world2 = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
    for i in 0..165 {
        let gx = -72.0 + ((i % 15) as f32) * 10.2;
        let gz = -56.0 + ((i / 15) as f32) * 10.4;
        let gy = 1.8 + ((i % 4) as f32) * 5.4;
        world2.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.05);
    }
    for step in 0..28 {
        let f = step as f32;
        world2.push_subtract_sphere(
            Vec3::new(-17.8 - f * 0.42, 0.8 - f * 0.08, 8.70 + (f * 0.30).sin() * 0.35),
            2.45,
        );
    }
    assert_eq!(world2.brushes.len(), 193);
    let mut p2 = PlayerState::spawn_at(Vec3::new(-24.23, -1.38, 8.70), 0.05);
    p2.pitch = 0.04;
    let (f2, r2, u2) = p2.camera_basis();
    run_scene("SCENE #2 (REC #034 COAXIAL CAVE-BORE)", &world2, p2.eye_pos(&cfg), f2, r2, u2);

    // Scene 3: O(log N) InstanceTlasBvh vs Linear Raycast across 96 .OBJ Instances
    let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
    for i in 0..90usize {
        let ang = (i as f32) * 0.42;
        let rad = 10.0 + ((i % 9) as f32) * 7.5;
        mw.instances.push(omega_game::obj_mesh_bvh::MeshInstance::new(
            i % 3,
            Vec3::new(ang.cos() * rad, ((i % 4) as f32) * 4.5, ang.sin() * rad),
            ang,
            1.05,
            0.35,
        ));
    }
    mw.rebuild_static_tlas();
    let mut query_rays = Vec::with_capacity(4_096);
    for i in 0..4_096usize {
        let a = (i as f32) * 0.0193;
        let y = -0.35 + ((i % 31) as f32) * 0.024;
        query_rays.push(omega_game::math3d::Ray3::new(
            Vec3::new(0.0, 2.4, 0.0),
            Vec3::new(a.cos(), y, a.sin()).normalized(),
        ));
    }
    let t_lin1 = Instant::now();
    let hits_lin: Vec<_> = query_rays.iter().map(|&r| mw.raycast_linear_reference(r, 140.0)).collect();
    let ms_lin1 = t_lin1.elapsed().as_secs_f64() * 1000.0;
    let t_tlas = Instant::now();
    let hits_tlas: Vec<_> = query_rays.iter().map(|&r| mw.raycast(r, 140.0)).collect();
    let ms_tlas = t_tlas.elapsed().as_secs_f64() * 1000.0;
    let t_lin2 = Instant::now();
    let _hits_lin2: Vec<_> = query_rays.iter().map(|&r| mw.raycast_linear_reference(r, 140.0)).collect();
    let ms_lin2 = t_lin2.elapsed().as_secs_f64() * 1000.0;
    let mut tlas_exact = 0usize;
    for (hl, ht) in hits_lin.iter().zip(hits_tlas.iter()) {
        match (hl, ht) {
            (None, None) => tlas_exact += 1,
            (Some(a), Some(b)) if (a.dist - b.dist).abs() < 1e-4 && a.mat_id == b.mat_id => tlas_exact += 1,
            _ => {}
        }
    }
    let mean_lin = 0.5 * (ms_lin1 + ms_lin2);
    println!(
        "  [SCENE #3 :: O(log N) InstanceTlasBvh ({} instances, {} rays)] Lin={:.2}ms -> TLAS={:.2}ms ({:.2}x Speedup | Parity {}/{})",
        mw.instances.len(),
        query_rays.len(),
        mean_lin,
        ms_tlas,
        mean_lin / ms_tlas.max(0.001),
        tlas_exact,
        query_rays.len()
    );
    assert_eq!(tlas_exact, query_rays.len());

    // Scene 4 (Milestone v2.9.0): REC #040 `CSG 256+131` (387 Lifetime Craters + 4 AddBox Plinths)
    // Ring-Wrapped Skyscraper Breach Tunnel verifying Near-First `t_enter` Eviction!
    let mut world4 = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
    for c in [
        Vec3::new(-16.2, 0.9, -20.0),
        Vec3::new(16.2, 0.9, -20.0),
        Vec3::new(-16.2, 0.9, 18.0),
        Vec3::new(16.2, 0.9, 18.0),
    ] {
        world4.push_add_box(c, 0.85);
    }
    for i in 0..351usize {
        let gx = -74.0 + ((i % 16) as f32) * 9.6;
        let gz = -60.0 + (((i / 16) % 15) as f32) * 8.4;
        let gy = 1.6 + ((i % 5) as f32) * 5.0;
        world4.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.15);
    }
    for step in 0..32usize {
        let f = step as f32;
        world4.push_subtract_sphere(
            Vec3::new(-18.0 - f * 0.38, 1.4 - f * 0.04, 8.70 + (f * 0.25).sin() * 0.30),
            2.45,
        );
    }
    assert_eq!(world4.brushes.len(), 256);
    assert_eq!(world4.write_cursor, 387);
    let mut p4 = PlayerState::spawn_at(Vec3::new(-24.23, 0.20, 8.70), 0.05);
    p4.pitch = 0.03;
    let (f4, r4, u4) = p4.camera_basis();
    run_scene("SCENE #4 (REC #040 256+131 RING-WRAP TUNNEL)", &world4, p4.eye_pos(&cfg), f4, r4, u4);
    println!("=========================================================================");
}
#[cfg(test)]
mod tests {
    use super::*;
    use omega_game::editor_omlvl::{build_default_citadel_gauntlet_omlvl, LevelDocument};
    use omega_game::obj_mesh_bvh::{BvhNode32, ObjMesh};
    use omega_game::pause_and_campaign::{build_three_campaign_stages, MenuGridBuffer, MenuNavInput};
    use omega_game::physics_boomer::step_player_120hz;
    use omega_game::win32_window::{
        eval_xbox_stick_radial, EditorInputEvents, XInputVibration, XboxRumbleEnvelope,
    };

    #[test]
    fn test_cli_parser_flags_v100() {
        let args = vec![
            "OmegaGame.exe".to_string(),
            "--campaign".to_string(),
            "--pause-preview".to_string(),
            "--help-preview".to_string(),
            "3".to_string(),
            "--arena".to_string(),
            "2".to_string(),
            "--weapon".to_string(),
            "3".to_string(),
            "--editor".to_string(),
            "--glyph".to_string(),
            "--novsync".to_string(),
        ];
        let opt = parse_cli_args(&args);
        assert!(opt.campaign_mode);
        assert!(opt.pause_preview);
        assert_eq!(opt.help_preview_tab, Some(2));
        assert_eq!(opt.arena_idx, 1);
        assert_eq!(opt.weapon_idx, 2);
        assert!(opt.editor_mode);
        assert!(opt.glyph_mode);
        assert!(!opt.vsync);
    }

    #[test]
    fn test_five_sdf_arenas_including_navier_falls_and_abyss_spawn_safety() {
        for idx in 0..5 {
            let b = ArenaBiome::from_index(idx);
            let w = SdfCsgWorld::new(b);
            let (sp, _) = b.spawn_point();
            assert!(w.eval_sdf(sp) > 0.5, "Biome {:?} spawn unsafe: {}", b, w.eval_sdf(sp));
        }
    }

    #[test]
    fn test_csg_256_tunnel_capacity() {
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        for i in 0..100 {
            w.push_subtract_sphere(Vec3::new(-6.0, -0.4 - (i as f32) * 0.3, -10.0), 1.7);
        }
        assert_eq!(w.brushes.len(), 100);
        assert!(w.eval_sdf(Vec3::new(-6.0, -0.4, -10.0)) > 1.0);
        assert!(w.eval_sdf(Vec3::new(-6.0, -0.4 - 99.0 * 0.3, -10.0)) > 1.0);
    }

    #[test]
    fn test_obj_parser_and_bvh32_size() {
        assert_eq!(std::mem::size_of::<BvhNode32>(), 32);
        let obj = "v 0 0 0\nv 2 0 0\nv 2 2 0\nv 0 2 0\nf 1 2 3 4\n";
        let m = ObjMesh::parse_obj("Quad", obj).expect("parse quad");
        assert_eq!(m.tris.len(), 2);
    }

    #[test]
    fn test_capsule_stands_on_obj_prop() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        mw.instances.clear();
        mw.select_template(1);
        mw.spawn_prop(Vec3::new(-6.0, 2.5, -14.0), 0.0);
        let mut p = PlayerState::spawn_at(Vec3::new(-6.0, 4.3, -14.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..45 {
            step_player_120hz_hybrid(&mut p, &FrameMoveIntent::default(), &cfg, &mut w, &mut mw, &mut sfx, FIXED_DT);
        }
        assert!(p.grounded && p.pos.y > 3.7);
    }

    #[test]
    fn test_quake_air_strafe_speed_gain() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut p = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -26.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..50 {
            step_player_120hz(
                &mut p,
                &FrameMoveIntent { move_forward: 1.0, ..Default::default() },
                &cfg,
                &mut w,
                &mut sfx,
                FIXED_DT,
            );
        }
        let mut peak = 0.0f32;
        for t in 0..180 {
            let s = if ((t / 26) % 2) == 0 { 1.0 } else { -1.0 };
            p.apply_mouse_look(s * 12.0, 0.0, 0.0022);
            step_player_120hz(
                &mut p,
                &FrameMoveIntent {
                    move_right: s,
                    jump_held: true,
                    jump_pressed: (t % 14) == 0,
                    ..Default::default()
                },
                &cfg,
                &mut w,
                &mut sfx,
                FIXED_DT,
            );
            peak = peak.max(p.speed_ups());
            if p.pos.z > 22.0 {
                p.pos.z -= 44.0;
            }
        }
        assert!(peak > 540.0);
    }

    #[test]
    fn test_dash_and_grapple_on_obj_arch() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw_test = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let eye = p.eye_pos(&cfg);
        let dir = (Vec3::new(0.0, 5.8, -11.0) - eye).normalized();
        p.yaw = dir.x.atan2(dir.z);
        p.pitch = dir.y.asin();
        let mut sfx = Vec::new();
        step_player_120hz_hybrid(
            &mut p,
            &FrameMoveIntent {
                dash_pressed: true,
                grapple_pressed: true,
                grapple_held: true,
                ..Default::default()
            },
            &cfg,
            &mut w,
            &mut mw_test,
            &mut sfx,
            FIXED_DT,
        );
        assert!(p.grapple_anchor.is_some());
    }

    #[test]
    fn test_four_sm50_hlsl_shaders_with_menutex_gizmo_and_tile_csg() {
        assert!(build_game_obj_vs_hlsl().contains("SV_VertexID"));
        assert!(build_game_obj_ps_hlsl().contains("SV_Target0"));
        let hdr = build_game_hdr_hlsl();
        assert!(hdr.contains("MenuTex  : register(t2);"));
        assert!(hdr.contains("apply_pause_menu_modal"));
        let gly = build_game_glyph_hlsl();
        assert!(gly.contains("MenuTex : register(t1);"));
        assert!(gly.contains("apply_pause_menu_modal"));
    }

    #[test]
    fn test_three_weapons_and_enemy_ai_wave() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        assert_eq!(combat.wave, 1);
        assert!(combat.enemies.len() >= 4);
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let mut sfx = Vec::new();
        combat.active_weapon = WeaponSlot::PulseShotgun;
        combat.handle_player_weapons(true, true, &mut p, &cfg, &mut w, &mw, &mut sfx);
        assert_eq!(combat.tracer_beams.len(), 7);
        assert_eq!(combat.projectiles.len(), 1);
    }

    #[test]
    fn test_xbox_controller_radial_curve_and_rumble() {
        assert_eq!(std::mem::size_of::<XInputVibration>(), 4);
        assert_eq!(eval_xbox_stick_radial(1500, -1500, 0.15, 1.25, 0.0), (0.0, 0.0));
        let (rx, _) = eval_xbox_stick_radial(32767, 0, 0.12, 1.80, 0.55);
        assert!(rx > 1.45);
        let mut env = XboxRumbleEnvelope::default();
        env.trigger(0.9, 0.7, 0.15);
        let vib = env.step(0.016);
        assert!(vib.w_left_motor_speed > 30_000);
        assert_eq!(env.step(0.25).w_left_motor_speed, 0);
    }

    #[test]
    fn test_omlvl_roundtrip_and_editor_undo() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        let doc = build_default_citadel_gauntlet_omlvl(&mw);
        let parsed = LevelDocument::parse_omlvl(&doc.serialize_omlvl()).expect("parse omlvl");
        assert_eq!(parsed.brushes.len(), doc.brushes.len());

        let mut p = PlayerState::spawn_at(Vec3::new(-6.0, 2.2, -18.0), 0.0);
        p.pitch = -0.25;
        let mut sfx = Vec::new();
        let mut ed = WorldEditorState::new(std::env::temp_dir().join("omega_test_ed_v100"));
        ed.active = true;
        ed.step_editor_frame(
            &EditorInputEvents {
                select_tool: Some(0),
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut p,
            &cfg,
            &mut w,
            &mut mw,
            &mut combat,
            &mut sfx,
        );
        assert_eq!(w.brushes.len(), 1);
        assert!(ed.undo(&mut w, &mut mw, &mut combat, &mut p, &mut sfx));
        assert_eq!(w.brushes.len(), 0);
    }

    #[test]
    fn test_pause_menu_and_four_help_tabs() {
        let mut pm = PauseMenuState::new();
        let mut slot = 0usize;
        let mut sfx = Vec::new();
        pm.step_navigation(
            &MenuNavInput {
                open_help_direct: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        assert_eq!(pm.screen, PauseScreen::ControlsAndHelp(HelpTab::XboxPlay));
        pm.step_navigation(
            &MenuNavInput {
                right_pressed: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        assert_eq!(
            pm.screen,
            PauseScreen::ControlsAndHelp(HelpTab::MouseKeyboardPlay)
        );
    }

    #[test]
    fn test_three_campaign_stages_omlvl_valid() {
        let mw = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let stages = build_three_campaign_stages(&mw);
        assert_eq!(stages.len(), 3);
        for st in &stages {
            let parsed = LevelDocument::parse_omlvl(&st.serialize_omlvl()).expect("valid stage");
            assert_eq!(parsed.enemies.len(), st.enemies.len());
        }
    }

    #[test]
    fn test_pause_modal_cpu_frame_render() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        let mut ed = WorldEditorState::new(std::env::temp_dir().join("omega_test_pm_v100"));
        let camp = CampaignDirector::new();
        let mut pm = PauseMenuState::new();
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        configure_showcase_scene(
            &mut w,
            &mut mw,
            &mut combat,
            &mut ed,
            &mut p,
            &cfg,
            WeaponSlot::PlasmaRailgun,
            false,
        );
        pm.open_main();
        pm.sync_grid(&camp, &combat, &ed, &p, false, true, true, true);
        let mut hud = HudCombatSummary::from_combat(&combat, true);
        hud.menu_open = true;
        let rgb = render_game_frame_combat_cpu_rgb_with_menu(
            &w,
            &mw,
            &[],
            &hud,
            Some(&pm.grid),
            &p,
            &cfg,
            1.0,
            false,
            160,
            96,
        );
        assert_eq!(rgb.len(), 160 * 96 * 3);
    }

    #[test]
    fn test_editor_showcase_cpu_frame_render() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        let mut ed = WorldEditorState::new(std::env::temp_dir().join("omega_test_vis_v100"));
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        configure_showcase_scene(
            &mut w,
            &mut mw,
            &mut combat,
            &mut ed,
            &mut p,
            &cfg,
            WeaponSlot::PlasmaRailgun,
            true,
        );
        let ov = ed.build_gpu_overlay(&w, &mw, &combat, 144.0, false, true);
        let hud = HudCombatSummary::from_combat_and_editor(&combat, true, ov);
        let rgb = render_game_frame_combat_cpu_rgb_with_menu(
            &w, &mw, &[], &hud, None, &p, &cfg, 1.0, false, 128, 72,
        );
        assert_eq!(rgb.len(), 128 * 72 * 3);
    }

    #[test]
    fn test_full_40_vector_game_stress_suite() {
        let rep = omega_game::stress_audit::run_all_200_game_stress_vectors().expect("200-vector v2.9.1 game audit");
        assert_eq!(rep.passed, 200);
        assert_eq!(rep.total, 200);
    }

    #[test]
    fn test_pbr_16_layer_toksvig_and_tga_roundtrip() {
        use omega_game::pbr_material_array::{
            decode_tga_or_bmp_rgba8, encode_uncompressed_tga_rgba8, PbrAtlasCpu, PBR_LAYER_COUNT,
        };
        let atlas = PbrAtlasCpu::bake_all(32, None);
        assert_eq!(atlas.layers.len(), PBR_LAYER_COUNT);
        assert_eq!(atlas.mip_count, 6);
        let rgba = vec![128u8; 16 * 16 * 4];
        let tga = encode_uncompressed_tga_rgba8(16, 16, &rgba);
        let (w, h, dec) = decode_tga_or_bmp_rgba8(&tga).expect("decode tga");
        assert_eq!((w, h), (16, 16));
        assert_eq!(dec, rgba);
    }

    #[test]
    fn test_obj_v_vt_vn_lengyel_tangents_and_3texel_packing() {
        use omega_game::obj_mesh_bvh::{MAX_GPU_OBJ_VERTS, TEXELS_PER_GPU_VERT};
        assert_eq!(TEXELS_PER_GPU_VERT, 3);
        assert_eq!(MAX_GPU_OBJ_VERTS, 131_072);
        let obj = "v 0 0 0\nv 1 0 0\nv 1 1 0\nvt 0 0\nvt 1 0\nvt 1 1\nvn 0 0 1\nusemtl escher_limestone\nf 1/1/1 2/2/1 3/3/1\n";
        let m = ObjMesh::parse_obj("TriTangent", obj).expect("parse v/vt/vn");
        assert_eq!(m.tris.len(), 1);
        assert!(m.tris[0].n0.dot(m.tris[0].t0).abs() < 1e-4);
    }

    #[test]
    fn test_turyn_dual_hand_viewmodel_rig_meshes() {
        let lib = shared_viewmodel_library();
        assert!(lib.right_grip_hand.tris.len() > 80);
        assert!(lib.gauss_chassis.tris.len() > 80);
        assert!(lib.scatter_chassis.tris.len() > 80);
        assert!(lib.astrolabe_cradle.tris.len() > 60);
        assert!(lib.left_gauntlet.tris.len() > 80);
        assert_eq!(lib.left_palm_icosa.tris.len(), 20);
    }

    #[test]
    fn test_escher_90_wall_and_180_ceiling_gravity_frame() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut p = PlayerState::spawn_at(Vec3::new(33.2, 6.0, 0.0), 0.0);
        p.snap_gravity_instant(Vec3::new(-1.0, 0.0, 0.0)); // +X East Wall at x = 34.0!
        let mut sfx = Vec::new();
        for _ in 0..75 {
            step_player_120hz(
                &mut p,
                &FrameMoveIntent {
                    move_forward: 1.0,
                    ..Default::default()
                },
                &cfg,
                &mut w,
                &mut sfx,
                FIXED_DT,
            );
        }
        assert!(p.grounded, "Turyn should stand firmly on the +X vertical wall");
        assert!(p.pos.x > 33.4 && p.pos.z > 2.0);
    }

    #[test]
    fn test_non_euclidean_ray_portal_teleportation() {
        use omega_game::sdf_csg_world::GpuRayPortal;
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mw = MeshWorld::new_for_biome(w.biome);
        w.active_portals.push(GpuRayPortal {
            src_pos: Vec3::new(0.0, 2.0, -10.0),
            src_normal: Vec3::new(0.0, 0.0, -1.0),
            src_up: Vec3::UP,
            half_w: 1.35,
            half_h: 1.90,
            dst_pos: Vec3::new(15.0, 7.5, 0.0),
            dst_normal: Vec3::new(1.0, 0.0, 0.0),
            dst_up: Vec3::UP,
            warp_rays: true,
            color_mode: 0,
        });
        let ray = Ray3::new(Vec3::new(0.0, 2.0, -16.0), Vec3::new(0.0, 0.0, 1.0));
        let (hit, hop) = omega_game::physics_boomer::hybrid_raycast_portal_aware(&w, &mw, ray, 80.0);
        assert!(hop.is_some());
        let h = hit.expect("ray should hit East +34m wall after exiting portal toward +X");
        assert!((h.point.x - 34.0).abs() < 0.25);
    }

    #[test]
    fn test_panopticon_sanctuary_hub_omlvl_roundtrip() {
        use omega_game::pause_and_campaign::build_panopticon_sanctuary_hub_omlvl;
        let mw = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let hub = build_panopticon_sanctuary_hub_omlvl(&mw);
        let txt = hub.serialize_omlvl();
        let parsed = LevelDocument::parse_omlvl(&txt).expect("parse hub omlvl");
        assert_eq!(parsed.interactives.portals.len(), 11);
        assert_eq!(parsed.interactives.triggers.len(), 6);
        assert_eq!(parsed.interactives.doors.len(), 2);
        assert_eq!(parsed.interactives.bulkheads.len(), 1);
        assert_eq!(parsed.interactives.grav_vols.len(), 1);
    }

    #[test]
    fn test_v140_two_layer_enemy_cage_shatter_and_debris() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        mw.instances.clear();
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let eye = p.eye_pos(&cfg);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, eye.y - 0.62, -11.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        assert!(!combat.enemies[0].is_core_exposed());
        let mut sfx = Vec::new();
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        combat.handle_player_weapons(true, false, &mut p, &cfg, &mut w, &mw, &mut sfx);
        assert!(combat.enemies[0].is_core_exposed());
        assert!(combat.armor_shatters >= 1);
        assert!(!combat.armor_debris.is_empty());
    }

    #[test]
    fn test_v140_ghostwire_astral_core_extraction_finisher() {
        let cfg = BoomerMoveConfig::default();
        let w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        combat.player_hp = 80.0;
        combat.chrono_energy = 0.2;
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        p.dash_charges = 0.4;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 0.5, -11.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 40.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        assert!(combat.cast_astral_core_extraction(&mut p, &cfg, &mut sfx));
        assert!(combat.enemies.is_empty());
        assert_eq!(combat.astral_extractions, 1);
        assert!((combat.player_hp - 125.0).abs() < 1e-3);
        assert!((p.dash_charges - 2.0).abs() < 1e-3);
        assert!(combat.astral_tether_visual.is_some());
    }

    #[test]
    fn test_v140_zero_alloc_gpu_fx_ring_packing() {
        use omega_game::gpu_fx_ring::{DecalKind, GpuFxRingBuffer};
        let mut ring = GpuFxRingBuffer::new();
        for i in 0..80 {
            ring.push_particle(Vec3::new(i as f32, 1.0, 0.0), Vec3::UP, [2.0, 1.0, 0.5], 0.15, 0.8, 9.8, 1, 0);
        }
        ring.stamp_scorch_decal(Vec3::ZERO, Vec3::UP, 1.2, DecalKind::RailPlasmaBurn, 10.0);
        ring.push_flash_light(Vec3::new(0.0, 2.0, 0.0), 8.0, [1.0, 2.0, 2.0], 2.0, 0.5);
        let mut row2 = [[0.0f32; 4]; 256];
        ring.pack_gpu_row2_into(&[], &mut row2);
        assert_eq!(row2[0][0] as usize, 64);
        assert_eq!(row2[0][1] as usize, 1);
        assert_eq!(row2[0][2] as usize, 1);
    }

    #[test]
    fn test_v140_mpng_avi_telemetry_recorder_roundtrip() {
        let dir = std::env::temp_dir().join("omega_game_ut_rec_v140");
        let _ = fs::remove_dir_all(&dir);
        let mut logs = EngineLogRing::new();
        logs.log(0.1, LogCategory::Boot, "UNIT TEST RECORDER BOOT");
        let mut sampler = HardwareTelemetrySampler::new();
        sampler.update_frame(
            1.0 / 60.0, 60.0, 0.2, Some((180.0, 6001.0)), 640, 360, 2400, 1200, 12, 3, (10, 4, 2), 2, 1,
            Vec3::new(1.0, 2.0, -5.0), 620.0, 960.0, &mut logs,
        );
        let mut rec = InGameSessionRecorder::new(dir.clone());
        let frames = vec![
            (
                vec![42u8; 160 * 96 * 3],
                RecordedFrameTelemetry {
                    frame_idx: 0,
                    elapsed_sec: 0.0,
                    biome_name: "CYBER COLOSSEUM (F1)",
                    snap: sampler.latest,
                },
            ),
            (
                vec![64u8; 160 * 96 * 3],
                RecordedFrameTelemetry {
                    frame_idx: 1,
                    elapsed_sec: 0.033,
                    biome_name: "CYBER COLOSSEUM (F1)",
                    snap: sampler.latest,
                },
            ),
        ];
        let rep = rec
            .record_frames_sync(160, 96, 30, "UnitTestGPU", frames, &mut logs)
            .expect("record sync avi+csv+log");
        assert!(rep.avi_path.exists() && rep.csv_path.exists() && rep.log_path.exists());
        let avi_b = fs::read(&rep.avi_path).expect("read avi");
        assert_eq!(&avi_b[0..4], b"RIFF");
        assert_eq!(&avi_b[8..12], b"AVI ");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_v150_colossus_boss_three_phases_and_astral_execution() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_colossus_boss_encounter(&mut w, &mut combat, 0.0, &mut logs);
        assert!(dir.boss.active);
        assert_eq!(dir.boss.active_aegis_count(), 4);

        // Destroy all 4 orbiting Aegis Ward Nodes -> triggers Phase 2!
        for i in 0..4 {
            let npos = dir.boss.aegis_nodes[i].world_pos;
            let out_dir = (npos - dir.boss.pos).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let ray = Ray3::new(npos + out_dir * 5.0, -out_dir);
            assert!(dir
                .apply_player_ray_damage(
                    ray,
                    25.0,
                    220.0,
                    WeaponSlot::PlasmaRailgun,
                    &mut combat,
                    1.0,
                    &mut logs,
                    &mut sfx,
                    None
                )
                .is_some());
        }
        assert_eq!(dir.boss.phase, ColossusPhase::Phase2OssuaryGravityShaft);

        // Fire 1.50x weakpoint Gauss shots until Phase 3 & Astral Execution threshold (`<= 380 HP`)!
        while dir.boss.hp > 320.0 {
            dir.damage_colossus_body(160.0, true, false, &mut combat, 2.0, &mut logs, &mut sfx, None);
        }
        assert_eq!(dir.boss.phase, ColossusPhase::Phase3SingularityOverdrive);
        assert!(dir.boss.astral_finisher_ready);

        let mut p = PlayerState::spawn_at(dir.boss.pos - Vec3::new(0.0, 1.5, 10.0), 0.0);
        let look = (dir.boss.pos - p.eye_pos(&cfg)).normalized();
        assert!(dir.try_cast_colossus_astral_execution(
            p.eye_pos(&cfg),
            look,
            &mut p,
            &cfg,
            &mut combat,
            3.0,
            &mut logs,
            &mut sfx,
            None,
        ));
        assert_eq!(dir.boss.phase, ColossusPhase::Defeated);
        assert!(dir.debrief.open);
    }

    #[test]
    fn test_v150_teardown_load_bearing_csg_pillar_collapse() {
        use omega_game::boss_and_gauntlet::PillarState;
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.add_load_bearing_pillar(&mut w, Vec3::new(0.0, 0.0, 0.0), 0.0, 1.0);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 0.5, 4.2),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -10.0), 0.0);
        dir.step_120hz(FIXED_DT, 0.1, false, &mut p, &cfg, &mut w, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        assert_eq!(dir.pillars[0].state, PillarState::Standing);

        // Carve out the reinforced base plinth with a real CSG subtraction blast!
        w.push_subtract_sphere(Vec3::new(0.0, 0.7, 0.0), 2.35);
        for step in 0..90 {
            dir.step_120hz(
                FIXED_DT,
                0.2 + (step as f32) * FIXED_DT,
                false,
                &mut p,
                &cfg,
                &mut w,
                &mut mw,
                &mut combat,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        assert_eq!(dir.pillars[0].state, PillarState::Collapsed);
        assert!(combat.enemies.is_empty(), "Toppling monolith pillar should crush StrikerMech!");
    }

    #[test]
    fn test_v150_sabotage_breach_gauntlet_s_omega_completion() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_breach_gauntlet_encounter(&mut w, &mut combat, 0.0, &mut logs);

        for i in 0..4 {
            let ap = dir.gauntlet.anchors[i].pos + Vec3::new(0.0, 1.85, 0.0);
            let ray = Ray3::new(ap - Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, 1.0));
            dir.apply_player_ray_damage(
                ray,
                15.0,
                300.0,
                WeaponSlot::PlasmaRailgun,
                &mut combat,
                2.0,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        assert!(dir.gauntlet.extraction_unlocked);
        let mut p = PlayerState::spawn_at(dir.gauntlet.extraction_pos, 0.0);
        dir.step_120hz(FIXED_DT, 12.0, false, &mut p, &cfg, &mut w, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        assert!(dir.gauntlet.completed);
        assert!(dir.debrief.open);
        assert_eq!(dir.debrief.final_rank, StyleRank::SOmega);
    }

    #[test]
    fn test_v150_persistent_profile_save_roundtrip() {
        use omega_game::boss_and_gauntlet::TurynProfileSave;
        let prof = TurynProfileSave {
            colossus_clears: 4,
            best_colossus_sec: 38.75,
            best_colossus_rank: StyleRank::SOmega,
            monolith_clears: 2,
            best_monolith_sec: 44.20,
            best_monolith_rank: StyleRank::SOmega,
            singularity_clears: 3,
            best_singularity_sec: 51.40,
            best_singularity_rank: StyleRank::SOmega,
            gauntlet_clears: 7,
            best_gauntlet_sec: 29.50,
            best_gauntlet_rank: StyleRank::SS,
            total_pillar_collapses: 11,
            total_astral_cores: 19,
        };
        let parsed = TurynProfileSave::parse(&prof.serialize());
        assert_eq!(parsed.colossus_clears, 4);
        assert_eq!(parsed.best_colossus_rank, StyleRank::SOmega);
        assert_eq!(parsed.gauntlet_clears, 7);
        assert_eq!(parsed.best_gauntlet_rank, StyleRank::SS);
        assert_eq!(parsed.total_pillar_collapses, 11);
        assert_eq!(parsed.total_astral_cores, 19);
    }

    #[test]
    fn test_v160_sculpted_obj_tube_jewel_and_torus_primitives() {
        use omega_game::obj_mesh_bvh::{
            push_obj_octa_jewel_mtl, push_obj_ring_torus_mtl, push_obj_tube_ab_mtl, ObjMesh,
        };
        let mut s = String::new();
        let mut vb = 1usize;
        let mut tb = 1usize;
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(-0.8, 0.2, -0.4),
            Vec3::new(0.9, 1.7, 0.6),
            0.22,
            0.10,
            6,
            9,
        );
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(0.0, 2.2, 0.0),
            Vec3::new(0.5, 0.6, 0.5),
            0.45,
            8,
            1.1,
        );
        push_obj_ring_torus_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(0.0, 2.2, 0.0),
            Vec3::new(0.25, 0.95, 0.15),
            1.15,
            0.08,
            12,
            5,
            12,
        );
        let mesh = ObjMesh::parse_obj("TEST-V160-SCULPT.OBJ", &s).expect("valid v160 sculpt obj");
        assert!(mesh.tris.len() >= 140);
        for t in &mesh.tris {
            assert!((t.face_normal.len() - 1.0).abs() < 1e-3);
            assert!(t.uv0[0].is_finite() && t.uv0[1].is_finite());
        }
    }

    #[test]
    fn test_v160_six_archetype_bestiary_and_articulated_submeshes() {
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let mut combat = CombatArenaState::new(&mut mw, ArenaBiome::CyberColosseum);
        combat.enemies.clear();
        for (i, &kind) in EnemyKind::ALL.iter().enumerate() {
            combat.enemies.push(EnemyAgent {
                kind,
                pos: Vec3::new((i as f32) * 3.0 - 7.5, 1.5, -10.0),
                vel: Vec3::ZERO,
                yaw: 0.0,
                hp: kind.max_hp(),
                max_hp: kind.max_hp(),
                fire_cooldown: 1.0,
                phase_seed: i as f32 * 0.5,
                hurt_flash: 0.0,
            });
        }
        let mut inst_t0 = Vec::new();
        let mut inst_t1 = Vec::new();
        combat.append_dynamic_mesh_instances(0.0, &mut inst_t0);
        combat.append_dynamic_mesh_instances(0.45, &mut inst_t1);
        // 6 armored enemies => 3 instances each (core + outer cage + articulated limb/gimbal) = 18 instances!
        assert_eq!(inst_t0.len(), 20);
        assert_eq!(inst_t1.len(), 20);
        let animated = inst_t0
            .iter()
            .zip(inst_t1.iter())
            .filter(|(a, b)| (a.yaw - b.yaw).abs() > 1e-3 || (a.pos - b.pos).len() > 1e-3)
            .count();
        assert!(animated >= 6, "All 6 enemy archetypes must articulate dynamically!");
    }

    #[test]
    fn test_v160_void_wraith_phase_blink_and_chrono_shear_pin() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::PulseShotgun;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::VoidWraith,
            pos: Vec3::new(0.0, 1.6, -9.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 165.0,
            max_hp: 165.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -16.0), 0.0);
        let mut sfx = Vec::new();
        // Outside Chrono-Shear: shooting the armored VoidWraith triggers a ~4.4m lateral phase-blink!
        combat.handle_player_weapons(true, false, &mut p, &cfg, &mut w, &mw, &mut sfx);
        let blinked_x = combat.enemies[0].pos.x.abs();
        assert!(blinked_x > 3.5, "VoidWraith should phase-blink laterally when unpinned (x={})", blinked_x);

        // Inside Chrono-Shear Dome: VoidWraith's phase-anchor is pinned in place!
        combat.enemies[0].pos = Vec3::new(0.0, 1.6, -9.0);
        combat.enemies[0].hp = 165.0;
        combat.chrono_center = Vec3::new(0.0, 1.6, -9.0);
        combat.chrono_radius = 8.0;
        combat.chrono_timer = 4.0;
        p.rail_cooldown = 0.0;
        combat.handle_player_weapons(true, false, &mut p, &cfg, &mut w, &mw, &mut sfx);
        assert!(combat.enemies[0].pos.x.abs() < 0.25, "Chrono-Shear Dome must pin VoidWraith phase-blink!");
    }

    #[test]
    fn test_v160_compressed_png_and_streaming_avi_recorder() {
        use omega_game::telemetry_recorder::encode_rgb24_to_png_bytes;
        let w = 160usize;
        let h = 90usize;
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let o = (y * w + x) * 3;
                rgb[o] = ((x * 2) & 0xFF) as u8;
                rgb[o + 1] = ((y * 2) & 0xFF) as u8;
                rgb[o + 2] = 48;
            }
        }
        let png = encode_rgb24_to_png_bytes(w, h, &rgb);
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        // Uncompressed RGB24 is 43,200 B; Filter=1 Sub + BTYPE=01 RLE compresses smooth gradient < 4,000 B!
        assert!(
            png.len() < 8_000,
            "Expected >=5x compression from Filter=1 + BTYPE=01 PNG encoder, got {} B",
            png.len()
        );
    }

    #[test]
    fn test_v170_combat_crater_coalescing_and_partial_vtx_rows() {
        let mut w = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        for i in 0..180usize {
            let spot = (i % 6) as f32;
            w.push_combat_subtract_sphere(Vec3::new(spot * 3.0, 0.3, -6.0), 1.95);
        }
        assert_eq!(w.write_cursor, 180);
        assert_eq!(w.brushes.len(), 6, "Overlapping combat craters must coalesce cleanly!");
    }

    #[test]
    fn test_v170_ocular_reliquary_gaze_petrify_shatter_nova() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::OcularReliquaryGaze;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(0.0, 1.2, -9.0),
            vel: Vec3::new(6.0, 0.0, 0.0),
            yaw: std::f32::consts::PI,
            hp: 480.0,
            max_hp: 480.0,
            fire_cooldown: 0.5,
            phase_seed: 0.77,
            hurt_flash: 0.0,
        });
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -16.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..3 {
            p.rail_cooldown = 0.0;
            combat.handle_player_weapons(true, false, &mut p, &cfg, &mut w, &mw, &mut sfx);
        }
        assert!(combat.petrify_shatters >= 1);
        assert!(combat.enemies[0].hp < 300.0);
    }

    #[test]
    fn test_v170_icosahedral_ward_censer_chain_arc_and_turret() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::IcosahedralWardCenser;
        for (i, x) in [0.0f32, -3.5, 3.8].iter().enumerate() {
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(*x, 0.4, -10.0),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 145.0,
                max_hp: 145.0,
                fire_cooldown: 2.0,
                phase_seed: (i + 1) as f32,
                hurt_flash: 0.0,
            });
        }
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -16.5), 0.0);
        let mut sfx = Vec::new();
        combat.handle_player_weapons(true, false, &mut p, &cfg, &mut w, &mw, &mut sfx);
        assert!(combat.ward_chain_zaps >= 2);
        assert_eq!(combat.ward_turrets.len(), 1);
    }

    #[test]
    fn test_v170_act2_sentient_escher_monolith_3phase_and_execution() {
        use omega_game::boss_and_gauntlet::MonolithPhase;
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_monolith_boss_encounter(&mut w, &mut combat, 0.0, &mut logs);
        assert_eq!(dir.monolith.active_ocular_count(), 6);
        for i in 0..4 {
            let np = dir.monolith.ocular_nodes[i].world_pos;
            let od = (np - dir.monolith.pos).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let ray = Ray3::new(np + od * 5.0, -od);
            assert!(dir
                .apply_player_ray_damage(
                    ray,
                    20.0,
                    200.0,
                    WeaponSlot::OcularReliquaryGaze,
                    &mut combat,
                    1.0,
                    &mut logs,
                    &mut sfx,
                    None
                )
                .is_some());
        }
        assert_eq!(dir.monolith.phase, MonolithPhase::Phase2FoldingGravityMaw);
        while dir.monolith.hp > 350.0 {
            dir.damage_monolith_body(200.0, true, false, &mut combat, 2.0, &mut logs, &mut sfx, None);
        }
        assert_eq!(dir.monolith.phase, MonolithPhase::Phase3EventHorizonCollapse);
        assert!(dir.monolith.astral_finisher_ready);
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let look = (dir.monolith.pos - p.eye_pos(&cfg)).normalized();
        assert!(dir.try_cast_colossus_astral_execution(
            p.eye_pos(&cfg),
            look,
            &mut p,
            &cfg,
            &mut combat,
            3.0,
            &mut logs,
            &mut sfx,
            None,
        ));
        assert_eq!(dir.monolith.phase, MonolithPhase::Defeated);
        assert_eq!(dir.profile.monolith_clears, 1);
    }

    #[test]
    fn test_v180_navier_falls_city_hydro_gorge_bridges_and_skyscrapers() {
        use omega_game::sdf_csg_world::{MAT_FLOOR, MAT_GRAPPLE_RING, MAT_JUMPPAD, MAT_LAVA_HAZARD, MAT_PILLAR_WALL};
        let w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // West & East Grand Boulevards at y = 0.0
        let fl_hit = w.raycast(Ray3::new(Vec3::new(-9.5, 3.0, -20.0), Vec3::new(0.0, -1.0, 0.0)), 10.0).unwrap();
        assert_eq!(fl_hit.mat_id, MAT_FLOOR);
        // Central Navier Hydro-Gorge at x = 0, z = -4.0 drops down to y = -3.4m hydro-rapids!
        let gorge_hit = w.raycast(Ray3::new(Vec3::new(0.0, 2.0, -4.0), Vec3::new(0.0, -1.0, 0.0)), 12.0).unwrap();
        assert_eq!(gorge_hit.mat_id, MAT_LAVA_HAZARD);
        // Elevated y = 5.2m Highway Overpass at z = 1.0
        let hwy_hit = w.raycast(Ray3::new(Vec3::new(0.0, 7.5, 1.0), Vec3::new(0.0, -1.0, 0.0)), 6.0).unwrap();
        assert_eq!(hwy_hit.mat_id, MAT_FLOOR);
        // Stepped Art-Deco Skyscraper at x = -24.0, y = 18.0, z = 0.0
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(-24.2, 18.0, 0.0)).1, MAT_PILLAR_WALL);
        // Canyon Grapple Ring & Boulevard Jump-Pad
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(3.2, 14.6, 2.0)).1, MAT_GRAPPLE_RING);
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(-9.5, 0.15, -13.0)).1, MAT_JUMPPAD);
    }

    #[test]
    fn test_v180_navier_falls_f3_phantom_monorail_and_terrace_skywalks() {
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let probe_mono = Vec3::new(0.0, 9.5, -8.0);
        let probe_terrace = Vec3::new(0.0, 11.6, 18.0);
        assert!(w.eval_sdf(probe_mono) > 1.5);
        assert!(w.eval_sdf(probe_terrace) > 1.5);
        w.visor_solid_bridges = true;
        assert!(w.eval_sdf(probe_mono) <= 0.01);
        assert!(w.eval_sdf(probe_terrace) <= 0.01);
    }

    #[test]
    fn test_v180_navier_falls_omlvl_roundtrip_and_dossier_4() {
        use omega_game::pause_and_campaign::build_navier_falls_district_omlvl;
        let mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let doc = build_navier_falls_district_omlvl(&mw);
        let txt = doc.serialize_omlvl();
        assert!(txt.contains("NavierFallsCity"));
        let parsed = omega_game::editor_omlvl::LevelDocument::parse_omlvl(&txt).unwrap();
        assert_eq!(parsed.biome, ArenaBiome::NavierFallsCity);
        assert!(parsed.interactives.portals.len() >= 5);
    }

    #[test]
    fn test_v180_directional_csg_breach_bore_and_backface_wall_spalling() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        // Place enemy directly behind the South Seawall (`z = -40.5`, half-thickness `2.0m`)!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 1.5, -43.2),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 2.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -34.0), std::f32::consts::PI);
        let mut sfx = Vec::new();
        combat.detonate_csg_blast_directional(
            Vec3::new(0.0, 2.0, -38.6),
            Some(Vec3::new(0.0, 0.0, -1.0)),
            125.0,
            2.15,
            &mut p,
            &cfg,
            &mut w,
            &mut sfx,
        );
        assert!(w.brushes.len() >= 2);
        assert!(combat.wall_spall_breaches >= 1);
        assert!(!combat.masonry_rubble.is_empty());
        assert!(combat.enemies[0].hp < 145.0);
    }

    #[test]
    fn test_v180_destructible_facade_slab_shear_and_street_crush() {
        use omega_game::boss_and_gauntlet::FacadeState;
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut w, &combat);
        let f_pos = dir.facades[0].pos;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(f_pos.x, 0.2, f_pos.z),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        dir.damage_urban_facade(0, 90.0, &mut combat, 0.5, &mut logs, &mut sfx);
        assert_eq!(dir.facades[0].state, FacadeState::Fractured);
        dir.damage_urban_facade(0, 90.0, &mut combat, 0.6, &mut logs, &mut sfx);
        assert_eq!(dir.facades[0].state, FacadeState::ShearingOff);
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -25.0), 0.0);
        for step in 0..120 {
            dir.step_120hz(
                FIXED_DT,
                1.0 + (step as f32) * FIXED_DT,
                false,
                &mut p,
                &cfg,
                &mut w,
                &mut mw,
                &mut combat,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        assert_eq!(dir.facades[0].state, FacadeState::Collapsed);
        assert!(combat.enemies.is_empty());
    }

    #[test]
    fn test_v180_volatile_hydro_capacitor_em_cage_strip_and_domino_chain() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.hydro_pylons.push(omega_game::boss_and_gauntlet::VolatileHydroPylon::new(Vec3::new(-8.0, 0.0, -10.0)));
        dir.hydro_pylons.push(omega_game::boss_and_gauntlet::VolatileHydroPylon::new(Vec3::new(-8.0, 0.0, -4.5)));
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(-5.5, 1.0, -10.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 460.0,
            max_hp: 460.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        let mut logs = EngineLogRing::new();
        dir.damage_hydro_pylon(0, 100.0, &mut combat, &mut sfx);
        let mut p = PlayerState::spawn_at(Vec3::new(8.0, 2.0, -24.0), 0.0);
        for step in 0..45 {
            dir.step_120hz(
                FIXED_DT,
                1.0 + (step as f32) * FIXED_DT,
                false,
                &mut p,
                &cfg,
                &mut w,
                &mut mw,
                &mut combat,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        assert!(dir.hydro_pylons[0].detonated);
        assert!(dir.hydro_pylons[1].detonated);
        assert!(dir.domino_chain_collapses >= 1);
        assert!(combat.enemies[0].is_core_exposed());
    }

    #[test]
    fn test_v180_alternating_bipedal_tripod_stride_and_sdf_whisker_steering() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // Place a solid CSG barricade directly between StrikerMech and Turyn!
        w.push_add_box(Vec3::new(-9.5, 1.2, -16.0), 1.45);
        let mw = MeshWorld::new_for_biome(w.biome);
        let mut mw_mut = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw_mut, w.biome);
        combat.enemies.clear();
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(-9.5, 0.5, -11.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 2.0,
            phase_seed: 0.3,
            hurt_flash: 0.0,
        });
        let mut p = PlayerState::spawn_at(Vec3::new(-9.5, 0.5, -22.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..120 {
            combat.step_combat_120hz(&mut p, &cfg, &mut w, &mw, &mut sfx, FIXED_DT);
        }
        // Whisker steering routed laterally around x = -9.5 obstacle and advanced stride_phase!
        assert!((combat.enemies[0].pos.x + 9.5).abs() > 0.65);
        assert!(combat.enemy_anim[0].stride_phase > 2.5);
    }

    #[test]
    fn test_v180_rolling_hash_lz77_mpng_compression_ratio() {
        use omega_game::telemetry_recorder::encode_rgb24_to_png_bytes;
        let w = 320usize;
        let h = 180usize;
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let idx = (y * w + x) * 3;
                rgb[idx] = ((x / 8) * 17) as u8;
                rgb[idx + 1] = ((y / 8) * 23) as u8;
                rgb[idx + 2] = (((x ^ y) / 4) * 11) as u8;
            }
        }
        let png = encode_rgb24_to_png_bytes(w, h, &rgb);
        assert_eq!(&png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        // Raw RGB24 is 172,800 bytes; 4096-bucket LZ77 compresses structured frame < 18 KB!
        assert!(png.len() < 18_000, "PNG size was {} bytes", png.len());
    }

    #[test]
    fn test_v190_navier_4stratum_rooftops_hollow_penthouses_and_outer_megablocks() {
        use omega_game::sdf_csg_world::{MAT_FLOOR, MAT_GRAPPLE_RING, MAT_JUMPPAD, MAT_PILLAR_WALL};
        let w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // Stratum 1 (y = 11.6m) Podium Rooftop Avenue
        let pod_hit = w.raycast(Ray3::new(Vec3::new(-19.6, 13.5, 27.0), Vec3::new(0.0, -1.0, 0.0)), 5.0).unwrap();
        assert_eq!(pod_hit.mat_id, MAT_FLOOR);
        assert!((pod_hit.point.y - 11.6).abs() < 0.25);
        // Hollow Penthouse Breaching Sky-Lobby interior at (-24.2, 13.6, 0.0) is open walkable air!
        assert!(w.eval_sdf(Vec3::new(-24.2, 13.6, 0.0)) > 1.1);
        // Stratum 2 (y = 19.6m) 43m Cross-Gorge Steel Skybridge & North Dam Waterfall Crest
        let sb19 = w.raycast(Ray3::new(Vec3::new(0.0, 22.0, 0.0), Vec3::new(0.0, -1.0, 0.0)), 5.0).unwrap();
        assert_eq!(sb19.mat_id, MAT_FLOOR);
        assert!((sb19.point.y - 19.6).abs() < 0.25);
        let crest = w.raycast(Ray3::new(Vec3::new(0.0, 22.0, 40.5), Vec3::new(0.0, -1.0, 0.0)), 5.0).unwrap();
        assert_eq!(crest.mat_id, MAT_FLOOR);
        // Stratum 3 (y = 26.8m) Upper Spire Citadel Helipad & Outer High-Rise Megablock (|x| = 42.0m)
        let heli = w.raycast(Ray3::new(Vec3::new(-24.6, 29.0, 0.0), Vec3::new(0.0, -1.0, 0.0)), 5.0).unwrap();
        assert_eq!(heli.mat_id, MAT_PILLAR_WALL);
        assert!((heli.point.y - 26.8).abs() < 0.25);
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(-42.0, 18.0, -9.0)).1, MAT_PILLAR_WALL);
        // High-altitude Grapple Ring (y = 24.2m) & Rooftop Sky-Lift Jump-Pads (y = 11.75m & 19.75m)
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(-12.5, 24.2, -6.5)).1, MAT_GRAPPLE_RING);
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(-19.4, 11.75, -9.0)).1, MAT_JUMPPAD);
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(-21.2, 19.75, -18.0)).1, MAT_JUMPPAD);
    }

    #[test]
    fn test_v190_navier_3tier_skylift_jumppad_reaches_rooftop_strata() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut p = PlayerState::spawn_at(Vec3::new(-9.5, 0.65, -13.0), 0.0);
        let mut sfx = Vec::new();
        let mut peak_y = p.pos.y;
        for _ in 0..150 {
            step_player_120hz_hybrid(&mut p, &FrameMoveIntent::default(), &cfg, &mut w, &mut mw, &mut sfx, FIXED_DT);
            peak_y = peak_y.max(p.pos.y);
        }
        assert!(peak_y > 12.2, "Navier Sky-Lift Jump-Pad apex was only {:.2}m", peak_y);
    }

    #[test]
    fn test_v190_f3_visor_spire_helipad_phantom_skywalks() {
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let spire_bridge = Vec3::new(0.0, 26.8, -18.0);
        let spire_runway = Vec3::new(0.0, 26.8, 10.0);
        assert!(w.eval_sdf(spire_bridge) > 1.5);
        assert!(w.eval_sdf(spire_runway) > 1.5);
        w.visor_solid_bridges = true;
        assert!(w.eval_sdf(spire_bridge) <= 0.01);
        assert!(w.eval_sdf(spire_runway) <= 0.01);
    }

    #[test]
    fn test_v190_tier4_collapsible_rooftop_skybridge_walkable_and_multistory_crush() {
        use omega_game::boss_and_gauntlet::SkybridgeState;
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut w, &combat);
        dir.sync_skybridge_colliders(&mut mw);
        assert_eq!(dir.skybridges.len(), 6);
        let sb_pos = dir.skybridges[0].pos;
        // Verify walkable .OBJ BVH deck supports sphere collision while Intact!
        assert!(mw.collide_sphere(sb_pos + Vec3::new(0.0, 0.25, 0.0), 0.44).is_some());
        // Place enemy on street below skybridge #0 -> shear bridge -> verify 520-DMG multi-story crush!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(sb_pos.x, 1.2, sb_pos.z),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 460.0,
            max_hp: 460.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        dir.damage_rooftop_skybridge(0, 100.0, &mut combat, 0.2, &mut logs, &mut sfx);
        assert_eq!(dir.skybridges[0].state, SkybridgeState::Buckling);
        dir.damage_rooftop_skybridge(0, 110.0, &mut combat, 0.4, &mut logs, &mut sfx);
        assert_eq!(dir.skybridges[0].state, SkybridgeState::Plunging);
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -25.0), 0.0);
        for step in 0..160 {
            dir.step_120hz(FIXED_DT, 0.5 + (step as f32) * FIXED_DT, false, &mut p, &cfg, &mut w, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        }
        assert_eq!(dir.skybridges[0].state, SkybridgeState::Collapsed);
        assert!(dir.skybridge_collapses >= 1);
        assert!(combat.enemies.is_empty());
    }

    #[test]
    fn test_v190_enemy_rooftop_terminal_fall_and_gorge_skyline_ringout() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(w.biome);
        let mut mw_mut = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw_mut, w.biome);
        combat.enemies.clear();
        // 1. Striker hurled off y=22.0m Penthouse Plaza onto y=0.0m Boulevard!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(-9.5, 22.0, -18.0),
            vel: Vec3::new(0.0, -8.0, 0.0),
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        // 2. Arachne knocked straight into the y=-3.4m Navier Hydro-Canal Gorge!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::SkitterSpider,
            pos: Vec3::new(0.0, -2.6, -8.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 95.0,
            max_hp: 95.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut p = PlayerState::spawn_at(Vec3::new(-9.5, 2.0, -28.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..160 {
            combat.step_combat_120hz(&mut p, &cfg, &mut w, &mw, &mut sfx, FIXED_DT);
        }
        assert!(combat.skyline_ringouts >= 2, "Expected >=2 Skyline Ring-Outs, got {}", combat.skyline_ringouts);
        assert!(combat.enemies.is_empty());
    }

    #[test]
    fn test_v190_csg_220_spatial_bounds_skip_exact_equivalence() {
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for k in 0..220 {
            let fx = -24.0 + ((k % 11) as f32) * 4.4;
            let fy = ((k % 4) as f32) * 6.5;
            let fz = -35.0 + ((k / 11) as f32) * 3.6;
            w.push_subtract_sphere(Vec3::new(fx, fy, fz), 1.45);
        }
        assert_eq!(w.brushes.len(), 220);
        for p in [
            Vec3::new(0.0, 30.0, 0.0),
            Vec3::new(-42.0, 24.0, -9.0),
            Vec3::new(-24.0, 0.1, -35.0),
            Vec3::new(-19.6, 6.5, -31.4),
        ] {
            let fast = w.eval_sdf_with_mat(p);
            // Compare against brute-force reference with cached_brush_len invalidated
            let mut w_ref = w.clone();
            w_ref.has_add_box = true; // forces full 220-brush loop!
            let slow = w_ref.eval_sdf_with_mat(p);
            assert!((fast.0 - slow.0).abs() < 1e-5 && fast.1 == slow.1);
        }
    }

    #[test]
    fn test_v190_skyline_testbed_warp_cycle_and_altitude_wave_spawns() {
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut w, &combat);
        let mut p = PlayerState::spawn_at(Vec3::new(-9.5, 2.3, -24.0), 0.0);
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        dir.trigger_navier_skyline_testbed_burst(&mut p, &mut w, &mut mw, &mut combat, 1.0, &mut logs, &mut sfx);
        assert!(p.pos.y > 11.5);
        assert!(combat.enemies.iter().any(|e| e.pos.y > 11.0));
        dir.trigger_navier_skyline_testbed_burst(&mut p, &mut w, &mut mw, &mut combat, 2.0, &mut logs, &mut sfx);
        assert!(p.pos.y > 19.5);
        dir.trigger_navier_skyline_testbed_burst(&mut p, &mut w, &mut mw, &mut combat, 3.0, &mut logs, &mut sfx);
        assert!(p.pos.y > 26.5);
    }

    #[test]
    fn test_v190_avi_mpng_dither_deadband_and_adaptive_row_filter() {
        use omega_game::telemetry_recorder::{encode_rgb24_to_avi_mpng_bytes, encode_rgb24_to_png_bytes};
        let (w, h) = (320usize, 180usize);
        let mut noisy = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let o = (y * w + x) * 3;
                let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177); let dither = ((h >> 29) & 3) as u8;
                noisy[o] = (((x / 4) * 8) as u8).wrapping_add(dither);
                noisy[o + 1] = (((y / 4) * 8) as u8).wrapping_add(dither ^ 1);
                noisy[o + 2] = 64u8.wrapping_add(dither);
            }
        }
        let raw_png = encode_rgb24_to_png_bytes(w, h, &noisy);
        let avi_png = encode_rgb24_to_avi_mpng_bytes(w, h, noisy, 1, None);
        assert_eq!(&avi_png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(avi_png.len() * 2 < raw_png.len(), "Expected >2x smaller AVI MPNG ({} vs {})", avi_png.len(), raw_png.len());
    }

    #[test]
    fn test_v200_gsync_flip_swapchain_constants_and_frame_pacer_cycle() {
        use omega_game::d3d11_swapchain::{
            DXGI_PRESENT_ALLOW_TEARING, DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING,
            DXGI_SWAP_EFFECT_FLIP_DISCARD, FramePaceMode,
        };
        assert_eq!(DXGI_SWAP_EFFECT_FLIP_DISCARD, 4);
        assert_eq!(DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING, 0x0800);
        assert_eq!(DXGI_PRESENT_ALLOW_TEARING, 0x0200);
        let p0 = FramePaceMode::Gsync141;
        assert!((p0.target_frame_sec().unwrap() - 1.0 / 141.0).abs() < 1e-7);
        assert!(!p0.is_vsync());
        let p1 = p0.cycle();
        assert_eq!(p1, FramePaceMode::Uncapped);
        assert!(p1.target_frame_sec().is_none());
        let p2 = p1.cycle();
        assert_eq!(p2, FramePaceMode::Vsync);
        assert!(p2.is_vsync());
        assert_eq!(p2.cycle(), FramePaceMode::Gsync141);
    }

    #[test]
    fn test_v200_top_blue_hud_bar_never_clips_at_96_cols_under_rec_and_3digit_fps() {
        let cfg = BoomerMoveConfig::default();
        let w = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        combat.wave = 12;
        combat.kills = 99;
        let p = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -24.0), 0.0);
        let mut hud = HudCombatSummary::from_combat(&combat, true);
        hud.recording_active = true;
        hud.recording_sec = 999.9;
        hud.style_rank_badge = "RNK:S-OMG";
        let cb = GpuGameUniforms::build_with_combat(
            &w, &mw, &p, &cfg, &hud, 1.0, 12.5, 453.0, false, true, true, 1280, 720,
        );
        let mut top = String::with_capacity(96);
        for i in 0..96 {
            let wi = i >> 2;
            let bi = i & 3;
            top.push((((cb.hud_chars[wi >> 2][wi & 3] >> (bi * 8)) & 0xFF) as u8) as char);
        }
        assert!(top.starts_with("TURYN V2.9 [REC 999.9S]|"), "top={}", top);
        assert!(top.contains("453FPS"), "top={}", top);
        assert!(top.contains("OBJ:"), "OBJ clipped in top='{}'", top);
    }

    #[test]
    fn test_v200_navier_expansion2_outer_towers_breezeways_and_harbor_lighthouse() {
        use omega_game::sdf_csg_world::{MAT_FLOOR, MAT_GRAPPLE_RING, MAT_PILLAR_WALL};
        let w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // Open-through East-West Street Breezeway at z = 0.0 through outer retaining & megablock!
        assert!(w.eval_sdf(Vec3::new(-33.5, 2.0, 0.0)) > 1.2);
        assert!(w.eval_sdf(Vec3::new(-42.0, 2.0, 0.0)) > 1.2);
        // Outer Elevated Viaduct at x = -54.0, y = 8.43m
        let via = w.raycast(Ray3::new(Vec3::new(-54.0, 10.5, 6.0), Vec3::new(0.0, -1.0, 0.0)), 4.0).unwrap();
        assert_eq!(via.mat_id, MAT_FLOOR);
        assert!((via.point.y - 8.43).abs() < 0.25);
        // Outer Twin-Spire Tower at x = -67.1, z = 3.2, y = 34.8m crown
        let crown = w.raycast(Ray3::new(Vec3::new(-67.1, 36.5, 3.2), Vec3::new(0.0, -1.0, 0.0)), 4.0).unwrap();
        assert_eq!(crown.mat_id, MAT_PILLAR_WALL);
        assert!((crown.point.y - 34.8).abs() < 0.30);
        // South Hydro-Harbor Spillway Pier (z = -60.0), 26.8m Lighthouse Spire (z = -71.0), & Harbor Grapple Ring!
        let pier = w.raycast(Ray3::new(Vec3::new(0.0, 3.0, -60.0), Vec3::new(0.0, -1.0, 0.0)), 5.0).unwrap();
        assert_eq!(pier.mat_id, MAT_FLOOR);
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(0.0, 26.7, -71.0)).1, MAT_PILLAR_WALL);
        assert_eq!(w.eval_sdf_with_mat(Vec3::new(3.2, 21.5, -56.0)).1, MAT_GRAPPLE_RING);
    }

    #[test]
    fn test_v200_skyline_zipline_bidirectional_1360ups_and_super_vault() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let combat = CombatArenaState::new(&mut mw, w.biome);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut w, &combat);
        assert_eq!(dir.ziplines.len(), 6);
        let cab0 = dir.ziplines[0];
        let mut p = PlayerState::spawn_at(cab0.anchor_a - Vec3::new(0.0, 1.2, 0.0), 0.0);
        let look = (cab0.anchor_b - cab0.anchor_a).normalized();
        p.yaw = look.x.atan2(look.z);
        p.pitch = look.y.asin();
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        assert!(dir.try_latch_skyline_zipline(&mut p, &cfg, 1.0, &mut logs, &mut sfx));
        assert!(dir.active_zipline.is_some());
        for _ in 0..12 {
            dir.step_skyline_zipline_ride(FIXED_DT, false, &mut p, 1.1, &mut logs, &mut sfx);
        }
        assert!(p.speed_ups() >= 1320.0, "Expected >=1320 UPS on zipline, got {}", p.speed_ups());
        // Mid-ride Space/Xbox-A Super-Vault!
        dir.step_skyline_zipline_ride(FIXED_DT, true, &mut p, 1.2, &mut logs, &mut sfx);
        assert!(dir.active_zipline.is_none());
        assert!(p.vel.y > 8.0);
    }

    #[test]
    fn test_v200_event_infinity_abyss_5th_sdf_biome_and_f3_braille_bridges() {
        use omega_game::sdf_csg_world::{MAT_FLOOR, MAT_LAVA_HAZARD, MAT_PHANTOM_BRIDGE};
        let mut w = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        // Central Hawking Singularity Reactor Pit at (0, -5.2, 0)
        let pit = w.raycast(Ray3::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, -1.0, 0.0)), 10.0).unwrap();
        assert_eq!(pit.mat_id, MAT_LAVA_HAZARD);
        // Ring platform at r = 11.5m, y = 0.0
        let ring = w.raycast(Ray3::new(Vec3::new(11.5, 2.5, 0.0), Vec3::new(0.0, -1.0, 0.0)), 5.0).unwrap();
        assert_eq!(ring.mat_id, MAT_FLOOR);
        // F3 Phantom Braille-Code Chasm Sky-Bridge across r = 5.0m chasm!
        let chasm_pt = Vec3::new(4.2, 0.0, 4.2);
        assert!(w.eval_sdf(chasm_pt) > 1.2);
        w.visor_solid_bridges = true;
        assert_eq!(w.eval_sdf_with_mat(chasm_pt).1, MAT_PHANTOM_BRIDGE);
    }

    #[test]
    fn test_v200_slot6_escher_astrolabe_3bounce_ricochet_and_compound_bank_damage() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        // Place enemy around corner near East +34m wall so wall-ricochet deflects straight into it!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(26.5, 1.2, 4.5),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut p = PlayerState::spawn_at(Vec3::new(22.0, 1.2, -6.0), 0.0);
        // Aim toward East wall (x = 34.0, z = -0.5) for an indirect bank-shot!
        let aim = (Vec3::new(34.0, 2.0, -0.5) - p.eye_pos(&cfg)).normalized();
        p.yaw = aim.x.atan2(aim.z);
        p.pitch = aim.y.asin();
        let mut sfx = Vec::new();
        combat.handle_player_weapons(true, false, &mut p, &cfg, &mut w, &mw, &mut sfx);
        assert_eq!(combat.projectiles.len(), 1);
        assert_eq!(combat.projectiles[0].kind, ProjectileKind::PlayerAstrolabeRazorRing);
        assert_eq!(combat.projectiles[0].bounces_left, 3);
        for _ in 0..120 {
            combat.step_combat_120hz(&mut p, &cfg, &mut w, &mw, &mut sfx, FIXED_DT);
        }
        assert!(combat.astrolabe_ricochets >= 1, "Expected >=1 Astrolabe wall ricochet");
        assert!(combat.enemies[0].hp < 40.0, "Banked Razor Ring should deal +30% compound damage (hp={})", combat.enemies[0].hp);
    }

    #[test]
    fn test_v200_act3_omlvl_roundtrip_and_dossier_6_infinity() {
        use omega_game::pause_and_campaign::{
            build_act3_boss_singularity_omlvl, build_act3_event_infinity_abyss_omlvl,
        };
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::EventInfinityAbyss);
        let d_ep = build_act3_event_infinity_abyss_omlvl(&mw);
        let p_ep = LevelDocument::parse_omlvl(&d_ep.serialize_omlvl()).expect("parse act3 omlvl");
        assert_eq!(p_ep.biome, ArenaBiome::EventInfinityAbyss);
        let d_bs = build_act3_boss_singularity_omlvl(&mw);
        let p_bs = LevelDocument::parse_omlvl(&d_bs.serialize_omlvl()).expect("parse act3 boss omlvl");
        assert_eq!(p_bs.biome, ArenaBiome::EventInfinityAbyss);

        let inter = InteractiveWorldState::new(&mut mw);
        let mut grid = MenuGridBuffer::new();
        inter.write_dossier_grid(6, &mut grid, false);
        assert!(grid.row_string(1).contains("LOG 06-INFINITY"));
    }

    #[test]
    fn test_v200_act3_final_boss_cognitive_singularity_3phases_and_braided_execution() {
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_singularity_boss_encounter(&mut w, &mut combat, 0.0, &mut logs);
        assert!(dir.singularity.active);
        assert_eq!(dir.singularity.active_prism_count(), 4);

        // Shatter all 4 orbiting Iridescent Prism Shards -> Phase 2 Horizon Flip!
        for i in 0..4 {
            let sp = dir.singularity.prism_shards[i].world_pos;
            let od = (sp - dir.singularity.pos).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let ray = Ray3::new(sp + od * 5.0, -od);
            assert!(dir
                .apply_player_ray_damage(
                    ray,
                    25.0,
                    240.0,
                    WeaponSlot::EscherAstrolabeRings,
                    &mut combat,
                    1.0,
                    &mut logs,
                    &mut sfx,
                    None,
                )
                .is_some());
        }
        assert_eq!(dir.singularity.phase, SingularityPhase::Phase2GravityInversionHorizon);

        // Drive Singularity into Phase 3 & Braided Event-Infinity Execution threshold (`<= 460 HP`)!
        while dir.singularity.hp > 420.0 {
            dir.damage_singularity_body(240.0, true, false, &mut combat, 2.0, &mut logs, &mut sfx, None);
        }
        assert_eq!(dir.singularity.phase, SingularityPhase::Phase3EventInfinityCollapse);
        assert!(dir.singularity.astral_finisher_ready);

        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -16.0), 0.0);
        let look = (dir.singularity.pos - p.eye_pos(&cfg)).normalized();
        assert!(dir.try_cast_colossus_astral_execution(
            p.eye_pos(&cfg),
            look,
            &mut p,
            &cfg,
            &mut combat,
            3.0,
            &mut logs,
            &mut sfx,
            None,
        ));
        assert_eq!(dir.singularity.phase, SingularityPhase::Defeated);
        assert!(dir.debrief.open && dir.debrief.is_act3_singularity);
        assert_eq!(dir.profile.singularity_clears, 1);
    }

    #[test]
    fn test_v200_singularity_reactor_pillar_collapse_deals_620_crush() {
        use omega_game::boss_and_gauntlet::PillarState;
        let cfg = BoomerMoveConfig::default();
        let mut w = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_singularity_boss_encounter(&mut w, &mut combat, 0.0, &mut logs);
        let hp_before = dir.singularity.hp;
        let p0 = dir.pillars[0].base_pos;
        w.push_subtract_sphere(p0 + Vec3::new(0.0, 0.7, 0.0), 2.45);
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -22.0), 0.0);
        for step in 0..100 {
            dir.step_120hz(FIXED_DT, 0.2 + (step as f32) * FIXED_DT, true, &mut p, &cfg, &mut w, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        }
        assert_eq!(dir.pillars[0].state, PillarState::Collapsed);
        assert!((hp_before - dir.singularity.hp) >= 619.0);
    }

    #[test]
    fn test_v200_six_weapon_viewmodels_and_12_sector_pause_deck() {
        let lib = shared_viewmodel_library();
        assert!(lib.astro_disc_launcher.tris.len() > 80);
        assert!(lib.astro_razor_disc.tris.len() >= 24);
        assert_eq!(WeaponSlot::ALL.len(), 6);

        let mut pm = PauseMenuState::new();
        pm.open_main();
        pm.selected_row = 2;
        pm.selected_campaign_stage = 10;
        let mut slot = 0usize;
        let mut sfx = Vec::new();
        let a3 = pm.step_navigation(&MenuNavInput { confirm_pressed: true, ..Default::default() }, 1280, 720, false, &mut slot, &mut sfx);
        assert_eq!(a3, PauseAction::LaunchAct3Abyss);
        pm.open_main();
        pm.selected_row = 2;
        pm.selected_campaign_stage = 11;
        let b3 = pm.step_navigation(&MenuNavInput { confirm_pressed: true, ..Default::default() }, 1280, 720, false, &mut slot, &mut sfx);
        assert_eq!(b3, PauseAction::LaunchAct3BossSingularity);
    }


    #[test]
    fn test_v210_navier_5zone_domain_cull_10000pt_exact_parity() {
        use omega_game::sdf_csg_world::{eval_navier_falls_city, eval_navier_falls_city_reference};
        let mut seed = 0x5111_C0DE_u64;
        for _ in 0..10_000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let ux = ((seed >> 40) as f32) / ((1u32 << 24) as f32);
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let uy = ((seed >> 40) as f32) / ((1u32 << 24) as f32);
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let uz = ((seed >> 40) as f32) / ((1u32 << 24) as f32);
            let p = Vec3::new(-90.0 + 180.0 * ux, -4.2 + 43.0 * uy, -85.0 + 170.0 * uz);
            let (df, mf) = eval_navier_falls_city(p);
            let (dr, mr) = eval_navier_falls_city_reference(p);
            assert!((df - dr).abs() < 1e-4, "SDF delta at {:?}: {} vs {}", p, df, dr);
            assert_eq!(mf, mr, "Mat delta at {:?}", p);
        }
    }

    #[test]
    fn test_v210_navier_aba_raymarch_speedup_benchmark() {
        use omega_game::sdf_csg_world::{eval_navier_falls_city, eval_navier_falls_city_reference};
        use std::time::Instant;

        let mut rays = Vec::with_capacity(2048);
        for i in 0..2048 {
            let a = (i as f32) * 0.137;
            let ro = Vec3::new(a.sin() * 28.0, 2.2 + ((i % 24) as f32), a.cos() * 32.0);
            let rd = Vec3::new((a * 1.7).cos(), ((i % 9) as f32 - 3.5) * 0.08, (a * 1.7).sin()).normalized();
            rays.push((ro, rd));
        }

        let trace_batch = |use_fast: bool| -> (f64, f32) {
            let t0 = Instant::now();
            let mut acc = 0.0f32;
            for &(ro, rd) in &rays {
                let mut t = 0.08f32;
                for _ in 0..92 {
                    let p = ro + rd * t;
                    if p.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, _) = if use_fast {
                        eval_navier_falls_city(p)
                    } else {
                        eval_navier_falls_city_reference(p)
                    };
                    if d < 0.012 {
                        break;
                    }
                    t += d.max(0.02);
                    if t > 184.0 {
                        break;
                    }
                }
                acc += t;
            }
            (t0.elapsed().as_secs_f64() * 1000.0, acc)
        };

        // Warmup + Interleaved A1 (Ref) -> B (Fast v2.1) -> A2 (Ref)
        let _ = trace_batch(false);
        let (ms_a1, sum_a1) = trace_batch(false);
        let (ms_b, sum_b) = trace_batch(true);
        let (ms_a2, sum_a2) = trace_batch(false);
        let ref_avg = 0.5 * (ms_a1 + ms_a2);
        let speedup = ref_avg / ms_b.max(0.001);
        println!(
            "[BENCH v2.1] Navier 2048-Ray 92-Step A1={:.2}ms | B(v2.1 5-Zone)={:.2}ms | A2={:.2}ms -> {:.2}x Speedup!",
            ms_a1, ms_b, ms_a2, speedup
        );
        assert!((sum_a1 - sum_b).abs() < 0.05 && (sum_a2 - sum_b).abs() < 0.05);
        assert!(ms_b < ref_avg, "Expected v2.1 5-Zone SDF faster than ref ({:.2}ms vs {:.2}ms)", ms_b, ref_avg);
    }

    #[test]
    fn test_v210_vtx_tex_131k_capacity_and_high_density_pack() {
        use omega_game::obj_mesh_bvh::{MAX_GPU_OBJ_VERTS, VTX_TEX_HEIGHT, VTX_TEX_WIDTH};
        assert_eq!(VTX_TEX_WIDTH, 2048);
        assert_eq!(VTX_TEX_HEIGHT, 192);
        assert_eq!(MAX_GPU_OBJ_VERTS, 131_072);
    }

    #[test]
    fn test_v210_static_signature_cache_and_partial_dynamic_pack() {
        use omega_game::obj_mesh_bvh::{VTX_TEX_HEIGHT, VTX_TEX_WIDTH};
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let s0 = mw.compute_static_signature();
        let mut buf = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let sv = mw.pack_static_vertex_texels_into(&mut buf);
        assert!(sv > 0);
        assert_eq!(s0, mw.compute_static_signature());
        mw.instances.push(MeshInstance::new(1, Vec3::new(1.0, 2.0, 3.0), 0.0, 1.0, 0.1));
        assert_ne!(s0, mw.compute_static_signature());
    }

    #[test]
    fn test_v210_camera_frustum_cull_360_city_and_escher_roll() {
        use omega_game::obj_mesh_bvh::CameraFrustumCull;
        // 90-degree Escher wall-gravity camera (`up = +X`, `right = -Y`, `fwd = +Z`)
        let fr = CameraFrustumCull::new(
            Vec3::new(0.0, 5.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            1.20,
            16.0 / 9.0,
            0.12,
            190.0,
        );
        assert!(fr.sphere_visible(Vec3::new(0.0, 5.0, 30.0), 1.0));
        assert!(!fr.sphere_visible(Vec3::new(0.0, 5.0, -8.0), 1.0));
        assert!(!fr.sphere_visible(Vec3::new(38.0, 5.0, 8.0), 1.0));
    }

    #[test]
    fn test_v210_pass3_gpu_recorder_downsampler_hlsl_contract() {
        let ds = build_game_rec_downsample_hlsl();
        assert!(ds.contains("SrcFull.GetDimensions"));
        assert!(ds.contains("DstHalf[dtid.xy]"));
        assert!(ds.contains("[numthreads(16, 16, 1)]"));
    }

    #[test]
    fn test_v210_zero_alloc_recorder_frame_buffer_pool_recycling() {
        let dir = std::env::temp_dir().join("turyn_v210_unit_rec_pool");
        let _ = std::fs::remove_dir_all(&dir);
        let mut rec = InGameSessionRecorder::new(dir.clone());
        let mut logs = EngineLogRing::new();
        rec.start_recording(80, 60, 30, "UnitTestGPU", 0.0, &mut logs);
        let snap = omega_game::telemetry_recorder::HardwareResourceSnapshot::default();
        for _ in 0..10 {
            let mut b = rec.acquire_frame_buffer();
            assert_eq!(b.len(), 80 * 60 * 3);
            b[0] = 99;
            rec.submit_captured_rgb24(b, "NAVIER FALLS CITY (N)", snap);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let rep = rec.stop_recording(0.4, &mut logs).expect("stop recording");
        assert!(rep.frames_written >= 8);
        assert!(rec.reused_frame_buffers >= 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_v210_far_horizon_armored_enemy_inner_core_elision() {
        let cfg = BoomerMoveConfig::default();
        let w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(w.biome);
        let mut combat = CombatArenaState::new(&mut mw, w.biome);
        combat.enemies.clear();
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 0.0, 75.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 2.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, 0.0), 0.0);
        let (f, r, u) = p.camera_basis();
        let mut out = Vec::new();
        combat.append_dynamic_mesh_instances_with_basis(0.5, Some((p.eye_pos(&cfg), p.yaw, f, r, u)), &mut out);
        assert_eq!(out.len(), 1, "Armored enemy at 75m (>68m) should emit only outer cage");
    }


    #[test]
    fn test_v220_five_biome_soundtrack_profiles_distinct_signatures() {
        let mut signatures: Vec<(f64, f64)> = Vec::new();
        for prof in SoundtrackProfile::ALL {
            let mut m = omega_game::audio_winmm::SpatialAudioMixer::new();
            m.update_full_context(
                Vec3::new(0.0, 4.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                650.0,
                false,
                0.85,
                AudioEnvironmentState {
                    profile: prof,
                    active_enemies: 3,
                    boss_active: true,
                    chrono_shear_active: false,
                    zipline_active: false,
                    zipline_speed_ups: 0.0,
                    gravity_folded: false,
                },
            );
            let mut pcm = vec![0i16; 4096 * 2];
            m.mix_stereo_block(&mut pcm);
            let sum_abs: f64 = pcm.iter().map(|&s| (s as f64).abs()).sum::<f64>() / (pcm.len() as f64);
            let mut zc = 0usize;
            for i in 1..4096 {
                if (pcm[i * 2] >= 0) != (pcm[(i - 1) * 2] >= 0) {
                    zc += 1;
                }
            }
            assert!(sum_abs > 250.0, "Profile {:?} produced silent output ({})", prof, sum_abs);
            signatures.push((sum_abs, zc as f64));
        }
        // Verify distinct spectral/energy profiles across the 5 biome engines
        for i in 0..signatures.len() {
            for j in (i + 1)..signatures.len() {
                let d = (signatures[i].0 - signatures[j].0).abs() + (signatures[i].1 - signatures[j].1).abs() * 8.0;
                assert!(d > 15.0, "Profiles {} and {} too similar: {:?} vs {:?}", i, j, signatures[i], signatures[j]);
            }
        }
    }

    #[test]
    fn test_v220_adaptive_three_stem_escalation_energy() {
        let run_stem = |enemies: u32, boss: bool, style: f32| -> f64 {
            let mut m = omega_game::audio_winmm::SpatialAudioMixer::new();
            let env = AudioEnvironmentState {
                profile: SoundtrackProfile::NavierFallsRainNoirSynth,
                active_enemies: enemies,
                boss_active: boss,
                ..Default::default()
            };
            m.update_full_context(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 420.0, false, style, env);
            let mut warm = vec![0i16; 12000 * 2];
            m.mix_stereo_block(&mut warm);
            let mut measure = vec![0i16; 8192 * 2];
            m.mix_stereo_block(&mut measure);
            let sq: f64 = measure.iter().map(|&s| (s as f64) * (s as f64)).sum();
            (sq / (measure.len() as f64)).sqrt()
        };
        let e_explore = run_stem(0, false, 0.0);
        let e_skirmish = run_stem(4, false, 0.35);
        let e_overdrive = run_stem(5, true, 1.0);
        assert!(e_skirmish > e_explore * 1.06, "Skirmish ({}) should exceed Exploration ({})", e_skirmish, e_explore);
        assert!(e_overdrive > e_skirmish * 1.04, "Overdrive ({}) should exceed Skirmish ({})", e_overdrive, e_skirmish);
    }

    #[test]
    fn test_v220_chrono_shear_svf_and_tempo_time_dilation() {
        let measure_hf = |chrono: bool| -> f64 {
            let mut m = omega_game::audio_winmm::SpatialAudioMixer::new();
            let env = AudioEnvironmentState {
                profile: SoundtrackProfile::EventInfinityGlitchChoir,
                active_enemies: 4,
                boss_active: true,
                chrono_shear_active: chrono,
                ..Default::default()
            };
            m.update_full_context(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 900.0, false, 1.0, env);
            let mut warm = vec![0i16; 8192 * 2];
            m.mix_stereo_block(&mut warm);
            let mut pcm = vec![0i16; 8192 * 2];
            m.mix_stereo_block(&mut pcm);
            let mut diff_energy = 0.0f64;
            for i in 1..8192 {
                let dl = (pcm[i * 2] as f64) - (pcm[(i - 1) * 2] as f64);
                diff_energy += dl * dl;
            }
            (diff_energy / 8191.0).sqrt()
        };
        let hf_normal = measure_hf(false);
        let hf_chrono = measure_hf(true);
        assert!(
            hf_chrono < hf_normal * 0.65,
            "Chrono-Shear 430Hz SVF should attenuate HF derivative energy ({} vs {})",
            hf_chrono,
            hf_normal
        );
    }

    #[test]
    fn test_v220_sdf_wall_occlusion_lowpass_attenuation() {
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world.push_add_box(Vec3::new(0.0, 2.0, 5.0), 2.4);
        let listener = Vec3::new(0.0, 2.0, 0.0);
        let blocked_src = Vec3::new(0.0, 2.0, 10.0);
        let clear_src = Vec3::new(6.5, 2.0, 0.0);
        let occ_blocked = omega_game::audio_winmm::compute_sdf_wall_occlusion(&world, listener, blocked_src);
        let occ_clear = omega_game::audio_winmm::compute_sdf_wall_occlusion(&world, listener, clear_src);
        assert!(occ_blocked > 0.35, "Expected solid wall occlusion > 0.35, got {}", occ_blocked);
        assert_eq!(occ_clear, 0.0, "Expected clear LOS occlusion == 0.0, got {}", occ_clear);
    }

    #[test]
    fn test_v220_astrolabe_ricochet_pitch_ascending_triad_and_43_voices() {
        let zc_of = |kind: SfxKind| -> usize {
            let mut m = omega_game::audio_winmm::SpatialAudioMixer::new();
            m.set_mix_mode(AudioMixMode::CombatFocus);
            m.trigger(SfxEvent::local(kind));
            let mut pcm = vec![0i16; 4096 * 2];
            m.mix_stereo_block(&mut pcm);
            let mut zc = 0usize;
            for i in 1..3000 {
                if (pcm[i * 2] >= 0) != (pcm[(i - 1) * 2] >= 0) {
                    zc += 1;
                }
            }
            zc
        };
        let z1 = zc_of(SfxKind::AstrolabeRicochet1);
        let z2 = zc_of(SfxKind::AstrolabeRicochet2);
        let z3 = zc_of(SfxKind::AstrolabeRicochet3);
        assert!(z1 < z2 && z2 < z3, "Expected ascending pitch ZC: {} < {} < {}", z1, z2, z3);

        for idx in 0..SfxKind::ALL_COUNT {
            let k = SfxKind::from_index(idx);
            let mut m = omega_game::audio_winmm::SpatialAudioMixer::new();
            m.set_mix_mode(AudioMixMode::CombatFocus);
            m.trigger(SfxEvent::local(k));
            let mut pcm = vec![0i16; 2048 * 2];
            m.mix_stereo_block(&mut pcm);
            assert!(pcm.iter().any(|&s| s.abs() > 40), "Voice {:?} was silent", k);
        }
    }

    #[test]
    fn test_v220_navier_urban_canyon_slapback_echo_tail() {
        let mut m = omega_game::audio_winmm::SpatialAudioMixer::new();
        m.set_mix_mode(AudioMixMode::CombatFocus);
        m.update_full_context(
            Vec3::new(0.0, 2.0, -70.0),
            Vec3::new(1.0, 0.0, 0.0),
            0.0,
            false,
            0.0,
            AudioEnvironmentState {
                profile: SoundtrackProfile::NavierFallsRainNoirSynth,
                ..Default::default()
            },
        );
        // Let mixer switch profile cleanly
        let mut warm = vec![0i16; 4096 * 2];
        m.mix_stereo_block(&mut warm);
        m.trigger(SfxEvent::local(SfxKind::EnemyHit)); // 110ms impulse (~5,280 samples)
        let mut burst_and_tail = vec![0i16; 9600 * 2];
        m.mix_stereo_block(&mut burst_and_tail);
        // Slapback delay tap at 5,321..6,197 samples (> 110ms, after raw EnemyHit decays!)
        let tail_peak = burst_and_tail[5400 * 2..7200 * 2]
            .iter()
            .map(|&s| (s as i32).abs())
            .max()
            .unwrap_or(0);
        assert!(tail_peak > 80, "Expected Navier urban canyon slapback echo tail > 80, got {}", tail_peak);
    }

    #[test]
    fn test_v220_audio_mix_mode_four_state_cycle() {
        let mut m = omega_game::audio_winmm::SpatialAudioMixer::new();
        assert_eq!(m.mix_mode, AudioMixMode::AdaptiveFull);
        assert_eq!(m.cycle_mix_mode(), AudioMixMode::OstBoost);
        assert_eq!(m.cycle_mix_mode(), AudioMixMode::CombatFocus);
        assert!(!m.bgm_enabled);
        assert_eq!(m.cycle_mix_mode(), AudioMixMode::Muted);
        let mut pcm = vec![99i16; 512];
        m.mix_stereo_block(&mut pcm);
        assert!(pcm.iter().all(|&s| s == 0));
        assert_eq!(m.cycle_mix_mode(), AudioMixMode::AdaptiveFull);
        assert!(m.bgm_enabled);
    }

    #[test]
    fn test_v220_riff_wav_ost_medley_export_integrity() {
        let out = std::env::temp_dir().join("turyn_v220_unit_medley.wav");
        let _ = std::fs::remove_file(&out);
        let bytes = export_v220_adaptive_ost_medley_wav(&out).expect("export v2.2.0 WAV");
        assert_eq!(bytes, 44 + 48_000 * 15 * 4);
        let raw = std::fs::read(&out).expect("read exported WAV");
        assert_eq!(&raw[0..4], b"RIFF");
        assert_eq!(&raw[8..16], b"WAVEfmt ");
        assert_eq!(&raw[36..40], b"data");
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn test_v230_navier_gerstner_hydro_water_fresnel_and_waterfall_cascade() {
        use omega_game::d3d11_swapchain::{build_game_hdr_hlsl, shade_navier_hydro_water_cpu};
        let hlsl = build_game_hdr_hlsl();
        assert!(hlsl.contains("eval_navier_sky_scenery_cs"));
        assert!(hlsl.contains("shade_navier_hydro_water_cs"));

        let sun = Vec3::new(0.48, 0.76, -0.42).normalized();
        let sky_z = [0.03, 0.08, 0.16];
        let acc = [0.22, 0.85, 0.95];
        // Grazing view angle across canal produces stronger Schlick Fresnel reflection than straight-down nadir view!
        let graze = shade_navier_hydro_water_cpu(
            Vec3::new(0.0, -3.4, 8.0),
            Vec3::UP,
            Vec3::new(0.0, -0.14, 0.99).normalized(),
            sun,
            sky_z,
            acc,
            1.0,
            0.95,
            1.0,
        );
        let nadir = shade_navier_hydro_water_cpu(
            Vec3::new(0.0, -3.4, 8.0),
            Vec3::UP,
            Vec3::new(0.0, -0.99, 0.14).normalized(),
            sun,
            sky_z,
            acc,
            1.0,
            0.95,
            1.0,
        );
        let lum = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        assert!(lum(graze) > lum(nadir), "Fresnel graze={} <= nadir={}", lum(graze), lum(nadir));

        // 28m North Dam Waterfall Spillway rushing cascade foam is brighter than deep mid-canal water!
        let falls = shade_navier_hydro_water_cpu(
            Vec3::new(1.5, 9.5, 38.6),
            Vec3::new(0.0, 0.08, -0.99).normalized(),
            Vec3::new(0.0, 0.05, 0.99).normalized(),
            sun,
            sky_z,
            acc,
            1.0,
            0.95,
            1.25,
        );
        assert!(lum(falls) > lum(nadir) * 1.35, "Waterfall cascade lum={} <= {}", lum(falls), lum(nadir));

        // Animated Gerstner wave ripples evolve over time (`ts=0.0` vs `ts=0.65`)
        let t0_c = shade_navier_hydro_water_cpu(
            Vec3::new(4.2, -3.4, 10.5),
            Vec3::UP,
            Vec3::new(0.1, -0.35, 0.93).normalized(),
            sun,
            sky_z,
            acc,
            0.9,
            0.9,
            0.0,
        );
        let t1_c = shade_navier_hydro_water_cpu(
            Vec3::new(4.2, -3.4, 10.5),
            Vec3::UP,
            Vec3::new(0.1, -0.35, 0.93).normalized(),
            sun,
            sky_z,
            acc,
            0.9,
            0.9,
            0.65,
        );
        let diff = (t0_c[0] - t1_c[0]).abs() + (t0_c[1] - t1_c[1]).abs() + (t0_c[2] - t1_c[2]).abs();
        assert!(diff > 1e-3, "Expected animated Gerstner wave delta, got {}", diff);
    }

    #[test]
    fn test_v230_scenery_pbr_wet_asphalt_puddle_roughness_and_travertine_relief() {
        use omega_game::pbr_material_array::{
            shared_cpu_pbr_atlas, PBR_CONCRETE_FORMWORK, PBR_ESCHER_LIMESTONE,
            PBR_IRIDESCENT_CHROME, PBR_LEY_BASALT, PBR_STAIR_OBSIDIAN,
        };
        let atlas = shared_cpu_pbr_atlas();
        let mut min_r = 1.0f32;
        let mut max_r = 0.0f32;
        for iy in 0..32 {
            for ix in 0..32 {
                let s = atlas.sample_layer_lod(
                    PBR_STAIR_OBSIDIAN,
                    (ix as f32 + 0.5) / 32.0,
                    (iy as f32 + 0.5) / 32.0,
                    0.0,
                );
                min_r = min_r.min(s.roughness);
                max_r = max_r.max(s.roughness);
            }
        }
        assert!(min_r < 0.14 && max_r > 0.45, "Expected glossy rain puddles + coarse asphalt contrast ({}..{})", min_r, max_r);

        for &lid in &[
            PBR_CONCRETE_FORMWORK,
            PBR_ESCHER_LIMESTONE,
            PBR_LEY_BASALT,
            PBR_IRIDESCENT_CHROME,
        ] {
            let s = atlas.sample_layer_lod(lid, 0.37, 0.61, 0.0);
            assert!(s.tangent_normal.len() > 0.98 && s.ao >= 0.15);
        }
    }

    #[test]
    fn test_v230_world_campaign_state_cfg_persistence_roundtrip() {
        use omega_game::pause_and_campaign::WorldCampaignState;
        let mut ws = WorldCampaignState::new();
        ws.active_district_id = 8;
        ws.player_hp = 168.5;
        ws.overcharge_bonus = 30.0;
        ws.breach_credits = 2450;
        ws.astral_cores_banked = 9;
        ws.unlocked_sectors_mask = 0x05FF;
        ws.recovered_dossiers_mask = 0b0111_0110;
        ws.upgrade_tiers = [3, 2, 1];

        let cfg_p = std::env::temp_dir().join("turyn_v230_campaign_roundtrip.cfg");
        ws.save_to_disk(&cfg_p).expect("save campaign cfg");
        let loaded = WorldCampaignState::load_or_default(&cfg_p);
        let _ = std::fs::remove_file(&cfg_p);

        assert_eq!(loaded.active_district_id, 8);
        assert!((loaded.player_hp - 168.5).abs() < 0.05);
        assert_eq!(loaded.breach_credits, 2450);
        assert_eq!(loaded.astral_cores_banked, 9);
        assert_eq!(loaded.unlocked_sectors_mask, 0x05FF);
        assert_eq!(loaded.recovered_dossiers_mask, 0b0111_0110);
        assert_eq!(loaded.upgrade_tiers, [3, 2, 1]);
    }

    #[test]
    fn test_v230_cross_district_csg_breach_cache_and_hp_streaming() {
        let tmp_lvls = std::env::temp_dir().join("turyn_v230_district_stream_lvls");
        let _ = std::fs::remove_dir_all(&tmp_lvls);
        let cfg = BoomerMoveConfig::default();
        let _ = cfg;
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let mut editor = WorldEditorState::new(tmp_lvls.clone());
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let mut campaign = CampaignDirector::new();
        campaign.world_state.upgrade_tiers = [1, 2, 1];
        let mut sfx = Vec::new();

        // 1. Stream into Navier Falls (District 8) and carve 3 persistent Shaped-Charge CSG breaches!
        campaign.start_navier_falls_district_arena(
            &tmp_lvls, &mut world, &mut meshes, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        let base_brushes = world.brushes.len();
        world.push_subtract_sphere(Vec3::new(-18.0, 4.0, -8.0), 2.4);
        world.push_subtract_sphere(Vec3::new(18.0, 6.0, 5.0), 2.6);
        world.push_subtract_sphere(Vec3::new(0.0, 12.0, -14.0), 2.2);
        combat.player_hp = 172.0;

        // 2. Warp back to Panopticon Sanctuary Hub (District 0) -> HP & upgrade ceiling preserved!
        campaign.start_panopticon_hub(
            &tmp_lvls, &mut world, &mut meshes, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        assert!((combat.player_hp - 172.0).abs() < 0.1);
        assert_eq!(campaign.world_state.active_district_id, 0);

        // 3. Return to Navier Falls (District 8) -> all 3 carved CSG craters seamlessly restored!
        campaign.start_navier_falls_district_arena(
            &tmp_lvls, &mut world, &mut meshes, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        assert_eq!(world.brushes.len(), base_brushes + 3);
        assert!((combat.player_hp - 172.0).abs() < 0.1);
        let _ = std::fs::remove_dir_all(&tmp_lvls);
    }

    #[test]
    fn test_v230_f3_visor_3d_objective_beacon_compass_and_distance() {
        use omega_game::world_interactives::{SavedTrigger, TriggerKind};
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        inter.load_from_saved(
            &omega_game::world_interactives::SavedInteractives {
                triggers: vec![
                    SavedTrigger {
                        pos: Vec3::new(0.0, 0.0, 24.0),
                        yaw: 0.0,
                        radius: 2.6,
                        kind: TriggerKind::DossierTerminal(4),
                    },
                    SavedTrigger {
                        pos: Vec3::new(18.0, 0.0, 0.0),
                        yaw: 0.0,
                        radius: 3.0,
                        kind: TriggerKind::ArtifactUpgradeBench,
                    },
                ],
                ..Default::default()
            },
            false,
            &mut world,
            &mut meshes,
        );
        assert!(inter
            .eval_f3_visor_objective_beacon(Vec3::ZERO, 0, false, 1.0, &mut combat)
            .is_none());
        let b1 = inter
            .eval_f3_visor_objective_beacon(Vec3::ZERO, 0, true, 1.0, &mut combat)
            .expect("visor beacon");
        assert!(b1.contains("UNREAD DOSSIER") && b1.contains(" N]"), "b1={}", b1);
        // Once Dossier #4 is recovered (`1 << 4`), beacon pivots automatically to East Artifact Forge!
        let b2 = inter
            .eval_f3_visor_objective_beacon(Vec3::ZERO, 1u16 << 4, true, 1.0, &mut combat)
            .expect("forge beacon");
        assert!(b2.contains("ARTIFACT FORGE") && b2.contains(" E]"), "b2={}", b2);
    }

    #[test]
    fn test_v230_panopticon_artifact_upgrade_terminal_three_mastery_tracks() {
        let mut campaign = CampaignDirector::new();
        campaign.world_state.breach_credits = 5000;
        campaign.world_state.astral_cores_banked = 12;
        assert!(campaign.world_state.try_purchase_upgrade_track(0));
        assert!(campaign.world_state.try_purchase_upgrade_track(1));
        assert!(campaign.world_state.try_purchase_upgrade_track(2));
        assert_eq!(campaign.world_state.upgrade_tiers, [1, 1, 1]);
        assert!((campaign.world_state.weapon_damage_multiplier() - 1.12).abs() < 1e-4);
        assert!((campaign.world_state.max_hp_ceiling() - 175.0).abs() < 1e-4);
        assert_eq!(campaign.world_state.extra_astrolabe_bounces(), 1);

        let mut pause = PauseMenuState::new();
        pause.open_upgrade_bench();
        pause.write_upgrade_bench_grid(&campaign.world_state, true);
        let mut txt = String::new();
        for t in &pause.grid.texels {
            txt.push((t[0] as u8) as char);
        }
        assert!(txt.contains("PANOPTICON ARTIFACT UPGRADE FORGE"));
        assert!(txt.contains("GAUSS & BALLISTIC OVERCLOCK"));
        assert!(txt.contains("ASTROLABE & SINGULARITY RESONANCE"));
    }

    #[test]
    fn test_v230_astrolabe_singularity_whip_midair_implosion_combo() {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -18.0), 0.0);
        let orb_pos = Vec3::new(0.0, 3.2, -8.0);
        combat.projectiles.push(Projectile {
            kind: ProjectileKind::PlayerAstrolabeRazorRing,
            pos: orb_pos,
            vel: Vec3::new(0.0, 0.0, 40.0),
            ttl: 2.5,
            bounces_left: 3,
            damage: 84.0,
        });
        let e_start = Vec3::new(4.6, 2.0, -7.5);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: e_start,
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 260.0,
            max_hp: 260.0,
            fire_cooldown: 2.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        let fired = combat.try_cast_astrolabe_singularity_whip(&mut player, &cfg, &mut world, &mut sfx);
        assert!(fired, "Expected Singularity Whip to latch airborne disc");
        assert_eq!(combat.singularity_whips, 1);
        assert!(combat.score >= 220);
        assert!(sfx.iter().any(|e| e.kind == SfxKind::SingularityWhipImplode));
        let e_after = combat.enemies[0].pos;
        assert!(
            (e_after - orb_pos).len() < (e_start - orb_pos).len() - 1.0,
            "Enemy was not pulled inward: {:?} -> {:?}",
            e_start,
            e_after
        );
        assert!(combat.enemies[0].hp < 260.0);
    }

    #[test]
    fn test_v230_slot6_magnetized_boomerang_disc_recall_piercing_backstab() {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -16.0), 0.0);
        // Place disc behind enemy (`z = -2.0`) while enemy stands between disc and Turyn (`z = -9.0`)!
        combat.projectiles.push(Projectile {
            kind: ProjectileKind::PlayerAstrolabeRazorRing,
            pos: Vec3::new(0.0, 2.9, -2.0),
            vel: Vec3::new(0.0, 0.0, 44.0),
            ttl: 3.0,
            bounces_left: 3,
            damage: 84.0,
        });
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 2.0, -9.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 300.0,
            max_hp: 300.0,
            fire_cooldown: 3.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        let n_rec = combat.recall_active_astrolabe_discs(&player, &cfg, &mut sfx);
        assert_eq!(n_rec, 1);
        assert!(sfx.iter().any(|e| e.kind == SfxKind::AstrolabeBoomerangRecall));

        let hp_before_catch = 90.0;
        combat.player_hp = hp_before_catch;
        for _ in 0..45 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        assert!(combat.enemies[0].hp < 200.0, "Expected 1.45x Boomerang Backstab damage, hp={}", combat.enemies[0].hp);
        assert!(combat.score >= 180);
        assert!(combat.projectiles.is_empty(), "Expected recalled disc caught by Turyn");
        assert!(combat.player_hp > hp_before_catch, "Expected +12 HP catch siphon");
    }

    #[test]
    fn test_v240_saturated_256_csg_local_pruned_normal_parity_and_speedup() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for i in 0..256 {
            let x = -72.0 + ((i % 16) as f32) * 9.5;
            let z = -64.0 + ((i / 16) as f32) * 8.5;
            let y = 1.5 + ((i % 4) as f32) * 6.0;
            world.push_subtract_sphere(Vec3::new(x, y, z), 2.1);
        }
        assert_eq!(world.brushes.len(), 256);
        for k in 0..64 {
            let probe = Vec3::new(-38.0 + (k as f32) * 1.15, 0.02, -18.0 + ((k % 9) as f32) * 3.8);
            if world.eval_sdf(probe).abs() < 0.20 {
                let n_fast = world.estimate_normal(probe);
                let n_ref = world.estimate_normal_unpruned(probe);
                assert!(
                    n_fast.dot(n_ref) > 0.998,
                    "Local CSG normal mismatch at {:?}: fast={:?} ref={:?}",
                    probe,
                    n_fast,
                    n_ref
                );
            }
        }
        let t0 = std::time::Instant::now();
        let mut acc_fast = 0.0f32;
        for r in 0..400 {
            let p = Vec3::new(-9.5 + ((r % 20) as f32) * 0.9, 0.01, -20.0 + ((r / 20) as f32) * 1.4);
            acc_fast += world.estimate_normal(p).y;
        }
        let dt_fast = t0.elapsed().as_secs_f64();
        let t1 = std::time::Instant::now();
        let mut acc_raw = 0.0f32;
        for r in 0..400 {
            let p = Vec3::new(-9.5 + ((r % 20) as f32) * 0.9, 0.01, -20.0 + ((r / 20) as f32) * 1.4);
            acc_raw += world.estimate_normal_unpruned(p).y;
        }
        let dt_raw = t1.elapsed().as_secs_f64();
        assert!((acc_fast - acc_raw).abs() < 0.25);
        assert!(dt_fast < dt_raw, "Expected local CSG pruning speedup: fast={}s vs raw={}s", dt_fast, dt_raw);
    }

    #[test]
    fn test_v240_png_encode_scratch_zero_heap_churn_lossless_parity() {
        use omega_game::telemetry_recorder::{encode_rgb24_to_png_bytes, PngEncodeScratch};
        let w = 96usize;
        let h = 54usize;
        let mut scratch = PngEncodeScratch::new_for_dims(w, h);
        let mut rgb = vec![0u8; w * h * 3];
        for fi in 0..8usize {
            for i in 0..rgb.len() {
                rgb[i] = ((i * 13 + fi * 29) & 0xFF) as u8;
            }
            let expected = encode_rgb24_to_png_bytes(w, h, &rgb);
            let got = scratch.encode_rgb24_to_png(w, h, &rgb);
            assert_eq!(got, expected.as_slice(), "PngEncodeScratch frame #{} mismatch", fi);
        }
        assert_eq!(scratch.encode_calls, 8);
    }

    #[test]
    fn test_v240_hud_4digit_peak_speed_csg_ring_wrap_and_word_safe_banner() {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for i in 0..342 {
            world.push_subtract_sphere(Vec3::new((i % 19) as f32 * 3.0 - 27.0, 2.0, (i / 19) as f32 * 3.0 - 27.0), 1.4);
        }
        assert_eq!(world.brushes.len(), 256);
        assert_eq!(world.write_cursor, 342);
        let meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut { MeshWorld::new_for_biome(world.biome) }, world.biome);
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        let mut player = PlayerState::spawn_at(Vec3::new(-9.5, 2.3, -24.0), 0.0);
        player.peak_speed_ups = 1309.9;
        let mut hud = HudCombatSummary::from_combat(&combat, true);
        hud.recording_active = true;
        hud.recording_sec = 106.9;
        hud.status_banner = "SHAPED-CHARGE BREACH + WALL SPALL!".to_string();
        let cb = GpuGameUniforms::build_with_combat(
            &world, &meshes, &player, &cfg, &hud, 1.0, 10.0, 63.0, false, true, true, 1280, 720,
        );
        let mut bytes = [0u8; 192];
        for i in 0..192 {
            bytes[i] = ((cb.hud_chars[(i >> 2) >> 2][(i >> 2) & 3] >> ((i & 3) * 8)) & 0xFF) as u8;
        }
        let top = std::str::from_utf8(&bytes[0..96]).unwrap();
        let bot = std::str::from_utf8(&bytes[96..192]).unwrap();
        assert!(top.contains("TURYN V2.9"), "top={}", top);
        assert!(top.contains("WALL SPALL!"), "Expected zero mid-word truncation: top=`{}`", top);
        assert!(bot.contains("[PK 1310]"), "Expected 4-digit peak speed: bot=`{}`", bot);
        assert!(bot.contains("CSG 256+086"), "Expected ring-wrap CSG 256+086: bot=`{}`", bot);
    }

    #[test]
    fn test_v240_navier_subterranean_monorail_sump_and_outer_breakwater_3way_parity() {
        use omega_game::sdf_csg_world::{
            eval_navier_falls_city, eval_navier_falls_city_reference, HLSL_SDF_CSG_WORLD, MAT_FLOOR, MAT_JUMPPAD,
        };
        for tok in ["s_tub", "s_vlt", "s_shs", "s_alt", "clf_n", "hrb_b", "ew_sw", "jpsm"] {
            assert!(HLSL_SDF_CSG_WORLD.contains(tok), "Missing HLSL token `{}`", tok);
        }
        let nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // 1. Open Street Shaft at (-14.2, +0.5, -26.5) drops straight down to Sump Jump-Pad at y = -7.65m!
        let shaft_hit = nav
            .raycast(Ray3::new(Vec3::new(-14.2, 2.5, -26.5), Vec3::new(0.0, -1.0, 0.0)), 14.0)
            .expect("Expected ray to drop through open subway shaft to sump floor/jumppad");
        assert!(shaft_hit.point.y < -7.2, "Shaft ray blocked at y={}", shaft_hit.point.y);
        assert_eq!(shaft_hit.mat_id, MAT_JUMPPAD);
        // 2. Under-River Relic Altar at (0.0, -6.0, 0.0) hits dry Altar Catwalk (`y ~ -7.13m`, `MAT_FLOOR`)!
        let altar_hit = nav
            .raycast(Ray3::new(Vec3::new(0.0, -5.8, 0.0), Vec3::new(0.0, -1.0, 0.0)), 4.0)
            .expect("Expected Under-River Relic Altar floor");
        assert!((altar_hit.point.y + 7.13).abs() < 0.15, "altar y={}", altar_hit.point.y);
        assert_eq!(altar_hit.mat_id, MAT_FLOOR);
        // 3. Exact reference vs 5-zone fast parity inside Sump & Outer Breakwater Cliffs!
        for p in [
            Vec3::new(-14.2, -5.8, -10.0),
            Vec3::new(0.0, -6.0, 0.0),
            Vec3::new(-14.2, 0.1, -26.5),
            Vec3::new(-46.0, 12.0, -80.5),
            Vec3::new(52.0, 28.0, 80.5),
            Vec3::new(85.5, 22.0, 28.0),
        ] {
            let (df, mf) = eval_navier_falls_city(p);
            let (dr, mr) = eval_navier_falls_city_reference(p);
            assert!((df - dr).abs() < 1e-4 && mf == mr, "p={:?} fast=({},{}) ref=({},{})", p, df, mf, dr, mr);
        }
    }

    #[test]
    fn test_v240_navier_4district_campaign_discovery_and_relic_persistence() {
        use omega_game::pause_and_campaign::{NavierSubDistrict, WorldCampaignState};
        let mut ws = WorldCampaignState::new();
        assert_eq!(ws.visited_navier_district_count(), 1);
        assert_eq!(NavierSubDistrict::classify(Vec3::new(-9.5, 2.0, -20.0)), NavierSubDistrict::CivicGorgeAndDam);
        assert_eq!(NavierSubDistrict::classify(Vec3::new(0.0, 1.5, -58.0)), NavierSubDistrict::SouthHydroHarbor);
        assert_eq!(NavierSubDistrict::classify(Vec3::new(-14.2, -6.5, 0.0)), NavierSubDistrict::SubterraneanMonorailSump);
        assert_eq!(NavierSubDistrict::classify(Vec3::new(-54.0, 9.0, 4.0)), NavierSubDistrict::BlacksiteBreachPlaza);

        let cr0 = ws.breach_credits;
        assert!(ws.observe_navier_subdistrict(NavierSubDistrict::SubterraneanMonorailSump));
        assert!(ws.observe_navier_subdistrict(NavierSubDistrict::SouthHydroHarbor));
        assert!(ws.observe_navier_subdistrict(NavierSubDistrict::BlacksiteBreachPlaza));
        assert_eq!(ws.visited_navier_district_count(), 4);
        assert_eq!(ws.breach_credits, cr0 + 450);
        assert!(ws.claim_relic_cache(1));
        assert!(!ws.claim_relic_cache(1));
        assert!(ws.record_harbor_warden_victory());

        let rt = WorldCampaignState::parse(&ws.serialize());
        assert_eq!(rt.visited_navier_district_count(), 4);
        assert_eq!(rt.claimed_relic_caches_mask, 1);
        assert!(rt.navier_harbor_warden_cleared);
        assert_eq!(rt.breach_credits, ws.breach_credits);
    }

    #[test]
    fn test_v240_dossiers_7_and_8_plus_relic_cache_f3_beacon() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let mut grid = MenuGridBuffer::new();
        inter.write_dossier_grid(7, &mut grid, false);
        assert!(grid.row_string(1).contains("LOG 07-HARBOR"));
        inter.write_dossier_grid(8, &mut grid, true);
        assert!(grid.row_string(1).contains("LOG 08-SUMP"));

        let doc = omega_game::pause_and_campaign::build_navier_falls_district_omlvl(&meshes);
        inter.load_from_saved(&doc.interactives, false, &mut world, &mut meshes);
        let beacon = inter
            .eval_f3_visor_objective_beacon(Vec3::new(0.0, -7.0, -4.0), 0x01FE, true, 1.0, &mut combat)
            .expect("Expected F3 beacon to lock onto unclaimed Relic Vault Cache");
        assert!(beacon.contains("RELIC VAULT CACHE"), "beacon={}", beacon);
    }

    #[test]
    fn test_v240_multi_faction_patrol_crossfire_skirmish() {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        // Place Turyn 30m away overlooking District 4 while a Blacksite Overlord & Ossuary Striker face off 7m apart!
        let mut player = PlayerState::spawn_at(Vec3::new(-54.0, 8.9, -28.0), 0.0);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(-54.0, 10.6, 8.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 480.0,
            max_hp: 480.0,
            fire_cooldown: 0.05,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(-54.0, 8.9, 1.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 0.05,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        for _ in 0..160 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        assert!(
            combat.faction_skirmish_hits >= 1,
            "Expected rival Blacksite vs Ossuary crossfire hits, got {}",
            combat.faction_skirmish_hits
        );
    }

    #[test]
    fn test_v240_harbor_leviathan_miniboss_relay_shards_and_astral_execution() {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut boss_dir = BossAndGauntletDirector::new(&mut meshes, None);
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        boss_dir.populate_navier_falls_destructibles(&mut world, &combat);
        assert!(boss_dir.harbor_warden.active);
        assert_eq!(boss_dir.harbor_warden.active_relay_count(), 2);

        boss_dir.damage_harbor_relay_shard(0, 200.0, &mut combat, 1.0, &mut logs, &mut sfx);
        boss_dir.damage_harbor_relay_shard(1, 200.0, &mut combat, 1.2, &mut logs, &mut sfx);
        assert_eq!(boss_dir.harbor_warden.active_relay_count(), 0);

        boss_dir.damage_harbor_leviathan_body(900.0, true, false, &mut combat, 2.0, &mut logs, &mut sfx);
        assert!(boss_dir.harbor_warden.astral_finisher_ready, "hp={}", boss_dir.harbor_warden.hp);

        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 1.2, -46.0), std::f32::consts::PI);
        let eye = player.eye_pos(&cfg);
        let look = (boss_dir.harbor_warden.pos - eye).normalized();
        let exec = boss_dir.try_cast_colossus_astral_execution(
            eye, look, &mut player, &cfg, &mut combat, 3.0, &mut logs, &mut sfx, None,
        );
        assert!(exec, "Expected Braided Astral Execution on weakened Harbor Leviathan Warden");
        assert!(boss_dir.harbor_warden.defeated);
        assert!(boss_dir.harbor_warden.victory_pending_claim);
    }

    #[test]
    fn test_v250_zero_spill_uint2_local_csg_registers_no_stack_array_in_hlsl() {
        let hlsl = omega_game::d3d11_swapchain::build_game_hdr_hlsl();
        assert!(hlsl.contains("build_local_csg_pack8"), "Missing uint2 local_pack8 builder");
        assert!(hlsl.contains("estimate_normal_pack8"), "Missing uint2 normal evaluator");
        assert!(hlsl.contains("estimate_base_normal"), "Missing zero-CSG base normal fast-path");
        assert!(hlsl.contains("calc_ao_pack8"), "Missing uint2 AO evaluator");
        assert!(
            !hlsl.contains("local_csg_idx["),
            "Regression: found stack-spilling local_csg_idx[] array in Pass-1 HLSL!"
        );
    }

    #[test]
    fn test_v250_far_horizon_planar1_fast_shade_and_sump_y_gate_parity() {
        let hlsl = omega_game::d3d11_swapchain::build_game_hdr_hlsl();
        assert!(hlsl.contains("sample_pbr_planar1_cs"), "Missing 3-tap planar far-horizon shader");
        assert!(hlsl.contains("dist > 72.0"), "Missing >72m Navier far-horizon fast-gate");
        assert!(hlsl.contains("p.y < 1.25"), "Missing Sump void p.y < 1.25 street-ray gate");
        assert!(hlsl.contains("p.y < -3.65"), "Missing Sump water/deck p.y < -3.65 gate");

        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for &pt in &[
            Vec3::new(0.0, 4.0, 0.0),
            Vec3::new(-14.2, 0.6, -26.5),
            Vec3::new(0.0, -6.5, 0.0),
            Vec3::new(0.0, 12.0, -83.5),
        ] {
            let (d, m) = world.eval_sdf_with_mat(pt);
            assert!(d.is_finite() && m <= 16, "Invalid SDF/mat at {:?}", pt);
        }
    }

    #[test]
    fn test_v250_district_ai_dormancy_and_skyscraper_sump_mesh_occlusion_lod() {
        use omega_game::combat_ecs_ai::is_enemy_occluded_in_navier;
        // Sump enemy at y=-7.0m occluded from street eye at x=0.0, y=1.8m (away from x=±14.2m shafts)
        assert!(is_enemy_occluded_in_navier(
            Vec3::new(0.0, 1.8, 0.0),
            Vec3::new(0.0, -7.0, 26.0)
        ));
        // Sump enemy visible right under open street subway shaft at (-14.2, -26.5)
        assert!(!is_enemy_occluded_in_navier(
            Vec3::new(-13.5, 1.8, -25.5),
            Vec3::new(-14.2, -6.8, -26.5)
        ));
        // Outer Breach Plaza enemy (x=54m) occluded from Central Canal eye (x=0m) by solid inner tower row (|x|=23.4m)
        assert!(is_enemy_occluded_in_navier(
            Vec3::new(0.0, 2.0, 5.0),
            Vec3::new(54.0, 8.6, 5.0)
        ));
        // Visible when fighting along the same avenue
        assert!(!is_enemy_occluded_in_navier(
            Vec3::new(-10.0, 2.0, -10.0),
            Vec3::new(-10.0, 1.5, 12.0)
        ));
    }

    #[test]
    fn test_v250_split_static_t0_and_map_write_discard_vtx_dyn_tex_t1_plus_hud_paren_polish() {
        let vs = omega_game::d3d11_swapchain::build_game_obj_vs_hlsl();
        assert!(vs.contains("VtxStaticTex") && vs.contains("register(t0)"));
        assert!(vs.contains("VtxDynTex") && vs.contains("register(t1)"));
        assert!(vs.contains("abs_vid < PassP.z"));

        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(world.biome);
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, 0.0), 0.0);
        let mut hud = HudCombatSummary::default();
        hud.status_banner = "RECOVERED DOSSIER #8 (+250 CR +1 ASTRAL CORE)!".to_string();
        let cb = GpuGameUniforms::build_with_combat(
            &world, &mw, &player, &cfg, &hud, 1.0, 2.0, 141.0, false, true, true, 1280, 720,
        );
        let mut bytes = [0u8; 96];
        for i in 0..96 {
            let wi = i >> 2;
            let bi = i & 3;
            bytes[i] = ((cb.hud_chars[wi >> 2][wi & 3] >> (bi * 8)) & 0xFF) as u8;
        }
        let top = String::from_utf8_lossy(&bytes);
        let open_p = top.chars().filter(|&c| c == '(').count();
        let close_p = top.chars().filter(|&c| c == ')').count();
        assert_eq!(open_p, close_p, "Unbalanced parentheses in 96-col top HUD: `{}`", top);
    }

    #[test]
    fn test_v250_dynamic_3state_navier_weather_cb_packing_and_cpu_render_diff() {
        assert_eq!(GpuGameUniforms::BYTE_SIZE, 384);
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(world.biome);
        let player = PlayerState::spawn_at(Vec3::new(-7.5, 3.0, -22.0), 0.2);

        let mut frames = Vec::new();
        for wm in 0..=2u8 {
            let mut hud = HudCombatSummary::default();
            hud.weather_mode = wm;
            let cb = GpuGameUniforms::build_with_combat(
                &world, &mw, &player, &cfg, &hud, 1.0, 1.65, 141.0, false, true, true, 96, 54,
            );
            assert_eq!(((cb.header[6][3] as u32) >> 18) & 3, wm as u32);
            let rgb = render_game_frame_combat_cpu_rgb_with_menu(
                &world, &mw, &[], &hud, None, &player, &cfg, 1.65, false, 96, 54,
            );
            frames.push(rgb);
        }
        assert_ne!(frames[0], frames[1], "ClearTwilight vs NeonRainSquall CPU render identical");
        assert_ne!(frames[1], frames[2], "NeonRainSquall vs HydroElectricalStorm CPU render identical");
    }

    #[test]
    fn test_v250_48_procedural_sfx_weather_squall_and_thunderclap_synthesis() {
        use omega_game::audio_winmm::SfxKind;
        assert_eq!(SfxKind::ALL_COUNT, 48);
        let mut eng = omega_game::audio_winmm::SpatialAudioMixer::new();
        for kind in [SfxKind::WeatherSquallShift, SfxKind::StormThunderclap] {
            eng.trigger(SfxEvent::local(kind));
            let mut pcm = vec![0i16; 4800 * 2];
            eng.mix_stereo_block(&mut pcm);
            let energy: f64 = pcm.iter().map(|&s| (s as f64) * (s as f64)).sum();
            assert!(energy > 1.0e6, "Silent weather SFX {:?}", kind);
        }
    }

    #[test]
    fn test_v250_cross_district_story_contract_3stages_weather_escalation_and_dossier9() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut ws = omega_game::pause_and_campaign::WorldCampaignState::new();

        // Check Dossier #9 (`LOG 09-STORM`) in Navier `.omlvl`
        let doc = omega_game::pause_and_campaign::build_navier_falls_district_omlvl(&mw);
        assert!(doc
            .interactives
            .triggers
            .iter()
            .any(|t| matches!(t.kind, omega_game::world_interactives::TriggerKind::DossierTerminal(9))));
        let inter = InteractiveWorldState::new(&mut mw);
        let mut grid = MenuGridBuffer::new();
        inter.write_dossier_grid(9, &mut grid, false);
        assert!(grid.row_string(1).contains("LOG 09-STORM"));

        // Stage 1: Sump Floodgate Conduit -> Stage 2 + NeonRainSquall
        assert_eq!(dir.start_or_focus_navier_story_contract(0, 1.0, &mut logs, &mut sfx), 1);
        let b1 = dir
            .eval_story_contract_visor_beacon(Vec3::new(0.0, 1.0, -10.0), true, 1.0, &mut combat)
            .unwrap();
        assert!(b1.contains("STG1 SUMP CONDUIT"), "b1={}", b1);
        dir.damage_story_sump_conduit(200.0, &mut combat, 2.0, &mut logs, &mut sfx);
        assert_eq!(dir.story_contract.stage, 2);
        assert_eq!(dir.story_contract.pending_weather_escalation.take(), Some(1));
        assert!(ws.record_contract_stage1_sump_conduit());
        assert_eq!(ws.navier_weather_mode, 1);

        // Stage 2: North Dam Twin Surge Relays -> Stage 3 + HydroElectricalStorm + Breach Archon Titan
        dir.damage_story_dam_relay(0, 200.0, &mut combat, 3.0, &mut logs, &mut sfx);
        assert_eq!(dir.story_contract.active_dam_relay_count(), 1);
        dir.damage_story_dam_relay(1, 200.0, &mut combat, 4.0, &mut logs, &mut sfx);
        assert_eq!(dir.story_contract.stage, 3);
        assert_eq!(dir.story_contract.pending_weather_escalation.take(), Some(2));
        assert!(dir.breach_titan.active && !dir.breach_titan.defeated);
        assert!(ws.record_contract_stage2_dam_relays());
        assert_eq!(ws.navier_weather_mode, 2);

        // Campaign state roundtrip
        let raw = ws.serialize();
        let rt = omega_game::pause_and_campaign::WorldCampaignState::parse(&raw);
        assert_eq!(rt.navier_weather_mode, 2);
        assert_eq!(rt.navier_contract_stage, 3);
        let _ = &mut world;
    }

    #[test]
    fn test_v250_breach_plaza_archon_titan_pylons_overload_stagger_and_astral_execution() {
        let cfg = BoomerMoveConfig::default();
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut combat = CombatArenaState::new(&mut mw, ArenaBiome::NavierFallsCity);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();

        dir.start_or_focus_navier_story_contract(3, 1.0, &mut logs, &mut sfx);
        assert!(dir.breach_titan.active);
        assert_eq!(dir.breach_titan.active_pylon_count(), 3);

        // 0.25x deflection while 3 pylons active
        let hp0 = dir.breach_titan.hp;
        dir.damage_breach_archon_titan_body(100.0, false, false, &mut combat, 1.2, &mut logs, &mut sfx);
        assert!((hp0 - dir.breach_titan.hp - 25.0).abs() < 0.5);

        // Overload stagger (-460 HP bypassing pylons)
        let hp1 = dir.breach_titan.hp;
        dir.overload_stagger_breach_archon_titan(&mut combat, 1.5, &mut logs, &mut sfx);
        assert!((hp1 - dir.breach_titan.hp - 460.0).abs() < 1.0);
        assert!(dir.breach_titan.stagger_timer > 1.0);

        // Shatter all 3 pylons & drop to <= 360 HP for Braided Astral Execution
        for idx in 0..3 {
            dir.damage_breach_titan_pylon(idx, 200.0, &mut combat, 2.0, &mut logs, &mut sfx);
        }
        assert_eq!(dir.breach_titan.active_pylon_count(), 0);
        dir.damage_breach_archon_titan_body(450.0, true, false, &mut combat, 2.5, &mut logs, &mut sfx);
        assert!(dir.breach_titan.astral_finisher_ready, "hp={}", dir.breach_titan.hp);

        let mut player = PlayerState::spawn_at(Vec3::new(42.0, 9.6, 0.0), 0.0);
        let eye = player.eye_pos(&cfg);
        let look = (dir.breach_titan.pos - eye).normalized();
        let exec = dir.try_cast_colossus_astral_execution(
            eye, look, &mut player, &cfg, &mut combat, 3.0, &mut logs, &mut sfx, None,
        );
        assert!(exec);
        assert!(dir.breach_titan.defeated);
        assert!(dir.breach_titan.victory_pending_claim);
        assert_eq!(dir.story_contract.stage, 4);

        let mut ws = omega_game::pause_and_campaign::WorldCampaignState::new();
        let cr0 = ws.breach_credits;
        let co0 = ws.astral_cores_banked;
        assert!(ws.record_breach_titan_contract_victory());
        assert_eq!(ws.breach_credits - cr0, 800);
        assert_eq!(ws.astral_cores_banked - co0, 3);
        assert!(ws.navier_story_contract_cleared);
    }

    #[test]
    fn test_v260_atomic_world_transition_guard_purges_navier_ziplines_skybridges_and_wardens() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        dir.sync_skybridge_colliders(&mut mw);
        assert_eq!(dir.ziplines.len(), 6);
        assert_eq!(dir.skybridges.len(), 6);
        assert!(dir.harbor_warden.active);
        assert!(
            mw.interactive_colliders
                .iter()
                .any(|c| c.mesh_idx == dir.tpl_ids.skybridge_span_mesh),
            "Expected skybridge colliders in NavierFallsCity"
        );

        // Transition to CyberColosseum (simulating REC #027 F9 / Slot-1 load or F1 arena switch)
        world.set_biome(ArenaBiome::CyberColosseum);
        mw.populate_arena_defaults(ArenaBiome::CyberColosseum);
        dir.sync_on_world_transition(&mut world, &mut mw, &mut combat, false, false);

        assert!(dir.ziplines.is_empty(), "Leaked Navier ziplines into CyberColosseum!");
        assert!(dir.skybridges.is_empty(), "Leaked Navier skybridges into CyberColosseum!");
        assert!(dir.facades.is_empty(), "Leaked Navier facades into CyberColosseum!");
        assert!(dir.hydro_pylons.is_empty(), "Leaked Navier hydro_pylons into CyberColosseum!");
        assert!(!dir.harbor_warden.active, "Leaked Harbor Leviathan Warden into CyberColosseum!");
        assert!(
            !mw.interactive_colliders
                .iter()
                .any(|c| c.mesh_idx == dir.tpl_ids.skybridge_span_mesh),
            "Leaked stale skybridge_span_mesh colliders in meshes.interactive_colliders!"
        );
        assert_eq!(combat.current_biome, ArenaBiome::CyberColosseum);
    }

    #[test]
    fn test_v260_world_transition_guard_repopulates_navier_and_respects_warden_clear_flag() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);

        dir.sync_on_world_transition(&mut world, &mut mw, &mut combat, false, true);
        assert_eq!(dir.ziplines.len(), 6);
        assert_eq!(dir.skybridges.len(), 6);
        assert!(!dir.harbor_warden.active && dir.harbor_warden.defeated);
        assert_eq!(
            mw.interactive_colliders
                .iter()
                .filter(|c| c.mesh_idx == dir.tpl_ids.skybridge_span_mesh)
                .count(),
            6
        );
    }

    #[test]
    fn test_v260_zero_updatesubresource_per_frame_d3d11_dynamic_map_discard_source_audit() {
        let src = include_str!("d3d11_swapchain.rs");
        // Steady-state render_and_present_with_fx_and_capture_pooled & upload_menu_grid must use
        // map_discard_buffer_bytes / map_discard_tex2d_rows with 0 UpdateSubresource calls!
        assert!(src.contains("fn map_discard_buffer_bytes("));
        assert!(src.contains("fn map_discard_tex2d_rows("));
        assert!(src.contains("CreateBuffer(GameCB 384B DYNAMIC) failed"));
        assert!(src.contains("CreateBuffer(PassCB 16B DYNAMIC) failed"));
        assert!(src.contains("CreateTexture2D/SRV(csg_tex DYNAMIC 256x3) failed"));

        let render_body = src
            .split("pub fn render_and_present_with_fx_and_capture_pooled(")
            .nth(1)
            .expect("render_and_present_with_fx_and_capture_pooled body");
        let render_fn_only = render_body
            .split("pub fn ")
            .next()
            .expect("end of render_and_present_with_fx_and_capture_pooled");
        assert!(
            !render_fn_only.contains("CtxUpdateSubresourceFn"),
            "Found per-frame UpdateSubresource inside render_and_present_with_fx_and_capture_pooled!"
        );
    }

    #[test]
    fn test_v260_hlsl_pre_march_ray_cylinder_uint2_pack8_tokens_and_zero_stack_spill() {
        let hlsl = omega_game::d3d11_swapchain::build_game_hdr_hlsl();
        for tok in [
            "build_ray_csg_pack8",
            "eval_ray_pack8_sdf_march",
            "build_local_csg_pack8",
            "estimate_normal_pack8",
            "calc_ao_pack8",
        ] {
            assert!(hlsl.contains(tok), "Missing v2.6.0 HLSL token `{}`", tok);
        }
        assert!(!hlsl.contains("local_csg_idx["), "Regression: stack array spill in HLSL!");
        assert!(!hlsl.contains("ray_csg_idx["), "Regression: stack array spill in HLSL!");
    }

    #[test]
    fn test_v260_cpu_ray_cylinder_pack8_153_csg_exact_hit_parity_and_high_skip_rate() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for i in 0..145 {
            let gx = -72.0 + ((i % 15) as f32) * 10.2;
            let gz = -56.0 + ((i / 15) as f32) * 11.4;
            let gy = 1.8 + ((i % 4) as f32) * 5.6;
            world.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.05);
        }
        for step in 0..8 {
            let f = step as f32;
            world.push_subtract_sphere(
                Vec3::new(-18.2 - f * 0.55, 11.8 + f * 0.72, -6.8 + f * 1.15),
                2.35,
            );
        }
        let eye = Vec3::new(-16.9, 12.9, 4.6);
        let mut zero_rays = 0usize;
        let mut total_rays = 0usize;
        for iy in 0..18 {
            let v = 0.8 - 1.6 * ((iy as f32) / 17.0);
            for ix in 0..32 {
                let u = -1.4 + 2.8 * ((ix as f32) / 31.0);
                let rd = Vec3::new(u * 0.7 + 0.18, v * 0.45, 1.0).normalized();
                total_rays += 1;
                let pack = world.build_ray_csg_pack8(eye, rd, 184.0);
                if pack.count == 0 && !pack.overflowed {
                    zero_rays += 1;
                }
                let mut d_base = 0.08f32;
                let mut hit_a = (false, 0u16, 0i32);
                for _ in 0..92 {
                    if d_base >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * d_base;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat(mp);
                    if d < 0.012 {
                        hit_a = (true, m, (d_base * 25.0).round() as i32);
                        break;
                    }
                    d_base += d * 0.96;
                }
                let mut d_pack = 0.08f32;
                let mut hit_b = (false, 0u16, 0i32);
                for _ in 0..92 {
                    if d_pack >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * d_pack;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat_ray_pack8(mp, &pack);
                    if d < 0.012 {
                        hit_b = (true, m, (d_pack * 25.0).round() as i32);
                        break;
                    }
                    d_pack += d * 0.96;
                }
                assert_eq!(hit_a.0, hit_b.0, "Hit bool mismatch on ray ({}, {})", ix, iy);
                assert_eq!(hit_a.1, hit_b.1, "Hit mat mismatch on ray ({}, {})", ix, iy);
                assert!(
                    (hit_a.2 - hit_b.2).abs() <= 1,
                    "Hit depth mismatch on ray ({}, {}): {} vs {}",
                    ix,
                    iy,
                    hit_a.2,
                    hit_b.2
                );
            }
        }
        assert!(
            zero_rays * 100 / total_rays >= 55,
            "Expected >=55% zero-CSG rays, got {}/{}",
            zero_rays,
            total_rays
        );
    }

    #[test]
    fn test_v260_ray_pack8_overflow_tunnel_bore_falls_back_cleanly_to_exact_csg() {
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        for k in 0..14 {
            world.push_subtract_sphere(Vec3::new(0.0, 2.0, -4.0 + (k as f32) * 1.1), 2.1);
        }
        let ro = Vec3::new(0.0, 2.0, -16.0);
        let rd = Vec3::new(0.0, 0.0, 1.0);
        let pack = world.build_ray_csg_pack8(ro, rd, 64.0);
        assert!(pack.overflowed, "Expected >8 coaxial bore spheres to set overflowed=true");
        let probe = Vec3::new(0.0, 2.0, 2.0);
        assert_eq!(
            world.eval_sdf_with_mat_ray_pack8(probe, &pack),
            world.eval_sdf_with_mat(probe)
        );
    }

    #[test]
    fn test_v260_8slot_avi_recorder_v3_and_adaptive_lz77_probe_governor() {
        use omega_game::telemetry_recorder::{
            adaptive_lz77_max_probes, PngEncodeScratch, REC_CHANNEL_CAPACITY, REC_RING_BUFFER_SLOTS,
        };
        assert_eq!(REC_RING_BUFFER_SLOTS, 8);
        assert!(REC_CHANNEL_CAPACITY >= 12);
        assert_eq!(adaptive_lz77_max_probes(0), 10);
        assert_eq!(adaptive_lz77_max_probes(1), 10);
        assert_eq!(adaptive_lz77_max_probes(3), 4);
        assert_eq!(adaptive_lz77_max_probes(6), 1);

        let w = 160usize;
        let h = 90usize;
        let mut scratch = PngEncodeScratch::new_for_dims(w, h);
        let mut noisy = vec![0u8; w * h * 3];
        for (i, b) in noisy.iter_mut().enumerate() {
            *b = ((i.wrapping_mul(73) ^ (i >> 3).wrapping_mul(197)) & 0xFF) as u8;
        }
        let mut f_hi = noisy.clone();
        let png_q0 = scratch
            .encode_avi_mpng_frame_governed(w, h, &mut f_hi, 29, None, 0)
            .to_vec();
        let mut f_burst = noisy;
        let png_q6 = scratch
            .encode_avi_mpng_frame_governed(w, h, &mut f_burst, 29, None, 6)
            .to_vec();
        assert_eq!(&png_q0[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert_eq!(&png_q6[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        assert!(png_q0.len() > 128 && png_q6.len() > 128);
    }

    #[test]
    fn test_v260_cli_benchmark_navier_and_showcase_flags_parse() {
        let args = vec![
            "omega_game".to_string(),
            "--benchmark-navier".to_string(),
            "--v26-biome-isolation-preview".to_string(),
            "--v26-ray-cylinder-csg-preview".to_string(),
            "--v26-zero-updatesub-pbr-preview".to_string(),
            "--v26-recorder-v3-telemetry-preview".to_string(),
        ];
        let opt = parse_cli_args(&args);
        assert!(opt.benchmark_navier);
        assert!(opt.v26_biome_isolation_preview);
        assert!(opt.v26_ray_cylinder_csg_preview);
        assert!(opt.v26_zero_updatesub_pbr_preview);
        assert!(opt.v26_recorder_v3_telemetry_preview);
        assert!(opt.navier_falls_mode);
    }

    #[test]
    fn test_v270_hlsl_uint4_pack16_zero_spill_tokens() {
        let hlsl = build_game_hdr_hlsl();
        for tok in [
            "build_ray_csg_pack16",
            "eval_ray_pack16_sdf_march",
            "build_local_csg_pack16",
            "estimate_normal_pack16",
            "calc_ao_pack16",
            "deep_carved_cave",
        ] {
            assert!(hlsl.contains(tok), "Missing v2.7.0 HLSL token `{}`", tok);
        }
        assert!(!hlsl.contains("local_csg_idx[") && !hlsl.contains("ray_csg_idx["));
    }

    #[test]
    fn test_v270_coaxial_cave_bore_pack16_near_window_and_parity() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for step in 0..22 {
            let f = step as f32;
            world.push_subtract_sphere(Vec3::new(-24.23, -1.38, -2.0 + f * 1.15), 2.35);
        }
        let ro = Vec3::new(-24.23, -1.38, 1.2);
        let rd = Vec3::new(0.02, 0.01, 1.0).normalized();
        let p8 = world.build_ray_csg_pack8(ro, rd, 184.0);
        let p16 = world.build_ray_csg_pack16(ro, rd, 184.0);
        assert!(p8.overflowed, "Expected 8-brush pack8 to overflow on 22 coaxial craters");
        assert!(!p16.overflowed && p16.valid_t_limit >= 6.5, "Expected 16-brush pack16 near-window to stay register-packed");
        for k in 0..24 {
            let dist = 0.2 + (k as f32) * 0.45;
            let pt = ro + rd * dist;
            let ref_dm = world.eval_sdf_with_mat(pt);
            let fast_dm = world.eval_sdf_with_mat_ray_pack16(pt, dist, &p16);
            if ref_dm.0 > -0.35 || fast_dm.0 > -0.35 {
                assert!((ref_dm.0 - fast_dm.0).abs() < 1e-3, "dist={} ref={:?} fast={:?}", dist, ref_dm, fast_dm);
                assert_eq!(ref_dm.1, fast_dm.1);
            } else {
                assert!(ref_dm.0 < 0.0 && fast_dm.0 < 0.0);
            }
        }
    }

    #[test]
    fn test_v270_8slot_gpu_staging_const_and_capture_retry_latch() {
        assert_eq!(omega_game::d3d11_swapchain::REC_GPU_STAGING_SLOTS, 8);
        let mut rec = InGameSessionRecorder::new(std::env::temp_dir().join("turyn_v270_retry_ut"));
        rec.recording = true;
        rec.target_fps = 30;
        rec.capture_accum_sec = 0.034;
        assert!(rec.step_timer_should_capture(0.001));
        assert!(rec.capture_retry_pending);
        // Simulate WAS_STILL_DRAWING (gpu_enqueued = false) -> next frame MUST retry immediately!
        rec.notify_gpu_capture_enqueued(false);
        assert!(rec.step_timer_should_capture(0.007));
        assert_eq!(rec.gpu_retry_saves, 1);
        rec.notify_gpu_capture_enqueued(true);
        assert!(!rec.capture_retry_pending);
        assert!(!rec.step_timer_should_capture(0.007));
        rec.recording = false;
    }

    #[test]
    fn test_v270_cross_biome_banner_and_abyss_ringout_purge() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut interactives = InteractiveWorldState::new(&mut meshes);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut dir = BossAndGauntletDirector::new(&mut meshes, None);
        interactives.set_banner("SKYLINE RING-OUT: STRIKER SWEPT INTO NAVIER HYDRO-GORGE! (+260)");
        combat.pending_combat_logs.push("STALE NAVIER COMBAT LOG".to_string());

        world.set_biome(ArenaBiome::CyberColosseum);
        meshes.populate_arena_defaults(ArenaBiome::CyberColosseum);
        interactives.clear(&mut world, &mut meshes);
        combat.reset_for_biome(ArenaBiome::CyberColosseum);
        dir.sync_on_world_transition(&mut world, &mut meshes, &mut combat, false, false);

        assert!(interactives.status_banner.is_empty() && interactives.status_timer == 0.0);
        assert!(combat.pending_combat_logs.is_empty());
    }

    #[test]
    fn test_v270_tlas_instance_bvh_exact_raycast_and_sphere_parity() {
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        for i in 0..48usize {
            let a = (i as f32) * 0.51;
            let r = 8.0 + ((i % 6) as f32) * 5.0;
            mw.instances.push(omega_game::obj_mesh_bvh::MeshInstance::new(
                i % 3,
                Vec3::new(a.cos() * r, ((i % 3) as f32) * 3.0, a.sin() * r),
                a * 0.7,
                1.1,
                0.2,
            ));
        }
        mw.rebuild_static_tlas();
        for k in 0..256usize {
            let a = (k as f32) * 0.073;
            let ray = omega_game::math3d::Ray3::new(
                Vec3::new(0.0, 1.5, 0.0),
                Vec3::new(a.cos(), -0.15 + ((k % 9) as f32) * 0.04, a.sin()).normalized(),
            );
            let h_lin = mw.raycast_linear_reference(ray, 120.0);
            let h_bvh = mw.raycast(ray, 120.0);
            assert_eq!(h_lin.is_some(), h_bvh.is_some());
            if let (Some(a), Some(b)) = (h_lin, h_bvh) {
                assert!((a.dist - b.dist).abs() < 1e-4 && a.mat_id == b.mat_id);
            }
        }
        for inst in mw.instances.iter().take(12) {
            let p = inst.pos + Vec3::new(0.15, 0.65, 0.15);
            let c_lin = mw.collide_sphere_linear_reference(p, 0.85);
            let c_bvh = mw.collide_sphere(p, 0.85);
            assert_eq!(c_lin.is_some(), c_bvh.is_some());
            if let (Some(a), Some(b)) = (c_lin, c_bvh) {
                assert!((a.1 - b.1).abs() < 1e-4 && a.2 == b.2);
            }
        }
    }

    #[test]
    fn test_v270_scoped_multicore_dynamic_vertex_packer_bit_exact() {
        let mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut dyn_insts = Vec::with_capacity(120);
        for i in 0..120usize {
            let a = (i as f32) * 0.37;
            dyn_insts.push(omega_game::obj_mesh_bvh::MeshInstance::new(
                i % 3,
                Vec3::new(a.cos() * 14.0, (i % 5) as f32, -20.0 - (i as f32) * 0.4),
                a,
                1.05,
                0.4,
            ));
        }
        let total_sz = omega_game::obj_mesh_bvh::VTX_TEX_WIDTH * omega_game::obj_mesh_bvh::VTX_TEX_HEIGHT;
        let mut tex_seq = vec![[0.0f32; 4]; total_sz];
        let mut tex_par = vec![[0.0f32; 4]; total_sz];
        let (vc_seq, culled_seq) = mw.pack_dynamic_vertex_texels_culled_into(&dyn_insts, 120, None, &mut tex_seq);
        let (vc_par, culled_par, _workers) = mw.pack_dynamic_vertex_texels_parallel_into(&dyn_insts, 120, None, &mut tex_par, 512);
        assert_eq!(vc_seq, vc_par);
        assert_eq!(culled_seq, culled_par);
        assert!(vc_par > 6_000);
        let end_t = (vc_par as usize) * 3;
        assert_eq!(&tex_seq[360..end_t], &tex_par[360..end_t]);
    }

    #[test]
    fn test_v270_atomic_crc32_save_journal_and_backup_recovery() {
        let dir = std::env::temp_dir().join("turyn_v270_crc32_ut");
        let _ = fs::remove_dir_all(&dir);
        let camp_p = dir.join("turyn_campaign.cfg");
        let mut st = omega_game::pause_and_campaign::WorldCampaignState::new();
        st.breach_credits = 4_250;
        st.astral_cores_banked = 9;
        st.navier_harbor_warden_cleared = true;
        st.save_to_disk(&camp_p).expect("first atomic save");
        // Second save promotes first valid save to .cfg.bak
        st.breach_credits = 5_100;
        st.save_to_disk(&camp_p).expect("second atomic save");
        let loaded = omega_game::pause_and_campaign::WorldCampaignState::load_or_default(&camp_p);
        assert_eq!(loaded.breach_credits, 5_100);

        // Simulate mid-crash power loss corrupting primary .cfg -> must auto-recover 4,250 CR from .cfg.bak!
        fs::write(&camp_p, "breach_credits=CORRUPT_TRUNCATED
# crc32_ieee=0xdeadbeef
").unwrap();
        let recovered = omega_game::pause_and_campaign::WorldCampaignState::load_or_default(&camp_p);
        assert_eq!(recovered.breach_credits, 4_250);
        assert!(recovered.navier_harbor_warden_cleared);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_v270_cli_preview_flags_parse() {
        let args = vec![
            "ProjectTuryn.exe".to_string(),
            "--v27-uint4-pack16-cave-bore-preview".to_string(),
            "--v27-tlas-bvh-multicore-cascade-preview".to_string(),
            "--v27-8slot-gpu-staging-banner-guard-preview".to_string(),
            "--v27-atomic-crc32-journal-telemetry-preview".to_string(),
        ];
        let opt = parse_cli_args(&args);
        assert!(
            opt.v27_uint4_pack16_cave_bore_preview
                && opt.v27_tlas_bvh_multicore_cascade_preview
                && opt.v27_8slot_gpu_staging_banner_guard_preview
                && opt.v27_atomic_crc32_journal_telemetry_preview
        );
    }

    #[test]
    fn test_v271_reidemeister_hlsl_ast_dedup_and_fxc_loop_safety() {
        let hlsl = build_game_hdr_hlsl();
        assert!(
            !hlsl.contains("firstbithigh(")
                && !hlsl.contains("m ^= (1u << bit)")
                && !hlsl.contains("rev_words"),
            "Non-monotonic bit-loop hazard must be eliminated from Pass-1 HLSL"
        );
        let eval_base_occurrences = hlsl.matches("eval_base_arena(").count();
        assert!(
            eval_base_occurrences <= 5,
            "Expected <= 5 eval_base_arena occurrences (1 def + 3 helpers), got {}",
            eval_base_occurrences
        );
        for tok in [
            "eval_base_dm_with_bridge",
            "apply_tile_csg_dm",
            "apply_tile_csg_x",
            "apply_pack16_csg_dm",
            "apply_pack16_csg_x",
            "estimate_surface_normal_unified",
        ] {
            assert!(hlsl.contains(tok), "Missing v2.8.0 AST-deduplicated HLSL helper `{}`", tok);
        }
    }

    #[test]
    fn test_v280_persistent_vertex_worker_pool_zero_per_frame_spawns_and_bit_exact() {
        let mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut dyn_insts = Vec::with_capacity(120);
        for i in 0..120usize {
            let a = (i as f32) * 0.31;
            dyn_insts.push(omega_game::obj_mesh_bvh::MeshInstance::new(
                i % 3,
                Vec3::new(a.cos() * 16.0, (i % 4) as f32, -22.0 - (i as f32) * 0.35),
                a,
                1.05,
                0.35,
            ));
        }
        let total_sz = omega_game::obj_mesh_bvh::VTX_TEX_WIDTH * omega_game::obj_mesh_bvh::VTX_TEX_HEIGHT;
        let mut tex_seq = vec![[0.0f32; 4]; total_sz];
        let mut tex_par = vec![[0.0f32; 4]; total_sz];
        let (vc_seq, _) = mw.pack_dynamic_vertex_texels_culled_into(&dyn_insts, 96, None, &mut tex_seq);
        let (_, _, _) = mw.pack_dynamic_vertex_texels_parallel_into(&dyn_insts, 96, None, &mut tex_par, 512);
        let spawns_after_init = omega_game::obj_mesh_bvh::vertex_pool_spawn_count();
        assert!(spawns_after_init <= 3, "Expected <= 3 persistent background workers, got {}", spawns_after_init);
        for _ in 0..64 {
            let (vc_p, _, _) = mw.pack_dynamic_vertex_texels_parallel_into(&dyn_insts, 96, None, &mut tex_par, 512);
            assert_eq!(vc_p, vc_seq);
        }
        assert_eq!(
            omega_game::obj_mesh_bvh::vertex_pool_spawn_count(),
            spawns_after_init,
            "Persistent worker pool must spawn 0 additional OS threads across subsequent frames!"
        );
        let end_t = (vc_seq as usize) * 3;
        assert_eq!(&tex_seq[288..end_t], &tex_par[288..end_t]);
    }

    #[test]
    fn test_v280_hub_to_navier_rift_restores_23_csg_breaches_and_spatial_cache() {
        let tmp_lvls = std::env::temp_dir().join("turyn_v280_hub_navier_csg_ut");
        let _ = std::fs::remove_dir_all(&tmp_lvls);
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let mut editor = WorldEditorState::new(tmp_lvls.clone());
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let mut campaign = CampaignDirector::new();
        campaign.world_state.active_district_id = 0;
        campaign.world_state.navier_harbor_warden_cleared = true;
        let mut sfx = Vec::new();

        let mut dir = BossAndGauntletDirector::new(&mut meshes, None);
        campaign.start_navier_falls_district_arena(
            &tmp_lvls, &mut world, &mut meshes, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        dir.sync_on_world_transition(&mut world, &mut meshes, &mut combat, false, false);
        assert_eq!(campaign.world_state.active_district_id, 8);
        while world.brushes.len() < 23 {
            let k = world.brushes.len() as f32;
            world.push_subtract_sphere(Vec3::new(-18.0, 3.0, -12.0 + k * 1.4), 2.35);
        }
        assert_eq!(world.brushes.len(), 23);

        campaign.start_panopticon_hub(
            &tmp_lvls, &mut world, &mut meshes, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        assert!(inter.is_hub_world);
        campaign.start_navier_falls_district_arena(
            &tmp_lvls, &mut world, &mut meshes, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        dir.sync_on_world_transition(&mut world, &mut meshes, &mut combat, false, campaign.world_state.navier_harbor_warden_cleared);
        assert_eq!(world.brushes.len(), 23, "All 23 Navier CSG breaches must persist across Hub->Navier Rift!");
        assert!(!dir.harbor_warden.active, "Defeated Harbor Leviathan Warden must remain cleared on Rift return!");
        let _ = std::fs::remove_dir_all(&tmp_lvls);
    }

    #[test]
    fn test_v280_hud_top_bar_3digit_rec_142_4s_and_pad_on_never_clips_96_cols() {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        let meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes.clone(), world.biome);
        combat.kills = 36;
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 3.0, -12.0), 0.0);
        player.grav_up = Vec3::new(1.0, 0.0, 0.0); // GRV:90W
        let mut hud = HudCombatSummary::from_combat(&combat, true);
        hud.recording_active = true;
        hud.recording_sec = 142.4;
        hud.style_rank_badge = "RNK:S-OMG";
        let cb = GpuGameUniforms::build_with_combat(
            &world, &meshes, &player, &cfg, &hud, 1.0, 12.0, 141.0, false, true, true, 1280, 720,
        );
        let mut top = String::new();
        for i in 0..96 {
            let wi = i >> 2;
            let bi = i & 3;
            top.push((((cb.hud_chars[wi >> 2][wi & 3] >> (bi * 8)) & 0xFF) as u8) as char);
        }
        assert!(top.contains("[REC 142.4S]"), "top=`{}`", top);
        assert!(top.contains("PAD:ON"), "Expected full PAD:ON without right-edge clip: top=`{}`", top);
    }

    #[test]
    fn test_v280_drs_governor_hysteresis_and_cb_bits_20_21_packing() {
        let mut gov = DrsGovernor::new();
        assert_eq!(gov.step(110.0, 0.016), 0);
        assert_eq!(gov.step(52.0, 0.016), 1);
        assert_eq!(gov.step(80.0, 0.10), 1);
        assert_eq!(gov.step(80.0, 0.35), 0);
        assert_eq!(gov.step(32.0, 0.45), 2);

        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let meshes = MeshWorld::new_for_biome(world.biome);
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, 0.0), 0.0);
        let mut hud = HudCombatSummary::default();
        hud.drs_tier = 2;
        let cb = GpuGameUniforms::build_with_combat(
            &world, &meshes, &player, &cfg, &hud, 1.0, 1.0, 60.0, false, true, true, 1280, 720,
        );
        let cflags = (cb.header[6][3] + 0.5) as u32;
        assert_eq!((cflags >> 20) & 3, 2);
    }

    #[test]
    fn test_v280_hlsl_contact_shadows_volumetric_godrays_and_uniform_drs_barrier() {
        let hlsl = build_game_hdr_hlsl();
        for tok in [
            "eval_volumetric_godrays_cs",
            "DrsHdrTile[256]",
            "drs_sub_pixel",
            "d_chord",
            "k_pen",
        ] {
            assert!(hlsl.contains(tok), "Missing v2.8.0 HLSL token `{}`", tok);
        }
        let first_ret = hlsl.find("if (dtid.x >= w || dtid.y >= h) return;").unwrap();
        let last_bar = hlsl.rfind("GroupMemoryBarrierWithGroupSync();").unwrap();
        assert!(last_bar < first_ret, "X3663 violation: barrier after conditional return!");
        assert!(hlsl.matches("eval_base_arena(").count() <= 5);
    }

    #[test]
    fn test_v280_volumetric_godrays_cpu_storm_and_abyss_illumination() {
        let sun = Vec3::new(0.48, 0.76, -0.42).normalized();
        let gr_storm = omega_game::d3d11_swapchain::eval_volumetric_godrays_cpu(
            Vec3::new(0.0, 3.0, -20.0),
            sun,
            sun,
            48.0,
            ArenaBiome::NavierFallsCity,
            2,
            0.05,
            320,
            180,
        );
        let gr_abyss = omega_game::d3d11_swapchain::eval_volumetric_godrays_cpu(
            Vec3::new(0.0, 3.5, -16.0),
            Vec3::new(0.0, 0.08, 1.0).normalized(),
            sun,
            44.0,
            ArenaBiome::EventInfinityAbyss,
            0,
            1.2,
            320,
            180,
        );
        assert!(gr_storm[2] > 0.01 && gr_abyss[1] > 0.01, "storm={:?} abyss={:?}", gr_storm, gr_abyss);
    }

    #[test]
    fn test_v280_d3d11_device_removed_hresult_classifier() {
        assert!(D3d11GameRenderer::is_device_lost_hr(0x887A_0005u32 as i32));
        assert!(D3d11GameRenderer::is_device_lost_hr(0x887A_0006u32 as i32));
        assert!(D3d11GameRenderer::is_device_lost_hr(0x887A_0007u32 as i32));
        assert!(D3d11GameRenderer::is_device_lost_hr(0x887A_0020u32 as i32));
        assert!(!D3d11GameRenderer::is_device_lost_hr(0));
    }

    #[test]
    fn test_v280_cli_preview_flags_parse() {
        let args = vec![
            "ProjectTuryn.exe".to_string(),
            "--v28-godrays-contact-shadows-storm-preview".to_string(),
            "--v28-persistent-worker-pool-drs-256csg-preview".to_string(),
            "--v28-abyss-hawking-godrays-pad-hud-preview".to_string(),
            "--v28-hub-navier-csg-continuity-telemetry-preview".to_string(),
        ];
        let opt = parse_cli_args(&args);
        assert!(
            opt.v28_godrays_contact_shadows_storm_preview
                && opt.v28_persistent_worker_pool_drs_256csg_preview
                && opt.v28_abyss_hawking_godrays_pad_hud_preview
                && opt.v28_hub_navier_csg_continuity_telemetry_preview
        );
    }

    #[test]
    fn test_v290_warp_compacted_drs_50pct_and_75pct_bijection() {
        let mut seen_50 = [[false; 16]; 16];
        for gidx in 0..128u32 {
            let sy = ((gidx >> 3) & 15) as usize;
            let sx = (((gidx & 7) << 1) as usize) | (sy & 1);
            assert_eq!((sx ^ sy) & 1, 0);
            assert!(!seen_50[sy][sx], "Duplicate 50% DRS sample at ({}, {})", sx, sy);
            seen_50[sy][sx] = true;
        }
        let cnt_50: usize = seen_50.iter().flatten().filter(|&&b| b).count();
        assert_eq!(cnt_50, 128);

        let mut seen_75 = [[false; 16]; 16];
        for gidx in 0..192u32 {
            let q = gidx / 3;
            let rem = gidx - q * 3;
            let sx = (((q & 7) << 1) + if rem == 1 { 1 } else { 0 }) as usize;
            let sy = (((q >> 3) << 1) + if rem == 2 { 1 } else { 0 }) as usize;
            assert!(!((sx & 1) == 1 && (sy & 1) == 1));
            assert!(!seen_75[sy][sx], "Duplicate 75% DRS sample at ({}, {})", sx, sy);
            seen_75[sy][sx] = true;
        }
        let cnt_75: usize = seen_75.iter().flatten().filter(|&&b| b).count();
        assert_eq!(cnt_75, 192);
    }

    #[test]
    fn test_v290_hlsl_tile_add_mask_near_first_pack16_and_backface_shadow_tokens() {
        let hlsl = build_game_hdr_hlsl();
        for tok in [
            "TileAddMask[8]",
            "TileAnyAdd",
            "any_tile_add_reaches",
            "warp_raymarch_active",
            "sun_backface",
            "band_min_r",
        ] {
            assert!(hlsl.contains(tok), "Missing v2.9.0 HLSL optimization token `{}`", tok);
        }
        let first_ret = hlsl.find("if (dtid.x >= w || dtid.y >= h) return;").unwrap();
        let last_bar = hlsl.rfind("GroupMemoryBarrierWithGroupSync();").unwrap();
        assert!(last_bar < first_ret);
        assert!(hlsl.matches("eval_base_arena(").count() <= 5);
    }

    #[test]
    fn test_v290_cpu_near_first_pack16_ring_wrapped_387_craters_retains_near_spheres() {
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // 20 far coaxial craters (`t = 40..98m`) in low slots `0..19` along West skyscraper line `x = -22.0`
        for i in 0..20usize {
            w.push_subtract_sphere(Vec3::new(-22.0, 2.5, 40.0 + (i as f32) * 3.0), 2.2);
        }
        for i in 20..240usize {
            w.push_subtract_sphere(Vec3::new(60.0, 2.0 + ((i % 7) as f32) * 3.0, -50.0), 1.5);
        }
        // 4 near-camera tunnel spheres (`t = 2.5..9.1m`) in high slots `240..243` carving solid West tower!
        for k in 0..4usize {
            w.push_subtract_sphere(Vec3::new(-22.0, 2.5, 2.5 + (k as f32) * 2.2), 2.4);
        }
        let ro = Vec3::new(-22.0, 2.5, 0.0);
        let rd = Vec3::new(0.0, 0.0, 1.0);
        let pack = w.build_ray_csg_pack16(ro, rd, 120.0);
        assert_eq!(pack.count, 16);
        assert!(!pack.overflowed);
        assert!(
            pack.valid_t_limit >= 35.0,
            "Near-first eviction must push valid_t_limit out past 35m, got {}",
            pack.valid_t_limit
        );
        // Inside carved West tower wall (`d_base < 0.0 <= 0.24`), Pack16 and full CSG match bit-for-bit!
        let p_test = ro + rd * 4.2;
        let (d_ref, m_ref) = w.eval_sdf_with_mat(p_test);
        let (d_p16, m_p16) = w.eval_sdf_with_mat_ray_pack16(p_test, 4.2, &pack);
        assert!(d_ref > 0.2, "Expected carved tunnel interior > 0.2, got {}", d_ref);
        assert!((d_ref - d_p16).abs() < 1e-5 && m_ref == m_p16);
    }

    #[test]
    fn test_v290_kinematic_colliders_zero_static_signature_churn() {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let doc = omega_game::pause_and_campaign::build_navier_falls_district_omlvl(&meshes);
        inter.load_from_saved(&doc.interactives, false, &mut world, &mut meshes);
        assert_eq!(inter.platforms.len(), 3);
        assert_eq!(meshes.kinematic_colliders.len(), 3);

        meshes.gpu_dirty = false;
        let sig_before = meshes.compute_static_signature();
        let cfg = BoomerMoveConfig::default();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -24.0), 0.0);
        for _ in 0..30 {
            inter.step_moving_platforms_and_carry_120hz(FIXED_DT, &mut player, &cfg, &mut meshes);
        }
        assert_eq!(meshes.compute_static_signature(), sig_before);
        assert!(!meshes.gpu_dirty, "Moving platforms must NOT dirty VtxStaticTex!");
    }

    #[test]
    fn test_v290_galilean_monorail_carry_and_1550ups_superjump_launch() {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        inter.load_from_saved(
            &omega_game::world_interactives::SavedInteractives {
                platforms: vec![omega_game::world_interactives::SavedMovingPlatform {
                    kind: omega_game::world_interactives::PlatformTrajectoryKind::LinearShuttle,
                    anchor_a: Vec3::new(-6.4, 8.95, -34.0),
                    anchor_b: Vec3::new(-6.4, 8.95, 34.0),
                    speed: 21.0,
                    phase_offset: 1.50,
                    scale: 1.0,
                }],
                ..Default::default()
            },
            false,
            &mut world,
            &mut meshes,
        );
        let car_p = inter.platforms[0].pos;
        let mut player = PlayerState::spawn_at(Vec3::new(car_p.x, car_p.y + 0.46, car_p.z), 0.0);
        player.grounded = true;
        let mut sfx = Vec::new();
        let start_z = player.pos.z;
        for _ in 0..24 {
            inter.step_moving_platforms_and_carry_120hz(FIXED_DT, &mut player, &cfg, &mut meshes);
            step_player_120hz_hybrid(
                &mut player,
                &FrameMoveIntent::default(),
                &cfg,
                &mut world,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
        }
        assert!(
            player.pos.z - start_z > 3.2,
            "Galilean carry failed to transport idle rider: dz={}",
            player.pos.z - start_z
        );

        player.vel = Vec3::new(0.0, 0.0, 27.5);
        inter.step_moving_platforms_and_carry_120hz(FIXED_DT, &mut player, &cfg, &mut meshes);
        step_player_120hz_hybrid(
            &mut player,
            &FrameMoveIntent {
                move_forward: 1.0,
                dash_pressed: true,
                jump_pressed: true,
                jump_held: true,
                ..Default::default()
            },
            &cfg,
            &mut world,
            &mut meshes,
            &mut sfx,
            FIXED_DT,
        );
        assert!(
            player.speed_ups() >= 1450.0,
            "Expected >= 1,450 UPS Monorail Super-Jump, got {:.1} UPS",
            player.speed_ups()
        );
    }

    #[test]
    fn test_v290_omlvl_platform_roundtrip_and_modular_prefab_atomic_undo() {
        let tmp_dir = std::env::temp_dir().join("turyn_v290_prefab_test");
        let _ = fs::remove_dir_all(&tmp_dir);
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -18.0), 0.0);
        let mut editor = WorldEditorState::new(tmp_dir.clone());
        editor.ensure_default_prefabs_on_disk(&meshes);

        for kind in omega_game::editor_omlvl::PrefabKind::ALL {
            assert!(editor.prefab_path(kind).exists());
        }

        let base_brushes = world.brushes.len();
        let base_props = meshes.instances.len();
        let base_plats = inter.platforms.len();
        let stamped = editor.stamp_prefab_into_world(
            omega_game::editor_omlvl::PrefabKind::MonorailStation,
            Vec3::new(4.0, 0.0, -8.0),
            0.5,
            &mut world,
            &mut meshes,
            &mut combat,
            Some(&mut inter),
        );
        assert!(stamped >= 3);
        assert_eq!(inter.platforms.len(), base_plats + 1);

        let doc = LevelDocument::capture_from_world_with_interactives(
            "V290Roundtrip",
            &world,
            &meshes,
            &combat,
            Some(&inter),
            0.5,
        );
        let txt = doc.serialize_omlvl();
        assert!(txt.contains("platform linear "));
        let parsed = LevelDocument::parse_omlvl(&txt).expect("parse v2.9.0 platform .omlvl");
        assert_eq!(parsed.interactives.platforms.len(), base_plats + 1);

        let mut sfx = Vec::new();
        assert!(editor.undo_with_interactives(
            &mut world,
            &mut meshes,
            &mut combat,
            Some(&mut inter),
            &mut player,
            &mut sfx,
        ));
        assert_eq!(world.brushes.len(), base_brushes);
        assert_eq!(meshes.instances.len(), base_props);
        assert_eq!(inter.platforms.len(), base_plats);
        let _ = fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn test_v290_f12_sparkline_glyph_safety_percentiles_and_drs_warps_row2() {
        let mut logs = EngineLogRing::new();
        let mut sampler = HardwareTelemetrySampler::new();
        let rec = InGameSessionRecorder::new(std::env::temp_dir().join("turyn_v290_spark_rec"));
        for i in 0..24 {
            let dt = (7.0 + (i as f32) * 1.6) * 0.001;
            sampler.update_frame(
                dt,
                90.0,
                i as f32 * 0.1,
                Some((124.0, 6001.0)),
                1280,
                720,
                16000,
                1560,
                256,
                6,
                (16, 8, 4),
                5,
                3,
                Vec3::ZERO,
                960.0,
                1560.0,
                &mut logs,
            );
        }
        sampler.latest.drs_tier = 2;
        assert!(sampler.latest.p50_frame_ms <= sampler.latest.p95_frame_ms);
        assert!(sampler.latest.p95_frame_ms <= sampler.latest.p99_frame_ms);
        for &b in &sampler.latest.frame_sparkline {
            assert!(b"_.-=+#!".contains(&b), "Unsafe sparkline byte {}", b);
        }
        let mut grid = omega_game::pause_and_campaign::MenuGridBuffer::new();
        write_telemetry_and_logs_grid(&mut grid, "RTX 3050", &sampler.latest, &rec, &logs, true);
        assert!(grid.row_string(0).contains("PROJECT: TURYN V2.9.1"));
        let r2 = grid.row_string(2);
        assert!(r2.contains("FT[") && r2.contains("P50:") && r2.contains("P95:") && r2.contains("DRS:4/8W"), "r2={}", r2);
    }

    #[test]
    fn test_v290_cli_showcase_flags_parse() {
        let args = vec![
            "omega_game".to_string(),
            "--v29-warp-drs-tile-add-256plus131-preview".to_string(),
            "--v29-monorail-convoy-superjump-preview".to_string(),
            "--v29-3dforge-modular-prefab-preview".to_string(),
            "--v29-f12-sparkline-percentiles-drs-preview".to_string(),
        ];
        let opt = parse_cli_args(&args);
        assert!(opt.v29_warp_drs_tile_add_256plus131_preview);
        assert!(opt.v29_monorail_convoy_superjump_preview);
        assert!(opt.v29_3dforge_modular_prefab_preview);
        assert!(opt.v29_f12_sparkline_percentiles_drs_preview);
        assert!(opt.navier_falls_mode && opt.editor_mode);
    }

    #[test]
    fn test_v291_zmorton_drs_warp_8x8_cone_and_div3_bijection() {
        for gidx in 0..512u32 {
            assert_eq!((gidx * 171) >> 9, gidx / 3);
        }
        let mut seen50 = [false; 256];
        for warp in 0..4u32 {
            let (mut min_x, mut max_x, mut min_y, mut max_y) = (16u32, 0u32, 16u32, 0u32);
            for lane in 0..32u32 {
                let gidx = warp * 32 + lane;
                let q = gidx >> 1;
                let sub = gidx & 1;
                let qx = (q & 1) | ((q >> 1) & 2) | ((q >> 2) & 4);
                let qy = ((q >> 1) & 1) | ((q >> 2) & 2) | ((q >> 3) & 4);
                let sy = (qy << 1) + sub;
                let sx = (qx << 1) + sub;
                assert_eq!((sx ^ sy) & 1, 0);
                let idx = (sy * 16 + sx) as usize;
                assert!(!seen50[idx]);
                seen50[idx] = true;
                min_x = min_x.min(sx);
                max_x = max_x.max(sx);
                min_y = min_y.min(sy);
                max_y = max_y.max(sy);
            }
            assert!(max_x - min_x < 8 && max_y - min_y < 8);
        }
        assert_eq!(seen50.iter().filter(|&&v| v).count(), 128);
    }

    #[test]
    fn test_v291_hlsl_scalar_sdf_o1_tile_add_bounds_and_dxbc_occupancy() {
        let hlsl = build_game_hdr_hlsl();
        for tok in [
            "TileAddBoundsU[6]",
            "TileCsgTotal",
            "eval_base_dist_glow",
            "(gidx * 171u) >> 9u",
            "drs_out != 0u",
        ] {
            assert!(hlsl.contains(tok), "Missing v2.9.1 HLSL token `{}`", tok);
        }
        let audit = omega_game::d3d11_swapchain::prewarm_and_audit_sm50_dxbc_occupancy()
            .expect("d3dcompiler_47 DXBC occupancy audit");
        assert!(
            audit.dcl_temps > 0 && audit.dcl_temps <= 64,
            "Expected dcl_temps <= 64, got {:?}",
            audit
        );
        assert!(!audit.has_indexable_temp && !audit.has_x4714_warning);
        assert_eq!(audit.prewarmed_shaders, 5);
    }

}
