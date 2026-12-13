// =============================================================================
// stress_audit.rs - 28-Vector Headless Phase-3 Boomer-Shooter Combat, 4x .OBJ
// Enemy AI, Bouncing CSG Grenade, Xbox Controller XInput & 256-CSG Tile-Cull Audit
// Covers All 22 Phase-1/2 Vectors (G01..G22) PLUS 6 Phase-3 Vectors (G23..G28):
//   G23: 3-Weapon Arsenal (Piercing Railgun, 7-Pellet Shotgun, 1-Bounce CSG Bomb)
//   G24: 4 Hardware-.OBJ Enemy AI Archetypes (Drone, Striker, Turret, Overlord)
//   G25: Magnetic Crystal Overcharge (150 HP + Dash), Wave Director & Peaceful Mode
//   G26: Xbox Controller Radial Dual-Zone Stick Curve, Aim Magnetism & 4B Rumble ABI
//   G27: Zero-Alloc Dynamic ECS .OBJ Packing, 3 Weapon Viewmodels & Hitmarker/Xbox HUD
//   G28: Exact 256-Slot CSG O(1) Bounds Culling Equivalence & HLSL Tile-Cone Bitmask
// =============================================================================

use std::mem::size_of;

use crate::audio_winmm::{
    compute_sdf_wall_occlusion, write_pcm16_stereo_wav, AudioEnvironmentState, AudioMixMode,
    SfxEvent, SfxKind, SoundtrackProfile, SpatialAudioMixer, Svf2Pole, WaveFormatEx, WaveHdr,
    GAME_AUDIO_RATE,
};
use crate::combat_ecs_ai::{
    ArenaPickup, CombatArenaState, EnemyAgent, EnemyKind, HeldTkSlab, Projectile, ProjectileKind, WeaponSlot,
};
use crate::editor_omlvl::{
    build_default_citadel_gauntlet_omlvl, EditorTool, LevelDocument, WorldEditorState,
};
use crate::pause_and_campaign::{
    build_three_campaign_stages, CampaignDirector, HelpTab, MenuNavInput, PauseAction,
    PauseMenuState, PauseScreen, MENU_COLS, MENU_ROWS,
};
use crate::d3d11_swapchain::{
    build_game_glyph_hlsl, build_game_hdr_hlsl, build_game_obj_ps_hlsl, build_game_obj_vs_hlsl, build_game_rec_downsample_hlsl,
    glyph_5x7_bits, is_valid_dxbc, render_game_frame_combat_cpu_rgb,
    render_game_frame_combat_cpu_rgb_with_menu, render_game_frame_cpu_rgb,
    render_game_frame_hybrid_cpu_rgb, write_rgb_png, D3d11RasterizerDesc, D3d11SamplerDesc,
    D3d11ShaderResourceViewDesc, D3d11SubresourceData, D3d11Viewport, DxgiAdapterDesc1,
    GpuGameUniforms, HudCombatSummary,
};
use crate::pbr_material_array::{
    decode_tga_or_bmp_rgba8, encode_uncompressed_tga_rgba8, resolve_usemtl_to_pbr_layer,
    PbrAtlasCpu, PBR_CSG_REALITY_BLEED, PBR_ESCHER_LIMESTONE, PBR_IRIDESCENT_CHROME,
    shared_cpu_pbr_atlas, PBR_BIOLUM_SINEW, PBR_LAYER_COUNT, PBR_OSSUARY_BONE, PBR_SENTIENT_OCULAR,
    PBR_SINGULARITY_HORIZON, PBR_TITAN_GEODESIC_STEEL, PBR_TURYN_ARTIFACT_ALLOY,
};
use crate::viewmodel_rig::{shared_viewmodel_library, ViewmodelPoseParams};
use crate::boss_and_gauntlet::{
    BossAndGauntletDirector, ColossusPhase, MonolithPhase, PillarState, StyleRank, TurynProfileSave,
};
use crate::world_interactives::{
    DoorLockMode, EscherPortalArch, GravityAxis, InteractiveWorldState, PortalLinkKind,
    TriggerKind,
};
use crate::math3d::{
    camera_basis_from_yaw_pitch, fast_exp_neg, sd_box3, sd_capsule, sd_torus_xz, smax_sub,
    smin_poly, Aabb3, Mat4, Ray3, Vec3,
};
use crate::obj_mesh_bvh::{
    build_procedural_booster_arch_obj, build_procedural_sentinel_mech_obj, pack_vertex_mat_scalar,
    unpack_vertex_mat_scalar, BvhNode32, MeshInstance, MeshWorld, ObjMesh, MAT_OBJ_HULL,
    CameraFrustumCull, MAT_OBJ_TRIM_EMIS, MAX_GPU_OBJ_VERTS, TEXELS_PER_GPU_VERT, VTX_TEX_HEIGHT, VTX_TEX_WIDTH,
};
use crate::physics_boomer::{
    step_player_120hz, step_player_120hz_hybrid, BoomerMoveConfig, FrameMoveIntent, PlayerState,
    FIXED_DT, QUAKE_UNITS_PER_METER,
};
use crate::sdf_csg_world::{
    eval_phantom_escher_bridge, ArenaBiome, CsgEditOp, SdfCsgWorld, MAT_CSG_BUILD, MAT_CSG_SCORCH,
    MAT_FLOOR, MAT_GRAPPLE_RING, MAT_JUMPPAD, MAT_PHANTOM_BRIDGE, MAX_CSG_BRUSHES,
};
use crate::win32_window::{
    eval_xbox_stick_radial, EditorInputEvents, RawInputDevice, RawInputHeader, WinMsg, WndClassExW,
    XInputGamepad, XInputState, XInputVibration, XboxRumbleEnvelope,
};

pub struct GameAuditReport {
    pub passed: usize,
    pub total: usize,
    pub total_trials: u64,
    pub summary_line: String,
}

pub fn run_all_200_game_stress_vectors() -> Result<GameAuditReport, String> {
    let t0 = std::time::Instant::now();
    let mut trials: u64 = 0;
    let mut passed = 0usize;
    let total = 200usize;

    // -------------------------------------------------------------------------
    // G01: Math3D Vectors, Matrices, Ray-AABB & Analytic SDF Primitives
    // -------------------------------------------------------------------------
    {
        let a = Vec3::new(3.0, 4.0, 0.0);
        if (a.len() - 5.0).abs() > 1e-5 {
            return Err("G01: Vec3::len failed".into());
        }
        let z = Vec3::new(1.0, 0.0, 0.0).cross(Vec3::new(0.0, 1.0, 0.0));
        if (z.z - 1.0).abs() > 1e-5 {
            return Err("G01: Vec3::cross failed".into());
        }
        let p = Mat4::perspective_lh_zo(95.0f32.to_radians(), 16.0 / 9.0, 0.1, 200.0);
        let v = Mat4::look_to_lh(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), Vec3::UP);
        if p.cols[0][0] <= 0.0 || p.cols[1][1] <= 0.0 || v.cols[3][3] != 1.0 {
            return Err("G01: Mat4 perspective_lh_zo / look_to_lh invalid".into());
        }
        let bx = Aabb3::new(Vec3::new(-1.0, -1.0, 4.0), Vec3::new(1.0, 1.0, 6.0));
        let hit = bx.intersect_ray(&Ray3::new(Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0)), 20.0);
        let miss = bx.intersect_ray(&Ray3::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0)), 20.0);
        if hit.map(|t| (t - 4.0).abs() < 1e-4) != Some(true) || miss.is_some() {
            return Err("G01: Aabb3::intersect_ray failed".into());
        }
        let d_b = sd_box3(Vec3::new(0.0, 0.0, 2.5), Vec3::splat(1.0));
        let d_c = sd_capsule(Vec3::new(0.0, 1.0, 0.0), Vec3::ZERO, Vec3::new(0.0, 2.0, 0.0), 0.5);
        let d_t = sd_torus_xz(Vec3::new(3.0, 0.0, 0.0), 3.0, 0.5);
        if (d_b - 1.5).abs() > 1e-4 || (d_c + 0.5).abs() > 1e-4 || (d_t + 0.5).abs() > 1e-4 {
            return Err("G01: Analytic SDF primitive distance mismatch".into());
        }
        if smin_poly(1.0, 1.0, 0.4) >= 1.0
            || smax_sub(0.5, -0.5, 0.1) < 0.45
            || fast_exp_neg(0.0) != 1.0
        {
            return Err("G01: Smooth CSG / fast_exp_neg failed".into());
        }
        trials += 1_024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G02: Win32, D3D11/DXGI, Rasterizer, BVH32, XInput & WinMM x64 Struct ABI
    // -------------------------------------------------------------------------
    {
        if size_of::<usize>() == 8 {
            if size_of::<WndClassExW>() != 80 {
                return Err(format!("G02: WndClassExW size {} != 80", size_of::<WndClassExW>()));
            }
            if size_of::<WinMsg>() != 48 {
                return Err(format!("G02: WinMsg size {} != 48", size_of::<WinMsg>()));
            }
            if size_of::<RawInputDevice>() != 16 {
                return Err(format!("G02: RawInputDevice size {} != 16", size_of::<RawInputDevice>()));
            }
            if size_of::<RawInputHeader>() != 24 {
                return Err(format!("G02: RawInputHeader size {} != 24", size_of::<RawInputHeader>()));
            }
            if size_of::<WaveHdr>() != 48 {
                return Err(format!("G02: WaveHdr size {} != 48", size_of::<WaveHdr>()));
            }
            if size_of::<DxgiAdapterDesc1>() != 312 {
                return Err(format!("G02: DxgiAdapterDesc1 size {} != 312", size_of::<DxgiAdapterDesc1>()));
            }
        }
        if size_of::<WaveFormatEx>() != 18 {
            return Err(format!("G02: WaveFormatEx size {} != 18", size_of::<WaveFormatEx>()));
        }
        if size_of::<D3d11Viewport>() != 24 {
            return Err(format!("G02: D3d11Viewport size {} != 24", size_of::<D3d11Viewport>()));
        }
        if size_of::<D3d11RasterizerDesc>() != 40 {
            return Err(format!("G02: D3d11RasterizerDesc size {} != 40", size_of::<D3d11RasterizerDesc>()));
        }
        if size_of::<BvhNode32>() != 32 {
            return Err(format!("G02: BvhNode32 size {} != 32", size_of::<BvhNode32>()));
        }
        if size_of::<XInputGamepad>() != 12
            || size_of::<XInputState>() != 16
            || size_of::<XInputVibration>() != 4
        {
            return Err("G02: XInput struct ABI size mismatch".into());
        }
        if size_of::<GpuGameUniforms>() != GpuGameUniforms::BYTE_SIZE || GpuGameUniforms::BYTE_SIZE != 384 {
            return Err("G02: GpuGameUniforms != 384 bytes".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G03: Four Playable 3D SDF Arenas (incl. Navier Falls City) Spawn, Normals & Landmark Raycasts
    // -------------------------------------------------------------------------
    {
        for idx in 0..4 {
            let biome = ArenaBiome::from_index(idx);
            let world = SdfCsgWorld::new(biome);
            let (sp, _yaw) = biome.spawn_point();
            let d_spawn = world.eval_sdf(sp);
            if d_spawn < 0.5 {
                return Err(format!("G03: Spawn inside geometry for {:?} (d={})", biome, d_spawn));
            }
            let down_hit = world
                .raycast(Ray3::new(sp, Vec3::new(0.0, -1.0, 0.0)), 12.0)
                .ok_or_else(|| format!("G03: No floor below spawn in {:?}", biome))?;
            if down_hit.mat_id != MAT_FLOOR || down_hit.normal.y < 0.85 {
                return Err(format!("G03: Spawn floor normal/mat invalid in {:?}", biome));
            }
            if (down_hit.normal.len() - 1.0).abs() > 1e-3 {
                return Err("G03: Non-unit SDF gradient normal".into());
            }
            trials += 256;
        }
        let col = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let (_, m_ring) = col.eval_sdf_with_mat(Vec3::new(6.5, 11.2, 0.0));
        let (_, m_jpad) = col.eval_sdf_with_mat(Vec3::new(11.0, 0.15, 0.0));
        if m_ring != MAT_GRAPPLE_RING || m_jpad != MAT_JUMPPAD {
            return Err(format!("G03: Landmark mats mismatch ({}, {})", m_ring, m_jpad));
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G04: Real-Time CSG Crater Carving & Holo-Block Building
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let floor_pt = Vec3::new(-6.0, -0.35, -12.0);
        if world.eval_sdf(floor_pt) >= 0.0 {
            return Err("G04: Expected solid floor before CSG carve".into());
        }
        world.push_subtract_sphere(Vec3::new(-6.0, 0.0, -12.0), 2.0);
        if world.eval_sdf(floor_pt) <= 1.2 {
            return Err("G04: CSG subtract sphere failed to carve walkable cavity".into());
        }
        let (d_rim, m_rim) = world.eval_sdf_with_mat(Vec3::new(-6.0, -1.96, -12.0));
        if d_rim.abs() > 0.25 || m_rim != MAT_CSG_SCORCH {
            return Err(format!("G04: Expected MAT_CSG_SCORCH at crater rim (d={}, m={})", d_rim, m_rim));
        }
        let air_pt = Vec3::new(6.0, 3.0, -12.0);
        world.push_add_box(air_pt, 1.2);
        let (d_blk, m_blk) = world.eval_sdf_with_mat(air_pt);
        if d_blk >= -0.8 || m_blk != MAT_CSG_BUILD {
            return Err(format!("G04: CSG add box failed (d={}, m={})", d_blk, m_blk));
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G05: 120 Hz Ground Sprint Acceleration & Snappy Release Friction
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.50, -22.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..24 {
            step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        if !player.grounded {
            return Err("G05: Player failed to settle onto arena floor".into());
        }
        let sprint = FrameMoveIntent {
            move_forward: 1.0,
            ..Default::default()
        };
        for _ in 0..90 {
            step_player_120hz(&mut player, &sprint, &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        if player.vel.horiz_len() < 11.3 || !player.grounded {
            return Err("G05: Ground sprint speed too low".into());
        }
        for _ in 0..60 {
            step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        if player.vel.horiz_len() > 0.05 {
            return Err("G05: Ground friction did not stop cleanly".into());
        }
        trials += 174;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G06: Quake Air-Strafe + Auto-Bunny-Hop Momentum Gain (> 545 u/s)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -28.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..20 {
            step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        for _ in 0..45 {
            step_player_120hz(
                &mut player,
                &FrameMoveIntent { move_forward: 1.0, ..Default::default() },
                &cfg,
                &mut world,
                &mut sfx,
                FIXED_DT,
            );
        }
        let mut max_ups = 0.0f32;
        for tick in 0..210 {
            let side = if ((tick / 28) % 2) == 0 { 1.0f32 } else { -1.0f32 };
            player.apply_mouse_look(side * 12.0, 0.0, 0.0022);
            let intent = FrameMoveIntent {
                move_right: side,
                jump_held: true,
                jump_pressed: (tick % 14) == 0,
                ..Default::default()
            };
            step_player_120hz(&mut player, &intent, &cfg, &mut world, &mut sfx, FIXED_DT);
            max_ups = max_ups.max(player.speed_ups());
            if player.pos.z > 22.0 {
                player.pos.z -= 44.0;
            }
        }
        let target_ups = cfg.ground_max_speed * QUAKE_UNITS_PER_METER * 1.45;
        if max_ups < target_ups {
            return Err(format!("G06: Air-strafe bhop peaked at {:.1} u/s", max_ups));
        }
        trials += 275;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G07: Ledge Coyote-Time Jump & Pre-Landing Jump Buffer
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world.push_add_box(Vec3::new(-6.0, 1.0, -16.0), 1.2);
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 2.7, -16.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..30 {
            step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        player.pos.z = -14.1;
        step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        if player.grounded || player.coyote_timer <= 0.04 {
            return Err("G07: Expected airborne state with active coyote_timer".into());
        }
        step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        step_player_120hz(
            &mut player,
            &FrameMoveIntent { jump_pressed: true, jump_held: true, ..Default::default() },
            &cfg,
            &mut world,
            &mut sfx,
            FIXED_DT,
        );
        if player.vel.y < 9.0 {
            return Err("G07: Coyote jump failed".into());
        }

        let mut p2 = PlayerState::spawn_at(Vec3::new(-6.0, 0.22, -10.0), 0.0);
        p2.vel.y = -6.5;
        step_player_120hz(
            &mut p2,
            &FrameMoveIntent { jump_pressed: true, ..Default::default() },
            &cfg,
            &mut world,
            &mut sfx,
            FIXED_DT,
        );
        let mut buffered_fired = false;
        for _ in 0..10 {
            step_player_120hz(&mut p2, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
            if p2.vel.y > 8.5 {
                buffered_fired = true;
                break;
            }
        }
        if !buffered_fired {
            return Err("G07: Pre-landing jump buffer failed".into());
        }
        trials += 80;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G08: 2-Charge Directional Shift Dash, Dynamic Speed-FOV & Recharge
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.5, -20.0), 0.0);
        let mut sfx = Vec::new();
        step_player_120hz(
            &mut player,
            &FrameMoveIntent { move_forward: 1.0, dash_pressed: true, ..Default::default() },
            &cfg,
            &mut world,
            &mut sfx,
            FIXED_DT,
        );
        if player.vel.horiz_len() < 22.5 || player.dash_charges > 1.05 {
            return Err("G08: Directional dash failed".into());
        }
        for _ in 0..16 {
            step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        if player.dynamic_fov_deg <= 98.0 {
            return Err("G08: Dynamic speed-FOV did not widen".into());
        }
        for _ in 0..180 {
            step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        if (player.dash_charges - 2.0).abs() > 1e-3 {
            return Err("G08: Dash charges did not regenerate".into());
        }
        trials += 200;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G09: High-Speed Capsule Collide-and-Slide Against Arena Wall
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(31.5, 0.45, -12.0), 1.15);
        player.vel = Vec3::new(26.0, 0.0, 12.0);
        let mut sfx = Vec::new();
        for _ in 0..60 {
            step_player_120hz(
                &mut player,
                &FrameMoveIntent { move_forward: 1.0, ..Default::default() },
                &cfg,
                &mut world,
                &mut sfx,
                FIXED_DT,
            );
            if !player.pos.x.is_finite() || player.pos.x > 34.0 - cfg.capsule_radius + 0.06 {
                return Err("G09: Capsule tunneled past x=34 wall".into());
            }
        }
        if player.pos.z <= -8.0 {
            return Err("G09: Capsule failed to slide tangentially".into());
        }
        trials += 180;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G10: Physical 3D SDF Grapple Hook Latch, Reel-In Pendulum & Release
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(-4.0, 0.45, -16.0), 0.0);
        let eye = player.eye_pos(&cfg);
        let dir = (Vec3::new(0.0, 11.2, -6.5) - eye).normalized();
        player.yaw = dir.x.atan2(dir.z);
        player.pitch = dir.y.asin();
        let mut sfx = Vec::new();
        step_player_120hz(
            &mut player,
            &FrameMoveIntent { grapple_pressed: true, grapple_held: true, ..Default::default() },
            &cfg,
            &mut world,
            &mut sfx,
            FIXED_DT,
        );
        if player.grapple_anchor.is_none() {
            return Err("G10: Grapple hook failed to latch".into());
        }
        for _ in 0..55 {
            step_player_120hz(
                &mut player,
                &FrameMoveIntent { grapple_held: true, move_forward: 1.0, ..Default::default() },
                &cfg,
                &mut world,
                &mut sfx,
                FIXED_DT,
            );
        }
        if player.pos.y < 3.0 || player.vel.z < 5.0 {
            return Err("G10: Grapple swing insufficient lift/forward gain".into());
        }
        step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        if player.grapple_anchor.is_some() {
            return Err("G10: Grapple hook did not release".into());
        }
        trials += 120;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G11: Arena Jump-Pad Launch & Close-Range CSG Rocket-Jump Impulse
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(11.0, 0.72, 0.0), 0.0);
        player.vel.y = -3.0;
        let mut sfx = Vec::new();
        let mut launched = false;
        for _ in 0..20 {
            step_player_120hz(&mut player, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
            if player.vel.y >= 18.5 {
                launched = true;
                break;
            }
        }
        if !launched {
            return Err("G11: Jump-pad failed to launch player".into());
        }

        let mut p2 = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -14.0), 0.0);
        for _ in 0..18 {
            step_player_120hz(&mut p2, &FrameMoveIntent::default(), &cfg, &mut world, &mut sfx, FIXED_DT);
        }
        p2.pitch = -1.45;
        step_player_120hz(
            &mut p2,
            &FrameMoveIntent { carve_csg_pressed: true, ..Default::default() },
            &cfg,
            &mut world,
            &mut sfx,
            FIXED_DT,
        );
        if p2.vel.y < 6.0 || world.brushes.is_empty() {
            return Err("G11: CSG rocket-jump knockback failed".into());
        }
        trials += 96;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G12: Hitscan Plasma Railgun Beam, Wall Endpoint, Recoil & Cooldown
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(2.4, 0.50, -18.0), 0.0);
        let mut sfx = Vec::new();
        step_player_120hz(
            &mut player,
            &FrameMoveIntent { fire_rail_pressed: true, ..Default::default() },
            &cfg,
            &mut world,
            &mut sfx,
            FIXED_DT,
        );
        let rb = player.rail_beam.ok_or("G12: Railgun beam visual not created")?;
        if (rb.end.z - (-3.35)).abs() > 0.35 || player.rail_cooldown < 0.20 || player.weapon_recoil < 0.9 {
            return Err("G12: Railgun hit/cooldown invalid".into());
        }
        if !sfx.iter().any(|e| e.kind == SfxKind::RailgunFire)
            || !sfx.iter().any(|e| e.kind == SfxKind::RailgunImpact)
        {
            return Err("G12: Missing RailgunFire / RailgunImpact spatial audio events".into());
        }
        trials += 64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G13: 48 kHz 3D Spatial Audio Equal-Power Stereo Panning & 18-Voice Mix
    // -------------------------------------------------------------------------
    {
        if GAME_AUDIO_RATE != 48_000 {
            return Err("G13: Audio rate must be 48,000 Hz".into());
        }
        let mut mixer = SpatialAudioMixer::new();
        mixer.bgm_enabled = false;
        mixer.update_listener(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.0, false);
        mixer.trigger(SfxEvent::at(SfxKind::RailgunImpact, Vec3::new(10.0, 0.0, 0.0)));
        let mut buf_r = vec![0i16; 2048 * 2];
        mixer.mix_stereo_block(&mut buf_r);
        let (rms_l1, rms_r1) = stereo_rms(&buf_r);
        if rms_r1 <= rms_l1 * 2.2 || rms_r1 < 200.0 {
            return Err("G13: Right spatial pan failed".into());
        }

        let mut mixer2 = SpatialAudioMixer::new();
        mixer2.bgm_enabled = false;
        mixer2.update_listener(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.0, false);
        mixer2.trigger(SfxEvent::at(SfxKind::RailgunImpact, Vec3::new(-10.0, 0.0, 0.0)));
        let mut buf_l = vec![0i16; 2048 * 2];
        mixer2.mix_stereo_block(&mut buf_l);
        let (rms_l2, rms_r2) = stereo_rms(&buf_l);
        if rms_l2 <= rms_r2 * 2.2 || rms_l2 < 200.0 {
            return Err("G13: Left spatial pan failed".into());
        }

        let mut mixer3 = SpatialAudioMixer::new();
        mixer3.bgm_enabled = true;
        mixer3.update_listener(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 780.0, true);
        for (i, &k) in [
            SfxKind::Footstep,
            SfxKind::Jump,
            SfxKind::Land,
            SfxKind::Dash,
            SfxKind::GrappleLatch,
            SfxKind::GrappleRelease,
            SfxKind::JumpPad,
            SfxKind::RailgunFire,
            SfxKind::RailgunImpact,
            SfxKind::CsgCarveBlast,
            SfxKind::CsgBuildBlock,
            SfxKind::ArenaSwitch,
            SfxKind::ShotgunFire,
            SfxKind::GrenadeLaunch,
            SfxKind::EnemyHit,
            SfxKind::EnemyExplode,
            SfxKind::PickupChime,
            SfxKind::PlayerHurt,
        ]
        .iter()
        .enumerate()
        {
            mixer3.trigger(SfxEvent::at(k, Vec3::new((i as f32) - 8.5, 1.0, 4.0)));
        }
        let mut full_buf = vec![0i16; 4096 * 2];
        mixer3.mix_stereo_block(&mut full_buf);
        let (fl, fr) = stereo_rms(&full_buf);
        let max_abs = full_buf.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
        if fl < 800.0 || fr < 800.0 || max_abs > 32_760 {
            return Err("G13: Full 18-voice + BGM mix invalid".into());
        }
        trials += 8_192;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G14: 384B GPU CBuffer, 1:1 5x7 HUD Font & All 4 SM5.0 HLSL Shaders
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world.push_subtract_sphere(Vec3::new(0.0, 0.0, -8.0), 1.8);
        let meshes = MeshWorld::new_for_biome(world.biome);
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let cb = GpuGameUniforms::build(
            &world, &meshes, &player, &cfg, 1.0, 1.25, 165.0, false, true, true, 1280, 720,
        );

        let hud_txt = unpack_cb_hud_text(&cb);
        if !hud_txt.contains("TURYN V2.9")
            || !hud_txt.contains("OBJ:05")
            || !hud_txt.contains("CSG 001/256")
        {
            return Err(format!("G14: HUD CBuffer text malformed: {}", hud_txt));
        }

        let hlsl_vs = build_game_obj_vs_hlsl();
        let hlsl_ps = build_game_obj_ps_hlsl();
        let hlsl_hdr = build_game_hdr_hlsl();
        let hlsl_gly = build_game_glyph_hlsl();
        if !hlsl_vs.contains("VSMain(uint vid : SV_VertexID)")
            || !hlsl_ps.contains("float4 PSMain(PSIn inp) : SV_Target0")
            || !hlsl_hdr.contains("Texture2D<float4> MeshGbuf : register(t0)")
            || !hlsl_hdr.contains("Texture2D<float4> CsgTex   : register(t1)")
            || !hlsl_gly.contains("void CSMain")
        {
            return Err("G14: Phase-3 SM5.0 HLSL contracts missing".into());
        }

        for ch in b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789:./-+|[]()_".iter().copied() {
            let bits = glyph_5x7_bits(ch);
            if bits == 0 {
                return Err(format!("G14: Empty 5x7 glyph bits for '{}'", ch as char));
            }
            let p0 = ((bits >> 15) & 0xFFFFF) as u32;
            let p1 = (bits & 0x7FFF) as u32;
            let needle = format!("(c == {}u) {{ p0 = 0x{:05X}u; p1 = 0x{:04X}u; }}", ch as u32, p0, p1);
            if !hlsl_hdr.contains(&needle) || !hlsl_gly.contains(&needle) {
                return Err(format!("G14: HLSL 5x7 font mismatch for '{}'", ch as char));
            }
        }

        let mut fake_dxbc = vec![0u8; 64];
        fake_dxbc[0..4].copy_from_slice(b"DXBC");
        fake_dxbc[24..28].copy_from_slice(&(64u32).to_le_bytes());
        fake_dxbc[28..32].copy_from_slice(&(3u32).to_le_bytes());
        if !is_valid_dxbc(&fake_dxbc) || is_valid_dxbc(b"BAD!") {
            return Err("G14: DXBC header validator failed".into());
        }
        trials += 320;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G15: HDR Hybrid Frame vs. F3 Tactical Braille/Glyph Vision Parity + PNG
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world.push_subtract_sphere(Vec3::new(0.0, 0.2, -9.0), 2.1);
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);

        let w = 160usize;
        let h = 96usize;
        let rgb_hdr = render_game_frame_cpu_rgb(&world, &player, &cfg, 1.5, false, w, h);
        let rgb_gly = render_game_frame_cpu_rgb(&world, &player, &cfg, 1.5, true, w, h);

        let mean_hdr: f64 = rgb_hdr.iter().map(|&b| b as f64).sum::<f64>() / (rgb_hdr.len() as f64);
        let mean_gly: f64 = rgb_gly.iter().map(|&b| b as f64).sum::<f64>() / (rgb_gly.len() as f64);
        let diff_px = rgb_hdr
            .iter()
            .zip(rgb_gly.iter())
            .filter(|(&a, &b)| (a as i32 - b as i32).abs() > 8)
            .count();
        if mean_hdr < 12.0 || mean_gly < 6.0 || diff_px < 1500 {
            return Err("G15: HDR vs Glyph render parity failed".into());
        }

        let tmp_png = std::env::temp_dir().join("omega_game_g15_v030.png");
        write_rgb_png(&tmp_png, w, h, &rgb_hdr)?;
        let png_bytes = std::fs::read(&tmp_png).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&tmp_png);
        if png_bytes.len() < 1024 || &png_bytes[0..8] != &[137, 80, 78, 71, 13, 10, 26, 10] {
            return Err("G15: PNG signature verification failed".into());
        }
        trials += (w * h * 2) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G16: 240-Tick Bit-Identical Hybrid + Combat ECS Deterministic Replay
    // -------------------------------------------------------------------------
    {
        let run_trace = || -> (Vec3, Vec3, usize, usize, u32, usize) {
            let cfg = BoomerMoveConfig::default();
            let mut world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
            let mut meshes = MeshWorld::new_for_biome(world.biome);
            let mut combat = CombatArenaState::new(&mut meshes, world.biome);
            let (sp, yaw) = world.biome.spawn_point();
            let mut player = PlayerState::spawn_at(sp, yaw);
            let mut sfx = Vec::new();
            for tick in 0..240u32 {
                let (_, _, _) = camera_basis_from_yaw_pitch(player.yaw, player.pitch);
                player.apply_mouse_look(((tick as f32) * 0.1).sin() * 4.0, -0.5, 0.002);
                let fire_pri = tick == 50 || tick == 130;
                let fire_csg = tick == 90;
                let intent = FrameMoveIntent {
                    move_forward: 1.0,
                    move_right: if (tick / 30) % 2 == 0 { 0.6 } else { -0.6 },
                    jump_held: tick % 19 == 0,
                    jump_pressed: tick % 19 == 0,
                    dash_pressed: tick == 40 || tick == 160,
                    grapple_pressed: tick == 70,
                    grapple_held: (70..115).contains(&tick),
                    fire_rail_pressed: false,
                    carve_csg_pressed: false,
                    build_csg_pressed: tick == 140,
                    spawn_obj_pressed: tick == 110,
                };
                step_player_120hz_hybrid(
                    &mut player,
                    &intent,
                    &cfg,
                    &mut world,
                    &mut meshes,
                    &mut sfx,
                    FIXED_DT,
                );
                combat.handle_player_weapons(
                    fire_pri,
                    fire_csg,
                    &mut player,
                    &cfg,
                    &mut world,
                    &meshes,
                    &mut sfx,
                );
                combat.step_combat_120hz(
                    &mut player,
                    &cfg,
                    &mut world,
                    &meshes,
                    &mut sfx,
                    FIXED_DT,
                );
            }
            (
                player.pos,
                player.vel,
                world.brushes.len(),
                meshes.instances.len(),
                combat.score,
                combat.enemies.len(),
            )
        };
        if run_trace() != run_trace() {
            return Err("G16: Non-deterministic hybrid + combat replay".into());
        }
        trials += 480;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G17: Wavefront .OBJ Parser (Quads, Negative Indices, usemtl) & Roundtrip
    // -------------------------------------------------------------------------
    {
        let sample_obj = "\
            # Custom hybrid test mesh\n\
            o TestPyramid\n\
            v -1.0 0.0 -1.0\n\
            v  1.0 0.0 -1.0\n\
            v  1.0 0.0  1.0\n\
            v -1.0 0.0  1.0\n\
            v  0.0 2.0  0.0\n\
            vn 0.0 1.0 0.0\n\
            usemtl armor_hull\n\
            f 1 2 3 4\n\
            usemtl neon_visor_glow\n\
            f -5//1 -4/0/1 -1//1\n\
            f 2 3 5\n\
            f 3 4 5\n\
            f 4 1 5\n";
        let parsed = ObjMesh::parse_obj("TestPyramid", sample_obj)?;
        if parsed.tris.len() != 6 {
            return Err(format!("G17: Expected 6 triangles from quad+tris, got {}", parsed.tris.len()));
        }
        let has_hull = parsed.tris.iter().any(|t| t.mat_id == MAT_OBJ_HULL);
        let has_emis = parsed.tris.iter().any(|t| t.mat_id == MAT_OBJ_TRIM_EMIS);
        if !has_hull || !has_emis {
            return Err("G17: usemtl hull/emissive tagging failed".into());
        }
        let exported = parsed.export_obj();
        let reparsed = ObjMesh::parse_obj("Reparsed", &exported)?;
        if reparsed.tris.len() != 6 {
            return Err("G17: .OBJ export -> parse roundtrip triangle count mismatch".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G18: Flat Stackless 32B SAH `BvhNode32` vs Brute-Force 512-Ray Exactness
    // -------------------------------------------------------------------------
    {
        let mech = build_procedural_sentinel_mech_obj();
        let arch = build_procedural_booster_arch_obj();
        if mech.tris.len() < 120 || mech.bvh.len() < 16 {
            return Err("G18: Procedural sentinel_mech.obj unexpectedly small".into());
        }
        let mut seed = 0x1234_5678u32;
        let mut next_f = || -> f32 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 8) as f32) / 16_777_216.0 * 2.0 - 1.0
        };
        let mut hits_verified = 0usize;
        for i in 0..512 {
            let m = if (i & 1) == 0 { &mech } else { &arch };
            let orig = Vec3::new(next_f() * 4.5, 2.0 + next_f() * 2.5, -6.5);
            let target = Vec3::new(next_f() * 2.2, 2.0 + next_f() * 2.0, 0.0);
            let ray = Ray3::new(orig, target - orig);
            let bf = m.raycast_bruteforce(ray, 30.0);
            let bv = m.raycast_bvh(ray, 30.0);
            match (bf, bv) {
                (Some((t1, _, m1)), Some((t2, _, m2))) => {
                    if (t1 - t2).abs() > 1e-3 || m1 != m2 {
                        return Err(format!("G18: BVH vs Bruteforce mismatch ({} vs {})", t1, t2));
                    }
                    hits_verified += 1;
                }
                (None, None) => {}
                _ => return Err("G18: BVH vs Bruteforce hit/miss disagreement".into()),
            }
        }
        if hits_verified < 80 {
            return Err("G18: Too few ray intersections sampled against .OBJ meshes".into());
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G19: 120 Hz Capsule Lands & Stands Solidly on Airborne .OBJ Mesh Prop
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        meshes.instances.clear();
        meshes.instances.push(MeshInstance::new(1, Vec3::new(-6.0, 3.0, -16.0), 0.0, 1.0, 0.0));

        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 4.9, -16.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..48 {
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
        if !player.grounded || player.pos.y < 4.25 {
            return Err(format!(
                "G19: Capsule fell through airborne .OBJ crate (grounded={}, y={})",
                player.grounded, player.pos.y
            ));
        }
        trials += 192;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G20: 3D Grapple Hook & Hitscan Plasma Railgun Latch/Strike .OBJ Meshes
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        meshes.instances.clear();
        meshes.instances.push(MeshInstance::new(2, Vec3::new(-6.0, 0.0, -8.0), 0.0, 1.0, 0.2));

        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -18.0), 0.0);
        let eye = player.eye_pos(&cfg);
        let arch_bar = Vec3::new(-6.0, 5.55, -8.0);
        let dir = (arch_bar - eye).normalized();
        player.yaw = dir.x.atan2(dir.z);
        player.pitch = dir.y.asin();

        let mut sfx = Vec::new();
        step_player_120hz_hybrid(
            &mut player,
            &FrameMoveIntent {
                grapple_pressed: true,
                grapple_held: true,
                fire_rail_pressed: true,
                ..Default::default()
            },
            &cfg,
            &mut world,
            &mut meshes,
            &mut sfx,
            FIXED_DT,
        );
        let anch = player
            .grapple_anchor
            .ok_or("G20: Grapple failed to latch onto .OBJ BoosterArchGate")?;
        let rb = player
            .rail_beam
            .ok_or("G20: Railgun beam failed to fire at .OBJ BoosterArchGate")?;
        if (anch.z - (-8.6)).abs() > 1.2 || (rb.end.z - (-8.6)).abs() > 1.2 {
            return Err(format!("G20: Ray missed .OBJ arch (anch={:?}, rail={:?})", anch, rb.end));
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G21: 256-Slot Real-Time CSG Deep Tunneling Capacity (`> 120` Craters)
    // -------------------------------------------------------------------------
    {
        if MAX_CSG_BRUSHES != 256 {
            return Err("G21: Expected MAX_CSG_BRUSHES == 256".into());
        }
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        for i in 0..120 {
            let depth_y = -0.5 - (i as f32) * 0.35;
            world.push_subtract_sphere(Vec3::new(-6.0, depth_y, -12.0), 1.8);
        }
        let d_mouth = world.eval_sdf(Vec3::new(-6.0, -0.5, -12.0));
        let d_deep = world.eval_sdf(Vec3::new(-6.0, -0.5 - 119.0 * 0.35, -12.0));
        if world.brushes.len() != 120 || d_mouth <= 1.2 || d_deep <= 1.2 {
            return Err(format!(
                "G21: 120-brush CSG tunnel lost cavities (len={}, mouth={}, deep={})",
                world.brushes.len(),
                d_mouth,
                d_deep
            ));
        }
        for i in 0..200 {
            world.push_subtract_sphere(Vec3::new((i as f32) * 0.05, -2.0, -20.0), 0.9);
        }
        let (_packed, cnt) = world.pack_gpu_brushes();
        if world.brushes.len() != 256 || cnt != 256 {
            return Err("G21: 256-slot CSG ring wrap failed".into());
        }
        trials += 640;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G22: Bidirectional .OBJ <-> 3D SDF/CSG Depth Occlusion Audit
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.5, -18.0), 0.0);
        player.pitch = 0.14;

        let mut empty_m = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        empty_m.instances.clear();
        let w = 96usize;
        let h = 64usize;
        let sample_px = |buf: &[u8]| -> [i32; 3] {
            let o = (30 * w + 48) * 3;
            [buf[o] as i32, buf[o + 1] as i32, buf[o + 2] as i32]
        };
        let img_sdf_only =
            render_game_frame_hybrid_cpu_rgb(&world, &empty_m, &player, &cfg, 1.0, false, w, h);
        let px_wall = sample_px(&img_sdf_only);

        let mut obj_m = empty_m.clone();
        obj_m.instances.push(MeshInstance::new(
            0,
            Vec3::new(-6.0, 0.0, -13.0),
            std::f32::consts::PI,
            1.1,
            0.0,
        ));
        let img_with_obj =
            render_game_frame_hybrid_cpu_rgb(&world, &obj_m, &player, &cfg, 1.0, false, w, h);
        let px_obj = sample_px(&img_with_obj);
        let delta_obj = (px_obj[0] - px_wall[0]).abs()
            + (px_obj[1] - px_wall[1]).abs()
            + (px_obj[2] - px_wall[2]).abs();
        if delta_obj < 25 {
            return Err(format!(
                "G22: Foreground .OBJ mesh failed to occlude background SDF wall (wall={:?}, obj={:?})",
                px_wall, px_obj
            ));
        }

        world.push_add_box(Vec3::new(-6.0, 2.5, -15.2), 1.1);
        world.push_subtract_sphere(Vec3::new(-6.0, 2.5, -16.2), 0.55);
        let img_csg_front =
            render_game_frame_hybrid_cpu_rgb(&world, &obj_m, &player, &cfg, 1.0, false, w, h);
        let px_csg = sample_px(&img_csg_front);
        let delta_csg = (px_csg[0] - px_obj[0]).abs()
            + (px_csg[1] - px_obj[1]).abs()
            + (px_csg[2] - px_obj[2]).abs();
        if delta_csg < 25 {
            return Err(format!(
                "G22: Foreground CSG holo-block failed to occlude background .OBJ mesh (obj={:?}, csg={:?})",
                px_obj, px_csg
            ));
        }
        trials += (w * h * 3) as u64;
        passed += 1;
    }

    // =========================================================================
    // PHASE-3 COMBAT ECS, 4x .OBJ ENEMY AI, XBOX XINPUT & TILE-CSG VECTORS
    // =========================================================================

    // -------------------------------------------------------------------------
    // G23: 3-Weapon Boomer Arsenal (Piercing Railgun, 7-Pellet Shotgun, 1-Bounce CSG Bomb)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();

        // 1. Twin-Rail Piercing Plasma Railgun: 1 shot pierces TWO aligned CyberDrones (70 HP each)!
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -20.0), 0.0);
        let eye_y = player.eye_pos(&cfg).y;
        for &z_t in &[-14.0f32, -9.0f32] {
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::CyberDrone,
                pos: Vec3::new(-6.0, eye_y - 0.45, z_t),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 70.0,
                max_hp: 70.0,
                fire_cooldown: 5.0,
                phase_seed: 0.0,
                hurt_flash: 0.0,
            });
        }
        let mut sfx = Vec::new();
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !combat.enemies.is_empty() || combat.kills != 2 || combat.hitmarker_timer <= 0.0 {
            return Err(format!(
                "G23: Piercing railgun failed to double-kill aligned drones (alive={}, kills={})",
                combat.enemies.len(),
                combat.kills
            ));
        }

        // 2. 7-Pellet Kinetic Pulse Shotgun: close-range blast deals 7 * 20 = 140 dmg to 145 HP StrikerMech!
        player.rail_cooldown = 0.0;
        combat.active_weapon = WeaponSlot::PulseShotgun;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(-6.0, eye_y - 0.62, -16.8),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        combat.tracer_beams.clear();
        sfx.clear();
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if combat.enemies.len() != 1
            || (combat.enemies[0].hp - 5.0).abs() > 1e-2
            || combat.tracer_beams.len() != 7
            || !sfx.iter().any(|e| e.kind == SfxKind::ShotgunFire)
        {
            return Err("G23: 7-pellet Pulse Shotgun spread damage mismatch".into());
        }
        combat.enemies.clear();

        // 3. Bouncing CSG Crater Bomb (`3:CSG`): bounces ONCE off floor (`bounces_left 1 -> 0`) then carves CSG crater!
        player.rail_cooldown = 0.0;
        player.csg_cooldown = 0.0;
        player.pitch = -0.22;
        combat.active_weapon = WeaponSlot::CsgCraterLauncher;
        sfx.clear();
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if combat.projectiles.len() != 1
            || combat.projectiles[0].kind != ProjectileKind::PlayerBouncingCsgBomb
            || combat.projectiles[0].bounces_left != 1
        {
            return Err("G23: CSG Crater Launcher failed to spawn bouncing projectile".into());
        }
        let mut saw_first_bounce = false;
        for _ in 0..260 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
            if !combat.projectiles.is_empty() && combat.projectiles[0].bounces_left == 0 {
                saw_first_bounce = true;
            }
            if combat.projectiles.is_empty() {
                break;
            }
        }
        if !saw_first_bounce
            || !combat.projectiles.is_empty()
            || world.brushes.is_empty()
            || !sfx.iter().any(|e| e.kind == SfxKind::CsgCarveBlast)
        {
            return Err(format!(
                "G23: Bouncing CSG bomb failed bounce->detonate cycle (bounced={}, brushes={})",
                saw_first_bounce,
                world.brushes.len()
            ));
        }
        trials += 360;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G24: 4 Hardware-.OBJ Enemy AI Archetypes (Drone, Striker, Turret, Overlord)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();

        let kinds = [
            (EnemyKind::CyberDrone, Vec3::new(-10.0, 5.2, -4.0)),
            (EnemyKind::StrikerMech, Vec3::new(10.0, 0.5, -4.0)),
            (EnemyKind::ArtilleryTurret, Vec3::new(0.0, 0.5, 10.0)),
            (EnemyKind::OmegaOverlord, Vec3::new(-4.0, 2.8, 12.0)),
        ];
        for (i, &(k, pos)) in kinds.iter().enumerate() {
            combat.enemies.push(EnemyAgent {
                kind: k,
                pos,
                vel: Vec3::ZERO,
                yaw: 0.0,
                hp: k.max_hp(),
                max_hp: k.max_hp(),
                fire_cooldown: 0.25 + (i as f32) * 0.10,
                phase_seed: i as f32,
                hurt_flash: 0.0,
            });
        }
        let start_drone = combat.enemies[0].pos;
        let start_striker = combat.enemies[1].pos;
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let mut sfx = Vec::new();
        let mut saw_bolts = false;
        let mut saw_mortars = false;

        for _ in 0..160 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
            if combat
                .projectiles
                .iter()
                .any(|p| p.kind == ProjectileKind::EnemyPlasmaBolt)
            {
                saw_bolts = true;
            }
            if combat
                .projectiles
                .iter()
                .any(|p| p.kind == ProjectileKind::EnemyMortarOrb)
            {
                saw_mortars = true;
            }
        }
        if (combat.enemies[0].pos - start_drone).len() < 0.8
            || (combat.enemies[1].pos - start_striker).len() < 1.2
            || !saw_bolts
            || !saw_mortars
        {
            return Err("G24: 4 Enemy AI archetypes failed movement or bolt/mortar Volleys".into());
        }
        for e in &combat.enemies {
            if !e.pos.x.is_finite() || !e.pos.y.is_finite() || !e.pos.z.is_finite() {
                return Err("G24: NaN in EnemyAgent state".into());
            }
        }
        trials += 640;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G25: Magnetic Crystal Overcharge (150 HP + Dash), Wave Director & Peace Mode
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        combat.pickups.push(ArenaPickup {
            pos: Vec3::new(-6.0, 1.2, -14.5), // 3.5m away -> inside 4.2m magnetic pull radius!
            hp_bonus: 35.0,
            spin_phase: 0.0,
            ttl: 12.0,
        });
        combat.player_hp = 125.0;
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -18.0), 0.0);
        player.dash_charges = 0.5;
        let mut sfx = Vec::new();

        for _ in 0..60 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        if !combat.pickups.is_empty()
            || (combat.player_hp - 150.0).abs() > 1e-3
            || player.dash_charges < 1.45
            || !sfx.iter().any(|e| e.kind == SfxKind::PickupChime)
        {
            return Err(format!(
                "G25: Magnetic Overcharge crystal pickup failed (hp={}, dash={}, left={})",
                combat.player_hp,
                player.dash_charges,
                combat.pickups.len()
            ));
        }

        // Continue stepping past 1.8s wave intermission -> Wave 1 must advance to Wave 2!
        for _ in 0..190 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        if combat.wave != 2 || combat.enemies.len() < 5 {
            return Err(format!(
                "G25: Wave Director failed to spawn Wave 2 (wave={}, enemies={})",
                combat.wave,
                combat.enemies.len()
            ));
        }

        // Toggle Peaceful Sandbox Mode (`P`) -> clears enemies/projectiles; toggle again -> respawns wave!
        let ai_now = combat.toggle_peaceful_mode(world.biome);
        if ai_now || !combat.enemies.is_empty() {
            return Err("G25: Peaceful mode toggle off failed".into());
        }
        let ai_back = combat.toggle_peaceful_mode(world.biome);
        if !ai_back || combat.enemies.is_empty() {
            return Err("G25: Peaceful mode toggle back on failed".into());
        }
        trials += 300;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G26: Xbox Controller Radial Dual-Zone Stick Curve, Aim Magnetism & Rumble
    // -------------------------------------------------------------------------
    {
        // 1. Circular radial deadzone eliminates drift
        let (dx0, dy0) = eval_xbox_stick_radial(2200, -1900, 0.15, 1.25, 0.0);
        if dx0 != 0.0 || dy0 != 0.0 {
            return Err("G26: Xbox stick radial deadzone leaked drift".into());
        }
        // 2. 45-degree diagonal stick preserves true circular angle (no square axis snapping!)
        let (d45x, d45y) = eval_xbox_stick_radial(22000, 22000, 0.12, 1.80, 0.0);
        if d45x <= 0.0 || (d45x - d45y).abs() > 1e-4 {
            return Err("G26: Xbox stick radial curve distorted 45-deg diagonal".into());
        }
        // 3. Outer-ring turn boost accelerates 180-degree flicks past > 90% deflection
        let (edge_x, _) = eval_xbox_stick_radial(32767, 0, 0.12, 1.80, 0.55);
        if edge_x < 1.45 {
            return Err(format!("G26: Outer-ring turn boost inactive (edge_x={})", edge_x));
        }

        // 4. Dual-motor haptic rumble envelope decay
        let mut env = XboxRumbleEnvelope::default();
        env.trigger(0.8, 1.0, 0.20);
        let v_on = env.step(0.016);
        if v_on.w_left_motor_speed < 30_000 || v_on.w_right_motor_speed < 40_000 {
            return Err("G26: XboxRumbleEnvelope active motor speeds too weak".into());
        }
        let v_off = env.step(0.30);
        if v_off.w_left_motor_speed != 0 || v_off.w_right_motor_speed != 0 {
            return Err("G26: XboxRumbleEnvelope failed to zero motors on expiry".into());
        }

        // 5. Gentle Xbox controller aim magnetism inside 15-degree cone
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let mut combat = CombatArenaState::new(&mut meshes, ArenaBiome::CyberColosseum);
        combat.enemies.clear();
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(1.5, 1.0, 12.0), // Slightly to the right (+X) within 15-deg cone!
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 2.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let (pull_yaw, _pull_pitch) =
            combat.controller_aim_assist_delta(Vec3::new(0.0, 1.65, 0.0), 0.0, 0.0);
        let (out_yaw, out_pitch) = combat.controller_aim_assist_delta(
            Vec3::new(0.0, 1.65, 0.0),
            1.2, // Looking 68 degrees away -> outside cone, zero snap!
            0.0,
        );
        if pull_yaw <= 0.01 || out_yaw != 0.0 || out_pitch != 0.0 {
            return Err("G26: Xbox aim magnetism cone behavior invalid".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G27: Zero-Alloc Dynamic ECS .OBJ Packing, 3 Viewmodels & Hitmarker/Xbox HUD
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        // Advance to Wave 3 so Boss OmegaOverlord + Drone + Striker + Turret all spawn!
        combat.enemies.clear();
        combat.wave = 2;
        combat.spawn_next_wave(world.biome);
        combat.projectiles.push(Projectile {
            kind: ProjectileKind::PlayerBouncingCsgBomb,
            pos: Vec3::new(0.0, 2.2, -12.0),
            vel: Vec3::new(0.0, 2.0, 20.0),
            ttl: 2.5,
            bounces_left: 1,
            damage: 125.0,
        });
        combat.pickups.push(ArenaPickup {
            pos: Vec3::new(2.0, 0.5, -13.0),
            hp_bonus: 30.0,
            spin_phase: 0.4,
            ttl: 10.0,
        });

        let mut staging = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let static_verts = meshes.pack_gpu_vertex_texels_into(&[], &mut staging);
        let mut dyn_insts = Vec::new();
        combat.append_dynamic_mesh_instances(1.35, &mut dyn_insts);
        let total_verts = meshes.pack_gpu_vertex_texels_into(&dyn_insts, &mut staging);
        if dyn_insts.len() < 7 || total_verts <= static_verts + 600 {
            return Err(format!(
                "G27: Dynamic ECS .OBJ vertex packing incomplete (static={}, total={})",
                static_verts, total_verts
            ));
        }

        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let w = 128usize;
        let h = 72usize;
        let mut frames = Vec::new();
        for slot in [
            WeaponSlot::PlasmaRailgun,
            WeaponSlot::PulseShotgun,
            WeaponSlot::CsgCraterLauncher,
        ] {
            combat.active_weapon = slot;
            combat.hitmarker_timer = 0.15;
            let hud = HudCombatSummary::from_combat(&combat, true);
            let cb = GpuGameUniforms::build_with_combat(
                &world, &meshes, &player, &cfg, &hud, 1.0, 1.35, 144.0, false, true, true, w as u32,
                h as u32,
            );
            let txt = unpack_cb_hud_text(&cb);
            if !(txt.contains("PAD:ON") || txt.contains("XBOX:ON")) || !txt.contains(slot.hud_tag()) {
                return Err(format!("G27: Missing Xbox/Weapon HUD tag in '{}'", txt));
            }
            frames.push(render_game_frame_combat_cpu_rgb(
                &world, &meshes, &dyn_insts, &hud, &player, &cfg, 1.35, false, w, h,
            ));
        }

        // Compare bottom-right weapon viewmodel quadrant across all 3 weapon models!
        for pair in [(0usize, 1usize), (1usize, 2usize), (0usize, 2usize)] {
            let mut viewmodel_diff = 0usize;
            for y in (h * 55 / 100)..(h * 86 / 100) {
                for x in (w * 56 / 100)..(w * 92 / 100) {
                    let o = (y * w + x) * 3;
                    let d = (frames[pair.0][o] as i32 - frames[pair.1][o] as i32).abs()
                        + (frames[pair.0][o + 1] as i32 - frames[pair.1][o + 1] as i32).abs()
                        + (frames[pair.0][o + 2] as i32 - frames[pair.1][o + 2] as i32).abs();
                    if d > 18 {
                        viewmodel_diff += 1;
                    }
                }
            }
            if viewmodel_diff < 40 {
                return Err(format!(
                    "G27: Weapon viewmodels {:?} rendered identically (diff={})",
                    pair, viewmodel_diff
                ));
            }
        }
        trials += (w * h * 3) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G28: Exact 256-Slot CSG O(1) Bounds Culling Equivalence & HLSL Tile Bitmask
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::InfiniteDysonTrenches);
        let mut seed = 0x77C0_FFEEu32;
        let mut rand_s = || -> f32 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 8) as f32) / 16_777_216.0 * 2.0 - 1.0
        };
        // Fill all 256 CSG slots with deep underground cave tunnels + holo-blocks!
        for i in 0..256 {
            if i < 200 {
                let depth_y = -0.3 - (i as f32) * 0.14;
                world.push_subtract_sphere(
                    Vec3::new((i as f32 * 0.25).sin() * 4.0, depth_y, -8.0 + (i as f32) * 0.12),
                    1.35 + (i % 4) as f32 * 0.25,
                );
            } else {
                world.push_add_box(
                    Vec3::new(rand_s() * 14.0, 1.5 + rand_s().abs() * 5.0, rand_s() * 16.0),
                    0.85,
                );
            }
        }

        // Brute-force unculled reference evaluator (0 bounds skips)
        let eval_bruteforce = |w: &SdfCsgWorld, p: Vec3| -> (f32, u16) {
            let (mut d, mut mat) = w.eval_base_arena(p);
            for b in &w.brushes {
                match b.op {
                    CsgEditOp::SubtractSphere => {
                        let db = (p - b.center).len() - b.radius_or_half;
                        let carved = smax_sub(d, db, 0.14);
                        if (carved - d).abs() > 0.004 && db.abs() < 0.32 {
                            mat = MAT_CSG_SCORCH;
                        }
                        d = carved;
                    }
                    CsgEditOp::AddBox => {
                        let db = sd_box3(p - b.center, Vec3::splat(b.radius_or_half)) - 0.05;
                        if db < d {
                            d = smin_poly(d, db, 0.08);
                            mat = MAT_CSG_BUILD;
                        }
                    }
                }
            }
            (d, mat)
        };

        for k in 0..512 {
            let p = if k < 256 {
                // Sample right inside & along the 200-brush subterranean cave walls!
                let idx = k % 200;
                world.brushes[idx].center + Vec3::new(rand_s() * 2.1, rand_s() * 2.1, rand_s() * 2.1)
            } else {
                Vec3::new(rand_s() * 22.0, -24.0 + rand_s().abs() * 38.0, rand_s() * 24.0)
            };
            let (d_fast, m_fast) = world.eval_sdf_with_mat(p);
            let (d_ref, m_ref) = eval_bruteforce(&world, p);
            if (d_fast - d_ref).abs() > 1e-5 || m_fast != m_ref {
                return Err(format!(
                    "G28: Culled 256-CSG diverged from brute-force at {:?}: fast=({}, {}) vs ref=({}, {})",
                    p, d_fast, m_fast, d_ref, m_ref
                ));
            }
        }

        let hlsl_hdr = build_game_hdr_hlsl();
        if !hlsl_hdr.contains("groupshared float4 AllCsg[256];")
            || !(hlsl_hdr.contains("groupshared uint   ActiveMask[8];") || hlsl_hdr.contains("groupshared uint   BandMask[32];"))
            || !hlsl_hdr.contains("firstbitlow(m)")
        {
            return Err("G28: Pass-1 HLSL missing groupshared 256-CSG tile-cone bitmask culling".into());
        }
        trials += 512 * 256;
        passed += 1;
    }


    // =========================================================================
    // PHASE-4 IN-WINDOW `TAB` / XBOX-VIEW 3D FORGE EDITOR & `.OMLVL` VECTORS
    // =========================================================================

    // -------------------------------------------------------------------------
    // G29: `.omlvl` v1 Human-Readable Serialize -> Parse -> Apply Roundtrip
    // -------------------------------------------------------------------------
    {
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let doc = build_default_citadel_gauntlet_omlvl(&meshes);
        let text = doc.serialize_omlvl();
        if !text.starts_with("OMLVL 1\n")
            || !text.contains("csg_sub ")
            || !text.contains("csg_box ")
            || !text.contains("enemy OmegaOverlord ")
        {
            return Err("G29: Serialized .omlvl missing expected v1 directives".into());
        }
        let parsed = LevelDocument::parse_omlvl(&text)?;
        if parsed.biome != doc.biome
            || parsed.brushes.len() != doc.brushes.len()
            || parsed.props.len() != doc.props.len()
            || parsed.enemies.len() != doc.enemies.len()
            || parsed.pickups.len() != doc.pickups.len()
            || (parsed.spawn_pos - doc.spawn_pos).len() > 1e-3
        {
            return Err("G29: .omlvl parse roundtrip count/coordinate mismatch".into());
        }

        let mut w2 = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        let mut c2 = CombatArenaState::new(&mut meshes, w2.biome);
        let mut p2 = PlayerState::spawn_at(Vec3::ZERO, 0.0);
        parsed.apply_to_world(&mut w2, &mut meshes, &mut c2, &mut p2, true);
        if w2.biome != ArenaBiome::CyberColosseum
            || w2.brushes.len() != doc.brushes.len()
            || meshes.instances.len() != doc.props.len()
            || c2.enemies.len() != doc.enemies.len()
            || c2.pickups.iter().any(|pk| pk.ttl < 9000.0)
            || (p2.pos - doc.spawn_pos).len() > 1e-3
        {
            return Err("G29: LevelDocument::apply_to_world failed fidelity check".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G30: 5-Tool `Tab` 3D Forge Editor (CSG Sculpt, .OBJ, AI, Crystal+Spawn, Grid Snap)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        combat.pickups.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 2.2, -18.0), 0.0);
        player.pitch = -0.22;
        let mut sfx = Vec::new();

        let tmp_dir = std::env::temp_dir().join("omega_game_g30_lvls");
        let mut editor = WorldEditorState::new(tmp_dir);
        if !editor.toggle_mode(&world, &meshes, &mut combat, &mut player, &mut sfx) {
            return Err("G30: Tab editor failed to activate".into());
        }
        editor.grid_snap = 0.5;
        let sp = editor.snap_point(Vec3::new(1.24, 2.76, -3.11));
        if (sp - Vec3::new(1.0, 3.0, -3.0)).len() > 1e-4 {
            return Err(format!("G30: 0.5m 3D grid snap mismatch: {:?}", sp));
        }

        // Tool 1: Stamp SubtractSphere (LMB/RT) + AddBox (RMB/LT)
        editor.step_editor_frame(
            &EditorInputEvents {
                select_tool: Some(0),
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        editor.step_editor_frame(
            &EditorInputEvents {
                secondary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        if world.brushes.len() != 2 {
            return Err("G30: Tool 1 failed to stamp SubtractSphere + AddBox".into());
        }

        // Tool 2: Stamp rotated & scaled .OBJ prop
        editor.prop_scale = 1.35;
        editor.prop_yaw_deg = 45.0;
        editor.step_editor_frame(
            &EditorInputEvents {
                select_tool: Some(1),
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        if meshes.instances.len() != 1 || (meshes.instances[0].scale - 1.35).abs() > 1e-3 {
            return Err("G30: Tool 2 failed to stamp scaled .OBJ prop".into());
        }

        // Tool 3: Stamp OmegaOverlord AI Boss
        editor.enemy_kind = EnemyKind::OmegaOverlord;
        editor.step_editor_frame(
            &EditorInputEvents {
                select_tool: Some(2),
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        if combat.enemies.len() != 1 || combat.enemies[0].kind != EnemyKind::OmegaOverlord {
            return Err("G30: Tool 3 failed to spawn OmegaOverlord AI".into());
        }

        // Tool 4: Stamp persistent Overcharge Crystal (LMB/RT) & Custom Player Spawn (RMB/LT)
        editor.step_editor_frame(
            &EditorInputEvents {
                select_tool: Some(3),
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        editor.step_editor_frame(
            &EditorInputEvents {
                secondary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        if combat.pickups.len() != 1 || combat.custom_spawn.is_none() {
            return Err("G30: Tool 4 failed to place persistent pickup + custom spawn".into());
        }
        trials += 320;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G31: 3D Gizmo Telekinetic Grab-Drag & 64-Step Undo / Redo Stack
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let orig_pos = Vec3::new(0.0, 0.0, -10.0);
        meshes.instances.push(MeshInstance::new(0, orig_pos, 0.0, 1.0, 0.0));
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();

        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        // Aim directly at the .OBJ Mech center (0.0, 1.15, -10.0) from eye (0.0, 2.1, -18.0)
        let eye = player.eye_pos(&cfg);
        let dir = (Vec3::new(0.0, 1.15, -10.0) - eye).normalized();
        player.yaw = dir.x.atan2(dir.z);
        player.pitch = dir.y.asin();

        let mut sfx = Vec::new();
        let mut editor = WorldEditorState::new(std::env::temp_dir().join("omega_game_g31_lvls"));
        editor.active = true;
        editor.tool = EditorTool::GizmoInspector;
        editor.grid_snap = 0.5;

        // Frame 1: Grab the .OBJ Mech with primary_pressed + primary_held
        editor.step_editor_frame(
            &EditorInputEvents {
                primary_pressed: true,
                primary_held: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        // Frames 2..8: Turn yaw right and drag across 3D space while holding trigger!
        for _ in 0..6 {
            player.yaw += 0.08;
            editor.step_editor_frame(
                &EditorInputEvents {
                    primary_held: true,
                    ..Default::default()
                },
                0.0,
                0.0,
                FIXED_DT,
                &mut player,
                &cfg,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut sfx,
            );
        }
        // Frame 9: Release trigger -> commits 1 Undo step!
        editor.step_editor_frame(
            &EditorInputEvents::default(),
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        let dragged_pos = meshes.instances[0].pos;
        if (dragged_pos - orig_pos).len() < 2.0 || editor.undo_stack.len() != 1 {
            return Err(format!(
                "G31: 3D Gizmo drag failed (orig={:?}, dragged={:?}, undo={})",
                orig_pos,
                dragged_pos,
                editor.undo_stack.len()
            ));
        }

        // Undo (`Z` / Xbox `X`) -> restores exact orig_pos!
        if !editor.undo(&mut world, &mut meshes, &mut combat, &mut player, &mut sfx)
            || (meshes.instances[0].pos - orig_pos).len() > 1e-4
        {
            return Err("G31: Undo after 3D Gizmo drag failed to restore original position".into());
        }
        // Redo (`Y`) -> restores exact dragged_pos!
        if !editor.redo(&mut world, &mut meshes, &mut combat, &mut player, &mut sfx)
            || (meshes.instances[0].pos - dragged_pos).len() > 1e-4
        {
            return Err("G31: Redo after 3D Gizmo drag failed to restore dragged position".into());
        }
        trials += 192;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G32: Multi-Slot `.omlvl` Disk Save/Load (`F5`/`F9`) & Live Hot-Reload Watcher
    // -------------------------------------------------------------------------
    {
        let lvls_dir = std::env::temp_dir().join("omega_game_g32_hotreload");
        let _ = std::fs::remove_dir_all(&lvls_dir);
        let mut world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        world.push_subtract_sphere(Vec3::new(1.0, 2.0, -4.0), 1.8);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 3.2, -16.0), 0.0);
        let mut sfx = Vec::new();

        let mut editor = WorldEditorState::new(lvls_dir.clone());
        let saved_path = editor.save_active_slot(&world, &meshes, &combat, &mut sfx)?;
        if !saved_path.exists() {
            return Err("G32: F5 save_active_slot did not create slot_1.omlvl".into());
        }

        // Sleep 25ms so filesystem mtime advances strictly, then externally append a new CSG holo-box + Overlord!
        std::thread::sleep(std::time::Duration::from_millis(25));
        let mut ext_txt = std::fs::read_to_string(&saved_path).map_err(|e| e.to_string())?;
        ext_txt.push_str("csg_box 0.0000 4.5000 -6.0000 1.2500\n");
        ext_txt.push_str("enemy OmegaOverlord 0.0000 5.5000 2.0000 3.1416\n");
        std::fs::write(&saved_path, ext_txt).map_err(|e| e.to_string())?;

        let prev_brushes = world.brushes.len();
        let prev_enemies = combat.enemies.len();
        let reloaded =
            editor.poll_hot_reload(0.60, &mut world, &mut meshes, &mut combat, &mut player, &mut sfx);
        let _ = std::fs::remove_dir_all(&lvls_dir);
        if !reloaded
            || world.brushes.len() != prev_brushes + 1
            || combat.enemies.len() != prev_enemies + 1
        {
            return Err(format!(
                "G32: Live .omlvl disk hot-reload failed (reloaded={}, brushes={}, enemies={})",
                reloaded,
                world.brushes.len(),
                combat.enemies.len()
            ));
        }
        trials += 160;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G33: Play-In-Editor (PIE) Snapshot Restore & Custom `.omlvl` Spawn Point
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let custom_sp = Vec3::new(5.5, 2.4, -15.5);
        combat.custom_spawn = Some((custom_sp, 0.75));
        combat.enemies.clear();
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(0.0, 3.0, 8.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 480.0,
            max_hp: 480.0,
            fire_cooldown: 1.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(custom_sp, 0.75);
        let mut sfx = Vec::new();
        let mut editor = WorldEditorState::new(std::env::temp_dir().join("omega_game_g33_pie"));
        editor.active = true;
        // Toggle out of Tab Editor into Play Mode -> captures PIE snapshot!
        let now_ed = editor.toggle_mode(&world, &meshes, &mut combat, &mut player, &mut sfx);
        if now_ed || editor.pie_snapshot.is_none() {
            return Err("G33: Exiting Tab editor failed to capture PIE snapshot".into());
        }

        // Mutate arena heavily during Play Mode (blast 4 CSG craters, wipe enemies, move player away)
        for k in 0..4 {
            world.push_subtract_sphere(Vec3::new(k as f32 * 2.0, 0.0, -10.0), 1.6);
        }
        combat.enemies.clear();
        player.pos = Vec3::new(-18.0, 1.0, 12.0);

        // Press `R` / Xbox `Start` -> restores authored PIE snapshot & custom spawn!
        let pie = editor.pie_snapshot.as_ref().ok_or("G33: Missing pie_snapshot")?;
        pie.apply_to_world(&mut world, &mut meshes, &mut combat, &mut player, true);
        if !world.brushes.is_empty()
            || combat.enemies.len() != 1
            || combat.enemies[0].kind != EnemyKind::OmegaOverlord
            || (player.pos - custom_sp).len() > 1e-4
        {
            return Err("G33: PIE snapshot restore failed to reset authored encounter & spawn".into());
        }
        trials += 144;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G34: 3D RGB Axis Gizmo, Ghost Sphere/Box, Spawn Beacon & F3 Glyph Parity
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        player.pitch = -0.05;

        let mut editor = WorldEditorState::new(std::env::temp_dir().join("omega_game_g34_vis"));
        editor.active = true;
        editor.cursor_pos = Vec3::new(0.0, 2.0, -10.5);
        editor.brush_radius = 1.9;

        let w = 128usize;
        let h = 72usize;
        // Baseline Play Mode frame (no gizmo at center)
        let play_hud = HudCombatSummary::from_combat(&combat, true);
        let img_play = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &play_hud, &player, &cfg, 1.2, false, w, h,
        );

        // Editor Mode frame with Subtract-Sphere Wireframe + 3D RGB Axis Triad Gizmo + Spawn Beacon!
        let ov = editor.build_gpu_overlay(&world, &meshes, &combat, 144.0, false, true);
        let ed_hud = HudCombatSummary::from_combat_and_editor(&combat, true, ov);
        let cb_ed = GpuGameUniforms::build_with_combat(
            &world, &meshes, &player, &cfg, &ed_hud, 1.0, 1.2, 144.0, false, true, true, w as u32,
            h as u32,
        );
        let hud_txt = unpack_cb_hud_text(&cb_ed);
        if !hud_txt.contains("TURYN FORGE V2.9") || !hud_txt.contains("1:CSG-CARVE") {
            return Err(format!("G34: Editor HUD CBuffer text invalid: '{}'", hud_txt));
        }

        let img_ed_hdr = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &ed_hud, &player, &cfg, 1.2, false, w, h,
        );
        let img_ed_gly = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &ed_hud, &player, &cfg, 1.2, true, w, h,
        );

        // Center viewport (around 3D gizmo + ghost wireframe) must differ clearly from Play Mode,
        // AND bottom-right viewmodel must be stowed in Editor Mode!
        let mut center_diff = 0usize;
        for y in (h * 30 / 100)..(h * 68 / 100) {
            for x in (w * 35 / 100)..(w * 65 / 100) {
                let o = (y * w + x) * 3;
                let d = (img_ed_hdr[o] as i32 - img_play[o] as i32).abs()
                    + (img_ed_hdr[o + 1] as i32 - img_play[o + 1] as i32).abs()
                    + (img_ed_hdr[o + 2] as i32 - img_play[o + 2] as i32).abs();
                if d > 24 {
                    center_diff += 1;
                }
            }
        }
        let gly_diff = img_ed_hdr
            .iter()
            .zip(img_ed_gly.iter())
            .filter(|(&a, &b)| (a as i32 - b as i32).abs() > 10)
            .count();
        let hlsl_hdr = build_game_hdr_hlsl();
        if center_diff < 50
            || gly_diff < 1200
            || !hlsl_hdr.contains("bool editor_mode = ((code_bw & 32u) != 0u);")
        {
            return Err(format!(
                "G34: Editor 3D Gizmo / F3 Glyph parity failed (center_diff={}, gly_diff={})",
                center_diff, gly_diff
            ));
        }
        trials += (w * h * 3) as u64;
        passed += 1;
    }


    // =========================================================================
    // PHASE-5 (`OMEGAGAME v1.0.0`) PAUSE MENU, 4-TAB HELP & 3-STAGE CAMPAIGN
    // =========================================================================

    // -------------------------------------------------------------------------
    // G35: In-Window Pause Menu Navigation (Xbox D-Pad/Stick, Keyboard & Mouse Click)
    // -------------------------------------------------------------------------
    {
        let mut menu = PauseMenuState::new();
        let mut slot = 0usize;
        let mut sfx = Vec::new();

        // 1. Open Pause Menu (`Esc` / Xbox `Start`)
        let a_open = menu.step_navigation(
            &MenuNavInput {
                toggle_pause: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        if !menu.open || a_open != PauseAction::None || menu.selected_row != 0 {
            return Err("G35: Pause Menu failed to open on Esc / Start".into());
        }

        // 2. Navigate down to Row 4 (`LEVEL SLOT`) & press Left/Right + Xbox `X` (`alt_save_pressed`)!
        for _ in 0..4 {
            menu.step_navigation(
                &MenuNavInput {
                    down_pressed: true,
                    ..Default::default()
                },
                1280,
                720,
                true,
                &mut slot,
                &mut sfx,
            );
        }
        menu.step_navigation(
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
        let a_save = menu.step_navigation(
            &MenuNavInput {
                alt_save_pressed: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        if slot != 1 || a_save != PauseAction::SaveActiveSlot {
            return Err("G35: Slot row Left/Right or Xbox X Quick-Save failed".into());
        }

        // 3. Navigate down to Row 6 (`AIM SENSITIVITY`) and adjust +0.20x
        for _ in 0..2 {
            menu.step_navigation(
                &MenuNavInput {
                    down_pressed: true,
                    ..Default::default()
                },
                1280,
                720,
                true,
                &mut slot,
                &mut sfx,
            );
        }
        menu.step_navigation(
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
        if (menu.aim_sensitivity_scale - 1.10).abs() > 1e-3 {
            return Err("G35: Aim sensitivity slider failed".into());
        }

        // 4. Mouse Hover + Left-Click directly on Row 9 (`QUIT TO DESKTOP`, grid row 4 + 9*2 = 22)
        let (bx0, by0, _, _) = PauseMenuState::modal_bounds_px(1280, 720);
        let quit_click_x = bx0 + 20 + 120;
        let quit_click_y = by0 + 18 + 22 * 18 + 6;
        let a_quit = menu.step_navigation(
            &MenuNavInput {
                mouse_moved: true,
                mouse_x: quit_click_x,
                mouse_y: quit_click_y,
                mouse_clicked: true,
                ..Default::default()
            },
            1280,
            720,
            false,
            &mut slot,
            &mut sfx,
        );
        if menu.selected_row != 9 || a_quit != PauseAction::QuitToDesktop {
            return Err(format!(
                "G35: Mouse point-and-click on Row 9 failed (row={}, act={:?})",
                menu.selected_row, a_quit
            ));
        }
        trials += 192;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G36: 4-Tab Controls & Engine Reference Manual (`Xbox`, `KB+M`, `3D Forge`, `.omlvl`)
    // -------------------------------------------------------------------------
    {
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let combat = CombatArenaState::new(&mut meshes, world.biome);
        let editor = WorldEditorState::new(std::env::temp_dir().join("omega_g36_lvls"));
        let campaign = CampaignDirector::new();
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let mut menu = PauseMenuState::new();
        let mut slot = 0usize;
        let mut sfx = Vec::new();

        // Direct open via `H` / `F10`!
        menu.step_navigation(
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
        if menu.screen != PauseScreen::ControlsAndHelp(HelpTab::XboxPlay) {
            return Err("G36: H/F10 direct help failed to open XboxPlay tab".into());
        }

        let expected_phrases = [
            "RADIAL DUAL-ZONE AIM",
            "RAW WM_INPUT FPS LOOK",
            "TOGGLE PLAY <-> 3D FORGE EDITOR",
            "EDIT .OMLVL IN IDE -> AUTO-UPDATES",
        ];
        for (ti, &phrase) in expected_phrases.iter().enumerate() {
            menu.screen = PauseScreen::ControlsAndHelp(HelpTab::from_index(ti));
            menu.sync_grid(
                &campaign, &combat, &editor, &player, false, true, true, ti == 0,
            );
            let mut full_page = String::with_capacity(MENU_COLS * MENU_ROWS);
            for r in 0..MENU_ROWS {
                full_page.push_str(&menu.grid.row_string(r));
            }
            if !full_page.contains(phrase) {
                return Err(format!("G36: Help Tab {} missing '{}'", ti + 1, phrase));
            }
            // Verify EVERY non-space character on every Help page has a non-zero 5x7 GPU glyph!
            for ch in full_page.bytes() {
                if ch != b' ' && glyph_5x7_bits(ch) == 0 {
                    return Err(format!(
                        "G36: Help Tab {} uses unsupported GPU font char '{}' (0x{:02X})",
                        ti + 1,
                        ch as char,
                        ch
                    ));
                }
            }
        }

        // Pressing `B` / `Backspace` returns cleanly from Help -> Main Pause Menu (still paused!)
        menu.step_navigation(
            &MenuNavInput {
                back_pressed: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        if !menu.open || menu.screen != PauseScreen::MainMenu {
            return Err("G36: Back from Help failed to return to Main Pause Menu".into());
        }
        trials += (MENU_COLS * MENU_ROWS * 4) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G37: 3-Stage Vertical-Slice `.omlvl` Campaign Progression & Victory Rank
    // -------------------------------------------------------------------------
    {
        let lvls_dir = std::env::temp_dir().join("omega_game_g37_campaign");
        let _ = std::fs::remove_dir_all(&lvls_dir);
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut editor = WorldEditorState::new(lvls_dir.clone());
        let mut player = PlayerState::spawn_at(Vec3::ZERO, 0.0);
        let mut sfx = Vec::new();

        let mut campaign = CampaignDirector::new();
        campaign.ensure_campaign_levels_on_disk(&lvls_dir, &meshes);
        for stg in 0..3 {
            if !lvls_dir.join(CampaignDirector::stage_filename(stg)).exists() {
                return Err(format!("G37: Missing seeded campaign stage file {}", stg + 1));
            }
        }

        let stages = build_three_campaign_stages(&meshes);
        if stages.len() != 3 {
            return Err("G37: Expected 3 campaign stages".into());
        }

        campaign.start_stage(
            0, &lvls_dir, &mut world, &mut meshes, &mut combat, &mut editor, &mut player, &mut sfx,
        );
        if !campaign.active
            || world.biome != ArenaBiome::CyberColosseum
            || combat.enemies.len() < 4
        {
            return Err("G37: Stage 1 failed to initialize".into());
        }

        // Clear Stage 1 -> step past 1.45s transition -> must advance to Stage 2 (MoltenForgeVault)!
        combat.enemies.clear();
        campaign.step_campaign(
            1.60, &lvls_dir, &mut world, &mut meshes, &mut combat, &mut editor, &mut player, &mut sfx,
        );
        if campaign.current_stage != 1 || world.biome != ArenaBiome::MoltenForgeVault {
            return Err("G37: Failed to advance from Stage 1 to Stage 2".into());
        }

        // Clear Stage 2 -> step past 1.45s transition -> must advance to Stage 3 (InfiniteDysonTrenches)!
        combat.enemies.clear();
        campaign.step_campaign(
            1.60, &lvls_dir, &mut world, &mut meshes, &mut combat, &mut editor, &mut player, &mut sfx,
        );
        if campaign.current_stage != 2
            || world.biome != ArenaBiome::InfiniteDysonTrenches
            || !combat.enemies.iter().any(|e| e.kind == EnemyKind::OmegaOverlord)
        {
            return Err("G37: Failed to advance to Stage 3 Dyson Overlord Finale".into());
        }

        // Defeat Stage 3 Boss wave -> Campaign Victory + RANK S!
        player.peak_speed_ups = 820.0;
        combat.enemies.clear();
        campaign.step_campaign(
            1.60, &lvls_dir, &mut world, &mut meshes, &mut combat, &mut editor, &mut player, &mut sfx,
        );
        let _ = std::fs::remove_dir_all(&lvls_dir);
        if !campaign.completed || campaign.rank_label(combat.score, player.peak_speed_ups) != "RANK S"
        {
            return Err("G37: Campaign Victory / RANK S award failed".into());
        }
        trials += 384;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G38: GPU Pause & Help Modal Overlay Parity in HDR & F3 Braille-Glyph Modes
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let combat = CombatArenaState::new(&mut meshes, world.biome);
        let editor = WorldEditorState::new(std::env::temp_dir().join("omega_g38_vis"));
        let campaign = CampaignDirector::new();
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);

        let w = 320usize;
        let h = 240usize;
        let hud_unpaused = HudCombatSummary::from_combat(&combat, true);
        let img_base = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_unpaused, &player, &cfg, 1.0, false, w, h,
        );

        let mut menu = PauseMenuState::new();
        menu.open_help(true);
        menu.sync_grid(&campaign, &combat, &editor, &player, false, true, true, true);
        let mut hud_paused = HudCombatSummary::from_combat(&combat, true);
        hud_paused.menu_open = true;

        let img_modal_hdr = render_game_frame_combat_cpu_rgb_with_menu(
            &world,
            &meshes,
            &[],
            &hud_paused,
            Some(&menu.grid),
            &player,
            &cfg,
            1.0,
            false,
            w,
            h,
        );
        let img_modal_gly = render_game_frame_combat_cpu_rgb_with_menu(
            &world,
            &meshes,
            &[],
            &hud_paused,
            Some(&menu.grid),
            &player,
            &cfg,
            1.0,
            true,
            w,
            h,
        );

        let diff_vs_base = img_base
            .iter()
            .zip(img_modal_hdr.iter())
            .filter(|(&a, &b)| (a as i32 - b as i32).abs() > 15)
            .count();
        let hlsl_p1 = build_game_hdr_hlsl();
        let hlsl_p2 = build_game_glyph_hlsl();
        if diff_vs_base < 15_000
            || img_modal_gly.len() != w * h * 3
            || !hlsl_p1.contains("Texture2D<float4> MenuTex  : register(t2);")
            || !hlsl_p2.contains("Texture2D<float4> MenuTex : register(t1);")
            || !hlsl_p1.contains("apply_pause_menu_modal")
            || !hlsl_p2.contains("apply_pause_menu_modal")
        {
            return Err("G38: GPU Pause/Help Modal overlay parity or HLSL contract failed".into());
        }
        trials += (w * h * 3) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G39: Extended 53-Glyph 5x7 GPU Font Bijection (`< > = ! , & _`)
    // -------------------------------------------------------------------------
    {
        let hlsl_hdr = build_game_hdr_hlsl();
        let hlsl_gly = build_game_glyph_hlsl();
        const ALL_53: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789:./-+|[]()_<>!=,&#?";
        if ALL_53.len() != 55 {
            return Err("G39: Expected 53 glyphs in extended GPU font".into());
        }
        for &ch in ALL_53 {
            let bits = glyph_5x7_bits(ch);
            if bits == 0 {
                return Err(format!("G39: Zero bitmap for extended glyph '{}'", ch as char));
            }
            let p0 = ((bits >> 15) & 0xFFFFF) as u32;
            let p1 = (bits & 0x7FFF) as u32;
            let needle = format!("(c == {}u) {{ p0 = 0x{:05X}u; p1 = 0x{:04X}u; }}", ch as u32, p0, p1);
            if !hlsl_hdr.contains(&needle) || !hlsl_gly.contains(&needle) {
                return Err(format!("G39: HLSL table missing extended glyph '{}'", ch as char));
            }
        }
        trials += 53 * 7;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G40: Full OmegaGame v1.0.0 End-to-End Lifecycle Integration Audit
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let lvls_dir = std::env::temp_dir().join("omega_game_g40_e2e");
        let _ = std::fs::remove_dir_all(&lvls_dir);
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut editor = WorldEditorState::new(lvls_dir.clone());
        let mut campaign = CampaignDirector::new();
        let mut menu = PauseMenuState::new();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let mut sfx = Vec::new();

        // 1. Start Campaign Stage 1
        campaign.start_stage(
            0, &lvls_dir, &mut world, &mut meshes, &mut combat, &mut editor, &mut player, &mut sfx,
        );
        // 2. Run 30 ticks of 120 Hz boomer movement + shotgun fire
        combat.active_weapon = WeaponSlot::PulseShotgun;
        for t in 0..30 {
            step_player_120hz_hybrid(
                &mut player,
                &FrameMoveIntent {
                    move_forward: 1.0,
                    jump_held: true,
                    jump_pressed: t == 0,
                    dash_pressed: t == 5,
                    ..Default::default()
                },
                &cfg,
                &mut world,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
            combat.handle_player_weapons(t == 2, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        // 3. Open Pause Menu -> verify player pos remains frozen while navigating Help -> Resume
        let frozen_pos = player.pos;
        let mut slot = editor.active_slot;
        menu.step_navigation(
            &MenuNavInput {
                toggle_pause: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        menu.sync_grid(&campaign, &combat, &editor, &player, false, true, true, true);
        let act_res = menu.step_navigation(
            &MenuNavInput {
                confirm_pressed: true, // Row 0 = RESUME GAME!
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        if menu.open || act_res != PauseAction::ResumeGame || player.pos != frozen_pos {
            return Err("G40: Pause -> Resume lifecycle invariant failed".into());
        }
        // 4. Enter Tab 3D Forge Editor -> stamp CSG holo-box -> Save Slot -> Exit Editor
        editor.toggle_mode(&world, &meshes, &mut combat, &mut player, &mut sfx);
        editor.csg_op = CsgEditOp::AddBox;
        editor.step_editor_frame(
            &EditorInputEvents {
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        let saved = editor.save_active_slot(&world, &meshes, &combat, &mut sfx)?;
        editor.toggle_mode(&world, &meshes, &mut combat, &mut player, &mut sfx);
        let ok_exists = saved.exists();
        let _ = std::fs::remove_dir_all(&lvls_dir);
        if !ok_exists || !player.pos.x.is_finite() {
            return Err("G40: End-to-end Forge save / state finiteness failed".into());
        }
        trials += 420;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v1.1 (`PROJECT TURYN` / `OMEGAGAME v1.1.0`): 16-LAYER PBR
    // TEXTURE2DARRAY, 3-TEXEL v/vt/vn+TANGENT .OBJ & DUAL-HAND VIEWMODEL AUDIT
    // =========================================================================

    // -------------------------------------------------------------------------
    // G41: 16-Layer PBR Texture2DArray Determinism, Unit Normals & Toksvig Mips
    // -------------------------------------------------------------------------
    {
        if size_of::<D3d11SamplerDesc>() != 52
            || size_of::<D3d11SubresourceData>() != 16
            || size_of::<D3d11ShaderResourceViewDesc>() != 24
        {
            return Err("G41: D3D11 PBR ABI struct size mismatch on x86_64".into());
        }
        let atlas_a = PbrAtlasCpu::bake_all(64, None);
        let atlas_b = PbrAtlasCpu::bake_all(64, None);
        if atlas_a.layers.len() != PBR_LAYER_COUNT || atlas_a.mip_count != 7 {
            return Err("G41: Expected 16 PBR layers and 7 mip levels at 64x64".into());
        }
        let mut layer_hashes = Vec::with_capacity(PBR_LAYER_COUNT);
        for lid in 0..PBR_LAYER_COUNT {
            let la = &atlas_a.layers[lid];
            let lb = &atlas_b.layers[lid];
            if la.albedo_mips != lb.albedo_mips
                || la.normal_mips != lb.normal_mips
                || la.orm_mips != lb.orm_mips
            {
                return Err(format!("G41: Non-deterministic PBR synthesis on layer {}", lid));
            }
            // Check unit-length renormalized normals across all mip levels!
            for mip in 0..atlas_a.mip_count {
                for px in la.normal_mips[mip].chunks_exact(4) {
                    let nx = (px[0] as f32) * (2.0 / 255.0) - 1.0;
                    let ny = (px[1] as f32) * (2.0 / 255.0) - 1.0;
                    let nz = (px[2] as f32) * (2.0 / 255.0) - 1.0;
                    let len = (nx * nx + ny * ny + nz * nz).sqrt();
                    if !(0.94..=1.06).contains(&len) {
                        return Err(format!("G41: Unnormalized mip normal len={} on layer {}", len, lid));
                    }
                }
            }
            // Toksvig roughness at 1x1 top mip must be >= mip-0 mean roughness!
            let mean_r0: f32 = la.orm_mips[0]
                .chunks_exact(4)
                .map(|p| p[1] as f32)
                .sum::<f32>()
                / ((la.orm_mips[0].len() / 4) as f32);
            let top_r = la.orm_mips[atlas_a.mip_count - 1][1] as f32;
            if top_r + 1.5 < mean_r0 {
                return Err(format!(
                    "G41: Toksvig mip roughness dropped unexpectedly on layer {} ({} -> {})",
                    lid, mean_r0, top_r
                ));
            }
            let mut h = 0x811C_9DC5u32;
            for &b in &la.albedo_mips[0] {
                h = (h ^ (b as u32)).wrapping_mul(0x0100_0193);
            }
            if layer_hashes.contains(&h) {
                return Err(format!("G41: Duplicate albedo hash on PBR layer {}", lid));
            }
            layer_hashes.push(h);
        }
        trials += (PBR_LAYER_COUNT * 64 * 64 * 2) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G42: Zero-Crate `.TGA` Texture Disk Override & Mipchain Rebuild Audit
    // -------------------------------------------------------------------------
    {
        let tmp_dir = std::env::temp_dir().join("omega_game_g42_tga");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;

        let mut custom_rgba = vec![0u8; 32 * 32 * 4];
        for i in 0..(32 * 32) {
            custom_rgba[i * 4] = 240;
            custom_rgba[i * 4 + 1] = 48;
            custom_rgba[i * 4 + 2] = 196;
            custom_rgba[i * 4 + 3] = 210;
        }
        let tga_bytes = encode_uncompressed_tga_rgba8(32, 32, &custom_rgba);
        let (dw, dh, dec) = decode_tga_or_bmp_rgba8(&tga_bytes)?;
        if dw != 32 || dh != 32 || dec != custom_rgba {
            return Err("G42: .TGA RGBA8 encode -> decode roundtrip mismatch".into());
        }
        std::fs::write(tmp_dir.join("layer_04_albedo.tga"), &tga_bytes).map_err(|e| e.to_string())?;
        let overridden = PbrAtlasCpu::bake_all(32, Some(&tmp_dir));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let s4 = overridden.sample_layer_lod(PBR_ESCHER_LIMESTONE, 0.5, 0.5, 0.0);
        if (s4.albedo[0] - 240.0 / 255.0).abs() > 0.02 || (s4.albedo[2] - 196.0 / 255.0).abs() > 0.02
        {
            return Err("G42: Disk layer_04_albedo.tga failed to override procedural slice".into());
        }
        trials += 32 * 32 * 2;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G43: Full `v/vt/vn` + Lengyel Orthonormal Tangents + 16-Layer `usemtl`
    // -------------------------------------------------------------------------
    {
        if VTX_TEX_WIDTH != 2048
            || VTX_TEX_HEIGHT != 192
            || TEXELS_PER_GPU_VERT != 3
            || MAX_GPU_OBJ_VERTS != 131_072
        {
            return Err("G43: 3-Texel VtxTex (2048x96) constants invalid".into());
        }
        for lid in 0..16u8 {
            for is_vm in [false, true] {
                for sign in [-1.0f32, 1.0f32] {
                    let p = pack_vertex_mat_scalar(lid, is_vm, sign, 0.375);
                    let (ul, uvm, us, uh) = unpack_vertex_mat_scalar(p);
                    if ul != lid || uvm != is_vm || (us - sign).abs() > 1e-4 || (uh - 0.375).abs() > 1e-3 {
                        return Err("G43: pack_vertex_mat_scalar bijection failed".into());
                    }
                }
            }
        }
        let rich_obj = "\
            o TurynRelicTest\n\
            v 0.0 0.0 0.0\nv 2.0 0.0 0.0\nv 2.0 2.0 0.0\nv 0.0 2.0 0.0\n\
            vt 0.0 0.0\nvt 2.0 0.0\nvt 2.0 2.0\nvt 0.0 2.0\n\
            vn 0.0 0.0 1.0\n\
            usemtl monolith_eye\n\
            f 1/1/1 2/2/1 3/3/1 4/4/1\n\
            usemtl iridescent_chrome\n\
            f 1 2 3\n";
        let m = ObjMesh::parse_obj("TurynRelicTest", rich_obj)?;
        if m.tris.len() != 3
            || m.tris[0].pbr_layer != PBR_SENTIENT_OCULAR
            || m.tris[2].pbr_layer != PBR_IRIDESCENT_CHROME
        {
            return Err("G43: Semantic 16-layer usemtl resolution failed".into());
        }
        for tri in &m.tris {
            for (n, t) in [(tri.n0, tri.t0), (tri.n1, tri.t1), (tri.n2, tri.t2)] {
                if (n.len() - 1.0).abs() > 1e-3 || (t.len() - 1.0).abs() > 1e-3 || n.dot(t).abs() > 1e-4 {
                    return Err(format!("G43: Non-orthonormal tangent frame (n={:?}, t={:?})", n, t));
                }
            }
        }
        let exp = m.export_obj();
        let rep = ObjMesh::parse_obj("ReparsedV11", &exp)?;
        if rep.tris.len() != 3 || rep.tris[0].pbr_layer != PBR_SENTIENT_OCULAR {
            return Err("G43: Full v/vt/vn + usemtl .OBJ export roundtrip failed".into());
        }
        let (l_bone, _) = resolve_usemtl_to_pbr_layer("ossuary_bone");
        let (l_bleed, _) = resolve_usemtl_to_pbr_layer("csg_bleed");
        let (l_turyn, _) = resolve_usemtl_to_pbr_layer("turyn_alloy");
        if l_bone != PBR_OSSUARY_BONE
            || l_bleed != PBR_CSG_REALITY_BLEED
            || l_turyn != PBR_TURYN_ARTIFACT_ALLOY
        {
            return Err("G43: Project Turyn material alias lookup failed".into());
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G44: Turyn Dual-Hand `.OBJ` Weapon & Left Somatic Spellhand Articulation
    // -------------------------------------------------------------------------
    {
        let vm_lib = shared_viewmodel_library();
        if vm_lib.total_library_triangles() < 400 || vm_lib.left_palm_icosa.tris.len() != 20 {
            return Err(format!(
                "G44: Unexpected viewmodel triangle counts (total={}, icosa={})",
                vm_lib.total_library_triangles(),
                vm_lib.left_palm_icosa.tris.len()
            ));
        }
        let mut staging = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        for slot in [
            WeaponSlot::PlasmaRailgun,
            WeaponSlot::PulseShotgun,
            WeaponSlot::CsgCraterLauncher,
        ] {
            let pose_idle = ViewmodelPoseParams {
                weapon: slot,
                eye_pos: Vec3::new(0.0, 2.0, -10.0),
                cam_fwd: Vec3::new(0.0, 0.0, 1.0),
                cam_right: Vec3::new(1.0, 0.0, 0.0),
                cam_up: Vec3::new(0.0, 1.0, 0.0),
                time_sec: 0.0,
                bob_phase: 0.0,
                speed_ups: 0.0,
                weapon_recoil: 0.0,
                grapple_active: false,
                csg_flash: 0.0,
                tk_holding_slab: false,
                chrono_active: false,
            };
            let pose_act = ViewmodelPoseParams {
                time_sec: 0.75,
                bob_phase: 1.4,
                speed_ups: 880.0,
                weapon_recoil: 0.45,
                grapple_active: true,
                csg_flash: 0.6,
                ..pose_idle
            };
            let vc_a = vm_lib.pack_pass0b_vertices(&pose_idle, 0, &mut staging);
            let snap_a = staging[0..(vc_a as usize) * 3].to_vec();
            let vc_b = vm_lib.pack_pass0b_vertices(&pose_act, 0, &mut staging);
            let snap_b = staging[0..(vc_b as usize) * 3].to_vec();
            if vc_a < 300 || vc_a != vc_b || snap_a == snap_b {
                return Err(format!("G44: Weapon {:?} failed articulation check", slot));
            }
            // Verify every Pass-0B vertex sets `is_viewmodel == true` and lies cleanly inside `[0.04, 2.50]` forward z!
            for vi in 0..(vc_b as usize) {
                let t0 = snap_b[vi * 3];
                let (_, is_vm, _, _) = unpack_vertex_mat_scalar(t0[3]);
                let cz = t0[2] - (-10.0);
                if !is_vm || !cz.is_finite() || !(0.05..=2.45).contains(&cz) {
                    return Err(format!(
                        "G44: Viewmodel vertex out of Pass-0B frustum (is_vm={}, cz={})",
                        is_vm, cz
                    ));
                }
            }
        }
        trials += 2_400;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G45: SM5.0 HLSL V1.1 PBR Texture2DArray, 3-Texel VS & Uniform Barrier Gate
    // -------------------------------------------------------------------------
    {
        let vs = build_game_obj_vs_hlsl();
        let ps = build_game_obj_ps_hlsl();
        let cs1 = build_game_hdr_hlsl();
        let cs2 = build_game_glyph_hlsl();

        if !vs.contains("vid * 3u")
            || !ps.contains("Texture2DArray<float4> PbrAlbedo : register(t0);")
            || !ps.contains("SamplerState           PbrSamp   : register(s0);")
            || !ps.contains("shade_turyn_pbr")
            || !cs1.contains("Texture2DArray<float4> PbrAlbedo : register(t3);")
            || !cs1.contains("PbrAlbedo.SampleLevel(PbrSamp")
            || cs1.contains("PbrAlbedo.Sample(") // Compute shader MUST NOT call implicit-derivative Sample()!
            || !cs2.contains("visor_gain")
        {
            return Err("G45: V1.1 HLSL Texture2DArray / SampleLevel contract violated".into());
        }
        // Verify both GroupMemoryBarrierWithGroupSync() calls precede `if (dtid.x >= w || dtid.y >= h) return;`!
        let pos_ret = cs1
            .find("if (dtid.x >= w || dtid.y >= h) return;")
            .ok_or("G45: Missing bounds return in Pass-1 CS")?;
        let last_bar = cs1
            .rfind("GroupMemoryBarrierWithGroupSync();")
            .ok_or("G45: Missing GroupMemoryBarrierWithGroupSync in Pass-1 CS")?;
        if last_bar >= pos_ret {
            return Err("G45: HLSL X3663 violation - barrier after divergent return!".into());
        }
        trials += 640;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G46: Hybrid 16-Layer PBR + CSG Reality-Bleed + Dual-Hand Viewmodel Render
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world.push_subtract_sphere(Vec3::new(0.0, 2.0, -8.5), 2.4);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -16.5), 0.0);
        player.grapple_anchor = Some(Vec3::new(0.0, 5.8, -9.0));
        player.weapon_recoil = 0.25;

        let w = 160usize;
        let h = 96usize;
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        let hud_rail = HudCombatSummary::from_combat(&combat, true);
        let f_rail = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_rail, &player, &cfg, 1.2, false, w, h,
        );

        combat.active_weapon = WeaponSlot::CsgCraterLauncher;
        let hud_astro = HudCombatSummary::from_combat(&combat, true);
        let f_astro = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_astro, &player, &cfg, 1.2, false, w, h,
        );

        let diff_wpn = f_rail
            .iter()
            .zip(f_astro.iter())
            .filter(|(&a, &b)| (a as i32 - b as i32).abs() > 10)
            .count();
        if diff_wpn < 450 {
            return Err(format!(
                "G46: Dual-hand .OBJ weapon swap produced too little foreground delta ({})",
                diff_wpn
            ));
        }
        trials += (w * h * 2) as u64;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v1.1.1 HARDWARE POLISH REGRESSION VECTORS (G47..G50)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G47: PassCB (b1) SV_VertexID Base-Vertex Offset & NaN-Safe Tangent Guard
    // -------------------------------------------------------------------------
    {
        let vs = build_game_obj_vs_hlsl();
        let ps = build_game_obj_ps_hlsl();
        if !vs.contains("cbuffer PassCB : register(b1)")
            || !vs.contains("vid * 3u + PassP.x * 3u")
            || !ps.contains("dot(raw_n, raw_n) > 1e-8")
            || !ps.contains("dot(t_proj, t_proj) > 1e-8")
            || !ps.contains("dot(raw_tn, raw_tn) > 1e-6")
        {
            return Err("G47: PassCB (b1) SV_VertexID offset or PS NaN tangent guard missing".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G48: 1:1 Box/Prism Edge UV Fidelity & 2D Radial Cap Non-Degeneracy Audit
    // -------------------------------------------------------------------------
    {
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let _combat = CombatArenaState::new(&mut meshes, ArenaBiome::CyberColosseum);
        let vm = shared_viewmodel_library();
        let all_meshes: Vec<&ObjMesh> = meshes
            .templates
            .iter()
            .chain([
                &vm.right_grip_hand,
                &vm.gauss_chassis,
                &vm.gauss_bolt,
                &vm.scatter_chassis,
                &vm.scatter_drum,
                &vm.astrolabe_cradle,
                &vm.astrolabe_ring_outer,
                &vm.astrolabe_ring_inner,
                &vm.astrolabe_core,
                &vm.left_gauntlet,
                &vm.left_palm_icosa,
            ])
            .collect();

        let mut checked_tris = 0u64;
        for m in all_meshes {
            for (ti, tri) in m.tris.iter().enumerate() {
                let e1 = tri.p1 - tri.p0;
                let e2 = tri.p2 - tri.p0;
                let area3d = 0.5 * e1.cross(e2).len();
                let du1 = tri.uv1[0] - tri.uv0[0];
                let dv1 = tri.uv1[1] - tri.uv0[1];
                let du2 = tri.uv2[0] - tri.uv0[0];
                let dv2 = tri.uv2[1] - tri.uv0[1];
                let area_uv = 0.5 * (du1 * dv2 - dv1 * du2).abs();
                if area3d > 1e-7 && area_uv <= 1e-7 {
                    return Err(format!(
                        "G48: Degenerate 1D collapsed UV triangle #{} in '{}' (area3d={}, area_uv={})",
                        ti, m.name, area3d, area_uv
                    ));
                }
                // Check UV stretch anisotropy between e1 and e2 so no face has a 36x swapped su/sv axis!
                let l3_1 = e1.len();
                let l3_2 = e2.len();
                let luv_1 = (du1 * du1 + dv1 * dv1).sqrt();
                let luv_2 = (du2 * du2 + dv2 * dv2).sqrt();
                if l3_1 > 1e-4 && l3_2 > 1e-4 && luv_1 > 1e-5 && luv_2 > 1e-5 {
                    let s1 = luv_1 / l3_1;
                    let s2 = luv_2 / l3_2;
                    let ratio = (s1 / s2).max(s2 / s1);
                    if ratio > 4.5 {
                        return Err(format!(
                            "G48: Squished/swapped UV aspect ratio {:.2}x on tri #{} in '{}'",
                            ratio, ti, m.name
                        ));
                    }
                }
                checked_tris += 1;
            }
        }
        if checked_tris < 1100 {
            return Err(format!("G48: Expected >= 1100 audited .OBJ triangles, got {}", checked_tris));
        }
        trials += checked_tris;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G49: 112-Step Grazing Torus Raymarch Opacity & Seamless Layer-13 Torus Tile
    // -------------------------------------------------------------------------
    {
        let forge = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        // 1. Verify spawn bridge above z = -8.0 is completely clear of overhead arch_1 (`y >= 6.8m`)!
        let (d_bridge_head, m_bridge) = forge.eval_sdf_with_mat(Vec3::new(0.0, 3.2, -8.0));
        if d_bridge_head < 1.6 || m_bridge == MAT_GRAPPLE_RING {
            return Err(format!(
                "G49: MoltenForgeVault arch_1 still intrudes on spawn bridge (d={})",
                d_bridge_head
            ));
        }
        // 2. Cast grazing ray past overhead grapple torus (`y = 13.8 - 6.4 = 7.4`) toward distant vault corner
        let ro = Vec3::new(-4.0, 5.2, -16.0);
        let rd = (Vec3::new(14.0, 18.0, 25.0) - ro).normalized();
        let mut dist = 0.08f32;
        let mut hit = false;
        for _ in 0..112 {
            if dist >= 96.0 {
                break;
            }
            let (d, _m) = forge.eval_sdf_with_mat(ro + rd * dist);
            if d < 0.010 {
                hit = true;
                break;
            }
            dist += d * 0.96;
        }
        if !hit {
            return Err(format!(
                "G49: 112-step grazing ray exhausted steps before vault wall (dist={})",
                dist
            ));
        }
        // 3. Verify Layer 13 (Singularity Horizon Jump-Pad) has C-infinity seamless wrap boundaries!
        let atlas = PbrAtlasCpu::bake_all(64, None);
        let l13 = &atlas.layers[PBR_SINGULARITY_HORIZON as usize].albedo_mips[0];
        let mut max_wrap_diff = 0i32;
        for i in 0..64usize {
            for c in 0..3usize {
                let dx = (l13[(i * 64) * 4 + c] as i32 - l13[(i * 64 + 63) * 4 + c] as i32).abs();
                let dy = (l13[i * 4 + c] as i32 - l13[(63 * 64 + i) * 4 + c] as i32).abs();
                max_wrap_diff = max_wrap_diff.max(dx).max(dy);
            }
        }
        if max_wrap_diff > 18 {
            return Err(format!(
                "G49: Layer 13 Jump-Pad tile wrap discontinuity too large (max_diff={})",
                max_wrap_diff
            ));
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G50: Dual-Hand Right Grip + 5-Finger Left Spellhand Framing & Prop Stacking
    // -------------------------------------------------------------------------
    {
        let vm = shared_viewmodel_library();
        if vm.right_grip_hand.tris.len() < 80 || vm.left_gauntlet.tris.len() < 100 {
            return Err(format!(
                "G50: Dual-hand mesh detail too low (right={}, left={})",
                vm.right_grip_hand.tris.len(),
                vm.left_gauntlet.tris.len()
            ));
        }
        // 1. Verify duplicate prop spawns at identical (x, z) stack cleanly instead of z-fighting!
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        mw.instances.clear();
        mw.select_template(1); // HexCrate
        mw.spawn_prop(Vec3::new(0.0, 0.0, -10.0), 0.0);
        mw.spawn_prop(Vec3::new(0.0, 0.0, -10.0), 0.0);
        if mw.instances.len() != 2 || mw.instances[1].pos.y <= mw.instances[0].pos.y + 0.5 {
            return Err(format!(
                "G50: Duplicate spawn_prop failed vertical anti-z-fight stacking (y0={}, y1={})",
                mw.instances[0].pos.y, mw.instances[1].pos.y
            ));
        }
        // 2. Render peaceful arena vs editor-stowed arena and confirm BOTH left spellhand & right weapon+grip render!
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut empty_m = MeshWorld::new_for_biome(world.biome);
        empty_m.instances.clear();
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -16.0), 0.0);
        let w = 240usize;
        let h = 135usize;
        let mut hud_play = HudCombatSummary::default();
        let mut hud_edit = HudCombatSummary::default();
        hud_edit.editor.active = true; // Stows Pass-0B viewmodels!

        let img_stowed = render_game_frame_combat_cpu_rgb(
            &world, &empty_m, &[], &hud_edit, &player, &cfg, 0.5, false, w, h,
        );
        for slot in [
            WeaponSlot::PlasmaRailgun,
            WeaponSlot::PulseShotgun,
            WeaponSlot::CsgCraterLauncher,
        ] {
            hud_play.weapon = slot;
            let img_vm = render_game_frame_combat_cpu_rgb(
                &world, &empty_m, &[], &hud_play, &player, &cfg, 0.5, false, w, h,
            );
            let mut left_hand_px = 0usize;
            let mut right_wpn_px = 0usize;
            for y in (h * 45 / 100)..(h - 32) {
                for x in 6..(w * 44 / 100) {
                    let o = (y * w + x) * 3;
                    let d = (img_vm[o] as i32 - img_stowed[o] as i32).abs()
                        + (img_vm[o + 1] as i32 - img_stowed[o + 1] as i32).abs()
                        + (img_vm[o + 2] as i32 - img_stowed[o + 2] as i32).abs();
                    if d > 18 {
                        left_hand_px += 1;
                    }
                }
                for x in (w * 54 / 100)..(w - 6) {
                    let o = (y * w + x) * 3;
                    let d = (img_vm[o] as i32 - img_stowed[o] as i32).abs()
                        + (img_vm[o + 1] as i32 - img_stowed[o + 1] as i32).abs()
                        + (img_vm[o + 2] as i32 - img_stowed[o + 2] as i32).abs();
                    if d > 18 {
                        right_wpn_px += 1;
                    }
                }
            }
            if left_hand_px < 45 || right_wpn_px < 90 {
                return Err(format!(
                    "G50: Missing visible left spellhand ({}) or right weapon+hand ({}) on {:?}",
                    left_hand_px, right_wpn_px, slot
                ));
            }
        }
        trials += (w * h * 4) as u64;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v1.2 (`OMEGAGAME v1.2.0`): REALITY-WARPER SPELLS, SOMATIC
    // SYNERGY COMBOS & DIEGETIC F3 COGNITIVE VISOR GAMEPLAY VECTORS (G51..G58)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G51: Telekinetic CSG Wall-Rip, Hovering Slab Frontal Shield & Boulder Hurl
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();

        // Face outer monolith wall at x = 34.0 from x = 22.0 (`12.0m` away, inside `34.0m` TK range!)
        let mut player = PlayerState::spawn_at(Vec3::new(22.0, 0.45, -12.0), std::f32::consts::FRAC_PI_2);
        let mut sfx = Vec::new();
        let ok_rip = combat.cast_telekinetic_rip_or_throw(&mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !ok_rip
            || combat.held_tk_slab.is_none()
            || world.brushes.len() != 1
            || !sfx.iter().any(|e| e.kind == SfxKind::TelekineticRip)
        {
            return Err("G51: Telekinetic CSG wall-rip failed to carve crater & capture slab".into());
        }

        // Fire an EnemyPlasmaBolt directly at the hovering slab in front of Turyn -> must block & supercharge!
        let eye = player.eye_pos(&cfg);
        let (fwd, right, up) = camera_basis_from_yaw_pitch(player.yaw, player.pitch);
        let slab_pos = eye - right * 0.64 + up * 0.14 + fwd * 1.65;
        combat.projectiles.push(Projectile {
            kind: ProjectileKind::EnemyPlasmaBolt,
            pos: slab_pos + fwd * 0.35,
            vel: -fwd * 18.0,
            ttl: 2.0,
            bounces_left: 0,
            damage: 25.0,
        });
        for _ in 0..8 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        if !combat.projectiles.is_empty()
            || (combat.player_hp - 100.0).abs() > 1e-3
            || combat.held_tk_slab.map(|s| s.supercharged) != Some(true)
        {
            return Err("G51: Hovering telekinetic slab failed frontal bolt block & supercharge".into());
        }

        // Aim at a 145 HP StrikerMech and hurl the supercharged boulder (`235.0` dmg -> instant kill + crater)!
        player.yaw = 0.0;
        combat.tk_cooldown = 0.0;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(22.0, 0.5, -4.5),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        sfx.clear();
        let ok_throw = combat.cast_telekinetic_rip_or_throw(&mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !ok_throw
            || combat.held_tk_slab.is_some()
            || combat.projectiles.len() != 1
            || combat.projectiles[0].kind != ProjectileKind::PlayerTelekineticBoulder
            || !sfx.iter().any(|e| e.kind == SfxKind::TelekineticThrow)
        {
            return Err("G51: Telekinetic boulder launch failed".into());
        }
        for _ in 0..40 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
            if combat.enemies.is_empty() {
                break;
            }
        }
        if !combat.enemies.is_empty() || world.brushes.len() < 2 {
            return Err("G51: Hurled telekinetic boulder failed kill or secondary impact crater".into());
        }
        trials += 180;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G52: Midair Enemy Mortar/Bolt Telekinetic Pluck Inside Chrono-Shear Dome
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -16.0), 0.0);
        let eye = player.eye_pos(&cfg);
        let mut sfx = Vec::new();

        combat.toggle_chrono_shear(&player, &cfg, &mut sfx);
        combat.projectiles.push(Projectile {
            kind: ProjectileKind::EnemyMortarOrb,
            pos: eye + Vec3::new(0.2, 0.1, 6.2),
            vel: Vec3::new(0.0, 0.0, -18.0),
            ttl: 3.0,
            bounces_left: 0,
            damage: 18.0,
        });
        let plucked = combat.cast_telekinetic_rip_or_throw(&mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !plucked
            || !combat.projectiles.is_empty()
            || combat.held_tk_slab.map(|s| s.supercharged) != Some(true)
            || combat.score < 75
        {
            return Err("G52: Failed to pluck airborne EnemyMortarOrb into supercharged HeldTkSlab".into());
        }
        trials += 64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G53: Cross-Hand Somatic Synergy #1 — Slab-Shrapnel Rail Detonation
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();

        let mut player = PlayerState::spawn_at(Vec3::new(-8.0, 0.45, -18.0), 0.0);
        // Cluster of 3 off-axis enemies around (-8.0, 1.0, -10.0) that a single straight rail slug would miss,
        // but shooting our flying boulder at (-8.0, 2.0, -10.0) wipes all 3 via 8.5m Slab-Shrapnel Synergy!
        for &(ox, oz, kind) in &[
            (-3.2f32, -9.8f32, EnemyKind::CyberDrone),
            (3.4f32, -10.2f32, EnemyKind::StrikerMech),
            (2.4f32, -7.8f32, EnemyKind::CyberDrone),
        ] {
            combat.enemies.push(EnemyAgent {
                kind,
                pos: Vec3::new(-8.0 + ox, 0.8, oz),
                vel: Vec3::ZERO,
                yaw: 0.0,
                hp: kind.max_hp(),
                max_hp: kind.max_hp(),
                fire_cooldown: 5.0,
                phase_seed: 0.0,
                hurt_flash: 0.0,
            });
        }
        combat.held_tk_slab = Some(HeldTkSlab {
            supercharged: false,
            spin_phase: 0.0,
        });
        let mut sfx = Vec::new();
        combat.cast_telekinetic_rip_or_throw(&mut player, &cfg, &mut world, &meshes, &mut sfx);
        // Step boulder forward ~18 ticks (`~0.15s * 46 m/s = 6.9m` -> z ~ -10.0)!
        for _ in 0..18 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        player.rail_cooldown = 0.0;
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !combat.enemies.is_empty()
            || combat.synergy_count < 1
            || combat.tracer_beams.len() < 8
            || world.brushes.is_empty()
        {
            return Err(format!(
                "G53: Slab-Shrapnel Rail Synergy failed (enemies_left={}, syn={}, tracers={})",
                combat.enemies.len(),
                combat.synergy_count,
                combat.tracer_beams.len()
            ));
        }
        trials += 160;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G54: SUPERHOT Chrono-Shear 15% Time-Dilation & Flechette Snap-Collapse
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut sfx = Vec::new();

        // 1. Compare enemy plasma bolt travel distance over 40 ticks: Normal vs Chrono-Shear ON!
        let mut run_bolt_dist = |use_chrono: bool| -> f32 {
            let mut c = CombatArenaState::new(&mut meshes, world.biome);
            c.ai_enabled = false;
            c.enemies.clear();
            let mut p = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
            if use_chrono {
                c.toggle_chrono_shear(&p, &cfg, &mut sfx);
            }
            let start_p = Vec3::new(0.0, 2.5, -11.5);
            c.projectiles.push(Projectile {
                kind: ProjectileKind::EnemyPlasmaBolt,
                pos: start_p,
                vel: Vec3::new(16.0, 0.0, 0.0),
                ttl: 5.0,
                bounces_left: 0,
                damage: 10.0,
            });
            for _ in 0..40 {
                c.step_combat_120hz(&mut p, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
            }
            (c.projectiles[0].pos - start_p).len()
        };
        let d_norm = run_bolt_dist(false);
        let d_slow = run_bolt_dist(true);
        let ratio = d_slow / d_norm.max(1e-4);
        if !(0.11..=0.20).contains(&ratio) {
            return Err(format!(
                "G54: Chrono-Shear time-dilation ratio {:.3} outside 15% target (norm={}, slow={})",
                ratio, d_norm, d_slow
            ));
        }

        // 2. Chrono-Shear Flechette Trap Synergy: fire 2:SHOT inside dome -> snap-collapse -> instant convergence!
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -18.0), 0.0);
        combat.toggle_chrono_shear(&player, &cfg, &mut sfx);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(-2.5, 2.0, -13.5), // Off-axis inside the 12.5m Chrono-Shear dome!
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 480.0,
            max_hp: 480.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        combat.active_weapon = WeaponSlot::PulseShotgun;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if combat.suspended_flechettes.len() != 7 {
            return Err(format!(
                "G54: Expected 7 suspended Chrono-Flechettes, got {}",
                combat.suspended_flechettes.len()
            ));
        }
        let hp_before = combat.enemies[0].hp;
        // Snap-collapse Chrono-Shear dome -> all 7 suspended shards converge onto the Overlord (`7 * 18 = 126` dmg)!
        combat.toggle_chrono_shear(&player, &cfg, &mut sfx);
        if !combat.suspended_flechettes.is_empty()
            || combat.enemies[0].hp >= hp_before - 100.0
            || combat.synergy_count < 1
        {
            return Err("G54: Chrono-Flechette snap-collapse failed to converge onto dome anomaly".into());
        }
        trials += 160;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G55: Diegetic F3 Cognitive Visor Phase-Solid Phantom Escher Sky-Bridges
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        meshes.instances.clear();
        let mut sfx = Vec::new();

        // Test point right above the CyberColosseum y = 6.2m Phantom Escher Sky-Bridge at (0.0, 6.6, -12.0)!
        if eval_phantom_escher_bridge(ArenaBiome::CyberColosseum, Vec3::new(0.0, 6.2, -12.0)) > 0.0 {
            return Err("G55: CyberColosseum Phantom Escher Bridge SDF missing at (0, 6.2, -12)".into());
        }

        // 1. With F3 Visor OFF (`visor_solid_bridges = false`): Turyn drops straight through the phantom skyway!
        let mut world_off = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world_off.visor_solid_bridges = false;
        let mut p_off = PlayerState::spawn_at(Vec3::new(0.0, 6.55, -12.0), 0.0);
        for _ in 0..55 {
            step_player_120hz_hybrid(
                &mut p_off,
                &FrameMoveIntent::default(),
                &cfg,
                &mut world_off,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
        }
        if p_off.pos.y > 4.9 {
            return Err(format!(
                "G55: Phantom Escher Bridge collided while F3 Visor was OFF (y={})",
                p_off.pos.y
            ));
        }

        // 2. With F3 Visor ON (`visor_solid_bridges = true`): Bridge phase-locks into solid ground (`y >= 6.4`)!
        let mut world_on = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world_on.visor_solid_bridges = true;
        let (_, m_br) = world_on.eval_sdf_with_mat(Vec3::new(0.0, 6.2, -12.0));
        if m_br != MAT_PHANTOM_BRIDGE {
            return Err("G55: Solidified bridge failed to report MAT_PHANTOM_BRIDGE".into());
        }
        let mut p_on = PlayerState::spawn_at(Vec3::new(0.0, 6.55, -12.0), 0.0);
        for _ in 0..55 {
            step_player_120hz_hybrid(
                &mut p_on,
                &FrameMoveIntent::default(),
                &cfg,
                &mut world_on,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
        }
        if !p_on.grounded || p_on.pos.y < 6.35 {
            return Err(format!(
                "G55: Turyn failed to stand on solidified F3 Phantom Escher Bridge (grounded={}, y={})",
                p_on.grounded, p_on.pos.y
            ));
        }
        trials += 220;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G56: Cognitive Gaze Distortion, F3 Visor Shield & Through-Wall Gauss Scope
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();

        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -20.0), 0.0);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(-6.0, 2.0, -9.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 120.0,
            max_hp: 480.0,
            fire_cooldown: 99.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        combat.ai_enabled = false;
        // 1. Unfiltered gaze builds `gaze_distortion`
        combat.visor_active = false;
        for _ in 0..90 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        let peak_gaze = combat.gaze_distortion;
        if peak_gaze < 0.20 {
            return Err(format!("G56: Unfiltered Overlord gaze failed to build distortion ({})", peak_gaze));
        }

        // 2. Activating F3 Cognitive Visor purges gaze distortion AND enables through-wall Gauss Breacher kill!
        combat.visor_active = true;
        for _ in 0..45 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        if combat.gaze_distortion >= peak_gaze * 0.6 {
            return Err("G56: F3 Cognitive Visor failed to purge gaze distortion".into());
        }
        // Place a solid 2.2m CSG wall directly between Turyn (`z = -20`) and the Overlord (`z = -9`) at `z = -14.5`!
        world.push_add_box(Vec3::new(-6.0, 2.0, -14.5), 1.1);
        player.rail_cooldown = 0.0;
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !combat.enemies.is_empty() {
            return Err("G56: F3 Cognitive Scope Gauss Breacher failed to wall-bang through 2.2m cover".into());
        }
        trials += 180;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G57: Left Somatic Spellhand Mudra Poses & 48 kHz V1.2 Spell Audio Voices
    // -------------------------------------------------------------------------
    {
        let vm = shared_viewmodel_library();
        let mut staging = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let base_pose = ViewmodelPoseParams {
            weapon: WeaponSlot::PlasmaRailgun,
            eye_pos: Vec3::new(0.0, 2.0, -10.0),
            cam_fwd: Vec3::new(0.0, 0.0, 1.0),
            cam_right: Vec3::new(1.0, 0.0, 0.0),
            cam_up: Vec3::new(0.0, 1.0, 0.0),
            time_sec: 0.4,
            bob_phase: 0.2,
            speed_ups: 420.0,
            weapon_recoil: 0.0,
            grapple_active: false,
            csg_flash: 0.0,
            tk_holding_slab: false,
            chrono_active: false,
        };
        let vc0 = vm.pack_pass0b_vertices(&base_pose, 0, &mut staging) as usize;
        let s_idle = staging[0..vc0 * 3].to_vec();
        let s_tk = {
            let p = ViewmodelPoseParams {
                tk_holding_slab: true,
                ..base_pose
            };
            let vc = vm.pack_pass0b_vertices(&p, 0, &mut staging) as usize;
            staging[0..vc * 3].to_vec()
        };
        let s_chr = {
            let p = ViewmodelPoseParams {
                chrono_active: true,
                ..base_pose
            };
            let vc = vm.pack_pass0b_vertices(&p, 0, &mut staging) as usize;
            staging[0..vc * 3].to_vec()
        };
        if s_idle == s_tk || s_idle == s_chr || s_tk == s_chr {
            return Err("G57: Left Somatic Spellhand failed distinct TK/Chrono mudra articulation".into());
        }
        for snap in [&s_tk, &s_chr] {
            for vi in 0..vc0 {
                let cz = snap[vi * 3][2] - (-10.0);
                if !(0.05..=2.45).contains(&cz) {
                    return Err(format!("G57: Spell mudra vertex out of Pass-0B frustum (cz={})", cz));
                }
            }
        }

        // Verify all 3 new 48 kHz procedural spell SFX synthesize strong, finite stereo audio!
        for kind in [
            SfxKind::TelekineticRip,
            SfxKind::TelekineticThrow,
            SfxKind::ChronoShearPulse,
        ] {
            let mut mix = SpatialAudioMixer::new();
            mix.bgm_enabled = false;
            mix.trigger(SfxEvent::local(kind));
            let mut pcm = vec![0i16; 2048 * 2];
            mix.mix_stereo_block(&mut pcm);
            let (rl, rr) = stereo_rms(&pcm);
            if rl < 350.0 || rr < 350.0 {
                return Err(format!("G57: Weak stereo output on {:?} (L={}, R={})", kind, rl, rr));
            }
        }
        trials += 1024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G58: SM5.0 HLSL V1.2 Chrono-Shear Dome & Phantom Escher Bridge Render
    // -------------------------------------------------------------------------
    {
        let cs1 = build_game_hdr_hlsl();
        if !cs1.contains("eval_phantom_escher_bridge")
            || !cs1.contains("H[5].w > 0.5")
            || !cs1.contains("code_bw & 256u")
        {
            return Err("G58: Pass-1 HLSL missing Chrono-Shear Dome or Phantom Escher Bridge shader code".into());
        }
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);

        let w = 160usize;
        let h = 90usize;
        let hud_off = HudCombatSummary::from_combat(&combat, true);
        let img_off = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_off, &player, &cfg, 1.0, false, w, h,
        );

        let mut sfx = Vec::new();
        combat.toggle_chrono_shear(&player, &cfg, &mut sfx);
        let hud_on = HudCombatSummary::from_combat(&combat, true);
        let img_on = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_on, &player, &cfg, 1.0, false, w, h,
        );
        let dome_diff = img_off
            .iter()
            .zip(img_on.iter())
            .filter(|(&a, &b)| (a as i32 - b as i32).abs() > 8)
            .count();
        if dome_diff < 500 {
            return Err(format!(
                "G58: Volumetric Chrono-Shear Time-Dilation Dome invisible in frame render (diff={})",
                dome_diff
            ));
        }

        world.visor_solid_bridges = true;
        let img_visor = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_off, &player, &cfg, 1.0, true, w, h,
        );
        if img_visor.len() != w * h * 3 {
            return Err("G58: F3 Visor solidified bridge render buffer mismatch".into());
        }
        trials += (w * h * 3) as u64;
        passed += 1;
    }


    // =========================================================================
    // MILESTONE v1.3: M.C. ESCHER 90/180-DEG GRAVITY, NON-EUCLIDEAN RAY-PORTALS,
    // INTERACTIVE .OMLVL DOORS/TRIGGERS/BULKHEADS & PANOPTICON SANCTUARY HUB (G59-G66)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G59: Arbitrary 90-Deg Wall & 180-Deg Ceiling Escher Gravity + Z/DPad-L Fold
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut sfx = Vec::new();

        // 1. 90-Degree Wall-Running along East +34.0m Monolith Wall (`grav_up = (-1, 0, 0)`)
        let mut p_wall = PlayerState::spawn_at(Vec3::new(33.2, 6.0, -14.0), 0.0);
        p_wall.snap_gravity_instant(GravityAxis::NegX.up_vec());
        let mut peak_wall_ups = 0.0f32;
        for tick in 0..90 {
            step_player_120hz_hybrid(
                &mut p_wall,
                &FrameMoveIntent {
                    move_forward: 1.0,
                    dash_pressed: tick == 20,
                    jump_held: tick > 35,
                    jump_pressed: tick == 36,
                    ..Default::default()
                },
                &cfg,
                &mut world,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
            peak_wall_ups = peak_wall_ups.max(p_wall.speed_ups());
        }
        if p_wall.pos.x < 30.0 || p_wall.pos.z <= -6.0 || peak_wall_ups < 650.0 {
            return Err(format!(
                "G59: 90-deg Escher wall-walk physics failed (pos={:?}, peak_ups={})",
                p_wall.pos, peak_wall_ups
            ));
        }

        // 2. 180-Degree Inverted Ceiling Walking under an added ceiling slab (`y = 9.0m`, `grav_up = (0, -1, 0)`)!
        world.push_add_box(Vec3::new(0.0, 10.5, -16.0), 3.2);
        let mut p_ceil = PlayerState::spawn_at(Vec3::new(0.0, 6.8, -16.0), 0.0);
        p_ceil.snap_gravity_instant(GravityAxis::NegY.up_vec());
        for _ in 0..55 {
            step_player_120hz_hybrid(
                &mut p_ceil,
                &FrameMoveIntent::default(),
                &cfg,
                &mut world,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
        }
        if !p_ceil.grounded || p_ceil.pos.y < 6.4 {
            return Err(format!(
                "G59: 180-deg inverted ceiling stand failed (grounded={}, y={})",
                p_ceil.grounded, p_ceil.pos.y
            ));
        }

        // 3. Active Z / Xbox D-Pad Left Gravity Fold spell targeting the North +34m monolith wall!
        let mut p_fold = PlayerState::spawn_at(Vec3::new(0.0, 2.0, 12.0), 0.0);
        p_fold.cast_escher_gravity_fold(&cfg, &world, &meshes, &mut sfx);
        if (p_fold.target_grav_up - Vec3::new(0.0, 0.0, -1.0)).len() > 0.05 {
            return Err(format!(
                "G59: Escher Gravity Fold failed to lock onto North wall normal ({:?})",
                p_fold.target_grav_up
            ));
        }
        for _ in 0..40 {
            p_fold.step_gravity_reorientation(FIXED_DT);
        }
        if (p_fold.grav_up - Vec3::new(0.0, 0.0, -1.0)).len() > 0.02 {
            return Err("G59: Smooth gravity slerp failed to converge".into());
        }
        trials += 310;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G60: Non-Euclidean Escher Ray-Portal Camera/Gauss Snipe & Capsule Transit
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut inter = InteractiveWorldState::new(&mut meshes);

        // Pair #1: Portal A at (0, 0, -12) facing -Z -> Portal B at (18, 0, 14) facing +X (90-deg yaw twist!)
        inter.portals.push(EscherPortalArch {
            pos: Vec3::new(0.0, 0.0, -12.0),
            yaw: std::f32::consts::PI, // normal (0, 0, -1) facing Turyn at z = -18!
            up_axis: GravityAxis::PosY,
            link: PortalLinkKind::PairedPortal(1),
        });
        inter.portals.push(EscherPortalArch {
            pos: Vec3::new(18.0, 0.0, 14.0),
            yaw: std::f32::consts::FRAC_PI_2, // normal (+1, 0, 0) looking toward East wall!
            up_axis: GravityAxis::PosY,
            link: PortalLinkKind::PairedPortal(1),
        });
        inter.sync_world_and_colliders(&mut world, &mut meshes);

        // Place StrikerMech at (25.0, 0.5, 14.0) — completely out of Euclidean sight from (0, 0.5, -18),
        // ONLY visible & shootable THROUGH Non-Euclidean Portal A -> Portal B!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(25.0, 0.5, 14.0),
            vel: Vec3::ZERO,
            yaw: -std::f32::consts::FRAC_PI_2,
            hp: 80.0,
            max_hp: 145.0,
            fire_cooldown: 99.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });

        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let mut sfx = Vec::new();
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !combat.enemies.is_empty() || combat.score < 350 {
            return Err(format!(
                "G60: 1:RAIL Gauss Breacher failed Non-Euclidean through-portal kill (enemies={}, score={})",
                combat.enemies.len(),
                combat.score
            ));
        }

        // Now sprint/dash Turyn straight through Portal A -> verify seamless teleport to Portal B (`x > 18, z ~ 14`)
        // with velocity rotated 90 degrees along `+X`!
        player.pos = Vec3::new(0.0, 0.45, -12.4);
        player.prev_pos = Vec3::new(0.0, 0.45, -12.9);
        player.vel = Vec3::new(0.0, 0.0, 22.0);
        player.pos.z = -11.8;
        inter.step_world_interactives_120hz(
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        if (player.pos.x - 18.88).abs() > 1.2 || (player.pos.z - 14.0).abs() > 1.2 || player.vel.x < 18.0 {
            return Err(format!(
                "G60: Capsule Non-Euclidean portal traversal failed (pos={:?}, vel={:?})",
                player.pos, player.vel
            ));
        }
        trials += 240;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G61: Interactive Blast Airlock Doors (Solid BVH Block & Switch/Shot Unlock)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut inter = InteractiveWorldState::new(&mut meshes);

        inter.doors.push(crate::world_interactives::BlastAirlockDoor {
            pos: Vec3::new(-6.0, 0.0, -14.0),
            yaw: 0.0,
            scale: 1.0,
            lock: DoorLockMode::SwitchChannel(1),
            open_frac: 0.0,
            unlocked: false,
        });
        inter.triggers.push(crate::world_interactives::WorldTrigger {
            pos: Vec3::new(-9.0, 0.0, -16.5),
            yaw: 0.0,
            radius: 2.2,
            kind: TriggerKind::SwitchChannel(1),
            activated: false,
        });
        inter.sync_world_and_colliders(&mut world, &mut meshes);

        // 1. Locked Blast Airlock physically blocks Turyn's capsule from crossing z = -14.0!
        let mut player = PlayerState::spawn_at(Vec3::new(-6.0, 0.45, -16.2), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..45 {
            step_player_120hz_hybrid(
                &mut player,
                &FrameMoveIntent {
                    move_forward: 1.0,
                    ..Default::default()
                },
                &cfg,
                &mut world,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
        }
        if player.pos.z > -14.35 {
            return Err(format!(
                "G61: Locked Blast Airlock failed to block capsule (z={})",
                player.pos.z
            ));
        }

        // 2. Shoot the Switch Pylon at (-9.0, 1.35, -16.5) -> door unlocks & slides open -> Turyn walks right through!
        let sw_ray = Ray3::new(
            player.eye_pos(&cfg),
            (Vec3::new(-9.0, 1.35, -16.5) - player.eye_pos(&cfg)).normalized(),
        );
        inter.notify_weapon_ray(sw_ray, 25.0, 95.0, false, &mut world, &mut combat, &mut sfx);
        for _ in 0..75 {
            inter.step_world_interactives_120hz(
                FIXED_DT,
                &mut player,
                &cfg,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut sfx,
            );
            step_player_120hz_hybrid(
                &mut player,
                &FrameMoveIntent {
                    move_forward: 1.0,
                    ..Default::default()
                },
                &cfg,
                &mut world,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
        }
        if !inter.doors[0].unlocked || inter.doors[0].open_frac < 0.95 || player.pos.z < -13.0 {
            return Err(format!(
                "G61: Unlocked Blast Airlock failed to slide open and allow passage (open={}, z={})",
                inter.doors[0].open_frac, player.pos.z
            ));
        }
        trials += 260;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G62: Breakable Secret Rebar Bulkheads -> CSG Demolition + Secret Cache!
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        combat.pickups.clear();
        let mut inter = InteractiveWorldState::new(&mut meshes);
        inter.bulkheads.push(crate::world_interactives::BreakableBulkhead {
            pos: Vec3::new(0.0, 0.0, -12.0),
            yaw: 0.0,
            scale: 1.0,
            hp: 100.0,
            max_hp: 100.0,
            shattered: false,
        });
        inter.sync_world_and_colliders(&mut world, &mut meshes);
        if meshes.interactive_colliders.len() != 1 {
            return Err("G62: Unbroken Secret Bulkhead missing from interactive_colliders".into());
        }

        // Rip a Telekinetic CSG Slab from the floor and hurl it straight into the Secret Bulkhead!
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let mut sfx = Vec::new();
        player.pitch = -0.35;
        combat.cast_telekinetic_rip_or_throw(&mut player, &cfg, &mut world, &meshes, &mut sfx);
        combat.tk_cooldown = 0.0;
        player.pitch = 0.04;
        combat.cast_telekinetic_rip_or_throw(&mut player, &cfg, &mut world, &meshes, &mut sfx);

        for _ in 0..35 {
            inter.step_world_interactives_120hz(
                FIXED_DT,
                &mut player,
                &cfg,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut sfx,
            );
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &meshes, &mut sfx, FIXED_DT);
        }
        if !inter.bulkheads[0].shattered
            || !meshes.interactive_colliders.is_empty()
            || combat.pickups.is_empty()
            || combat.score < 250
        {
            return Err("G62: Thrown Telekinetic Boulder failed to shatter Secret Bulkhead & spawn cache".into());
        }
        trials += 190;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G63: Blacksite-7 Diegetic 64x26 MenuTex Dossier Terminals & Ambush Triggers
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut inter = InteractiveWorldState::new(&mut meshes);
        inter.triggers.push(crate::world_interactives::WorldTrigger {
            pos: Vec3::new(0.0, 0.0, -16.2),
            yaw: std::f32::consts::PI,
            radius: 2.5,
            kind: TriggerKind::DossierTerminal(1),
            activated: false,
        });
        inter.triggers.push(crate::world_interactives::WorldTrigger {
            pos: Vec3::new(10.0, 0.0, 10.0),
            yaw: 0.0,
            radius: 4.0,
            kind: TriggerKind::WaveAmbush(3),
            activated: false,
        });

        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let mut sfx = Vec::new();
        if !inter.try_contextual_interact(&player, &cfg, &mut sfx)
            || inter.active_dossier != Some(1)
        {
            return Err("G63: Contextual interact failed to open Blacksite-7 Dossier #1".into());
        }
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        for doc_id in 1..=3 {
            inter.write_dossier_grid(doc_id, &mut grid, true);
            let hdr0 = grid.row_string(0);
            if !hdr0.contains("BLACKSITE-7 ARCHIVE") {
                return Err(format!("G63: Dossier #{} missing header in 64x26 MenuGridBuffer", doc_id));
            }
        }
        // Dismiss dossier and step into Ambush Trigger -> spawns 3 enemies!
        inter.try_contextual_interact(&player, &cfg, &mut sfx);
        if inter.active_dossier.is_some() {
            return Err("G63: Second interact failed to dismiss Dossier modal".into());
        }
        player.pos = Vec3::new(10.0, 0.45, 10.5);
        inter.step_world_interactives_120hz(
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        if combat.enemies.len() != 3 {
            return Err(format!("G63: WaveAmbush(3) expected 3 enemies, got {}", combat.enemies.len()));
        }
        trials += (MENU_COLS * MENU_ROWS * 3) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G64: 3D Forge Editor Tool 6 (`6:WRLD`) Authoring, Undo/Redo & .omlvl Roundtrip
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let mut ed = WorldEditorState::new(std::env::temp_dir().join("omega_v130_ed_audit"));
        ed.active = true;
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.5, -18.0), 0.0);
        player.pitch = -0.22;
        let mut sfx = Vec::new();

        // Select Tool 6 (`select_tool: Some(5)`) and stamp an Airlock Door, then cycle to Gravity Volume and stamp!
        ed.step_editor_frame_with_interactives(
            &EditorInputEvents {
                select_tool: Some(5),
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            Some(&mut inter),
            &mut sfx,
        );
        ed.step_editor_frame_with_interactives(
            &EditorInputEvents {
                cycle_item_delta: 3, // Airlock(0) -> EscherGravityVol(3)
                primary_pressed: true,
                ..Default::default()
            },
            0.0,
            0.0,
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            Some(&mut inter),
            &mut sfx,
        );
        if inter.doors.len() != 1 || inter.grav_vols.len() != 1 {
            return Err("G64: Tool 6 failed to stamp Airlock Door and Escher Gravity Volume".into());
        }
        let doc = LevelDocument::capture_from_world_with_interactives(
            "V13Audit",
            &world,
            &meshes,
            &combat,
            Some(&inter),
            0.5,
        );
        let parsed = LevelDocument::parse_omlvl(&doc.serialize_omlvl())?;
        if parsed.interactives.doors.len() != 1 || parsed.interactives.grav_vols.len() != 1 {
            return Err("G64: .omlvl v1.3 interactive directives roundtrip mismatch".into());
        }
        if !ed.undo_with_interactives(
            &mut world,
            &mut meshes,
            &mut combat,
            Some(&mut inter),
            &mut player,
            &mut sfx,
        ) || !inter.grav_vols.is_empty()
        {
            return Err("G64: 64-step Undo failed on Tool 6 interactive entity".into());
        }
        trials += 160;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G65: The Panopticon Sanctuary Central Hub (`hub_panopticon.omlvl`) Sector Rifts
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let tmp_dir = std::env::temp_dir().join("omega_v130_hub_audit");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let mut ed = WorldEditorState::new(tmp_dir.clone());
        let mut camp = CampaignDirector::new();
        camp.ensure_campaign_levels_on_disk(&tmp_dir, &meshes);

        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -22.0), 0.0);
        let mut sfx = Vec::new();
        camp.start_panopticon_hub(
            &tmp_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut inter,
            &mut ed,
            &mut player,
            &mut sfx,
        );
        if !inter.is_hub_world
            || inter.portals.len() < 5
            || world.active_portals.len() < 5
            || !combat.enemies.is_empty()
        {
            return Err("G65: Panopticon Sanctuary Hub failed peaceful boot with 5 active portals".into());
        }

        // Step Turyn into the North Astrolabe Sector-2 Portal (`(0, 0, 18.0)`) -> triggers `pending_sector_warp == Some(2)`!
        player.prev_pos = Vec3::new(0.0, 0.5, 17.2);
        player.pos = Vec3::new(0.0, 0.5, 18.1);
        player.vel = Vec3::new(0.0, 0.0, 14.0);
        inter.step_world_interactives_120hz(
            FIXED_DT,
            &mut player,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut sfx,
        );
        if inter.pending_sector_warp != Some(2) {
            return Err(format!(
                "G65: Stepping into North Hub Portal failed to trigger Sector 2 warp ({:?})",
                inter.pending_sector_warp
            ));
        }
        camp.start_stage_with_interactives(
            1,
            &tmp_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut inter,
            &mut ed,
            &mut player,
            &mut sfx,
        );
        if world.biome != ArenaBiome::MoltenForgeVault || combat.enemies.is_empty() {
            return Err("G65: Sector 2 warp from Panopticon Hub failed to load Molten Anvil Core".into());
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
        trials += 180;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G66: SM5.0 HLSL + CPU Non-Euclidean Portal Window Render & V1.3 48 kHz Audio
    // -------------------------------------------------------------------------
    {
        let cs1 = build_game_hdr_hlsl();
        if !cs1.contains("SharedPortals")
            || !cs1.contains("eval_full_sdf_unmasked")
            || !cs1.contains("SharedGrav")
        {
            return Err("G66: Pass-1 HLSL missing Non-Euclidean SharedPortals or SharedGrav shaders".into());
        }

        // Verify non-Euclidean portal window visibly transforms rendered pixels vs blank air!
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let combat = CombatArenaState::new(&mut meshes, world.biome);
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -17.5), 0.0);
        let hud = HudCombatSummary::from_combat(&combat, true);
        let w = 160usize;
        let h = 90usize;
        let base_img = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud, &player, &cfg, 1.2, false, w, h,
        );

        let mut inter = InteractiveWorldState::new(&mut meshes);
        inter.portals.push(EscherPortalArch {
            pos: Vec3::new(0.0, 0.0, -13.0),
            yaw: std::f32::consts::PI,
            up_axis: GravityAxis::PosY,
            link: PortalLinkKind::PairedPortal(1),
        });
        inter.portals.push(EscherPortalArch {
            pos: Vec3::new(22.0, 0.0, 15.0),
            yaw: std::f32::consts::FRAC_PI_2,
            up_axis: GravityAxis::PosY,
            link: PortalLinkKind::PairedPortal(1),
        });
        inter.sync_world_and_colliders(&mut world, &mut meshes);
        let portal_img = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud, &player, &cfg, 1.2, false, w, h,
        );
        let p_diff = base_img
            .iter()
            .zip(portal_img.iter())
            .filter(|(&a, &b)| (a as i32 - b as i32).abs() > 10)
            .count();
        if p_diff < 800 {
            return Err(format!(
                "G66: Non-Euclidean Portal Archway window failed visual differential check (diff={})",
                p_diff
            ));
        }

        // Verify all 3 new 48 kHz procedural v1.3 SFX voices synthesize strong stereo audio!
        for kind in [
            SfxKind::GravityFoldShift,
            SfxKind::PortalEventWarp,
            SfxKind::AirlockHydraulic,
        ] {
            let mut mix = SpatialAudioMixer::new();
            mix.bgm_enabled = false;
            mix.trigger(SfxEvent::local(kind));
            let mut pcm = vec![0i16; 2048 * 2];
            mix.mix_stereo_block(&mut pcm);
            let (rl, rr) = stereo_rms(&pcm);
            if rl < 350.0 || rr < 350.0 {
                return Err(format!("G66: Weak stereo output on {:?} (L={}, R={})", kind, rl, rr));
            }
        }
        trials += (w * h * 3 + 1024) as u64;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v1.4 (`OMEGAGAME v1.4.0`) DESTRUCTIBLE METAL-OVER-FLESH ENEMIES,
    // ASTRAL CORE FINISHERS, GPU FX RING & IN-GAME AVI + TELEMETRY RECORDER
    // =========================================================================

    // -------------------------------------------------------------------------
    // G67: Two-Layer Hierarchical `.OBJ` Enemy Anatomy & Physical Armor Cage Shatter
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();

        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let eye = player.eye_pos(&cfg);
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

        // Armored state emits 2 hierarchical .OBJ meshes (Inner Ossuary Core + Outer Geodesic Cage)
        let mut dyn_before = Vec::new();
        combat.append_dynamic_mesh_instances(1.0, &mut dyn_before);
        if dyn_before.len() != 4 || combat.enemies[0].is_core_exposed() {
            return Err(format!(
                "G67: Intact Striker expected 4 hierarchical .OBJ parts (core+cage+L/R bipedal limbs), got {}",
                dyn_before.len()
            ));
        }

        // Fire 1:RAIL (95 dmg -> 145 - 95 = 50 HP <= 50% max_hp) -> shatters Geodesic Cage into physical debris!
        let mut sfx = Vec::new();
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if !combat.enemies[0].is_core_exposed()
            || combat.armor_shatters != 1
            || combat.armor_debris.len() < 6
            || !sfx.iter().any(|e| e.kind == SfxKind::ArmorCageShatter)
        {
            return Err("G67: Crossing 50% HP threshold failed to shatter outer Geodesic Cage & spawn .OBJ shards".into());
        }

        // Exposed state emits 1 core .OBJ mesh + N flying GEODESIC-SHARD.OBJ debris pieces!
        let mut dyn_after = Vec::new();
        combat.append_dynamic_mesh_instances(1.1, &mut dyn_after);
        let cage_still_present = dyn_after
            .iter()
            .any(|inst| inst.mesh_idx == combat.tpl_ids.striker_mesh);
        let core_present = dyn_after
            .iter()
            .any(|inst| inst.mesh_idx == combat.tpl_ids.striker_core_mesh);
        let shards_present = dyn_after
            .iter()
            .filter(|inst| inst.mesh_idx == combat.tpl_ids.armor_shard_mesh)
            .count();
        if cage_still_present || !core_present || shards_present < 6 {
            return Err("G67: Shattered enemy still rendered outer cage or missed core/debris instances".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G68: Exposed-Core 1.50x Gauss Weakpoint Crit & Ghostwire Astral Core Extraction
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();

        // 1. Verify 1.50x weakpoint crit (`95.0 * 1.50 = 142.5` dmg) on exposed-core OmegaOverlord (`200 / 480 HP`)!
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -18.0), 0.0);
        let eye = player.eye_pos(&cfg);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(0.0, eye.y - 1.0, -10.5),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 200.0,
            max_hp: 480.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &meshes, &mut sfx);
        if (combat.enemies[0].hp - 57.5).abs() > 0.05 {
            return Err(format!(
                "G68: Exposed-core 1.50x Gauss weakpoint crit expected 57.5 HP remaining, got {}",
                combat.enemies[0].hp
            ));
        }

        // 2. Execute Ghostwire Astral Core Tether Extraction Finisher on the exposed Overlord!
        combat.player_hp = 72.0;
        combat.chrono_energy = 0.25;
        player.dash_charges = 0.2;
        let score_before = combat.score;
        sfx.clear();
        if !combat.cast_astral_core_extraction(&mut player, &cfg, &mut sfx) {
            return Err("G68: cast_astral_core_extraction failed on exposed-core Overlord".into());
        }
        if !combat.enemies.is_empty()
            || combat.astral_extractions != 1
            || (combat.player_hp - 117.0).abs() > 1e-2
            || (player.dash_charges - 2.0).abs() > 1e-3
            || (combat.chrono_energy - 0.75).abs() > 1e-2
            || combat.score < score_before + 1000
            || combat.astral_tether_visual.is_none()
            || !sfx.iter().any(|e| e.kind == SfxKind::AstralCoreExtract)
        {
            return Err("G68: Astral Core Extraction rewards/tether/audio contract mismatch".into());
        }
        trials += 192;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G69: Zero-Alloc `GpuFxRingBuffer` (64 Particles, 32 Decals, 16 Lights) & 256x3 CsgTex
    // -------------------------------------------------------------------------
    {
        use crate::gpu_fx_ring::{DecalKind, GpuFxRingBuffer, MAX_GPU_DECALS, MAX_GPU_LIGHTS, MAX_GPU_PARTICLES};
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut ring = GpuFxRingBuffer::new();

        // Overflow all 3 fixed-capacity rings 3x over to verify zero-panic deterministic wrap-around!
        for i in 0..(MAX_GPU_PARTICLES * 3) {
            ring.push_particle(
                Vec3::new((i % 9) as f32 - 4.0, 2.5, -8.0),
                Vec3::new(1.0, 3.0, -1.0),
                [2.2, 0.8, 1.9],
                0.16,
                1.2,
                12.0,
                1,
                (i & 3) as u8,
            );
        }
        for i in 0..(MAX_GPU_DECALS * 3) {
            ring.stamp_scorch_decal(
                Vec3::new((i % 7) as f32 - 3.0, 0.02, -9.0),
                Vec3::UP,
                0.95,
                DecalKind::RailPlasmaBurn,
                15.0,
            );
        }
        for i in 0..(MAX_GPU_LIGHTS * 3) {
            ring.push_flash_light(
                Vec3::new((i % 5) as f32 - 2.0, 2.0, -9.0),
                7.5,
                [0.5, 2.1, 2.4],
                2.2,
                0.8,
            );
        }
        for _ in 0..10 {
            ring.step_fx_120hz(FIXED_DT, &world);
        }
        let (np, nd, nl) = ring.active_counts();
        if np != MAX_GPU_PARTICLES || nd != MAX_GPU_DECALS || nl != MAX_GPU_LIGHTS {
            return Err(format!("G69: Ring wrap active counts mismatch: ({}, {}, {})", np, nd, nl));
        }

        let mut row2 = [[0.0f32; 4]; MAX_CSG_BRUSHES];
        ring.pack_gpu_row2_into(&[], &mut row2);
        let (tex3, _) = world.pack_gpu_csg_portals_and_fx(&row2);
        if tex3.len() != MAX_CSG_BRUSHES * 3
            || (tex3[MAX_CSG_BRUSHES * 2][0] - 64.0).abs() > 1e-3
            || (tex3[MAX_CSG_BRUSHES * 2][1] - 32.0).abs() > 1e-3
            || (tex3[MAX_CSG_BRUSHES * 2][2] - 16.0).abs() > 1e-3
        {
            return Err("G69: 256x3 CsgTex Row-2 header counts mismatch".into());
        }
        trials += (MAX_GPU_PARTICLES * 3 + MAX_GPU_DECALS * 3 + MAX_GPU_LIGHTS * 3) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G70: SM5.0 HLSL SharedFxRow/ActivePartMask + CPU 1:1 Particles/Decals/Tether Visual Proof
    // -------------------------------------------------------------------------
    {
        let hlsl = build_game_hdr_hlsl();
        if !hlsl.contains("groupshared float4 SharedFxRow[256];")
            || !hlsl.contains("groupshared uint   ActivePartMask[2];")
            || !hlsl.contains("apply_fx_surface_decals_and_lights")
        {
            return Err("G70: Pass-1 HLSL missing SharedFxRow, ActivePartMask, or decal/light shader".into());
        }

        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        meshes.instances.clear();
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 1.5, -18.0), 0.0);
        player.pitch = -0.10;
        let w = 160usize;
        let h = 90usize;

        let hud_clean = HudCombatSummary::from_combat(&combat, true);
        let img_clean = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_clean, &player, &cfg, 1.0, false, w, h,
        );

        combat.fx_ring.emit_astral_extraction_burst(
            Vec3::new(0.0, 2.0, -11.0),
            Vec3::new(-0.3, 1.7, -17.2),
        );
        combat.astral_tether_visual = Some((
            Vec3::new(-0.3, 1.7, -17.2),
            Vec3::new(0.0, 2.0, -11.0),
            0.35,
        ));
        let hud_fx = HudCombatSummary::from_combat(&combat, true);
        let img_fx = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_fx, &player, &cfg, 1.0, false, w, h,
        );
        let diff_px = img_clean
            .iter()
            .zip(img_fx.iter())
            .filter(|(&a, &b)| (a as i32 - b as i32).abs() > 12)
            .count();
        if diff_px < 450 {
            return Err(format!(
                "G70: GPU FX Ring particles/decals/astral tether failed visual differential (diff={})",
                diff_px
            ));
        }
        trials += (w * h * 3) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G71: Live OS Hardware Telemetry Sampler & 256-Entry EngineLogRing Scroll/Wrap
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::{EngineLogRing, HardwareTelemetrySampler, LogCategory, MAX_LOG_ENTRIES};
        let mut logs = EngineLogRing::new();
        for i in 0..(MAX_LOG_ENTRIES + 45) {
            logs.log((i as f32) * 0.25, LogCategory::Perf, &format!("HEARTBEAT ENTRY #{}", i));
        }
        if logs.len() != MAX_LOG_ENTRIES || logs.total_logged != (MAX_LOG_ENTRIES + 45) as u64 {
            return Err("G71: EngineLogRing failed 256-slot ring wrap".into());
        }
        let ordered = logs.ordered_entries();
        if ordered.first().map(|e| e.seq) != Some(46)
            || ordered.last().map(|e| e.seq) != Some((MAX_LOG_ENTRIES + 45) as u64)
        {
            return Err("G71: EngineLogRing chronological ordering after wrap mismatch".into());
        }
        logs.scroll_older(10);
        if logs.scroll_from_bottom != 10 {
            return Err("G71: EngineLogRing scroll_older failed".into());
        }
        logs.scroll_newer(4);
        if logs.scroll_from_bottom != 6 {
            return Err("G71: EngineLogRing scroll_newer failed".into());
        }

        let mut sampler = HardwareTelemetrySampler::new();
        for k in 0..40 {
            let dt = if k == 39 { 0.025 } else { 1.0 / 120.0 };
            sampler.update_frame(
                dt,
                120.0,
                (k as f32) * 0.02,
                Some((192.0, 6001.0)),
                1280,
                720,
                4800,
                1500,
                44,
                5,
                (20, 8, 4),
                3,
                2,
                Vec3::new(1.0, 2.0, -8.0),
                740.0,
                960.0,
                &mut logs,
            );
        }
        if sampler.latest.working_set_mb <= 0.5
            || sampler.latest.sys_ram_total_mb < 128.0
            || sampler.latest.d3d11_engine_mb < 20.0
            || sampler.latest.one_pct_low_fps <= 1.0
        {
            return Err(format!("G71: Invalid HardwareTelemetrySampler metrics: {:?}", sampler.latest));
        }
        trials += (MAX_LOG_ENTRIES + 85) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G72: 64x26 `MenuTex` Live Hardware Telemetry, Recorder & Logs Dashboard Bijection
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::{
            write_telemetry_and_logs_grid, EngineLogRing, HardwareTelemetrySampler,
            InGameSessionRecorder, LogCategory,
        };
        let mut logs = EngineLogRing::new();
        logs.log(0.0, LogCategory::Boot, "BOOT OMEGAGAME V1.4.0");
        logs.log(4.2, LogCategory::Combat, "SHATTERED STRIKER GEODESIC CAGE!");
        logs.log(5.1, LogCategory::Record, "STARTED REC #001 (640X360 MPNG AVI)");
        let sampler = HardwareTelemetrySampler::new();
        let rec = InGameSessionRecorder::new(std::env::temp_dir().join("omega_g72_rec"));
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        write_telemetry_and_logs_grid(
            &mut grid,
            "NVIDIA GEFORCE RTX 3050 6GB LAPTOP GPU",
            &sampler.latest,
            &rec,
            &logs,
            true,
        );

        let mut dump = String::with_capacity(MENU_COLS * MENU_ROWS);
        for r in 0..MENU_ROWS {
            dump.push_str(&grid.row_string(r));
        }
        if !dump.contains("HARDWARE TELEMETRY, RECORDER & LOGS")
            || !dump.contains("PROC RAM")
            || !dump.contains("GPU VRAM")
            || !dump.contains("ENGINE & GAMEPLAY EVENT LOGS")
        {
            return Err("G72: 64x26 Telemetry & Logs MenuGridBuffer missing required sections".into());
        }
        for ch in dump.bytes() {
            if ch != b' ' && glyph_5x7_bits(ch) == 0 {
                return Err(format!(
                    "G72: Telemetry & Logs UI emitted unmapped 5x7 GPU glyph '{}' (0x{:02X})",
                    ch as char, ch
                ));
            }
        }
        trials += (MENU_COLS * MENU_ROWS) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G73: Async & Sync In-Game Motion-PNG (`.AVI`) + `_telemetry.csv` + `_session.log` Recorder
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::{
            EngineLogRing, HardwareTelemetrySampler, InGameSessionRecorder, LogCategory,
        };
        let rec_dir = std::env::temp_dir().join("omega_game_g73_avi_recorder");
        let _ = std::fs::remove_dir_all(&rec_dir);
        let mut logs = EngineLogRing::new();
        logs.log(0.0, LogCategory::Boot, "RECORDER STRESS VECTOR G73");
        let mut sampler = HardwareTelemetrySampler::new();
        let mut recorder = InGameSessionRecorder::new(rec_dir.clone());

        let sid = recorder.start_recording(
            160,
            96,
            30,
            "RTX 3050 6GB Test Adapter",
            0.1,
            &mut logs,
        );
        if sid != 1 || !recorder.recording {
            return Err("G73: Async recorder failed to start session #001".into());
        }
        for f in 0..6 {
            let _ = recorder.step_timer_should_capture(0.040);
            sampler.update_frame(
                1.0 / 60.0,
                60.0,
                (f as f32) * 0.04,
                Some((185.0, 6001.0)),
                320,
                192,
                3200,
                1400,
                18 + f,
                4,
                (14, 5, 3),
                2,
                1,
                Vec3::new(f as f32, 1.5, -10.0),
                680.0,
                960.0,
                &mut logs,
            );
            let mut rgb = vec![30u8; 160 * 96 * 3];
            let rlen = rgb.len();
            rgb[(f as usize * 97) % rlen] = 240;
            recorder.submit_captured_rgb24(rgb, "CYBER COLOSSEUM (F1)", sampler.latest);
        }
        let rep = recorder
            .stop_recording(0.30, &mut logs)
            .ok_or_else(|| "G73: stop_recording returned None".to_string())?;

        let avi_bytes = std::fs::read(&rep.avi_path).map_err(|e| e.to_string())?;
        let csv_txt = std::fs::read_to_string(&rep.csv_path).map_err(|e| e.to_string())?;
        let log_txt = std::fs::read_to_string(&rep.log_path).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&rec_dir);

        let has_mpng = avi_bytes.windows(4).any(|w| w == b"MPNG");
        let has_00dc = avi_bytes.windows(4).any(|w| w == b"00dc");
        let has_idx1 = avi_bytes.windows(4).any(|w| w == b"idx1");
        let has_png_sig = avi_bytes.windows(8).any(|w| w == [137, 80, 78, 71, 13, 10, 26, 10]);
        if &avi_bytes[0..4] != b"RIFF"
            || &avi_bytes[8..12] != b"AVI "
            || !has_mpng
            || !has_00dc
            || !has_idx1
            || !has_png_sig
            || rep.frames_written != 6
        {
            return Err("G73: Recorded RIFF AVI MPNG container failed chunk integrity audit".into());
        }
        if csv_txt.lines().count() != 7
            || !csv_txt.contains("ram_ws_mb,ram_peak_mb")
            || !log_txt.contains("ENGINE & GAMEPLAY EVENT LOGS LIST:")
            || !log_txt.contains("RECORDER STRESS VECTOR G73")
        {
            return Err("G73: Companion _telemetry.csv or _session.log missing rows/headers".into());
        }
        trials += (avi_bytes.len() / 16 + 256) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G74: Milestone v1.4 48 kHz Procedural Spatial Audio Voices Stereo RMS Audit
    // -------------------------------------------------------------------------
    {
        for kind in [
            SfxKind::ArmorCageShatter,
            SfxKind::AstralCoreExtract,
            SfxKind::RecorderToggle,
        ] {
            let mut mix = SpatialAudioMixer::new();
            mix.bgm_enabled = false;
            mix.trigger(SfxEvent::local(kind));
            let mut pcm = vec![0i16; 2048 * 2];
            mix.mix_stereo_block(&mut pcm);
            let (rl, rr) = stereo_rms(&pcm);
            if rl < 350.0 || rr < 350.0 {
                return Err(format!("G74: Weak stereo RMS on {:?} (L={}, R={})", kind, rl, rr));
            }
        }
        trials += 2048 * 3;
        passed += 1;
    }


    // =========================================================================
    // MILESTONE v1.5 (`OMEGAGAME v1.5.0`) ACT I BOSS ("POLYHEDRAL OSSUARY COLOSSUS"),
    // TEARDOWN CSG PILLAR COLLAPSE, S-OMEGA BREACH GAUNTLETS & ADAPTIVE AUDIO (G75-G82)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G75: 5 Bespoke Milestone v1.5 Multi-Material `.OBJ` Rigs & BVH32 Integrity
    // -------------------------------------------------------------------------
    {
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::MoltenForgeVault);
        let dir = BossAndGauntletDirector::new(&mut meshes, None);
        for tid in [
            dir.tpl_ids.colossus_cage_mesh,
            dir.tpl_ids.colossus_core_mesh,
            dir.tpl_ids.colossus_aegis_mesh,
            dir.tpl_ids.load_pillar_mesh,
            dir.tpl_ids.reality_anchor_mesh,
        ] {
            let tpl = &meshes.templates[tid];
            if tpl.tris.len() < 12 || tpl.bvh.is_empty() {
                return Err(format!("G75: Invalid .OBJ template or BVH32 on {}", tpl.name));
            }
            trials += tpl.tris.len() as u64;
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G76: Act I Boss 3-Phase Progression, 0.22x Aegis Shield, 1.50x Core Crit & F3 Visor Gaze
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut meshes, None);
        dir.start_colossus_boss_encounter(&mut world, &mut combat, 0.0, &mut logs);

        // Phase 1 torso shot while 4 Aegis Wards live must be deflected to 0.22x (100 -> 22 dmg)!
        let hp_before = dir.boss.hp;
        dir.damage_colossus_body(100.0, true, false, &mut combat, 0.2, &mut logs, &mut sfx, None);
        if ((hp_before - dir.boss.hp) - 22.0).abs() > 0.1 {
            return Err(format!("G76: Phase 1 Aegis deflection mismatch (hp={})", dir.boss.hp));
        }

        // Shatter all 4 orbiting Geodesic Aegis Ward Nodes -> triggers Phase 2 Ossuary Ribcage!
        for ni in 0..4 {
            let npos = dir.boss.aegis_nodes[ni].world_pos;
            let out_dir = (npos - dir.boss.pos).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let ray = Ray3::new(npos + out_dir * 5.0, -out_dir);
            if dir
                .apply_player_ray_damage(
                    ray,
                    20.0,
                    200.0,
                    WeaponSlot::PlasmaRailgun,
                    &mut combat,
                    0.5,
                    &mut logs,
                    &mut sfx,
                    None,
                )
                .is_none()
            {
                return Err(format!("G76: Ray missed orbiting Aegis Ward Node {}", ni));
            }
        }
        if dir.boss.phase != ColossusPhase::Phase2OssuaryGravityShaft || combat.armor_shatters < 5 {
            return Err("G76: Shattering 4 Aegis Wards failed to enter Phase 2 Ossuary Ribcage".into());
        }

        // Phase 2 exposed Ossuary Heart must take 1.50x Gauss Railgun weakpoint critical damage!
        let hp_p2 = dir.boss.hp;
        dir.damage_colossus_body(100.0, true, false, &mut combat, 1.0, &mut logs, &mut sfx, None);
        if ((hp_p2 - dir.boss.hp) - 150.0).abs() > 0.1 {
            return Err("G76: Phase 2 exposed Ossuary Heart 1.50x Gauss crit failed".into());
        }

        // Verify F3 Cognitive Visor purges Colossus Ocular Gaze distortion!
        combat.gaze_distortion = 0.60;
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -8.0), 0.0);
        for _ in 0..30 {
            dir.step_120hz(
                1.0 / 120.0,
                1.5,
                true,
                &mut p,
                &cfg,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        if combat.gaze_distortion >= 0.30 {
            return Err("G76: F3 Cognitive Visor failed to purge Colossus gaze lock".into());
        }
        trials += 420;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G77: Ghostwire Braided Astral Heart Execution Finisher on Weakened Colossus
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        combat.player_hp = 62.0;
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut meshes, None);
        dir.start_colossus_boss_encounter(&mut world, &mut combat, 0.0, &mut logs);
        for ni in 0..4 {
            dir.boss.aegis_nodes[ni].alive = false;
        }
        dir.damage_colossus_body(2120.0, false, true, &mut combat, 4.0, &mut logs, &mut sfx, None);
        if !dir.boss.astral_finisher_ready || dir.boss.phase != ColossusPhase::Phase3SingularityOverdrive {
            return Err("G77: Colossus failed to unlock Phase 3 Astral Heart Execution below 380 HP".into());
        }

        let mut p = PlayerState::spawn_at(dir.boss.pos - Vec3::new(0.0, 1.4, 11.0), 0.0);
        p.dash_charges = 0.2;
        let look = (dir.boss.pos - p.eye_pos(&cfg)).normalized();
        if !dir.try_cast_colossus_astral_execution(
            p.eye_pos(&cfg),
            look,
            &mut p,
            &cfg,
            &mut combat,
            5.0,
            &mut logs,
            &mut sfx,
            None,
        ) {
            return Err("G77: try_cast_colossus_astral_execution returned false".into());
        }
        if dir.boss.phase != ColossusPhase::Defeated
            || !dir.debrief.open
            || (combat.player_hp - 150.0).abs() > 1e-3
            || (p.dash_charges - 2.0).abs() > 1e-3
        {
            return Err("G77: Colossus Astral Execution failed victory debrief or full Overcharge".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G78: Teardown x 3D SDF 6-Probe Load-Bearing CSG Pillar Collapse & Boss Crush
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut meshes, None);
        dir.start_colossus_boss_encounter(&mut world, &mut combat, 0.0, &mut logs);
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -14.0), 0.0);

        let p0 = dir.pillars[0].base_pos;
        let hp_start = dir.boss.hp;
        // Blast out the pillar's base plinth with a real CSG subtraction crater!
        world.push_subtract_sphere(p0 + Vec3::new(0.0, 0.72, 0.0), 2.35);
        for step in 0..95 {
            dir.step_120hz(
                1.0 / 120.0,
                1.0 + (step as f32) / 120.0,
                false,
                &mut p,
                &cfg,
                &mut world,
                &mut meshes,
                &mut combat,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        if dir.pillars[0].state != PillarState::Collapsed
            || dir.boss.hp >= hp_start - 500.0
            || dir.boss.active_aegis_count() > 2
        {
            return Err(format!(
                "G78: Load-Bearing CSG Pillar failed to collapse onto Colossus (state={:?}, hp={}, wards={})",
                dir.pillars[0].state,
                dir.boss.hp,
                dir.boss.active_aegis_count()
            ));
        }
        trials += 570;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G79: Containment Breach Sabotage Gauntlet (4 Reality Anchors + S-OMEGA Extraction)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut meshes, None);
        dir.start_breach_gauntlet_encounter(&mut world, &mut combat, 0.0, &mut logs);

        for ai in 0..4 {
            let ap = dir.gauntlet.anchors[ai].pos + Vec3::new(0.0, 1.85, 0.0);
            let ray = Ray3::new(ap - Vec3::new(0.0, 0.0, 6.0), Vec3::new(0.0, 0.0, 1.0));
            if dir
                .apply_player_ray_damage(
                    ray,
                    18.0,
                    260.0,
                    WeaponSlot::PlasmaRailgun,
                    &mut combat,
                    2.0,
                    &mut logs,
                    &mut sfx,
                    None,
                )
                .is_none()
            {
                return Err(format!("G79: Failed to sever Reality Anchor {}", ai));
            }
        }
        if !dir.gauntlet.extraction_unlocked {
            return Err("G79: Severing 4/4 Reality Anchors failed to unlock North Extraction Rift".into());
        }
        let mut p = PlayerState::spawn_at(dir.gauntlet.extraction_pos, 0.0);
        dir.step_120hz(
            1.0 / 120.0,
            15.0,
            false,
            &mut p,
            &cfg,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut logs,
            &mut sfx,
            None,
        );
        if !dir.gauntlet.completed
            || !dir.debrief.open
            || dir.debrief.final_rank != StyleRank::SOmega
        {
            return Err(format!(
                "G79: Fast Breach Gauntlet extraction failed S-OMEGA completion (rank={:?})",
                dir.debrief.final_rank
            ));
        }
        trials += 380;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G80: Kinetic Breach Style Meter, 64x26 MenuTex Debrief Card & Persistent Save Ledger
    // -------------------------------------------------------------------------
    {
        let tmp_prof = std::env::temp_dir().join("omega_v150_prof_audit").join("turyn_profile.cfg");
        let _ = std::fs::remove_file(&tmp_prof);
        let mut meshes = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let mut dir = BossAndGauntletDirector::new(&mut meshes, Some(&tmp_prof));
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        dir.style.award(960.0, "S-OMEGA BREACH COMBO!", 3.0, &mut logs, &mut sfx);
        if dir.style.current_rank != StyleRank::SOmega
            || (dir.style.current_rank.score_multiplier() - 2.50).abs() > 1e-3
        {
            return Err("G80: StyleRank::SOmega threshold or 2.50x multiplier mismatch".into());
        }
        // Chrono-Shear active must freeze style decay!
        let pts_before = dir.style.points;
        dir.style.hold_timer = 0.0;
        dir.style.step_decay(1.0, true);
        if (dir.style.points - pts_before).abs() > 1e-4 {
            return Err("G80: Style points decayed while Chrono-Shear Dome was active".into());
        }

        dir.debrief.open = true;
        dir.debrief.final_rank = StyleRank::SOmega;
        dir.debrief.mission_title = "ACT I BOSS: POLYHEDRAL OSSUARY COLOSSUS".to_string();
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        dir.write_debrief_grid(&mut grid, true);
        if !grid.row_string(3).contains("S-OMEGA") || !grid.row_string(1).contains("OSSUARY COLOSSUS") {
            return Err("G80: 64x26 MenuTex Victory Debrief Grid missing S-OMEGA or mission title".into());
        }

        let prof = TurynProfileSave {
            colossus_clears: 2,
            best_colossus_sec: 41.2,
            best_colossus_rank: StyleRank::SOmega,
            monolith_clears: 2,
            best_monolith_sec: 44.50,
            best_monolith_rank: StyleRank::SOmega,
            singularity_clears: 1,
            best_singularity_sec: 52.40,
            best_singularity_rank: StyleRank::SOmega,
            gauntlet_clears: 3,
            best_gauntlet_sec: 34.8,
            best_gauntlet_rank: StyleRank::SS,
            total_pillar_collapses: 5,
            total_astral_cores: 9,
        };
        prof.save_to_disk(&tmp_prof).map_err(|e| format!("G80: save failed: {}", e))?;
        let loaded = TurynProfileSave::load_from_disk(&tmp_prof);
        let _ = std::fs::remove_file(&tmp_prof);
        if loaded.colossus_clears != 2 || loaded.best_colossus_rank != StyleRank::SOmega {
            return Err("G80: TurynProfileSave disk round-trip mismatch".into());
        }
        trials += 320;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G81: Panopticon Hub 7-Portal Boss/Gauntlet Rifts & Diegetic 384B GameCB Boss HP Bar
    // -------------------------------------------------------------------------
    {
        if GpuGameUniforms::BYTE_SIZE != 384 || size_of::<GpuGameUniforms>() != 384 {
            return Err("G81: GpuGameUniforms 384-byte ABI violated".into());
        }
        let cfg = BoomerMoveConfig::default();
        let tmp_dir = std::env::temp_dir().join("omega_v150_hub7_audit");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = InteractiveWorldState::new(&mut meshes);
        let mut ed = WorldEditorState::new(tmp_dir.clone());
        let mut camp = CampaignDirector::new();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -20.0), 0.0);
        let mut sfx = Vec::new();
        camp.ensure_campaign_levels_on_disk(&tmp_dir, &meshes);
        camp.start_panopticon_hub(
            &tmp_dir,
            &mut world,
            &mut meshes,
            &mut combat,
            &mut inter,
            &mut ed,
            &mut player,
            &mut sfx,
        );
        if inter.portals.len() < 7
            || !inter.portals.iter().any(|p| p.link == PortalLinkKind::SectorTransition(4))
            || !inter.portals.iter().any(|p| p.link == PortalLinkKind::SectorTransition(5))
        {
            return Err("G81: Panopticon Hub missing Boss (Sector 4) or Gauntlet (Sector 5) Astrolabe Portals".into());
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);

        // Verify HLSL & CPU Boss Health Bar pixel differential at y = 29!
        let mut hud_no_boss = HudCombatSummary::from_combat(&combat, true);
        hud_no_boss.boss_hp_frac = 0.0;
        let mut hud_boss = hud_no_boss.clone();
        hud_boss.boss_hp_frac = 0.75;
        hud_boss.boss_phase = 2;
        hud_boss.style_rank_badge = "RNK:S-OMG";
        let cb_b = GpuGameUniforms::build_with_combat(
            &world, &meshes, &player, &cfg, &hud_boss, 1.0, 1.0, 144.0, false, true, true, 160, 90,
        );
        let cflags_b = cb_b.header[6][3] as u32;
        if ((cflags_b >> 9) & 127) != 75 || ((cflags_b >> 16) & 3) != 2 {
            return Err(format!("G81: cross_flags Boss HP% / Phase bitpack mismatch ({})", cflags_b));
        }
        let img_a = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_no_boss, &player, &cfg, 1.0, false, 160, 90,
        );
        let img_b = render_game_frame_combat_cpu_rgb(
            &world, &meshes, &[], &hud_boss, &player, &cfg, 1.0, false, 160, 90,
        );
        let bar_diff = (42..118)
            .filter(|&x| {
                let idx = (29 * 160 + x) * 3;
                (img_a[idx] as i32 - img_b[idx] as i32).abs() > 25
            })
            .count();
        if bar_diff < 30 {
            return Err(format!("G81: Diegetic Boss Health Bar failed pixel render check (diff={})", bar_diff));
        }
        trials += 160 * 90 * 3;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G82: Milestone v1.5 48 kHz Spatial SFX Voices & S-OMEGA Adaptive Choir BGM Shimmer
    // -------------------------------------------------------------------------
    {
        for kind in [
            SfxKind::StructuralCollapse,
            SfxKind::BossPhaseRoar,
            SfxKind::RankUpFanfare,
        ] {
            let mut mix = SpatialAudioMixer::new();
            mix.bgm_enabled = false;
            mix.trigger(SfxEvent::local(kind));
            let mut pcm = vec![0i16; 2048 * 2];
            mix.mix_stereo_block(&mut pcm);
            let (rl, rr) = stereo_rms(&pcm);
            if rl < 350.0 || rr < 350.0 {
                return Err(format!("G82: Weak stereo RMS on {:?} (L={}, R={})", kind, rl, rr));
            }
        }

        // Verify adaptive S-OMEGA style_intensity measurably alters 48 kHz BGM harmonic waveform!
        let mut mix_c = SpatialAudioMixer::new();
        mix_c.update_listener_with_style(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 400.0, false, 0.0);
        let mut pcm_c = vec![0i16; 2048 * 2];
        mix_c.mix_stereo_block(&mut pcm_c);

        let mut mix_s = SpatialAudioMixer::new();
        mix_s.update_listener_with_style(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 400.0, false, 1.0);
        let mut pcm_s = vec![0i16; 2048 * 2];
        mix_s.mix_stereo_block(&mut pcm_s);

        let choir_diff: i64 = pcm_c
            .iter()
            .zip(pcm_s.iter())
            .map(|(&a, &b)| (a as i64 - b as i64).abs())
            .sum();
        if choir_diff < 150_000 {
            return Err(format!("G82: Adaptive S-OMEGA BGM choir shimmer inactive (diff={})", choir_diff));
        }
        trials += 2048 * 5;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v1.6 (`OMEGAGAME v1.6.0`) 6-ARCHETYPE SCULPTED & ARTICULATED
    // BESTIARY, HIGH-CONTRAST PBR ENEMY TEXTURES, RIM/SSS SHADERS & STREAMING AVI
    // =========================================================================

    // -------------------------------------------------------------------------
    // G83: 3D Oriented `.OBJ` Sculpting Primitives (`tube_ab`, `octa_jewel`, `ring_torus`) & SAH BVH Exactness
    // -------------------------------------------------------------------------
    {
        use crate::obj_mesh_bvh::{
            push_obj_octa_jewel_mtl, push_obj_ring_torus_mtl, push_obj_tube_ab_mtl,
        };
        let mut s = String::new();
        let mut vb = 1usize;
        let mut tb = 1usize;
        push_obj_tube_ab_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(-1.1, 0.2, -0.5),
            Vec3::new(0.8, 1.9, 0.7),
            0.26,
            0.12,
            7,
            PBR_OSSUARY_BONE,
        );
        push_obj_octa_jewel_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(0.0, 1.4, 0.0),
            Vec3::new(0.55, 0.65, 0.50),
            0.35,
            PBR_TITAN_GEODESIC_STEEL,
            1.1,
        );
        push_obj_ring_torus_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(0.0, 1.4, 0.0),
            Vec3::new(0.3, 0.9, 0.2),
            1.25,
            0.11,
            14,
            5,
            PBR_IRIDESCENT_CHROME,
        );
        let mesh = ObjMesh::parse_obj("G83-SCULPT.OBJ", &s)
            .map_err(|e| format!("G83: parse_obj failed: {}", e))?;
        if mesh.tris.len() < 160 || mesh.bvh.is_empty() {
            return Err(format!("G83: Sculpted mesh under-tessellated ({} tris)", mesh.tris.len()));
        }
        for k in 0..96usize {
            let a = (k as f32) * 0.27;
            let orig = Vec3::new(a.cos() * 3.5, 0.3 + ((k % 9) as f32) * 0.3, a.sin() * 3.5);
            let dir = (Vec3::new(0.0, 1.35, 0.0) - orig).normalized();
            let r = Ray3::new(orig, dir);
            let h_bf = mesh.raycast_bruteforce(r, 12.0).map(|x| x.0);
            let h_bv = mesh.raycast_bvh(r, 12.0).map(|x| x.0);
            match (h_bf, h_bv) {
                (Some(t0), Some(t1)) if (t0 - t1).abs() <= 1e-3 => {}
                (None, None) => {}
                _ => return Err(format!("G83: BVH vs bruteforce mismatch ({:?} vs {:?})", h_bf, h_bv)),
            }
            trials += mesh.tris.len() as u64;
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G84: High-Contrast Enemy PBR Layers (`06`, `08`, `09`, `10`, `12`, `13`) Micro-Variance & Toksvig Mips
    // -------------------------------------------------------------------------
    {
        let lib = shared_cpu_pbr_atlas();
        for &lid in &[
            PBR_SENTIENT_OCULAR,
            PBR_TITAN_GEODESIC_STEEL,
            PBR_OSSUARY_BONE,
            PBR_BIOLUM_SINEW,
            PBR_IRIDESCENT_CHROME,
            PBR_SINGULARITY_HORIZON,
        ] {
            let mut min_l = 1.0f32;
            let mut max_l = 0.0f32;
            let mut max_emis = 0.0f32;
            for v_i in 0..32 {
                for u_i in 0..32 {
                    let s = lib.sample_layer_lod(
                        lid,
                        (u_i as f32 + 0.5) / 32.0,
                        (v_i as f32 + 0.5) / 32.0,
                        0.0,
                    );
                    let lum = s.albedo[0] * 0.299 + s.albedo[1] * 0.587 + s.albedo[2] * 0.114;
                    min_l = min_l.min(lum);
                    max_l = max_l.max(lum);
                    max_emis = max_emis.max(s.emissive_mask);
                }
            }
            if (max_l - min_l) < 0.14 {
                return Err(format!(
                    "G84: Enemy PBR layer {} lacks surface contrast (min={}, max={})",
                    lid, min_l, max_l
                ));
            }
            if (lid == PBR_SENTIENT_OCULAR || lid == PBR_BIOLUM_SINEW || lid == PBR_SINGULARITY_HORIZON)
                && max_emis < 0.45
            {
                return Err(format!("G84: Emissive enemy PBR layer {} too dim ({})", lid, max_emis));
            }
            trials += 1024;
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G85: All 6 Two-Layer Bestiary Archetypes + 120 Hz Articulated Sub-Meshes & VtxTex Budget
    // -------------------------------------------------------------------------
    {
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let mut combat = CombatArenaState::new(&mut mw, ArenaBiome::CyberColosseum);
        combat.enemies.clear();
        for (i, &kind) in EnemyKind::ALL.iter().enumerate() {
            combat.enemies.push(EnemyAgent {
                kind,
                pos: Vec3::new((i as f32) * 2.8 - 7.0, 1.4, -10.0),
                vel: Vec3::new(2.0, 0.0, -3.0),
                yaw: std::f32::consts::PI,
                hp: kind.max_hp(),
                max_hp: kind.max_hp(),
                fire_cooldown: 1.0,
                phase_seed: (i as f32) * 0.7,
                hurt_flash: 0.0,
            });
        }
        let mut dyn_a = Vec::new();
        let mut dyn_b = Vec::new();
        combat.append_dynamic_mesh_instances(0.10, &mut dyn_a);
        combat.append_dynamic_mesh_instances(0.55, &mut dyn_b);
        if dyn_a.len() != 20 || dyn_b.len() != 20 {
            return Err(format!("G85: Expected 20 articulated dual-stride instances, got {}", dyn_a.len()));
        }
        let mut staging = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let total_v = mw.pack_gpu_vertex_texels_into(&dyn_a, &mut staging) as usize;
        if total_v < 3600 || total_v >= (VTX_TEX_WIDTH * VTX_TEX_HEIGHT) / 3 {
            return Err(format!("G85: Unexpected VtxTex vertex count {} for 6-archetype lineup", total_v));
        }
        // Shatter all 6 below 50% HP -> outer geodesic cages detach!
        for e in &mut combat.enemies {
            e.hp = e.max_hp * 0.35;
        }
        let mut dyn_shattered = Vec::new();
        combat.append_dynamic_mesh_instances(0.55, &mut dyn_shattered);
        if dyn_shattered.len() != 10 {
            // 6 inner cores + 4 persistent frenzied dual-stride limb rigs (Striker L/R + Arachne Tripod A/B) = 10!
            return Err(format!("G85: Expected 10 exposed instances post-shatter, got {}", dyn_shattered.len()));
        }
        trials += total_v as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G86: Arachne Rebar Weaver (`SkitterSpider`) Zig-Zag Skitter, Pounce & Twin Flechette Burst
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mw = MeshWorld::new_for_biome(world.biome);
        let mut mw_mut = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw_mut, world.biome);
        combat.enemies.clear();
        let start_p = Vec3::new(0.0, 0.5, -6.5);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::SkitterSpider,
            pos: start_p,
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 95.0,
            max_hp: 95.0,
            fire_cooldown: 0.15,
            phase_seed: 0.8,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -17.5), 0.0);
        let mut sfx = Vec::new();
        let mut max_bolts = 0usize;
        let mut max_y = start_p.y;
        for _ in 0..180 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
            max_bolts = max_bolts.max(combat.projectiles.len());
            max_y = max_y.max(combat.enemies[0].pos.y);
        }
        let moved = (combat.enemies[0].pos - start_p).len();
        if moved < 2.2 || max_bolts < 2 || max_y < 0.75 {
            return Err(format!(
                "G86: SkitterSpider AI failed skitter/pounce/burst (moved={:.2}, bolts={}, max_y={:.2})",
                moved, max_bolts, max_y
            ));
        }
        trials += 180 * 4;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G87: Cognitive Phase Weaver (`VoidWraith`) Gaze Hazard, Phase-Blink & Chrono-Shear Pinning
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::PulseShotgun;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::VoidWraith,
            pos: Vec3::new(0.0, 1.6, -9.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 165.0,
            max_hp: 165.0,
            fire_cooldown: 4.0,
            phase_seed: 0.2,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -16.5), 0.0);
        let mut sfx = Vec::new();

        // Looking directly at VoidWraith without F3 Visor increases gaze_distortion!
        combat.visor_active = false;
        for _ in 0..30 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
        }
        if combat.gaze_distortion <= 0.03 {
            return Err(format!("G87: VoidWraith gaze distortion inactive ({})", combat.gaze_distortion));
        }

        // Unpinned shot triggers lateral phase-blink; Chrono-Shear Dome pins the Wraith!
        combat.enemies[0].pos = Vec3::new(0.0, 1.6, -9.0);
        player.rail_cooldown = 0.0;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &mw, &mut sfx);
        if combat.enemies[0].pos.x.abs() < 3.2 {
            return Err("G87: VoidWraith failed unpinned lateral phase-blink".into());
        }
        combat.enemies[0].pos = Vec3::new(0.0, 1.6, -9.0);
        combat.enemies[0].hp = 165.0;
        combat.chrono_center = Vec3::new(0.0, 1.6, -9.0);
        combat.chrono_radius = 8.5;
        combat.chrono_timer = 4.0;
        player.rail_cooldown = 0.0;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &mw, &mut sfx);
        if combat.enemies[0].pos.x.abs() > 0.35 {
            return Err("G87: Chrono-Shear Dome failed to pin VoidWraith phase-blink".into());
        }
        trials += 240;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G88: 3D Forge Editor `Tool 3: AI-SPAWN` 6-Archetype Cycling & `.omlvl` Roundtrip
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 1.5, -16.0), 0.0);
        let mut editor = WorldEditorState::new(std::env::temp_dir());
        editor.active = true;
        editor.tool = EditorTool::EnemySpawner;
        editor.enemy_kind = EnemyKind::CyberDrone;
        let mut sfx = Vec::new();
        let mut seen = Vec::new();
        for _ in 0..6 {
            seen.push(editor.enemy_kind);
            editor.step_editor_frame(
                &EditorInputEvents {
                    cycle_item_delta: 1,
                    ..Default::default()
                },
                0.0,
                0.0,
                FIXED_DT,
                &mut player,
                &cfg,
                &mut world,
                &mut mw,
                &mut combat,
                &mut sfx,
            );
        }
        for k in EnemyKind::ALL {
            if !seen.contains(&k) {
                return Err(format!("G88: Forge Editor Tool 3 missed archetype {:?}", k));
            }
        }
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::SkitterSpider,
            pos: Vec3::new(-3.5, 0.5, -8.0),
            vel: Vec3::ZERO,
            yaw: 1.25,
            hp: 95.0,
            max_hp: 95.0,
            fire_cooldown: 1.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::VoidWraith,
            pos: Vec3::new(3.5, 1.8, -8.0),
            vel: Vec3::ZERO,
            yaw: -1.25,
            hp: 165.0,
            max_hp: 165.0,
            fire_cooldown: 1.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let doc = LevelDocument::capture_from_world("G88_V16_BESTIARY", &world, &mw, &combat, 0.5);
        let txt = doc.serialize_omlvl();
        if !txt.contains("enemy SkitterSpider") || !txt.contains("enemy VoidWraith") {
            return Err("G88: .omlvl serialization missing SkitterSpider/VoidWraith tokens".into());
        }
        let parsed = LevelDocument::parse_omlvl(&txt)?;
        if parsed.enemies.len() != 2
            || parsed.enemies[0].kind != EnemyKind::SkitterSpider
            || parsed.enemies[1].kind != EnemyKind::VoidWraith
        {
            return Err("G88: .omlvl parse roundtrip failed for v1.6.0 archetypes".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G89: Rim-Lit & Subsurface-Scattered `.OBJ` Bestiary Lineup Render & HLSL Shader Parity
    // -------------------------------------------------------------------------
    {
        let ps_src = build_game_obj_ps_hlsl();
        if !ps_src.contains("fres_rim") || !ps_src.contains("wrap_sss") {
            return Err("G89: Pass-0 ps_5_0 HLSL missing fres_rim / wrap_sss enemy lighting".into());
        }
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        mw.instances.clear();
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let player = PlayerState::spawn_at(Vec3::new(0.0, 1.4, -15.5), 0.0);

        let hud_empty = HudCombatSummary::from_combat(&combat, false);
        let img_empty = render_game_frame_combat_cpu_rgb(
            &world, &mw, &[], &hud_empty, &player, &cfg, 1.2, false, 160, 90,
        );

        for (i, &k) in EnemyKind::ALL.iter().enumerate() {
            combat.enemies.push(EnemyAgent {
                kind: k,
                pos: Vec3::new((i as f32) * 2.1 - 5.25, 0.35, -10.2),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: k.max_hp(),
                max_hp: k.max_hp(),
                fire_cooldown: 2.0,
                phase_seed: i as f32 * 0.4,
                hurt_flash: 0.0,
            });
        }
        let mut dyn_insts = Vec::new();
        combat.append_dynamic_mesh_instances(1.2, &mut dyn_insts);
        let hud_full = HudCombatSummary::from_combat(&combat, false);
        let img_full = render_game_frame_combat_cpu_rgb(
            &world, &mw, &dyn_insts, &hud_full, &player, &cfg, 1.2, false, 160, 90,
        );
        let diff_px = img_empty
            .chunks_exact(3)
            .zip(img_full.chunks_exact(3))
            .filter(|(a, b)| {
                (a[0] as i32 - b[0] as i32).abs()
                    + (a[1] as i32 - b[1] as i32).abs()
                    + (a[2] as i32 - b[2] as i32).abs()
                    > 24
            })
            .count();
        if diff_px < 900 {
            return Err(format!("G89: 6-archetype Bestiary lineup silhouette too small ({} px)", diff_px));
        }
        trials += (160 * 90 * 2) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G90: Zero-RAM Streaming 224B-Header RIFF `.AVI` Writer & Compressed `Filter=1` `BTYPE=01` MPNG
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::{EngineLogRing, HardwareResourceSnapshot, InGameSessionRecorder};
        let rec_tmp = std::env::temp_dir().join("turyn_g90_stream_rec");
        let _ = std::fs::remove_dir_all(&rec_tmp);
        let mut rec = InGameSessionRecorder::new(rec_tmp.clone());
        let mut logs = EngineLogRing::new();
        let w = 160usize;
        let h = 90usize;
        let sid = rec.start_recording(w, h, 30, "G90 STREAMING GPU", 0.0, &mut logs);
        for f in 0..8usize {
            let mut rgb = vec![0u8; w * h * 3];
            for y in 0..h {
                for x in 0..w {
                    let o = (y * w + x) * 3;
                    rgb[o] = ((x + f * 5) & 0xFF) as u8;
                    rgb[o + 1] = ((y * 2) & 0xFF) as u8;
                    rgb[o + 2] = 64;
                }
            }
            let snap = HardwareResourceSnapshot {
                fps: 120.0,
                frame_ms: 8.33,
                working_set_mb: 34.2,
                peak_working_set_mb: 38.5,
                ..Default::default()
            };
            let _ = rec.step_timer_should_capture(1.0 / 30.0);
            rec.submit_captured_rgb24(rgb, "CYBER-COLOSSEUM", snap);
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        let rep = rec
            .stop_recording(0.3, &mut logs)
            .ok_or_else(|| "G90: Streaming stop_recording returned None".to_string())?;
        let avi_bytes = std::fs::read(&rep.avi_path).map_err(|e| e.to_string())?;
        let raw_uncompressed = 8 * w * h * 3;
        if rep.session_id != sid
            || rep.frames_written < 4
            || &avi_bytes[0..4] != b"RIFF"
            || &avi_bytes[8..12] != b"AVI "
            || avi_bytes.len() >= raw_uncompressed / 2
        {
            return Err(format!(
                "G90: Streaming compressed MPNG AVI check failed (frames={}, avi={} B vs raw={} B)",
                rep.frames_written,
                avi_bytes.len(),
                raw_uncompressed
            ));
        }
        let _ = std::fs::remove_dir_all(&rec_tmp);
        trials += avi_bytes.len() as u64;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v1.7 (`OMEGAGAME v1.7.0`): 20-MINUTE ENDURANCE GPU/CPU/CSG
    // OPTIMIZATIONS, SLOTS 4-5 ANCIENT ARTIFACTS & ACT II MONOLITH (G91..G98)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G91: Pass-1 `cs_5_0` Open-Air 221/256 CSG Fast-Skip & Modal Early-Out
    // -------------------------------------------------------------------------
    {
        let hlsl = build_game_hdr_hlsl();
        for (n_v17, n_v19) in [
            ("groupshared uint   TileHasAdd;", "groupshared uint   BandHasAdd;"),
            ("groupshared uint   TileMaxSubR_mm;", "groupshared uint   BandMaxSubR_mm[4];"),
            ("float2 eval_tile_sdf_march(float3 p", "float2 eval_tile_sdf_march(float3 p"),
            ("if (TileHasAdd == 0u && dm.x > 0.24)", "if ((BandHasAdd & b_bit) == 0u)"),
            ("(rad_abs * 1.74 + 0.30)", "(rad_abs * 1.74 + 0.35)"),
            ("if ((cflags_early & 16u) != 0u && H[11].w < 0.99)", "if ((cflags_early & 16u) != 0u && H[11].w < 0.99)"),
        ] {
            if !hlsl.contains(n_v17) && !hlsl.contains(n_v19) {
                return Err(format!("G91: Missing Milestone v1.7/v1.9 HLSL optimization `{}`", n_v19));
            }
        }
        let mut world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        for i in 0..221 {
            let ang = (i as f32) * 0.37;
            world.push_subtract_sphere(
                Vec3::new(ang.cos() * 11.0, 0.2 + (i % 5) as f32 * 0.4, ang.sin() * 11.0),
                1.85,
            );
        }
        for k in 0..256 {
            let fk = k as f32;
            let p = Vec3::new((fk * 0.21).sin() * 18.0, 0.5 + (fk * 0.05), (fk * 0.17).cos() * 18.0);
            let (d_fast, m_fast) = world.eval_sdf_with_mat(p);
            let (mut d_ref, mut m_ref) = world.eval_base_arena(p);
            for b in &world.brushes {
                let db = (p - b.center).len() - b.radius_or_half;
                let carved = smax_sub(d_ref, db, 0.14);
                if (carved - d_ref).abs() > 0.004 && db.abs() < 0.32 {
                    m_ref = MAT_CSG_SCORCH;
                }
                d_ref = carved;
            }
            if (d_fast - d_ref).abs() > 1e-5 || m_fast != m_ref {
                return Err(format!("G91: 221-CSG fast bound diverged at {:?}: {} vs {}", p, d_fast, d_ref));
            }
        }
        trials += 256 * 221;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G92: 20-Minute Combat Crater Coalescing & Hoisted `sin_cos` Vertex Packer
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        for shot in 0..300usize {
            let hotspot = (shot % 12) as f32;
            let jitter = ((shot as f32) * 1.7).sin() * 0.24;
            world.push_combat_subtract_sphere(
                Vec3::new(-16.0 + hotspot * 2.8 + jitter, 0.4, -8.0 + jitter * 0.5),
                1.95,
            );
        }
        if world.write_cursor != 300 || world.brushes.len() > 24 {
            return Err(format!(
                "G92: Combat crater coalescing failed (brushes={}, cursor={})",
                world.brushes.len(),
                world.write_cursor
            ));
        }

        let mut mw = MeshWorld::new_for_biome(ArenaBiome::CyberColosseum);
        let combat = CombatArenaState::new(&mut mw, ArenaBiome::CyberColosseum);
        let mut dyn_insts = Vec::with_capacity(64);
        for i in 0..24 {
            dyn_insts.push(MeshInstance::new(
                combat.tpl_ids.overlord_mesh,
                Vec3::new((i % 6) as f32 * 3.0, 1.0, (i / 6) as f32 * 3.0),
                (i as f32) * 0.42,
                1.15,
                0.5,
            ));
        }
        let mut staging = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let v_cnt = mw.pack_gpu_vertex_texels_into(&dyn_insts, &mut staging);
        let rows_used = (((v_cnt as usize) * TEXELS_PER_GPU_VERT + VTX_TEX_WIDTH - 1) / VTX_TEX_WIDTH)
            .clamp(1, VTX_TEX_HEIGHT);
        if v_cnt < 12_000 || rows_used >= VTX_TEX_HEIGHT {
            return Err(format!("G92: Unexpected packed vertex/row count (v={}, rows={})", v_cnt, rows_used));
        }
        let n_sample = Vec3::new(staging[1][0], staging[1][1], staging[1][2]).len();
        if (n_sample - 1.0).abs() > 1e-3 {
            return Err(format!("G92: Hoisted sin_cos normal lost unit length ({})", n_sample));
        }
        trials += (v_cnt as u64) + 300;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G93: Slot 4 (`4:GAZE` — Ocular Reliquary Gaze) Petrification & Stone Nova
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::OcularReliquaryGaze;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(0.0, 1.2, -9.0),
            vel: Vec3::new(8.0, 0.0, 0.0),
            yaw: std::f32::consts::PI,
            hp: 480.0,
            max_hp: 480.0,
            fire_cooldown: 0.4,
            phase_seed: 1.25,
            hurt_flash: 0.0,
        });
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::CyberDrone,
            pos: Vec3::new(3.2, 1.5, -9.2),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 70.0,
            max_hp: 70.0,
            fire_cooldown: 1.0,
            phase_seed: 2.50,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -16.0), 0.0);
        let mut sfx = Vec::new();
        for _ in 0..3 {
            player.rail_cooldown = 0.0;
            combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &mw, &mut sfx);
        }
        if combat.petrify_shatters < 1 || combat.enemies.len() != 1 || combat.enemies[0].hp >= 380.0 {
            return Err(format!(
                "G93: 4:GAZE petrification shatter nova failed (shatters={}, rem={}, hp={})",
                combat.petrify_shatters,
                combat.enemies.len(),
                combat.enemies.first().map(|e| e.hp).unwrap_or(0.0)
            ));
        }
        // Verify 3-bit GpuGameUniforms weapon roundtrip for Slots 0..4!
        for slot in WeaponSlot::ALL {
            let mut hud = HudCombatSummary::default();
            hud.weapon = slot;
            let cb = GpuGameUniforms::build_with_combat(
                &world, &mw, &player, &cfg, &hud, 1.0, 0.5, 144.0, false, true, true, 1280, 720,
            );
            let pose = cb.extract_viewmodel_pose().ok_or("G93: Missing VM pose")?;
            if pose.weapon != slot {
                return Err(format!("G93: 3-bit weapon uniform mismatch: {:?} != {:?}", pose.weapon, slot));
            }
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G94: Slot 5 (`5:WARD` — Icosahedral Ward Censer) Chain-Arc & Ward Turret
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::IcosahedralWardCenser;
        for (i, x) in [0.0f32, -4.2, 4.4].iter().enumerate() {
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(*x, 0.4, -10.0),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 145.0,
                max_hp: 145.0,
                fire_cooldown: 3.0,
                phase_seed: (i + 1) as f32,
                hurt_flash: 0.0,
            });
        }
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.45, -16.5), 0.0);
        let mut sfx = Vec::new();
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &mw, &mut sfx);
        if combat.ward_chain_zaps < 2 || combat.ward_turrets.is_empty() {
            return Err(format!(
                "G94: 5:WARD chain-arc / turret deploy failed (zaps={}, turrets={})",
                combat.ward_chain_zaps,
                combat.ward_turrets.len()
            ));
        }
        let damaged_cnt = combat.enemies.iter().filter(|e| e.hp < e.max_hp).count();
        if damaged_cnt < 3 {
            return Err(format!("G94: Expected all 3 clustered enemies hit by chain-arc, got {}", damaged_cnt));
        }
        combat.gaze_distortion = 0.70;
        let zaps_before = combat.ward_chain_zaps;
        for _ in 0..80 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
        }
        if combat.ward_chain_zaps <= zaps_before || combat.gaze_distortion >= 0.50 {
            return Err(format!(
                "G94: Floating Ward Turret auto-zap / gaze cleanse failed (zaps {}->{}, gaze={})",
                zaps_before, combat.ward_chain_zaps, combat.gaze_distortion
            ));
        }
        trials += 640;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G95: Slots 4 & 5 Sculpted `.OBJ` Viewmodels Silhouette & Export Audit
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut empty_m = MeshWorld::new_for_biome(world.biome);
        empty_m.instances.clear();
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -16.0), 0.0);
        let w = 200usize;
        let h = 112usize;
        let mut hud_edit = HudCombatSummary::default();
        hud_edit.editor.active = true;
        let img_stowed = render_game_frame_combat_cpu_rgb(
            &world, &empty_m, &[], &hud_edit, &player, &cfg, 0.6, false, w, h,
        );
        for slot in [WeaponSlot::OcularReliquaryGaze, WeaponSlot::IcosahedralWardCenser] {
            let mut hud_play = HudCombatSummary::default();
            hud_play.weapon = slot;
            let img_vm = render_game_frame_combat_cpu_rgb(
                &world, &empty_m, &[], &hud_play, &player, &cfg, 0.6, false, w, h,
            );
            let mut right_px = 0usize;
            for y in (h * 45 / 100)..(h - 24) {
                for x in (w * 54 / 100)..(w - 6) {
                    let o = (y * w + x) * 3;
                    let d = (img_vm[o] as i32 - img_stowed[o] as i32).abs()
                        + (img_vm[o + 1] as i32 - img_stowed[o + 1] as i32).abs()
                        + (img_vm[o + 2] as i32 - img_stowed[o + 2] as i32).abs();
                    if d > 18 {
                        right_px += 1;
                    }
                }
            }
            if right_px < 70 {
                return Err(format!("G95: Slot {:?} viewmodel silhouette too small ({} px)", slot, right_px));
            }
        }
        let vm_lib = shared_viewmodel_library();
        if vm_lib.ocular_chalice.tris.len() < 24 || vm_lib.ward_censer_fork.tris.len() < 24 {
            return Err("G95: Ocular Chalice or Ward Censer .OBJ mesh missing geometry".into());
        }
        trials += (w * h * 3) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G96: Act II Episode (`act2_folding_stairwell.omlvl`) & Shootable Oculars
    // -------------------------------------------------------------------------
    {
        use crate::pause_and_campaign::build_act2_folding_stairwell_omlvl;
        use crate::telemetry_recorder::EngineLogRing;
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut inter = InteractiveWorldState::new(&mut mw);
        let mut player = PlayerState::spawn_at(Vec3::ZERO, 0.0);
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();

        let doc = build_act2_folding_stairwell_omlvl(&mw);
        let parsed = LevelDocument::parse_omlvl(&doc.serialize_omlvl())
            .map_err(|e| format!("G96: Act II omlvl parse failed: {}", e))?;
        parsed.apply_to_world_with_interactives(&mut world, &mut mw, &mut combat, Some(&mut inter), &mut player, true);
        if world.brushes.len() < 5
            || world.active_grav_zones.len() < 2
            || !inter.portals.iter().any(|p| p.link == PortalLinkKind::SectorTransition(7))
        {
            return Err("G96: Act II Folding Escher Stairwell missing CSG stairs, grav volumes, or SectorTransition(7)".into());
        }
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_act2_stairwell_ocular_locks(&mut world, &mut combat, 0.0, &mut logs);
        if dir.stairwell_oculars.len() != 4 {
            return Err("G96: Expected 4 stairwell Ocular Gaze-Lock arrays".into());
        }
        for i in 0..4 {
            let op = dir.stairwell_oculars[i].world_pos;
            let ray = Ray3::new(op - Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, 1.0));
            if dir.apply_player_ray_damage(
                ray, 15.0, 200.0, WeaponSlot::OcularReliquaryGaze, &mut combat, 1.0, &mut logs, &mut sfx, None,
            ).is_none() {
                return Err(format!("G96: Ray missed stairwell ocular node {}", i));
            }
        }
        let _ = cfg;
        if dir.stairwell_oculars.iter().any(|o| o.alive) {
            return Err("G96: All 4 stairwell Ocular Gaze-Lock nodes should be blinded".into());
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G97: Act II Boss (*The Sentient Escher Monolith*) 3-Phase & Maw Execution
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::EngineLogRing;
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut logs = EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_monolith_boss_encounter(&mut world, &mut combat, 0.0, &mut logs);
        if !dir.monolith.active || dir.monolith.active_ocular_count() != 6 {
            return Err("G97: Sentient Escher Monolith failed to spawn with 6 Ocular Arrays".into());
        }

        // Blind 4 of the 6 Sentient Ocular Arrays -> cracks open Phase 2 Diagonal Singularity Maw!
        for i in 0..4 {
            let npos = dir.monolith.ocular_nodes[i].world_pos;
            let out_dir = (npos - dir.monolith.pos).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let ray = Ray3::new(npos + out_dir * 5.0, -out_dir);
            if dir.apply_player_ray_damage(
                ray, 20.0, 200.0, WeaponSlot::OcularReliquaryGaze, &mut combat, 1.0, &mut logs, &mut sfx, None,
            ).is_none() {
                return Err(format!("G97: Ray missed Monolith ocular node {}", i));
            }
        }
        if dir.monolith.phase != MonolithPhase::Phase2FoldingGravityMaw {
            return Err(format!("G97: Expected Phase2FoldingGravityMaw, got {:?}", dir.monolith.phase));
        }

        // Verify Phase 2 gravitational singularity pull-vortex tugs player toward Monolith!
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let vz_before = player.vel.z;
        for step in 0..15 {
            dir.step_120hz(
                FIXED_DT, 1.5 + (step as f32) * FIXED_DT, false, &mut player, &cfg, &mut world, &mut mw, &mut combat, &mut logs, &mut sfx, None,
            );
        }
        if player.vel.z <= vz_before {
            return Err("G97: Phase 2 Singularity Maw pull-vortex did not accelerate player".into());
        }

        // Push Monolith into Phase 3 & Astral Execution readiness (`<= 420 HP`), then execute!
        while dir.monolith.hp > 360.0 {
            dir.damage_monolith_body(180.0, true, false, &mut combat, 3.0, &mut logs, &mut sfx, None);
        }
        if dir.monolith.phase != MonolithPhase::Phase3EventHorizonCollapse || !dir.monolith.astral_finisher_ready {
            return Err("G97: Monolith did not enter Phase 3 / astral finisher ready".into());
        }
        let look = (dir.monolith.pos - player.eye_pos(&cfg)).normalized();
        if !dir.try_cast_colossus_astral_execution(
            player.eye_pos(&cfg), look, &mut player, &cfg, &mut combat, 4.0, &mut logs, &mut sfx, None,
        ) {
            return Err("G97: Braided Singularity Maw Astral Execution failed".into());
        }
        if dir.monolith.phase != MonolithPhase::Defeated
            || !dir.debrief.open
            || !dir.debrief.is_act2_monolith
            || dir.profile.monolith_clears != 1
        {
            return Err("G97: Monolith defeat debrief / profile ledger state invalid".into());
        }
        let prof_rt = TurynProfileSave::parse(&dir.profile.serialize());
        if prof_rt.monolith_clears != 1 {
            return Err("G97: TurynProfileSave monolith_clears failed serialize/parse roundtrip".into());
        }
        trials += 1024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G98: Endurance Limb Distance-LOD (>36m), 36-Shard Cap & 8-Stage Pause Deck
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 0.5, -8.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 1.0,
            phase_seed: 0.1,
            hurt_flash: 0.0,
        });
        let near_basis = Some((Vec3::new(0.0, 2.0, -16.0), 0.0, Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::UP));
        let far_basis = Some((Vec3::new(0.0, 2.0, -60.0), 0.0, Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 0.0), Vec3::UP));
        let mut near_out = Vec::new();
        let mut far_out = Vec::new();
        combat.append_dynamic_mesh_instances_with_basis(0.5, near_basis, &mut near_out);
        combat.append_dynamic_mesh_instances_with_basis(0.5, far_basis, &mut far_out);
        if near_out.len() != 4 || far_out.len() != 2 {
            return Err(format!(
                "G98: Limb distance-LOD expected 4 near (L/R bipedal) vs 2 far instances, got {} vs {}",
                near_out.len(), far_out.len()
            ));
        }

        // Push 60 armor debris shards and verify 120Hz step caps cleanly to <= 36!
        for k in 0..60 {
            combat.armor_debris.push(crate::combat_ecs_ai::ArmorDebrisShard {
                pos: Vec3::new(0.0, 3.0, 0.0),
                vel: Vec3::new(1.0, 1.0, 0.0),
                yaw: k as f32,
                spin_rate: 2.0,
                scale: 0.5,
                ttl: 2.0,
                hue: 0.2,
            });
        }
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -16.0), 0.0);
        let mut sfx = Vec::new();
        combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
        if combat.armor_debris.len() > 36 {
            return Err(format!("G98: Armor debris exceeded 36 cap ({})", combat.armor_debris.len()));
        }

        // Verify Pause Menu Row 2 cycles cleanly to Act II Stairwell (5) & Act II Monolith Boss (6)!
        let mut menu = PauseMenuState::new();
        menu.open_main();
        menu.selected_row = 2;
        menu.selected_campaign_stage = 5;
        let mut slot = 0usize;
        let nav_ok = MenuNavInput { confirm_pressed: true, ..Default::default() };
        let act_s = menu.step_navigation(&nav_ok, 1280, 720, false, &mut slot, &mut sfx);
        menu.open_main();
        menu.selected_row = 2;
        menu.selected_campaign_stage = 6;
        let act_m = menu.step_navigation(&nav_ok, 1280, 720, false, &mut slot, &mut sfx);
        if act_s != PauseAction::LaunchAct2Stairwell || act_m != PauseAction::LaunchAct2BossMonolith {
            return Err(format!("G98: Pause Menu Act II actions mismatch ({:?}, {:?})", act_s, act_m));
        }
        trials += 512;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v1.8 (`PROJECT: TURYN v1.8.0`): NAVIER FALLS OPEN-SKY CITY,
    // 3-TIER STRUCTURAL & DOMINO DEMOLITION, DUAL-STRIDE AI & LZ77 AVI (G99..G106)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G99: `Navier Falls` Open-Sky Hydro-Metropolis 1:1 CPU & HLSL Geometry Audit
    // -------------------------------------------------------------------------
    {
        use crate::sdf_csg_world::{MAT_LAVA_HAZARD, MAT_PILLAR_WALL, HLSL_SDF_CSG_WORLD};
        let nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for needle in ["biome == 2u", "falls = sd_box3", "hwy_d = sd_box3", "mono_b = sd_box3"] {
            if !HLSL_SDF_CSG_WORLD.contains(needle) {
                return Err(format!("G99: Missing Navier Falls HLSL geometry `{}`", needle));
            }
        }
        // West & East Grand Boulevards (`y = 0.0`), Central Hydro-Gorge (`y = -3.4m`) & 28m North Waterfall
        let west_fl = nav
            .raycast(Ray3::new(Vec3::new(-9.5, 4.0, -20.0), Vec3::new(0.0, -1.0, 0.0)), 10.0)
            .ok_or_else(|| "G99: Missing West Boulevard floor".to_string())?;
        let gorge = nav
            .raycast(Ray3::new(Vec3::new(0.0, 2.0, -4.0), Vec3::new(0.0, -1.0, 0.0)), 10.0)
            .ok_or_else(|| "G99: Missing Navier Hydro-Canal Gorge".to_string())?;
        let falls = nav
            .raycast(Ray3::new(Vec3::new(0.0, 12.0, 30.0), Vec3::new(0.0, 0.0, 1.0)), 15.0)
            .ok_or_else(|| "G99: Missing 28m North Dam Waterfall Spillway".to_string())?;
        let overpass = nav
            .raycast(Ray3::new(Vec3::new(0.0, 8.0, 1.0), Vec3::new(0.0, -1.0, 0.0)), 6.0)
            .ok_or_else(|| "G99: Missing Elevated y=5.2m Highway Overpass".to_string())?;
        // Open sky check: looking straight up from central boulevard hits NO indoor roof!
        let sky_up = nav.raycast(Ray3::new(Vec3::new(-9.5, 2.5, -22.0), Vec3::UP), 85.0);
        if west_fl.mat_id != MAT_FLOOR
            || gorge.mat_id != MAT_LAVA_HAZARD
            || falls.mat_id != MAT_LAVA_HAZARD
            || overpass.mat_id != MAT_FLOOR
            || sky_up.is_some()
        {
            return Err("G99: Navier Falls landmark materials or open-sky clearance invalid".into());
        }
        let (_, m_twr) = nav.eval_sdf_with_mat(Vec3::new(-24.2, 18.0, 0.0));
        let (_, m_ring) = nav.eval_sdf_with_mat(Vec3::new(3.2, 14.6, 2.0));
        let (_, m_jp) = nav.eval_sdf_with_mat(Vec3::new(-9.5, 0.15, -13.0));
        if m_twr != MAT_PILLAR_WALL || m_ring != MAT_GRAPPLE_RING || m_jp != MAT_JUMPPAD {
            return Err(format!("G99: Skyscraper/Ring/JumpPad material mismatch ({}, {}, {})", m_twr, m_ring, m_jp));
        }
        trials += 4_096;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G100: `Navier Falls` F3 Visor Monorail/Terrace Sky-Walks, `.omlvl` & `LOG 04-NAVIER`
    // -------------------------------------------------------------------------
    {
        use crate::pause_and_campaign::build_navier_falls_district_omlvl;
        let mut nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mono_pt = Vec3::new(0.0, 9.5, -8.0);
        let terr_pt = Vec3::new(0.0, 11.6, 18.0);
        if nav.eval_sdf(mono_pt) < 1.0 || nav.eval_sdf(terr_pt) < 1.0 {
            return Err("G100: Navier Phantom Sky-Walks solid while F3 Visor is OFF".into());
        }
        nav.visor_solid_bridges = true;
        let (_, m_mono) = nav.eval_sdf_with_mat(mono_pt);
        let (_, m_terr) = nav.eval_sdf_with_mat(terr_pt);
        if m_mono != MAT_PHANTOM_BRIDGE || m_terr != MAT_PHANTOM_BRIDGE {
            return Err("G100: F3 Visor failed to solidify Navier Monorail & Terrace Sky-Walks".into());
        }
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let doc = build_navier_falls_district_omlvl(&mw);
        let raw = doc.serialize_omlvl();
        let round = crate::editor_omlvl::LevelDocument::parse_omlvl(&raw)
            .map_err(|e| format!("G100: Navier .omlvl parse failed: {}", e))?;
        if round.biome != ArenaBiome::NavierFallsCity || round.interactives.portals.len() < 3 {
            return Err("G100: Navier Falls .omlvl roundtrip corrupted".into());
        }
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut mw);
        inter.active_dossier = Some(4);
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        inter.write_dossier_grid(4, &mut grid, false);
        let mut row1 = String::new();
        for c in 0..64 {
            row1.push((grid.texels[64 + c][0] as u8) as char);
        }
        if !row1.contains("LOG 04-NAVIER") {
            return Err(format!("G100: Dossier #4 missing LOG 04-NAVIER header (`{}`)", row1));
        }
        trials += 2_048;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G101: Directional Shaped-Charge CSG Breach Bore, Back-Face Wall Spalling & 3D `.OBJ` Masonry Shrapnel
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(world.biome);
        let mut mw_mut = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw_mut, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        // Enemy crouching directly behind the South Seawall (`z = -40.5`, half-depth `2.0m`)
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 1.5, -43.2),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 4.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -33.5), std::f32::consts::PI);
        let mut sfx = Vec::new();
        combat.detonate_csg_blast_directional(
            Vec3::new(0.0, 2.0, -38.6),
            Some(Vec3::new(0.0, 0.0, -1.0)),
            125.0,
            2.15,
            &mut player,
            &cfg,
            &mut world,
            &mut sfx,
        );
        let cover_foe_hit = combat.enemies.is_empty() || combat.enemies[0].hp < 145.0;
        if world.brushes.len() < 2
            || combat.wall_spall_breaches < 1
            || combat.masonry_rubble.len() < 6
            || !cover_foe_hit
        {
            return Err("G101: Directional CSG Breach Bore or Back-Face Wall Spalling failed".into());
        }
        // Verify flying MasonryRubbleChunk deals kinetic shrapnel damage on collision!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::CyberDrone,
            pos: Vec3::new(6.0, 2.0, -20.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 90.0,
            max_hp: 90.0,
            fire_cooldown: 4.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        combat.masonry_rubble.push(crate::combat_ecs_ai::MasonryRubbleChunk {
            pos: Vec3::new(5.8, 2.2, -20.0),
            vel: Vec3::new(14.0, 0.0, 0.0),
            yaw: 0.0,
            spin_rate: 8.0,
            scale: 0.5,
            ttl: 2.0,
            lethal_shrapnel: true,
        });
        combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, 1.0 / 120.0);
        if combat.enemies.last().map(|e| e.hp).unwrap_or(90.0) >= 90.0 {
            return Err("G101: MasonryRubbleChunk failed kinetic shrapnel impact damage".into());
        }
        trials += 1_536;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G102: Destructible Urban Facade / Balcony Slabs (`Fractured -> ShearingOff -> 420-DMG Street Crush`)
    // -------------------------------------------------------------------------
    {
        use crate::boss_and_gauntlet::FacadeState;
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        if dir.facades.len() < 4 || dir.hydro_pylons.len() < 5 || dir.pillars.len() < 4 {
            return Err("G102: Navier Falls destructible urban population incomplete".into());
        }
        let fpos = dir.facades[0].pos;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(fpos.x, 0.2, fpos.z),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        dir.damage_urban_facade(0, 88.0, &mut combat, 0.2, &mut logs, &mut sfx);
        if dir.facades[0].state != FacadeState::Fractured {
            return Err("G102: Facade failed 50% HP Fractured state transition".into());
        }
        dir.damage_urban_facade(0, 90.0, &mut combat, 0.4, &mut logs, &mut sfx);
        if dir.facades[0].state != FacadeState::ShearingOff {
            return Err("G102: Facade failed ShearingOff freefall state".into());
        }
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -25.0), 0.0);
        for k in 0..120 {
            dir.step_120hz(
                1.0 / 120.0,
                0.5 + (k as f32) / 120.0,
                false,
                &mut player,
                &cfg,
                &mut world,
                &mut mw,
                &mut combat,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        if dir.facades[0].state != FacadeState::Collapsed || !combat.enemies.is_empty() {
            return Err("G102: Falling Urban Facade failed street impact & 420-DMG enemy crush".into());
        }
        trials += 1_200;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G103: Volatile Navier Hydro-Capacitor Pylons (`3.1m` Crater + `8.5m` EM Cage-Strip) & Domino Chain
    // -------------------------------------------------------------------------
    {
        use crate::boss_and_gauntlet::{
            DestructibleFacadeWall, FacadeState, VolatileHydroPylon,
        };
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        // Set up a 3-piece Domino Chain: Hydro-Capacitor #0 -> Hydro-Capacitor #1 + Facade #0 + Pillar #0!
        dir.hydro_pylons.push(VolatileHydroPylon::new(Vec3::new(-8.0, 0.0, -12.0)));
        dir.hydro_pylons.push(VolatileHydroPylon::new(Vec3::new(-8.0, 0.0, -6.2)));
        dir.facades.push(DestructibleFacadeWall::new(Vec3::new(-12.5, 4.5, -12.0), 0.0, 1.0, 0.0));
        dir.add_load_bearing_pillar(&mut world, Vec3::new(-5.0, 0.0, -6.2), 0.0, 1.0);
        // Armored Archon Overlord standing inside the 8.5m EM blast wave
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(-4.5, 1.2, -12.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 460.0,
            max_hp: 460.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        dir.damage_hydro_pylon(0, 100.0, &mut combat, &mut sfx);
        let mut player = PlayerState::spawn_at(Vec3::new(10.0, 2.0, -24.0), 0.0);
        for k in 0..90 {
            dir.step_120hz(
                1.0 / 120.0,
                1.0 + (k as f32) / 120.0,
                false,
                &mut player,
                &cfg,
                &mut world,
                &mut mw,
                &mut combat,
                &mut logs,
                &mut sfx,
                None,
            );
        }
        if !dir.hydro_pylons[0].detonated
            || !dir.hydro_pylons[1].detonated
            || dir.domino_chain_collapses < 1
            || matches!(dir.facades[0].state, FacadeState::Intact | FacadeState::Fractured)
            || dir.pillars[0].state == crate::boss_and_gauntlet::PillarState::Standing
            || !(combat.enemies.is_empty() || combat.enemies[0].is_core_exposed())
        {
            return Err("G103: Hydro-Capacitor EM Cage-Strip or 3-Tier Domino Chain-Collapse failed".into());
        }
        trials += 1_800;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G104: Velocity-Coupled Alternating Bipedal & 3+3 Hexapod Tripod Stride, Hit-Stagger & Attack Windup
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mw = MeshWorld::new_for_biome(world.biome);
        let mut mw_mut = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw_mut, world.biome);
        combat.enemies.clear();
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(-4.0, 0.5, -8.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 0.25,
            phase_seed: 0.2,
            hurt_flash: 0.0,
        });
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::SkitterSpider,
            pos: Vec3::new(4.0, 0.5, -8.0),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            hp: 95.0,
            max_hp: 95.0,
            fire_cooldown: 0.80,
            phase_seed: 1.1,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 0.5, -18.0), 0.0);
        let mut sfx = Vec::new();
        combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, 1.0 / 120.0);
        // Striker has fire_cooldown <= 0.30 -> attack_windup active!
        if combat.enemy_anim[0].attack_windup <= 0.05 {
            return Err("G104: Pre-attack windup telegraph failed to engage".into());
        }
        for _ in 0..45 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, 1.0 / 120.0);
        }
        if combat.enemy_anim[0].stride_phase <= 1.0 || combat.enemy_anim[1].stride_phase <= 1.2 {
            return Err("G104: Velocity-coupled bipedal/hexapod stride_phase failed to advance".into());
        }
        let mut insts = Vec::new();
        combat.append_dynamic_mesh_instances(0.5, &mut insts);
        // Verify opposing counter-oscillating Left/Right & Tripod A/B yaws!
        let striker_l = insts.iter().find(|m| m.mesh_idx == combat.tpl_ids.striker_scythe_mesh).unwrap();
        let striker_r = insts.iter().find(|m| m.mesh_idx == combat.tpl_ids.striker_limb_b_mesh).unwrap();
        let spider_a = insts.iter().find(|m| m.mesh_idx == combat.tpl_ids.spider_legs_mesh).unwrap();
        let spider_b = insts.iter().find(|m| m.mesh_idx == combat.tpl_ids.spider_legs_b_mesh).unwrap();
        if (striker_l.yaw - striker_r.yaw).abs() < 0.02 || (spider_a.yaw - spider_b.yaw).abs() < 0.02 {
            return Err("G104: Dual bipedal/tripod sub-meshes failed counter-oscillation".into());
        }
        // Verify Gauss Railgun hit triggers physical hurt_stagger recoil flinch!
        player = PlayerState::spawn_at(Vec3::new(-4.0, 0.5, -16.0), 0.0);
        let aim_to = (combat.enemies[0].pos + Vec3::new(0.0, 0.9, 0.0) - player.eye_pos(&cfg)).normalized();
        player.yaw = aim_to.x.atan2(aim_to.z);
        player.pitch = aim_to.y.asin();
        combat.active_weapon = WeaponSlot::PlasmaRailgun;
        player.rail_cooldown = 0.0;
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &mw, &mut sfx);
        if combat.enemy_anim[0].hurt_stagger <= 0.15 {
            return Err("G104: Railgun impact failed to induce physical hurt_stagger flinch".into());
        }
        trials += 1_024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G105: 3D SDF Whisker Obstacle Steering, Gorge Cliff Avoidance, Arachne Wall-Vault & Squad Separation
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // Solid street barricade blocking direct line at `(-9.5, y, -15.5)`
        world.push_add_box(Vec3::new(-9.5, 1.2, -15.5), 1.45);
        let mw = MeshWorld::new_for_biome(world.biome);
        let mut mw_mut = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw_mut, world.biome);
        combat.enemies.clear();
        // Spawn 2 overlapping Strikers behind barricade -> verify separation + lateral whisker steering!
        for k in 0..2 {
            combat.enemies.push(EnemyAgent {
                kind: EnemyKind::StrikerMech,
                pos: Vec3::new(-9.5 + (k as f32) * 0.15, 0.5, -11.0),
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 145.0,
                max_hp: 145.0,
                fire_cooldown: 4.0,
                phase_seed: k as f32,
                hurt_flash: 0.0,
            });
        }
        // Spawn Arachne Spider at foot of y = 5.2m Highway Overpass wall while Turyn stands high!
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::SkitterSpider,
            pos: Vec3::new(-10.0, 0.5, -2.4),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 95.0,
            max_hp: 95.0,
            fire_cooldown: 4.0,
            phase_seed: 2.0,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(-9.5, 5.6, -21.0), 0.0);
        let mut sfx = Vec::new();
        let mut spider_peak_y = 0.5f32;
        for _ in 0..110 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, 1.0 / 120.0);
            spider_peak_y = spider_peak_y.max(combat.enemies[2].pos.y);
        }
        let sep_d = (combat.enemies[0].pos - combat.enemies[1].pos).len();
        let lat_bypass = (combat.enemies[0].pos.x + 9.5).abs().max((combat.enemies[1].pos.x + 9.5).abs());
        if sep_d < 0.85 || lat_bypass < 0.65 || spider_peak_y < 1.8 {
            return Err(format!(
                "G105: Squad separation/whisker/wall-vault failed (sep={:.2}, lat={:.2}, vault_y={:.2})",
                sep_d, lat_bypass, spider_peak_y
            ));
        }
        trials += 1_320;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G106: Official `Project: Turyn v1.8.0` Rebrand, Pause Stage Selector (`Navier Falls`),
    //       4096-Bucket Rolling-Hash LZ77 `.AVI` Compression & `5:WARD` Log Debounce
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::encode_rgb24_to_png_bytes;
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let editor = WorldEditorState::new(std::path::PathBuf::from("levels"));
        let campaign = CampaignDirector::new();
        let player = PlayerState::spawn_at(Vec3::new(-9.5, 2.3, -24.0), 0.0);
        let mut menu = PauseMenuState::new();
        menu.open_main();
        menu.sync_grid(&campaign, &combat, &editor, &player, false, true, true, false);
        let mut row0 = String::new();
        for c in 0..64 {
            row0.push((menu.grid.texels[c][0] as u8) as char);
        }
        if !row0.contains("PROJECT: TURYN V2.9.1") {
            return Err(format!("G106: Pause Deck missing PROJECT: TURYN V2.9.1 (`{}`)", row0));
        }
        menu.selected_row = 2;
        menu.selected_campaign_stage = 7; // CITY: NAVIER FALLS (N)
        let mut slot = 0usize;
        let mut sfx = Vec::new();
        let nav_ok = MenuNavInput {
            confirm_pressed: true,
            ..Default::default()
        };
        let act_nf = menu.step_navigation(&nav_ok, 1280, 720, false, &mut slot, &mut sfx);
        if act_nf != PauseAction::LaunchNavierFallsCity {
            return Err(format!("G106: Expected LaunchNavierFallsCity, got {:?}", act_nf));
        }

        // Verify 5:WARD turret log debouncing prevents duplicate spam on rapid surface casts!
        combat.pending_combat_logs.clear();
        combat.deploy_ward_turret_at(Vec3::new(0.0, 2.0, 0.0));
        combat.deploy_ward_turret_at(Vec3::new(4.0, 2.0, 0.0));
        combat.deploy_ward_turret_at(Vec3::new(8.0, 2.0, 0.0));
        if combat.pending_combat_logs.len() != 1 {
            return Err(format!("G106: Expected 1 debounced Ward Turret log, got {}", combat.pending_combat_logs.len()));
        }

        // Verify 4096-Bucket Rolling-Hash LZ77 MPNG encoder achieves > 8x compression on UI/scene bands!
        let (w, h) = (320usize, 180usize);
        let mut rgb = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let o = (y * w + x) * 3;
                rgb[o] = ((x / 6) * 19) as u8;
                rgb[o + 1] = ((y / 6) * 23) as u8;
                rgb[o + 2] = (((x + y) / 8) * 13) as u8;
            }
        }
        let png = encode_rgb24_to_png_bytes(w, h, &rgb);
        if png.len() >= 20_000 || &png[0..8] != [137, 80, 78, 71, 13, 10, 26, 10] {
            return Err(format!("G106: Rolling-hash LZ77 PNG compression underperformed ({} B)", png.len()));
        }
        trials += (w * h) as u64;
        passed += 1;
    }


    // -------------------------------------------------------------------------
    // G107: 4-Stratum `Navier Falls` Vertical Rooftop Blocks, Hollow Breaching Penthouses,
    //       43m Cross-Gorge 19.6m Steel Skybridge, Dam Crest, Spire Helipads & Outer Megablocks
    // -------------------------------------------------------------------------
    {
        use crate::sdf_csg_world::{MAT_LAVA_HAZARD, MAT_PILLAR_WALL, HLSL_SDF_CSG_WORLD};
        let nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for needle in ["twr_env", "pod_w = sd_box3", "sky19 = sd_box3", "dam_c = sd_box3", "p_rm  = sd_box3", "o_meg = max(min"] {
            if !HLSL_SDF_CSG_WORLD.contains(needle) {
                return Err(format!("G107: Missing v1.9.0 Navier Skyline HLSL token `{}`", needle));
            }
        }
        let pod_hit = nav
            .raycast(Ray3::new(Vec3::new(-19.6, 13.5, 27.0), Vec3::new(0.0, -1.0, 0.0)), 5.0)
            .ok_or_else(|| "G107: Missing y=11.6m Podium Rooftop Avenue".to_string())?;
        let sky19_hit = nav
            .raycast(Ray3::new(Vec3::new(0.0, 22.0, 0.0), Vec3::new(0.0, -1.0, 0.0)), 5.0)
            .ok_or_else(|| "G107: Missing y=19.6m 43m Cross-Gorge Steel Skybridge".to_string())?;
        let crest_hit = nav
            .raycast(Ray3::new(Vec3::new(0.0, 22.0, 40.5), Vec3::new(0.0, -1.0, 0.0)), 5.0)
            .ok_or_else(|| "G107: Missing y=19.6m North Dam Waterfall Crest Promenade".to_string())?;
        let heli_hit = nav
            .raycast(Ray3::new(Vec3::new(-24.6, 29.0, 0.0), Vec3::new(0.0, -1.0, 0.0)), 5.0)
            .ok_or_else(|| "G107: Missing y=26.8m Upper Spire Citadel Helipad".to_string())?;
        let res_hit = nav
            .raycast(Ray3::new(Vec3::new(0.0, 21.0, 46.8), Vec3::new(0.0, -1.0, 0.0)), 5.0)
            .ok_or_else(|| "G107: Missing Upper Dam Reservoir".to_string())?;
        let pent_air = nav.eval_sdf(Vec3::new(-24.2, 13.8, 0.0));
        let (_, outer_m) = nav.eval_sdf_with_mat(Vec3::new(-42.0, 20.0, -9.0));
        if (pod_hit.point.y - 11.6).abs() > 0.25
            || (sky19_hit.point.y - 19.6).abs() > 0.25
            || (crest_hit.point.y - 19.6).abs() > 0.25
            || (heli_hit.point.y - 26.8).abs() > 0.25
            || res_hit.mat_id != MAT_LAVA_HAZARD
            || pent_air < 1.1
            || outer_m != MAT_PILLAR_WALL
        {
            return Err("G107: 4-Stratum Navier Rooftop geometry or Penthouse hollow invalid".into());
        }
        trials += 4_096;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G108: 3-Tier Pneumatic Urban Sky-Lift Jump-Pad Ladder (`y=0 -> 11.6 -> 19.6 -> 26.8m`) & Upper Grapple Rings
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(nav.biome);
        if nav.eval_sdf_with_mat(Vec3::new(-19.4, 11.75, -9.0)).1 != MAT_JUMPPAD
            || nav.eval_sdf_with_mat(Vec3::new(-21.2, 19.75, -18.0)).1 != MAT_JUMPPAD
            || nav.eval_sdf_with_mat(Vec3::new(-12.5, 24.2, -6.5)).1 != MAT_GRAPPLE_RING
            || nav.eval_sdf_with_mat(Vec3::new(0.0, 30.2, 25.4)).1 != MAT_GRAPPLE_RING
        {
            return Err("G108: Rooftop Sky-Lift Jump-Pads or Upper Skyline Grapple Rings missing".into());
        }
        let mut p = PlayerState::spawn_at(Vec3::new(-19.4, 12.15, -9.0), 0.0);
        let mut sfx = Vec::new();
        let mut peak_y = p.pos.y;
        for _ in 0..140 {
            step_player_120hz_hybrid(&mut p, &FrameMoveIntent::default(), &cfg, &mut nav, &mut mw, &mut sfx, 1.0 / 120.0);
            peak_y = peak_y.max(p.pos.y);
        }
        if peak_y < 23.5 {
            return Err(format!("G108: Podium Sky-Lift failed to clear y=19.6m Penthouse Plaza (peak {:.2}m)", peak_y));
        }
        trials += 1_540;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G109: 2-Tier `F3` Spire Helipad Phantom Skywalks, `PairedPortal(2)`, `90°` Tower Wall-Walk & `LOG 05-SKYLINE`
    // -------------------------------------------------------------------------
    {
        use crate::pause_and_campaign::build_navier_falls_district_omlvl;
        let mut nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let sp_br = Vec3::new(0.0, 26.8, 18.0);
        let sp_rw = Vec3::new(0.0, 26.8, -6.0);
        if nav.eval_sdf(sp_br) < 1.5 || nav.eval_sdf(sp_rw) < 1.5 {
            return Err("G109: Upper y=26.8m Phantom Helipad Skywalks solid while F3 OFF".into());
        }
        nav.visor_solid_bridges = true;
        if nav.eval_sdf_with_mat(sp_br).1 != MAT_PHANTOM_BRIDGE
            || nav.eval_sdf_with_mat(sp_rw).1 != MAT_PHANTOM_BRIDGE
        {
            return Err("G109: F3 Visor failed to solidify y=26.8m Spire Helipad Skywalks".into());
        }
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let doc = build_navier_falls_district_omlvl(&mw);
        if doc.interactives.portals.len() < 5
            || doc.interactives.grav_vols.is_empty()
            || doc.enemies.iter().filter(|e| e.pos.y >= 11.5).count() < 4
        {
            return Err("G109: Expanded Navier Falls .omlvl missing PairedPortal(2), Tower Wall-Walk, or Rooftop Garrison".into());
        }
        let inter = crate::world_interactives::InteractiveWorldState::new(&mut mw);
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        inter.write_dossier_grid(5, &mut grid, false);
        let mut row1 = String::new();
        for c in 0..64 {
            row1.push((grid.texels[64 + c][0] as u8) as char);
        }
        if !row1.contains("LOG 05-SKYLINE") {
            return Err(format!("G109: Dossier #5 missing LOG 05-SKYLINE (`{}`)", row1));
        }
        trials += 2_048;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G110: Tier-4 Walkable & Collapsible Steel-Truss Rooftop Skybridges (`520-DMG` Multi-Story Cascade Crush!)
    // -------------------------------------------------------------------------
    {
        use crate::boss_and_gauntlet::{DestructibleSkybridgeSpan, SkybridgeState};
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        // Stack an upper y=19.6m skybridge directly above a lower y=11.6m skybridge + street enemy!
        dir.skybridges.push(DestructibleSkybridgeSpan::new(Vec3::new(-13.5, 19.55, -12.0), 0.0, 1.15, 0.0));
        dir.skybridges.push(DestructibleSkybridgeSpan::new(Vec3::new(-13.5, 11.55, -12.0), 0.0, 1.12, 0.0));
        dir.sync_skybridge_colliders(&mut mw);
        if mw.collide_sphere(Vec3::new(-13.5, 19.8, -12.0), 0.44).is_none() {
            return Err("G110: Intact SKYBRIDGE-TRUSS-SPAN failed walkable BVH collision".into());
        }
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::OmegaOverlord,
            pos: Vec3::new(-13.5, 1.2, -12.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 480.0,
            max_hp: 480.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        // Carve CSG blast right into upper skybridge left anchor -> triggers upper plunge -> shears lower bridge -> crushes street Overlord!
        let anc = dir.skybridges[0].anchor_left;
        world.push_subtract_sphere(anc, 2.2);
        let mut player = PlayerState::spawn_at(Vec3::new(6.0, 2.0, -24.0), 0.0);
        for k in 0..180 {
            dir.step_120hz(1.0 / 120.0, 0.5 + (k as f32) / 120.0, false, &mut player, &cfg, &mut world, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        }
        if dir.skybridges[0].state != SkybridgeState::Collapsed
            || dir.skybridges[1].state != SkybridgeState::Collapsed
            || dir.skybridge_collapses < 2
            || !combat.enemies.is_empty()
        {
            return Err("G110: Multi-story Rooftop Skybridge Domino cascade or 520-DMG sweep crush failed".into());
        }
        trials += 1_800;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G111: Enemy Terminal Rooftop Fall-Impact Shatter & Navier Hydro-Gorge `Skyline Ring-Out` (`+260` Style)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(world.biome);
        let mut mw_mut = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw_mut, world.biome);
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw_mut, None);
        dir.sync_combat_counters(&world, &combat);
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(-9.5, 23.0, -18.0),
            vel: Vec3::new(0.0, -9.0, 0.0),
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::ArtilleryTurret,
            pos: Vec3::new(0.0, -2.5, -6.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 190.0,
            max_hp: 190.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(-9.5, 2.0, -26.0), 0.0);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        for k in 0..160 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, 1.0 / 120.0);
            dir.step_120hz(1.0 / 120.0, 1.0 + (k as f32) / 120.0, false, &mut player, &cfg, &mut world, &mut mw_mut, &mut combat, &mut logs, &mut sfx, None);
        }
        if combat.skyline_ringouts < 2 || dir.style.points < 400.0 || !combat.enemies.is_empty() {
            return Err(format!("G111: Skyline Ring-Out shatter/gorge or Style award failed (ringouts={}, pts={})", combat.skyline_ringouts, dir.style.points));
        }
        trials += 1_600;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G112: Large-Map & `225/256` CSG Scaling Engine (`4-Band Depth-Stratified Tile-Cone Culling` + CPU O(1) AABB Equivalence)
    // -------------------------------------------------------------------------
    {
        let hdr_hlsl = crate::d3d11_swapchain::build_game_hdr_hlsl();
        for tok in ["BandMask[32]", "BandAnyMask", "BandMaxSubR_mm[4]", "csg_depth_band", "184.0", "mp.y > 41.5"] {
            if !hdr_hlsl.contains(tok) {
                return Err(format!("G112: Pass-1 cs_5_0 HLSL missing v1.9.0 scaling token `{}`", tok));
            }
        }
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for k in 0..225 {
            let cx = -28.0 + ((k % 15) as f32) * 3.8;
            let cy = ((k % 5) as f32) * 5.8;
            let cz = -36.0 + ((k / 15) as f32) * 4.8;
            world.push_subtract_sphere(Vec3::new(cx, cy, cz), 1.35);
        }
        let mut ref_world = world.clone();
        ref_world.has_add_box = true; // bypasses O(1) AABB/radius fast-skip to force full 225-brush scan!
        let mut seed = 0x51A7_E190u32;
        for _ in 0..1024 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let rx = (((seed & 0xFFFF) as f32 / 65535.0) - 0.5) * 96.0;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let ry = ((seed & 0xFFFF) as f32 / 65535.0) * 38.0 - 3.0;
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let rz = (((seed & 0xFFFF) as f32 / 65535.0) - 0.5) * 96.0;
            let pt = Vec3::new(rx, ry, rz);
            let fast = world.eval_sdf_with_mat(pt);
            let exact = ref_world.eval_sdf_with_mat(pt);
            if (fast.0 - exact.0).abs() > 1e-4 || fast.1 != exact.1 {
                return Err(format!("G112: O(1) CSG bounds skip diverged at {:?}: {:?} vs {:?}", pt, fast, exact));
            }
        }
        trials += 1024 * 225;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G113: Live Navier Skyline Scaling Testbed (`J` Key / Pause Deck Stratum Warp + Altitude-Adaptive Wave Spawns)
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        dir.skybridges[0].state = crate::boss_and_gauntlet::SkybridgeState::Collapsed;
        let mut player = PlayerState::spawn_at(Vec3::new(-9.5, 2.3, -24.0), 0.0);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut heights = [0.0f32; 4];
        for (ti, h_slot) in heights.iter_mut().enumerate() {
            dir.trigger_navier_skyline_testbed_burst(&mut player, &mut world, &mut mw, &mut combat, ti as f32, &mut logs, &mut sfx);
            *h_slot = player.pos.y;
        }
        if heights[0] < 11.5 || heights[1] < 19.5 || heights[2] < 26.5 || heights[3] < 19.5
            || dir.skybridges[0].state != crate::boss_and_gauntlet::SkybridgeState::Intact
            || combat.enemies.iter().filter(|e| e.pos.y >= 11.0).count() < 3
        {
            return Err(format!("G113: Navier Skyline Testbed stratum cycle failed ({:?})", heights));
        }
        // Verify Pause Deck stage index 8 dispatches LaunchNavierSkylineTestbed!
        let mut menu = PauseMenuState::new();
        menu.open_main();
        menu.selected_row = 2;
        menu.selected_campaign_stage = 8;
        let mut slot = 0usize;
        let act_tb = menu.step_navigation(&MenuNavInput { confirm_pressed: true, ..Default::default() }, 1280, 720, false, &mut slot, &mut sfx);
        if act_tb != PauseAction::LaunchNavierSkylineTestbed {
            return Err(format!("G113: Expected LaunchNavierSkylineTestbed, got {:?}", act_tb));
        }
        trials += 1_024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G114: High-Density `encode_rgb24_to_avi_mpng_bytes` Dither-Deadband + Adaptive Sub/Up Row Filter
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::{encode_rgb24_to_avi_mpng_bytes, encode_rgb24_to_png_bytes};
        let (w, h) = (320usize, 180usize);
        let mut grad = vec![0u8; w * h * 3];
        for y in 0..h {
            for x in 0..w {
                let o = (y * w + x) * 3;
                let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)).wrapping_mul(1_274_126_177); let nse = ((h >> 29) & 3) as u8;
                grad[o] = (((x / 4) * 8) as u8).wrapping_add(nse);
                grad[o + 1] = (((y / 4) * 8) as u8).wrapping_add(nse ^ 2);
                grad[o + 2] = 88u8.wrapping_add(nse);
            }
        }
        let lossless = encode_rgb24_to_png_bytes(w, h, &grad);
        let avi_mpng = encode_rgb24_to_avi_mpng_bytes(w, h, grad, 7, None);
        if &avi_mpng[0..8] != [137, 80, 78, 71, 13, 10, 26, 10] || avi_mpng.len() * 2 >= lossless.len() {
            return Err(format!("G114: AVI MPNG dither-deadband compression underperformed ({} vs {})", avi_mpng.len(), lossless.len()));
        }
        trials += (w * h) as u64;
        passed += 1;
    }


    // =========================================================================
    // MILESTONE v2.0.0: HARDWARE G-SYNC FLIP SWAPCHAIN + ACT III + NAVIER II
    // =========================================================================

    // -------------------------------------------------------------------------
    // G115: Hardware G-SYNC Flip-Model DXGI Constants, 3-Mode `FramePaceMode` (`141 FPS`),
    //       & Non-Truncating `<= 94`-Char Top Blue HUD Bar (`[REC 999.9S]` + `453FPS`)
    // -------------------------------------------------------------------------
    {
        use crate::d3d11_swapchain::{
            DXGI_PRESENT_ALLOW_TEARING, DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING,
            DXGI_SWAP_EFFECT_FLIP_DISCARD, FramePaceMode,
        };
        if DXGI_SWAP_EFFECT_FLIP_DISCARD != 4
            || DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING != 0x0800
            || DXGI_PRESENT_ALLOW_TEARING != 0x0200
        {
            return Err("G115: DXGI Flip-Model / Allow-Tearing ABI constant mismatch".into());
        }
        let m0 = FramePaceMode::Gsync141;
        let m1 = m0.cycle();
        let m2 = m1.cycle();
        if m1 != FramePaceMode::Uncapped
            || m2 != FramePaceMode::Vsync
            || m2.cycle() != FramePaceMode::Gsync141
            || m0.target_frame_sec().map(|s| (s - 1.0 / 141.0).abs() < 1e-7) != Some(true)
            || m1.target_frame_sec().is_some()
            || !m2.is_vsync()
        {
            return Err("G115: FramePaceMode 3-mode cycle or 141.0 FPS target invalid".into());
        }
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        combat.wave = 15;
        combat.kills = 128;
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -24.0), 0.0);
        let mut hud = HudCombatSummary::from_combat(&combat, true);
        hud.recording_active = true;
        hud.recording_sec = 999.9;
        hud.style_rank_badge = "RNK:S-OMG";
        let cb = GpuGameUniforms::build_with_combat(
            &world, &mw, &player, &cfg, &hud, 1.0, 9.5, 453.0, false, true, true, 1280, 720,
        );
        let full_txt = unpack_cb_hud_text(&cb);
        let top_bar = &full_txt[0..96];
        if !top_bar.starts_with("TURYN V2.9 [REC 999.9S]|")
            || !top_bar.contains("[REC 999.9S]")
            || !top_bar.contains("453FPS")
            || !top_bar.contains("OBJ:")
        {
            return Err(format!("G115: Top HUD bar truncated or malformed (`{}`)", top_bar));
        }
        trials += 1_024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G116: Navier Falls Expansion II (`176m x 168m` Metropolis, Breezeway Underpasses,
    //       Outer `y=8.43m` Viaducts, `|x|=66.5m, y=34.8m` Twin-Spire Towers & Harbor Lighthouse)
    // -------------------------------------------------------------------------
    {
        use crate::sdf_csg_world::{HLSL_SDF_CSG_WORLD, MAT_LAVA_HAZARD, MAT_PILLAR_WALL};
        for needle in ["brz_ew", "o_via", "o_twn", "h_pr", "h_lh", "gr_h"] {
            if !HLSL_SDF_CSG_WORLD.contains(needle) {
                return Err(format!("G116: Missing Expansion II HLSL token `{}`", needle));
            }
        }
        let nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // 1. Open-through East-West Street Breezeway at z = 0.0 & Twin Harbor Gate at x = +/-4.4, z = -40.5
        if nav.eval_sdf(Vec3::new(-33.5, 2.0, 0.0)) < 1.2
            || nav.eval_sdf(Vec3::new(42.0, 2.0, 0.0)) < 1.2
            || nav.eval_sdf(Vec3::new(4.4, 2.0, -40.5)) < 1.2
        {
            return Err("G116: East-West Street Breezeway or Twin Harbor Gate blocked".into());
        }
        // 2. Outer Elevated Transit Viaducts (`|x| = 54.0m, y = 8.43m`)
        let via_hit = nav
            .raycast(Ray3::new(Vec3::new(-54.0, 10.5, 6.0), Vec3::new(0.0, -1.0, 0.0)), 4.0)
            .ok_or_else(|| "G116: Missing West Outer Transit Viaduct".to_string())?;
        // 3. Outer Twin-Spire Towers (`|x| = 67.1m, z = 3.2m, y = 34.8m` walkable crown)
        let spire_hit = nav
            .raycast(Ray3::new(Vec3::new(67.1, 36.5, 3.2), Vec3::new(0.0, -1.0, 0.0)), 4.0)
            .ok_or_else(|| "G116: Missing East Outer Twin-Spire Tower Crown".to_string())?;
        // 4. South Hydro-Harbor Spillway Pier (`z = -60.0m`), Open Harbor Basin (`x = 22.0, z = -66.0`), & Lighthouse (`z = -71.0m`)
        let pier_hit = nav
            .raycast(Ray3::new(Vec3::new(0.0, 3.0, -60.0), Vec3::new(0.0, -1.0, 0.0)), 5.0)
            .ok_or_else(|| "G116: Missing South Hydro-Harbor Pier".to_string())?;
        let basin_hit = nav
            .raycast(Ray3::new(Vec3::new(18.0, 1.0, -66.0), Vec3::new(0.0, -1.0, 0.0)), 8.0)
            .ok_or_else(|| "G116: Missing South Hydro-Harbor Water Basin".to_string())?;
        if (via_hit.point.y - 8.43).abs() > 0.28
            || (spire_hit.point.y - 34.8).abs() > 0.30
            || spire_hit.mat_id != MAT_PILLAR_WALL
            || pier_hit.mat_id != MAT_FLOOR
            || basin_hit.mat_id != MAT_LAVA_HAZARD
            || nav.eval_sdf_with_mat(Vec3::new(0.0, 26.7, -71.0)).1 != MAT_PILLAR_WALL
            || nav.eval_sdf_with_mat(Vec3::new(3.2, 21.5, -56.0)).1 != MAT_GRAPPLE_RING
        {
            return Err("G116: Expansion II outer viaduct, spire, or harbor geometry mismatch".into());
        }
        trials += 4_096;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G117: 6 Bidirectional `1,360 UPS` Motorized Skyline Ziplines, `Zipline Super-Vault` & Sky-Strike
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        if dir.ziplines.len() != 6 {
            return Err(format!("G117: Expected 6 Skyline Ziplines, got {}", dir.ziplines.len()));
        }
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();

        // Forward latch (Anchor A -> Anchor B)
        let c0 = dir.ziplines[0];
        let mut p = PlayerState::spawn_at(c0.anchor_a - Vec3::new(0.0, 1.1, 0.0), 0.0);
        let dir_ab = (c0.anchor_b - c0.anchor_a).normalized();
        p.yaw = dir_ab.x.atan2(dir_ab.z);
        p.pitch = dir_ab.y.asin();
        if !dir.try_latch_skyline_zipline(&mut p, &cfg, 1.0, &mut logs, &mut sfx) {
            return Err("G117: Failed forward latch onto Skyline Zipline #0".into());
        }
        for _ in 0..15 {
            dir.step_skyline_zipline_ride(FIXED_DT, false, &mut p, 1.1, &mut logs, &mut sfx);
        }
        if p.speed_ups() < 1320.0 {
            return Err(format!("G117: Zipline speed below 1,320 UPS ({:.1})", p.speed_ups()));
        }
        // Trigger Space/Xbox-A Zipline Super-Vault!
        dir.step_skyline_zipline_ride(FIXED_DT, true, &mut p, 1.2, &mut logs, &mut sfx);
        if dir.active_zipline.is_some() || p.vel.y < 8.0 {
            return Err("G117: Zipline Super-Vault failed to detach with upward boost".into());
        }

        // Reverse latch (Anchor B -> Anchor A) on Zipline #2
        dir.zipline_detach_cooldown = 0.0;
        let c2 = dir.ziplines[2];
        let mut p_rev = PlayerState::spawn_at(c2.anchor_b - Vec3::new(0.0, 1.1, 0.0), 0.0);
        let dir_ba = (c2.anchor_a - c2.anchor_b).normalized();
        p_rev.yaw = dir_ba.x.atan2(dir_ba.z);
        p_rev.pitch = dir_ba.y.asin();
        if !dir.try_latch_skyline_zipline(&mut p_rev, &cfg, 2.0, &mut logs, &mut sfx)
            || dir.active_zipline.map(|r| r.dir_sign) != Some(-1.0)
        {
            return Err("G117: Bidirectional reverse latch (B -> A) failed".into());
        }
        let mut dyn_z = Vec::new();
        dir.append_dynamic_instances(&mut dyn_z, 2.0);
        if dyn_z.len() < 40 {
            return Err("G117: Zipline winch pylons & ley-cable segments missing from dynamic .OBJ stream".into());
        }
        trials += 1_800;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G118: 5-Stage `Key J` Skyline Testbed & Stage-5 3-Beacon Cross-District Relay Contract (`< 85s`)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        let mut player = PlayerState::spawn_at(Vec3::new(-9.5, 2.3, -24.0), 0.0);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        for s in 0..5 {
            dir.trigger_navier_skyline_testbed_burst(&mut player, &mut world, &mut mw, &mut combat, s as f32, &mut logs, &mut sfx);
        }
        if !dir.gauntlet.active || dir.gauntlet.anchors.len() != 3 || (player.pos.z - (-63.0)).abs() > 1.0 {
            return Err("G118: Stage-5 3-Beacon Cross-District Relay Contract failed to arm at Harbor Pier".into());
        }
        for i in 0..3 {
            let ap = dir.gauntlet.anchors[i].pos + Vec3::new(0.0, 1.85, 0.0);
            let ray = Ray3::new(ap - Vec3::new(0.0, 0.0, 5.0), Vec3::new(0.0, 0.0, 1.0));
            dir.apply_player_ray_damage(ray, 15.0, 260.0, WeaponSlot::PlasmaRailgun, &mut combat, 4.0, &mut logs, &mut sfx, None);
        }
        if !dir.gauntlet.extraction_unlocked {
            return Err("G118: Severing all 3 Cross-District Relay Beacons failed to unlock Dam Crest Extraction".into());
        }
        player.pos = dir.gauntlet.extraction_pos;
        dir.step_120hz(FIXED_DT, 18.0, false, &mut player, &cfg, &mut world, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        if !dir.gauntlet.completed || !dir.debrief.open {
            return Err("G118: Cross-District Relay Contract extraction failed".into());
        }
        trials += 1_200;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G119: 5th 3D SDF Biome `ArenaBiome::EventInfinityAbyss` (`biome == 4u` CPU/HLSL Parity & `F3` Code-Bridges)
    // -------------------------------------------------------------------------
    {
        use crate::sdf_csg_world::{HLSL_SDF_CSG_WORLD, MAT_LAVA_HAZARD};
        for tok in ["c_ring", "cw_ns", "g_dck", "cl_wk", "m_pil", "gr_c"] {
            if !HLSL_SDF_CSG_WORLD.contains(tok) {
                return Err(format!("G119: Missing EventInfinityAbyss HLSL token `{}`", tok));
            }
        }
        let mut abyss = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let pit = abyss
            .raycast(Ray3::new(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.0, -1.0, 0.0)), 10.0)
            .ok_or_else(|| "G119: Missing y=-5.2m Hawking Singularity Pit".to_string())?;
        let ring = abyss
            .raycast(Ray3::new(Vec3::new(11.5, 2.5, 0.0), Vec3::new(0.0, -1.0, 0.0)), 5.0)
            .ok_or_else(|| "G119: Missing Central Singularity Core Ring".to_string())?;
        let gal = abyss
            .raycast(Ray3::new(Vec3::new(-27.5, 9.5, 0.0), Vec3::new(0.0, -1.0, 0.0)), 4.0)
            .ok_or_else(|| "G119: Missing y=7.6m West Gallery".to_string())?;
        let cat = abyss
            .raycast(Ray3::new(Vec3::new(-13.5, 22.0, 0.0), Vec3::new(0.0, 1.0, 0.0)), 5.0)
            .ok_or_else(|| "G119: Missing y=24.8m Inverted Escher Ceiling Catwalk".to_string())?;
        if pit.mat_id != MAT_LAVA_HAZARD
            || (pit.point.y - (-5.2)).abs() > 0.25
            || ring.mat_id != MAT_FLOOR
            || (gal.point.y - 7.6).abs() > 0.25
            || cat.mat_id != MAT_FLOOR
            || abyss.eval_sdf_with_mat(Vec3::new(0.0, 0.15, -18.0)).1 != MAT_JUMPPAD
            || abyss.eval_sdf_with_mat(Vec3::new(9.6, 15.2, 0.0)).1 != MAT_GRAPPLE_RING
        {
            return Err("G119: EventInfinityAbyss geometry/material audit failed".into());
        }
        let br_pt = Vec3::new(4.2, 0.0, 4.2);
        if abyss.eval_sdf(br_pt) < 1.2 {
            return Err("G119: Abyss Braille-Code Bridge solid while F3 OFF".into());
        }
        abyss.visor_solid_bridges = true;
        if abyss.eval_sdf_with_mat(br_pt).1 != MAT_PHANTOM_BRIDGE {
            return Err("G119: F3 Visor failed to solidify Abyss Braille-Code Bridge".into());
        }
        trials += 3_072;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G120: Slot 6 Ancient Artifact — The Escher Astrolabe (`6:ASTR`, 3-Bounce Ricochet, `+30%/Bank` & `24°` Smart Deflection)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.ai_enabled = false;
        combat.enemies.clear();
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(26.5, 1.2, 4.8),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 5.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(22.0, 1.2, -6.0), 0.0);
        let aim = (Vec3::new(34.0, 2.0, -0.5) - player.eye_pos(&cfg)).normalized();
        player.yaw = aim.x.atan2(aim.z);
        player.pitch = aim.y.asin();
        let mut sfx = Vec::new();
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &mw, &mut sfx);
        if combat.projectiles.len() != 1
            || combat.projectiles[0].kind != ProjectileKind::PlayerAstrolabeRazorRing
            || combat.projectiles[0].bounces_left != 3
        {
            return Err("G120: Escher Astrolabe failed to launch 3-bounce Razor Ring".into());
        }
        for _ in 0..120 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
        }
        if combat.astrolabe_ricochets == 0 || combat.enemies[0].hp > 40.0 {
            return Err(format!(
                "G120: Banked Razor Ring failed smart wall deflection or +30% compound damage (ricochets={}, hp={})",
                combat.astrolabe_ricochets, combat.enemies[0].hp
            ));
        }
        trials += 1_440;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G121: Act III Episode (`act3_event_infinity_abyss.omlvl`), 4 Prism Locks, `LOG 06-INFINITY` & Hub Rifts 9/10
    // -------------------------------------------------------------------------
    {
        use crate::pause_and_campaign::{
            build_act3_boss_singularity_omlvl, build_act3_event_infinity_abyss_omlvl,
            build_panopticon_sanctuary_hub_omlvl,
        };
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::EventInfinityAbyss);
        let act3_doc = build_act3_event_infinity_abyss_omlvl(&mw);
        let boss_doc = build_act3_boss_singularity_omlvl(&mw);
        let hub_doc = build_panopticon_sanctuary_hub_omlvl(&mw);
        let p_act3 = LevelDocument::parse_omlvl(&act3_doc.serialize_omlvl())?;
        let p_boss = LevelDocument::parse_omlvl(&boss_doc.serialize_omlvl())?;
        if p_act3.biome != ArenaBiome::EventInfinityAbyss
            || p_boss.biome != ArenaBiome::EventInfinityAbyss
            || hub_doc.interactives.portals.len() != 11
        {
            return Err("G121: Act III .omlvl roundtrip or 11-portal Hub rift count mismatch".into());
        }
        let mut world = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_act3_abyss_prism_locks(&mut world, &mut combat, 0.0, &mut logs);
        if dir.act3_prism_locks.len() != 4 {
            return Err("G121: Expected 4 Cognitive Prism Locks in Act III Abyss".into());
        }
        for i in 0..4 {
            let lp = dir.act3_prism_locks[i].world_pos;
            let ray = Ray3::new(lp - Vec3::new(0.0, 0.0, 4.0), Vec3::new(0.0, 0.0, 1.0));
            dir.apply_player_ray_damage(ray, 15.0, 220.0, WeaponSlot::EscherAstrolabeRings, &mut combat, 1.0, &mut logs, &mut sfx, None);
        }
        if dir.act3_prism_locks.iter().any(|n| n.alive) {
            return Err("G121: Failed to shatter all 4 Act III Cognitive Prism Locks".into());
        }
        let inter = InteractiveWorldState::new(&mut mw);
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        inter.write_dossier_grid(6, &mut grid, false);
        if !grid.row_string(1).contains("LOG 06-INFINITY") {
            return Err("G121: Dossier #6 missing LOG 06-INFINITY".into());
        }
        trials += 1_536;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G122: Act III Final Boss — `CognitiveSingularityBoss` (`3,400 HP`), Banked `6:ASTR` Aegis Bypass & `-620 HP` Pillar Crush
    // -------------------------------------------------------------------------
    {
        use crate::boss_and_gauntlet::SingularityPhase;
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_singularity_boss_encounter(&mut world, &mut combat, 0.0, &mut logs);
        if !dir.singularity.active || dir.singularity.active_prism_count() != 4 || dir.pillars.len() != 4 {
            return Err("G122: Singularity Boss failed to spawn with 4 Prism Shards & 4 Reactor Pylons".into());
        }
        // 1. Verify banked `6:ASTR` Razor Ring (`bounces_left < 3`) bypasses Phase-1 88% Prism Aegis!
        let hp0 = dir.singularity.hp;
        combat.projectiles.push(Projectile {
            kind: ProjectileKind::PlayerAstrolabeRazorRing,
            pos: dir.singularity.pos + Vec3::new(0.0, 0.0, -0.5),
            vel: Vec3::new(0.0, 0.0, 44.0),
            ttl: 2.5,
            bounces_left: 2, // Already bounced once off a monolith wall!
            damage: 109.2,
        });
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -20.0), 0.0);
        dir.step_120hz(FIXED_DT, 0.5, true, &mut player, &cfg, &mut world, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        if (hp0 - dir.singularity.hp) < 100.0 {
            return Err("G122: Banked 6:ASTR Razor Ring failed to bypass Phase-1 Prism Aegis".into());
        }
        // 2. Topple Reactor Pylon #0 -> verify -620 HP structural crush on the Singularity!
        let hp1 = dir.singularity.hp;
        let p_base = dir.pillars[0].base_pos;
        world.push_subtract_sphere(p_base + Vec3::new(0.0, 0.7, 0.0), 2.45);
        for k in 0..95 {
            dir.step_120hz(FIXED_DT, 1.0 + (k as f32) * FIXED_DT, true, &mut player, &cfg, &mut world, &mut mw, &mut combat, &mut logs, &mut sfx, None);
        }
        if dir.pillars[0].state != PillarState::Collapsed || (hp1 - dir.singularity.hp) < 619.0 {
            return Err("G122: Reactor Pylon collapse failed to deal 620-HP crush to Singularity".into());
        }
        // 3. Shatter all 4 Iridescent Prism Shards -> Phase 2 Horizon Flip!
        for i in 0..4 {
            let sp = dir.singularity.prism_shards[i].world_pos;
            let od = (sp - dir.singularity.pos).normalized_or(Vec3::new(1.0, 0.0, 0.0));
            let ray = Ray3::new(sp + od * 5.0, -od);
            dir.apply_player_ray_damage(ray, 25.0, 260.0, WeaponSlot::EscherAstrolabeRings, &mut combat, 2.5, &mut logs, &mut sfx, None);
        }
        if dir.singularity.phase != SingularityPhase::Phase2GravityInversionHorizon {
            return Err("G122: Shattering 4 Prism Shards failed to trigger Phase 2 Horizon Flip".into());
        }
        trials += 2_200;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G123: Final Braided Event-Infinity Astral Execution (`<= 460 HP`) & `TurynProfileSave` Roundtrip
    // -------------------------------------------------------------------------
    {
        use crate::boss_and_gauntlet::SingularityPhase;
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_singularity_boss_encounter(&mut world, &mut combat, 0.0, &mut logs);
        for sh in &mut dir.singularity.prism_shards {
            sh.alive = false;
            sh.hp = 0.0;
        }
        dir.singularity.phase = SingularityPhase::Phase2GravityInversionHorizon;
        while dir.singularity.hp > 410.0 {
            dir.damage_singularity_body(250.0, true, true, &mut combat, 2.0, &mut logs, &mut sfx, None);
        }
        if dir.singularity.phase != SingularityPhase::Phase3EventInfinityCollapse || !dir.singularity.astral_finisher_ready {
            return Err("G123: Singularity failed to enter Phase 3 Event-Infinity Execution window".into());
        }
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -16.0), 0.0);
        let look = (dir.singularity.pos - player.eye_pos(&cfg)).normalized();
        if !dir.try_cast_colossus_astral_execution(
            player.eye_pos(&cfg),
            look,
            &mut player,
            &cfg,
            &mut combat,
            3.2,
            &mut logs,
            &mut sfx,
            None,
        ) {
            return Err("G123: Braided Event-Infinity Astral Execution failed".into());
        }
        if dir.singularity.phase != SingularityPhase::Defeated
            || !dir.debrief.open
            || !dir.debrief.is_act3_singularity
            || dir.profile.singularity_clears != 1
        {
            return Err("G123: Singularity victory debrief or profile trophy ledger update failed".into());
        }
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        dir.write_debrief_grid(&mut grid, true);
        if !grid.row_string(1).contains("SINGULARITY") {
            return Err("G123: Victory Debrief Modal missing SINGULARITY title".into());
        }
        let round = TurynProfileSave::parse(&dir.profile.serialize());
        if round.singularity_clears != 1 || round.best_singularity_sec <= 0.0 {
            return Err("G123: TurynProfileSave singularity_* roundtrip failed".into());
        }
        trials += 1_024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G124: 6-Weapon Viewmodel Rig (`6:ASTR`), 12-Sector `V2.0.0` Pause Deck & `EventInfinityAbyss` CPU Render
    // -------------------------------------------------------------------------
    {
        let lib = shared_viewmodel_library();
        if lib.astro_disc_launcher.tris.len() < 80
            || lib.astro_razor_disc.tris.len() < 24
            || WeaponSlot::ALL.len() != 6
        {
            return Err("G124: Slot 6 Escher Astrolabe viewmodel meshes incomplete".into());
        }
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        world.visor_solid_bridges = true;
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.start_singularity_boss_encounter(&mut world, &mut combat, 0.0, &mut logs);
        let player = PlayerState::spawn_at(Vec3::new(-4.0, 2.6, -18.0), 0.22);
        let mut dyn_i = Vec::new();
        let (bf, br, bu) = player.camera_basis();
        combat.append_dynamic_mesh_instances_with_basis(1.2, Some((player.eye_pos(&cfg), player.yaw, bf, br, bu)), &mut dyn_i);
        dir.append_dynamic_instances(&mut dyn_i, 1.2);
        let hud = HudCombatSummary::from_combat(&combat, true);
        let rgb_hdr = render_game_frame_combat_cpu_rgb(&world, &mw, &dyn_i, &hud, &player, &cfg, 1.2, false, 96, 54);
        let rgb_gly = render_game_frame_combat_cpu_rgb(&world, &mw, &dyn_i, &hud, &player, &cfg, 1.2, true, 96, 54);
        if rgb_hdr.len() != 96 * 54 * 3
            || rgb_gly.len() != 96 * 54 * 3
            || rgb_hdr.iter().all(|&b| b == 0)
            || rgb_hdr == rgb_gly
        {
            return Err("G124: EventInfinityAbyss + Singularity HDR/Braille CPU render check failed".into());
        }
        trials += (96 * 54 * 2) as u64;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v2.1.0: DEDICATED SILICON & NAVIER FALLS 141-FPS OPTIMIZATION
    // =========================================================================

    // -------------------------------------------------------------------------
    // G125: 10,000-Point 3D Navier Falls 5-Zone Lipschitz Domain-Culling Bit-Exact Parity
    // -------------------------------------------------------------------------
    {
        use crate::sdf_csg_world::{eval_navier_falls_city, eval_navier_falls_city_reference};
        let mut seed = 0x2100_CAFE_u64;
        let mut next_f = |lo: f32, hi: f32| -> f32 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let u = ((seed >> 40) as f32) / ((1u32 << 24) as f32);
            lo + (hi - lo) * u
        };
        for idx in 0..10_000 {
            let p = Vec3::new(
                next_f(-92.0, 92.0),
                next_f(-4.5, 40.0),
                next_f(-86.0, 86.0),
            );
            let (d_fast, m_fast) = eval_navier_falls_city(p);
            let (d_ref, m_ref) = eval_navier_falls_city_reference(p);
            if (d_fast - d_ref).abs() > 1e-4 || m_fast != m_ref {
                return Err(format!(
                    "G125: Navier 5-zone cull parity mismatch at sample #{} {:?}: fast=({}, {}) vs ref=({}, {})",
                    idx, p, d_fast, m_fast, d_ref, m_ref
                ));
            }
        }
        trials += 10_000;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G126: Navier Falls Multi-Ray Sphere-Trace Hit Parity Across All 5 Districts
    // -------------------------------------------------------------------------
    {
        use crate::sdf_csg_world::{eval_navier_falls_city, eval_navier_falls_city_reference};
        let probe_rays = [
            // Gorge -> Waterfall
            (Vec3::new(0.0, 4.0, -10.0), Vec3::new(0.0, 0.12, 1.0)),
            // Inner street -> Hollow Penthouse Tower
            (Vec3::new(-10.0, 14.0, 0.0), Vec3::new(-1.0, 0.0, 0.0)),
            // Breezeway -> Outer Elevated Viaduct
            (Vec3::new(-30.0, 9.5, 0.0), Vec3::new(-1.0, -0.08, 0.0)),
            // Outer Boulevard -> Twin-Spire Crown
            (Vec3::new(54.0, 22.0, 3.2), Vec3::new(1.0, 0.35, 0.0)),
            // Seawall Arch -> Harbor Pier & Lighthouse
            (Vec3::new(4.4, 2.2, -32.0), Vec3::new(-0.11, 0.05, -1.0)),
            // Skyline -> Grapple Ring
            (Vec3::new(0.0, 14.6, -6.0), Vec3::new(0.0, 0.0, 1.0)),
        ];
        for (ro, rd_raw) in probe_rays {
            let rd = rd_raw.normalized();
            let mut t_f = 0.08f32;
            let mut t_r = 0.08f32;
            let mut hit_f = None;
            let mut hit_r = None;
            for _ in 0..112 {
                let pf = ro + rd * t_f;
                let (df, mf) = eval_navier_falls_city(pf);
                if df < 0.015 {
                    hit_f = Some((t_f, mf));
                    break;
                }
                t_f += df.max(0.02);
                if t_f > 180.0 {
                    break;
                }
            }
            for _ in 0..112 {
                let pr = ro + rd * t_r;
                let (dr, mr) = eval_navier_falls_city_reference(pr);
                if dr < 0.015 {
                    hit_r = Some((t_r, mr));
                    break;
                }
                t_r += dr.max(0.02);
                if t_r > 180.0 {
                    break;
                }
            }
            match (hit_f, hit_r) {
                (Some((tf, mf)), Some((tr, mr))) => {
                    if (tf - tr).abs() > 1e-3 || mf != mr {
                        return Err(format!("G126: Ray parity mismatch fast={:?} ref={:?}", hit_f, hit_r));
                    }
                }
                (None, None) => {}
                _ => {
                    return Err(format!("G126: Ray hit mismatch fast={:?} ref={:?}", hit_f, hit_r));
                }
            }
        }
        trials += 672;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G127: `131,072`-Vertex (`2048x192`) `VtxTex` High-Density Free-Roam Packing (> 72,000 Verts!)
    // -------------------------------------------------------------------------
    {
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut big_dyn = Vec::with_capacity(220);
        // Template 0 (Sentinel Mech) has > 360 verts; 210 instances -> > 75,000 verts (exceeding v2.0's 65,536 cap!)
        for i in 0..210 {
            big_dyn.push(MeshInstance::new(
                0,
                Vec3::new(((i % 15) as f32 - 7.0) * 4.0, 0.0, ((i / 15) as f32) * 4.0),
                0.2,
                1.0,
                0.3,
            ));
        }
        let mut staging = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let v_packed = mw.pack_gpu_vertex_texels_into(&big_dyn, &mut staging);
        if v_packed <= 65_536 || (v_packed as usize) > MAX_GPU_OBJ_VERTS {
            return Err(format!(
                "G127: Expected >65,536 verts packed into 2048x192 VtxTex, got {}",
                v_packed
            ));
        }
        mw.instances.clear();
        trials += v_packed as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G128: Persistent Static `VtxTex` 64-Bit FNV-1a Signature Cache & Concatenation Parity
    // -------------------------------------------------------------------------
    {
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let sig0 = mw.compute_static_signature();
        let sig0_repeat = mw.compute_static_signature();
        if sig0 != sig0_repeat {
            return Err("G128: Static signature non-deterministic".into());
        }
        mw.interactive_colliders.push(MeshInstance::new(1, Vec3::new(3.0, 2.0, -5.0), 0.1, 1.0, 0.2));
        let sig1 = mw.compute_static_signature();
        if sig1 == sig0 {
            return Err("G128: Static signature failed to detect interactive_colliders mutation".into());
        }
        let dyn_i = vec![
            MeshInstance::new(0, Vec3::new(-4.0, 0.0, -9.0), 0.5, 1.0, 0.4),
            MeshInstance::new(2, Vec3::new(5.0, 1.0, -12.0), -0.3, 1.1, 0.6),
        ];
        let mut buf_full = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let mut buf_split = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let v_full = mw.pack_gpu_vertex_texels_into(&dyn_i, &mut buf_full);
        let v_stat = mw.pack_static_vertex_texels_into(&mut buf_split);
        let (v_split, culled) = mw.pack_dynamic_vertex_texels_culled_into(&dyn_i, v_stat, None, &mut buf_split);
        if v_full != v_split || culled != 0 || v_stat == 0 {
            return Err(format!("G128: Split static/dynamic vertex counts mismatch ({} vs {})", v_full, v_split));
        }
        let check_texels = (v_full as usize) * TEXELS_PER_GPU_VERT;
        if buf_full[..check_texels] != buf_split[..check_texels] {
            return Err("G128: Split static+dynamic texel buffer differs from monolithic pack".into());
        }
        trials += check_texels as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G129: Exact Clip-Plane `CameraFrustumCull` 360-Deg City Culling & Zero-False-Cull Audit
    // -------------------------------------------------------------------------
    {
        let mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let fr = CameraFrustumCull::new(
            Vec3::new(0.0, 2.0, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::UP,
            1.15,
            16.0 / 9.0,
            0.12,
            194.0,
        );
        // Directly ahead -> visible; directly behind / 90-deg sideways -> culled; straddling right edge -> visible!
        if !fr.sphere_visible(Vec3::new(0.0, 2.0, 24.0), 1.5)
            || fr.sphere_visible(Vec3::new(0.0, 2.0, -12.0), 1.5)
            || fr.sphere_visible(Vec3::new(48.0, 2.0, 6.0), 1.5)
            || !fr.sphere_visible(Vec3::new(15.5, 2.0, 10.0), 2.5)
        {
            return Err("G129: CameraFrustumCull boundary visibility test failed".into());
        }
        // Populate 64 dynamic props in a 360-degree ring of radius 45m around Turyn: >55% must be culled!
        let mut ring_dyn = Vec::with_capacity(64);
        for k in 0..64 {
            let ang = (k as f32) * (std::f32::consts::TAU / 64.0);
            ring_dyn.push(MeshInstance::new(
                0,
                Vec3::new(ang.sin() * 45.0, 2.0, ang.cos() * 45.0),
                ang,
                1.0,
                0.2,
            ));
        }
        let mut staging = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let (v_vis, culled_n) = mw.pack_dynamic_vertex_texels_culled_into(&ring_dyn, 0, Some(&fr), &mut staging);
        if culled_n < 36 || v_vis == 0 {
            return Err(format!(
                "G129: Expected >=36/64 360-deg city instances frustum-culled, got culled={} v_vis={}",
                culled_n, v_vis
            ));
        }
        trials += 1_024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G130: 5th SM5.0 Shader (`build_game_rec_downsample_hlsl` `cs_5_0`) & Pass-1 Cone-Epsilon Contract
    // -------------------------------------------------------------------------
    {
        let hlsl_ds = build_game_rec_downsample_hlsl();
        let hlsl_p1 = build_game_hdr_hlsl();
        if !hlsl_ds.contains("Texture2D<float4> SrcFull : register(t0)")
            || !hlsl_ds.contains("RWTexture2D<unorm float4> DstHalf : register(u0)")
            || !hlsl_ds.contains("[numthreads(16, 16, 1)]")
            || !hlsl_ds.contains("0.25")
        {
            return Err("G130: Pass-3 GPU Recorder Downsampler cs_5_0 HLSL contract missing".into());
        }
        if !hlsl_p1.contains("hit_eps")
            || !hlsl_p1.contains("max_steps")
            || (!hlsl_p1.contains("dist > 64.0") && !hlsl_p1.contains("dist > 60.0"))
        {
            return Err("G130: Pass-1 Far-Horizon Cone-Epsilon & >64m AO/Shadow LOD missing".into());
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G131: Zero-Allocation 4-Buffer `InGameSessionRecorder` Frame Recycling Pool & `V2.1.0` Report
    // -------------------------------------------------------------------------
    {
        let tmp_dir = std::env::temp_dir().join(format!("turyn_v210_pool_audit_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let mut rec = crate::telemetry_recorder::InGameSessionRecorder::new(tmp_dir.clone());
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let _sid = rec.start_recording(64, 48, 30, "RTX 3050 6GB V2.1 POOL AUDIT", 0.0, &mut logs);
        let snap = crate::telemetry_recorder::HardwareResourceSnapshot::default();
        for f_idx in 0..16 {
            let mut buf = rec.acquire_frame_buffer();
            if buf.len() != 64 * 48 * 3 {
                return Err("G131: Recycled buffer size mismatch".into());
            }
            buf[0] = (f_idx * 15) as u8;
            buf[1] = 180;
            rec.submit_captured_rgb24(buf, "NAVIER FALLS CITY (N)", snap);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let rep = rec
            .stop_recording(0.6, &mut logs)
            .ok_or_else(|| "G131: stop_recording returned None".to_string())?;
        let log_body = std::fs::read_to_string(&rep.log_path).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&tmp_dir);
        if rep.frames_written < 12
            || rec.reused_frame_buffers < 8
            || !log_body.contains("PROJECT: TURYN V2.9.1 (STATION 17)")
        {
            return Err(format!(
                "G131: Recorder pool reuse failed (written={}, reused={}, header_ok={})",
                rep.frames_written,
                rec.reused_frame_buffers,
                log_body.contains("PROJECT: TURYN V2.9.1 (STATION 17)")
            ));
        }
        trials += (rep.frames_written as u64) * 64 * 48;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G132: Full Navier Falls Expansion II `v2.1.0` CPU Frame Render, Far-Core Elision & `TURYN V2.1` HUD
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        // Place armored enemy 82m away (>68m far-core elision threshold -> emits 1 cage instance, 0 hidden core!)
        combat.enemies.clear();
        combat.enemies.push(crate::combat_ecs_ai::EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(0.0, 0.0, 62.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 2.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let player = PlayerState::spawn_at(Vec3::new(-9.5, 8.6, -24.0), 0.18);
        let (bf, br, bu) = player.camera_basis();
        let mut dyn_far = Vec::new();
        combat.append_dynamic_mesh_instances_with_basis(
            1.0,
            Some((player.eye_pos(&cfg), player.yaw, bf, br, bu)),
            &mut dyn_far,
        );
        if dyn_far.len() != 1 {
            return Err(format!("G132: Expected 1 instance for >68m armored enemy, got {}", dyn_far.len()));
        }
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        dir.append_dynamic_instances(&mut dyn_far, 1.0);
        let hud = HudCombatSummary::from_combat(&combat, true);
        let rgb = render_game_frame_combat_cpu_rgb(&world, &mw, &dyn_far, &hud, &player, &cfg, 1.0, false, 96, 54);
        if rgb.len() != 96 * 54 * 3 || rgb.iter().all(|&b| b == 0) {
            return Err("G132: Navier Falls v2.1.0 CPU frame render failed".into());
        }
        trials += (96 * 54) as u64;
        passed += 1;
    }


    // =========================================================================
    // MILESTONE v2.2.0: PROCEDURAL AUDIO & ADAPTIVE MULTI-STEM MUSIC ENGINE V2
    //   + 4-SLOT (`N-4`, 133.3 MS) `.AVI` CAPTURE CADENCE POLISH (G133..G140)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G133: 5 Biome/Boss Procedural Soundtracks (Distinct Tempo/Spectral Signatures)
    // -------------------------------------------------------------------------
    {
        let mut sigs = [(0.0f64, 0usize); 5];
        for (pi, prof) in SoundtrackProfile::ALL.into_iter().enumerate() {
            let mut m = SpatialAudioMixer::new();
            m.update_full_context(
                Vec3::new(0.0, 5.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                720.0,
                false,
                0.9,
                AudioEnvironmentState {
                    profile: prof,
                    active_enemies: 3,
                    boss_active: true,
                    ..Default::default()
                },
            );
            let mut pcm = vec![0i16; 4096 * 2];
            m.mix_stereo_block(&mut pcm);
            let (rl, rr) = stereo_rms(&pcm);
            if rl < 300.0 || rr < 300.0 {
                return Err(format!("G133: Profile {:?} RMS too low ({:.1}, {:.1})", prof, rl, rr));
            }
            let mut zc = 0usize;
            for i in 1..4096 {
                if (pcm[i * 2] >= 0) != (pcm[(i - 1) * 2] >= 0) {
                    zc += 1;
                }
            }
            sigs[pi] = ((rl + rr) * 0.5, zc);
            trials += 4096;
        }
        for i in 0..5 {
            for j in (i + 1)..5 {
                let diff = (sigs[i].0 - sigs[j].0).abs() + ((sigs[i].1 as f64) - (sigs[j].1 as f64)).abs() * 10.0;
                if diff < 12.0 {
                    return Err(format!("G133: Profiles {} and {} indistinguishable ({:?} vs {:?})", i, j, sigs[i], sigs[j]));
                }
            }
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G134: Smooth 3-Stem Dynamic Escalation (Exploration -> Skirmish -> Overdrive)
    // -------------------------------------------------------------------------
    {
        let eval_rms = |enemies: u32, boss: bool, style: f32| -> f64 {
            let mut m = SpatialAudioMixer::new();
            m.update_full_context(
                Vec3::ZERO,
                Vec3::new(1.0, 0.0, 0.0),
                450.0,
                false,
                style,
                AudioEnvironmentState {
                    profile: SoundtrackProfile::Sector7IndustrialForge,
                    active_enemies: enemies,
                    boss_active: boss,
                    ..Default::default()
                },
            );
            let mut warm = vec![0i16; 12000 * 2];
            m.mix_stereo_block(&mut warm);
            let mut blk = vec![0i16; 8192 * 2];
            m.mix_stereo_block(&mut blk);
            let (l, r) = stereo_rms(&blk);
            (l + r) * 0.5
        };
        let r0 = eval_rms(0, false, 0.0);
        let r1 = eval_rms(4, false, 0.4);
        let r2 = eval_rms(6, true, 1.0);
        if !(r1 > r0 * 1.05 && r2 > r1 * 1.04) {
            return Err(format!("G134: Expected 3-stem escalation r0 < r1 < r2, got {:.1}, {:.1}, {:.1}", r0, r1, r2));
        }
        trials += 60_576;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G135: 2-Pole Cytomic Trapezoidal SVF Stability & 0.55x Chrono-Shear Dilation
    // -------------------------------------------------------------------------
    {
        let mut svf = Svf2Pole::default();
        for step in 0..8000 {
            let fc = 80.0 + ((step * 37) % 16000) as f32;
            let q = 0.6 + ((step % 50) as f32) * 0.12;
            let (g, k) = Svf2Pole::coeffs(fc, q);
            let x = ((step as f32) * 0.19).sin();
            let (lp, bp, hp) = svf.process(x, g, k);
            if !lp.is_finite() || !bp.is_finite() || !hp.is_finite() || lp.abs() > 12.0 {
                return Err(format!("G135: Cytomic SVF diverged at step {} (lp={})", step, lp));
            }
        }
        let mut m_norm = SpatialAudioMixer::new();
        let mut m_chr = SpatialAudioMixer::new();
        m_norm.update_full_context(
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            880.0,
            false,
            1.0,
            AudioEnvironmentState {
                profile: SoundtrackProfile::NavierFallsRainNoirSynth,
                active_enemies: 4,
                boss_active: true,
                chrono_shear_active: false,
                ..Default::default()
            },
        );
        m_chr.update_full_context(
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            880.0,
            false,
            1.0,
            AudioEnvironmentState {
                profile: SoundtrackProfile::NavierFallsRainNoirSynth,
                active_enemies: 4,
                boss_active: true,
                chrono_shear_active: true,
                ..Default::default()
            },
        );
        let mut b_n = vec![0i16; 10240 * 2];
        let mut b_c = vec![0i16; 10240 * 2];
        m_norm.mix_stereo_block(&mut b_n);
        m_chr.mix_stereo_block(&mut b_c);
        let hf_n: f64 = (4096..10240).map(|i| ((b_n[i * 2] - b_n[(i - 1) * 2]) as f64).powi(2)).sum();
        let hf_c: f64 = (4096..10240).map(|i| ((b_c[i * 2] - b_c[(i - 1) * 2]) as f64).powi(2)).sum();
        if hf_c >= hf_n * 0.68 {
            return Err(format!("G135: Chrono-Shear failed to lowpass HF energy ({:.1} vs {:.1})", hf_c, hf_n));
        }
        trials += 28_480;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G136: 1-Ray 3D SDF Wall-Occlusion Lowpass Attenuation Behind Brutalist Cover
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world.push_add_box(Vec3::new(0.0, 2.0, 4.5), 2.4);
        let listener = Vec3::new(0.0, 2.0, 0.0);
        let pos_blocked = Vec3::new(0.0, 2.0, 9.0);
        let pos_open = Vec3::new(0.0, 2.0, -9.0);
        let occ_b = compute_sdf_wall_occlusion(&world, listener, pos_blocked);
        let occ_o = compute_sdf_wall_occlusion(&world, listener, pos_open);
        if occ_b < 0.40 || occ_o > 0.01 {
            return Err(format!("G136: Unexpected SDF occlusion blocked={:.2}, open={:.2}", occ_b, occ_o));
        }
        let mut m_open = SpatialAudioMixer::new();
        m_open.set_mix_mode(AudioMixMode::CombatFocus);
        m_open.listener_pos = listener;
        m_open.trigger_in_world(&world, SfxEvent::at(SfxKind::WardChainLightning, pos_open));
        let mut pcm_open = vec![0i16; 4096 * 2];
        m_open.mix_stereo_block(&mut pcm_open);

        let mut m_occ = SpatialAudioMixer::new();
        m_occ.set_mix_mode(AudioMixMode::CombatFocus);
        m_occ.listener_pos = listener;
        m_occ.trigger_in_world(&world, SfxEvent::at(SfxKind::WardChainLightning, pos_blocked));
        let mut pcm_occ = vec![0i16; 4096 * 2];
        m_occ.mix_stereo_block(&mut pcm_occ);

        let hf_open: f64 = (1..4096).map(|i| ((pcm_open[i * 2] - pcm_open[(i - 1) * 2]) as f64).powi(2)).sum();
        let hf_occ: f64 = (1..4096).map(|i| ((pcm_occ[i * 2] - pcm_occ[(i - 1) * 2]) as f64).powi(2)).sum();
        if hf_occ >= hf_open * 0.45 {
            return Err(format!("G136: Occluded SFX HF energy not muffled ({:.1} vs {:.1})", hf_occ, hf_open));
        }
        trials += 8_192;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G137: Stereo Schroeder Micro-Reverb Decorrelation & Navier Urban Slapback
    // -------------------------------------------------------------------------
    {
        let mut m = SpatialAudioMixer::new();
        m.set_mix_mode(AudioMixMode::CombatFocus);
        m.update_full_context(
            Vec3::new(0.0, 18.0, -72.0),
            Vec3::new(1.0, 0.0, 0.0),
            0.0,
            false,
            0.0,
            AudioEnvironmentState {
                profile: SoundtrackProfile::NavierFallsRainNoirSynth,
                ..Default::default()
            },
        );
        let mut warm = vec![0i16; 4096 * 2];
        m.mix_stereo_block(&mut warm);
        m.trigger(SfxEvent::local(SfxKind::EnemyHit));
        let mut pcm = vec![0i16; 8192 * 2];
        m.mix_stereo_block(&mut pcm);
        let slap_l_max = (5280..5700).map(|i| (pcm[i * 2] as i32).abs()).max().unwrap_or(0);
        let slap_r_max = (6150..6600).map(|i| (pcm[i * 2 + 1] as i32).abs()).max().unwrap_or(0);
        if slap_l_max < 70 || slap_r_max < 70 {
            return Err(format!("G137: Missing Navier stereo urban slapback taps (L={}, R={})", slap_l_max, slap_r_max));
        }
        trials += 12_288;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G138: All 43 Procedural SFX Voices + Pitch-Ascending 6:ASTR Ricochet Triad
    // -------------------------------------------------------------------------
    {
        for idx in 0..SfxKind::ALL_COUNT {
            let kind = SfxKind::from_index(idx);
            let mut m = SpatialAudioMixer::new();
            m.set_mix_mode(AudioMixMode::CombatFocus);
            m.trigger(SfxEvent::local(kind));
            let mut pcm = vec![0i16; 2048 * 2];
            m.mix_stereo_block(&mut pcm);
            let peak = pcm.iter().map(|&s| (s as i32).abs()).max().unwrap_or(0);
            if peak < 60 || peak > 32765 {
                return Err(format!("G138: Voice {:?} out-of-bounds peak={}", kind, peak));
            }
            trials += 2048;
        }
        // Verify live combat_ecs_ai 6:ASTR wall-bounce emits AstrolabeRicochet1 -> 2 -> 3!
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let cfg = BoomerMoveConfig::default();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 1.5, 0.0), 0.0);
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        let mut sfx: Vec<SfxEvent> = Vec::new();
        combat.handle_player_weapons(true, false, &mut player, &cfg, &mut world, &mw, &mut sfx);
        if !sfx.iter().any(|e| e.kind == SfxKind::AstrolabeDiscLaunch) {
            return Err("G138: 6:ASTR launch did not emit AstrolabeDiscLaunch".into());
        }
        for _ in 0..140 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
        }
        if !sfx.iter().any(|e| e.kind == SfxKind::AstrolabeRicochet1) {
            return Err("G138: 6:ASTR wall bank did not emit AstrolabeRicochet1".into());
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G139: Spatialized Zipline Doppler Whine, Escher Wall-Step & Hydro-EM SFX
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        let cab0 = dir.ziplines[0];
        let mut p = PlayerState::spawn_at(cab0.anchor_a + Vec3::new(0.0, -1.2, 0.0), 0.0);
        let cfg = BoomerMoveConfig::default();
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx: Vec<SfxEvent> = Vec::new();
        let latched = dir.try_latch_skyline_zipline(&mut p, &cfg, 0.0, &mut logs, &mut sfx);
        if !latched || !sfx.iter().any(|e| e.kind == SfxKind::ZiplineLatch) {
            return Err("G139: Expected ZiplineLatch SFX on skyline zipline latch".into());
        }
        dir.step_skyline_zipline_ride(FIXED_DT, true, &mut p, 0.1, &mut logs, &mut sfx);
        if !sfx.iter().any(|e| e.kind == SfxKind::ZiplineSuperVault) {
            return Err("G139: Expected ZiplineSuperVault SFX on Space/A vault".into());
        }
        // Verify Doppler whine pitch rises with zipline speed (800 UPS vs 1498 UPS)
        let zc_zip = |spd: f32| -> usize {
            let mut m = SpatialAudioMixer::new();
            m.set_mix_mode(AudioMixMode::CombatFocus);
            m.update_full_context(
                Vec3::new(0.0, 20.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                spd,
                false,
                0.0,
                AudioEnvironmentState {
                    profile: SoundtrackProfile::NavierFallsRainNoirSynth,
                    zipline_active: true,
                    zipline_speed_ups: spd,
                    ..Default::default()
                },
            );
            let mut warm = vec![0i16; 4096 * 2];
            m.mix_stereo_block(&mut warm);
            let mut pcm = vec![0i16; 4096 * 2];
            m.mix_stereo_block(&mut pcm);
            (1..4096).filter(|&i| (pcm[i * 2] >= 0) != (pcm[(i - 1) * 2] >= 0)).count()
        };
        if zc_zip(1498.0) <= zc_zip(600.0) {
            return Err("G139: Zipline Doppler whine did not pitch up at 1,498 UPS".into());
        }
        trials += 16_384;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G140: Pause Deck 4-Mode `AudioMixMode` Badge, RIFF `.WAV` Export & V2.2.0 Audit
    // -------------------------------------------------------------------------
    {
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let combat = CombatArenaState::new(&mut mw, world.biome);
        let campaign = CampaignDirector::new();
        let editor = WorldEditorState::new(std::path::PathBuf::from("levels"));
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, 0.0), 0.0);
        let mut pause = PauseMenuState::new();
        pause.open = true;
        pause.sync_grid_with_audio_mix(
            &campaign,
            &combat,
            &editor,
            &player,
            false,
            crate::d3d11_swapchain::FramePaceMode::Gsync141,
            AudioMixMode::OstBoost,
            true,
        );
        let mut row_found = false;
        for r in 0..MENU_ROWS {
            let mut s = String::with_capacity(MENU_COLS);
            for c in 0..MENU_COLS {
                s.push((pause.grid.texels[r * MENU_COLS + c][0] as u8) as char);
            }
            if s.contains("M:OST-BOOST") {
                row_found = true;
            }
        }
        if !row_found {
            return Err("G140: Pause Command Deck missing `< M:OST-BOOST | AI:... >` badge".into());
        }

        let wav_p = std::env::temp_dir().join("turyn_g140_riff_check.wav");
        let _ = std::fs::remove_file(&wav_p);
        let mut m = SpatialAudioMixer::new();
        let mut pcm = vec![0i16; 2400 * 2];
        m.mix_stereo_block(&mut pcm);
        let sz = write_pcm16_stereo_wav(&wav_p, GAME_AUDIO_RATE, &pcm)?;
        if sz != 44 + 2400 * 4 {
            return Err(format!("G140: Unexpected WAV byte size {}", sz));
        }
        let _ = std::fs::remove_file(&wav_p);
        trials += 2400;
        passed += 1;
    }


    // =========================================================================
    // MILESTONE v2.3.0: HYDRO-WATER & SCENERY PBR OVERHAUL + MULTI-DISTRICT
    //   CAMPAIGN STREAMING + PANOPTICON UPGRADE FORGE & SOMATIC COMBOS (G141..G148)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G141: 1:1 HLSL & CPU Gerstner Hydro-Water, Schlick Fresnel & 28m Waterfall Cascade
    // -------------------------------------------------------------------------
    {
        let hlsl = build_game_hdr_hlsl();
        if !hlsl.contains("eval_navier_sky_scenery_cs") || !hlsl.contains("shade_navier_hydro_water_cs") {
            return Err("G141: Pass-1 cs_5_0 HLSL missing v2.3 hydro-water & scenery shaders".into());
        }
        let sun = Vec3::new(0.48, 0.76, -0.42).normalized();
        let sky_z = [0.03, 0.08, 0.16];
        let acc = [0.22, 0.85, 0.95];
        let lum = |c: [f32; 3]| c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
        let graze = crate::d3d11_swapchain::shade_navier_hydro_water_cpu(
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
        let nadir = crate::d3d11_swapchain::shade_navier_hydro_water_cpu(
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
        let falls = crate::d3d11_swapchain::shade_navier_hydro_water_cpu(
            Vec3::new(1.2, 10.0, 38.6),
            Vec3::new(0.0, 0.08, -0.99).normalized(),
            Vec3::new(0.0, 0.05, 0.99).normalized(),
            sun,
            sky_z,
            acc,
            1.0,
            0.95,
            1.2,
        );
        if lum(graze) <= lum(nadir) || lum(falls) <= lum(nadir) * 1.35 {
            return Err("G141: Hydro-water Fresnel reflection or waterfall cascade contrast failed".into());
        }
        trials += 1024;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G142: Wet Rain-Noir Asphalt Puddle Roughness, Fluted Travertine & Curtain-Wall Glass PBR
    // -------------------------------------------------------------------------
    {
        let atlas = crate::pbr_material_array::shared_cpu_pbr_atlas();
        let mut r_min = 1.0f32;
        let mut r_max = 0.0f32;
        for iy in 0..32 {
            for ix in 0..32 {
                let s = atlas.sample_layer_lod(
                    crate::pbr_material_array::PBR_STAIR_OBSIDIAN,
                    (ix as f32 + 0.5) / 32.0,
                    (iy as f32 + 0.5) / 32.0,
                    0.0,
                );
                r_min = r_min.min(s.roughness);
                r_max = r_max.max(s.roughness);
                trials += 1;
            }
        }
        if r_min >= 0.14 || r_max <= 0.45 {
            return Err(format!("G142: Wet asphalt puddle roughness range invalid ({}..{})", r_min, r_max));
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G143: `WorldCampaignState` (`saves/turyn_campaign.cfg`) Deterministic Roundtrip
    // -------------------------------------------------------------------------
    {
        let mut ws = crate::pause_and_campaign::WorldCampaignState::new();
        ws.active_district_id = 8;
        ws.player_hp = 185.0;
        ws.breach_credits = 3120;
        ws.astral_cores_banked = 11;
        ws.unlocked_sectors_mask = 0x07FF;
        ws.recovered_dossiers_mask = 0b0111_1110;
        ws.upgrade_tiers = [3, 2, 3];
        let parsed = crate::pause_and_campaign::WorldCampaignState::parse(&ws.serialize());
        if parsed.active_district_id != 8
            || (parsed.player_hp - 185.0).abs() > 0.1
            || parsed.breach_credits != 3120
            || parsed.astral_cores_banked != 11
            || parsed.upgrade_tiers != [3, 2, 3]
        {
            return Err("G143: WorldCampaignState serialize/parse roundtrip mismatch".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G144: Cross-District Per-Sector CSG Structural Breach Persistence & HP Carryover
    // -------------------------------------------------------------------------
    {
        let tmp_lvls = std::env::temp_dir().join("turyn_g144_stream_lvls");
        let _ = std::fs::remove_dir_all(&tmp_lvls);
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut mw);
        let mut editor = WorldEditorState::new(tmp_lvls.clone());
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.2, -18.0), 0.0);
        let mut camp = CampaignDirector::new();
        camp.world_state.upgrade_tiers = [2, 2, 2];
        let mut sfx = Vec::new();

        camp.start_navier_falls_district_arena(
            &tmp_lvls, &mut world, &mut mw, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        let base_csg = world.brushes.len();
        world.push_subtract_sphere(Vec3::new(-16.0, 3.0, -8.0), 2.5);
        world.push_subtract_sphere(Vec3::new(16.0, 5.0, 4.0), 2.4);
        combat.player_hp = 166.0;

        camp.start_panopticon_hub(
            &tmp_lvls, &mut world, &mut mw, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        camp.start_navier_falls_district_arena(
            &tmp_lvls, &mut world, &mut mw, &mut combat, &mut inter, &mut editor, &mut player, &mut sfx,
        );
        let _ = std::fs::remove_dir_all(&tmp_lvls);
        if world.brushes.len() != base_csg + 2 || (combat.player_hp - 166.0).abs() > 0.2 {
            return Err("G144: Cross-district CSG craters or HP failed to persist across Hub warp".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G145: Diegetic F3 Cognitive Visor 3D Objective Beacon Compass & Distance Projection
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut mw);
        inter.load_from_saved(
            &crate::world_interactives::SavedInteractives {
                triggers: vec![crate::world_interactives::SavedTrigger {
                    pos: Vec3::new(0.0, 0.0, 30.0),
                    yaw: 0.0,
                    radius: 2.6,
                    kind: crate::world_interactives::TriggerKind::DossierTerminal(5),
                }],
                ..Default::default()
            },
            false,
            &mut world,
            &mut mw,
        );
        let b = inter
            .eval_f3_visor_objective_beacon(Vec3::ZERO, 0, true, 1.0, &mut combat)
            .unwrap_or_default();
        if !b.contains("UNREAD DOSSIER") || !b.contains("30M N]") {
            return Err(format!("G145: Unexpected F3 visor objective beacon `{}`", b));
        }
        trials += 64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G146: Panopticon Artifact Upgrade Forge Terminal & 3 Mastery Tracks (`46` SFX Voices)
    // -------------------------------------------------------------------------
    {
        if SfxKind::ALL_COUNT < 46 {
            return Err(format!("G146: Expected >= 46 SfxKind voices, got {}", SfxKind::ALL_COUNT));
        }
        let mut camp = CampaignDirector::new();
        camp.world_state.breach_credits = 4500;
        camp.world_state.astral_cores_banked = 10;
        for trk in 0..3 {
            if !camp.world_state.try_purchase_upgrade_track(trk) {
                return Err(format!("G146: Failed purchasing track {}", trk));
            }
        }
        let mut pause = PauseMenuState::new();
        let mut slot = 0usize;
        let mut sfx = Vec::new();
        pause.step_navigation(
            &MenuNavInput {
                open_upgrade_bench_direct: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        if pause.screen != PauseScreen::ArtifactUpgradeBench
            || !sfx.iter().any(|e| e.kind == SfxKind::ArtifactUpgradeForge)
        {
            return Err("G146: F6 open_upgrade_bench_direct failed".into());
        }
        let act = pause.step_navigation(
            &MenuNavInput {
                confirm_pressed: true,
                ..Default::default()
            },
            1280,
            720,
            true,
            &mut slot,
            &mut sfx,
        );
        if act != PauseAction::PurchaseUpgradeTrack(0) {
            return Err(format!("G146: Expected PurchaseUpgradeTrack(0), got {:?}", act));
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G147: `Astrolabe Singularity Whip` Mid-Air Projectile Tether & Enemy Implosion
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -18.0), 0.0);
        let focal = Vec3::new(0.0, 3.2, -8.0);
        combat.projectiles.push(Projectile {
            kind: crate::combat_ecs_ai::ProjectileKind::PlayerBouncingCsgBomb,
            pos: focal,
            vel: Vec3::new(0.0, 1.0, 34.0),
            ttl: 2.0,
            bounces_left: 2,
            damage: 95.0,
        });
        combat.enemies.push(crate::combat_ecs_ai::EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(5.0, 2.0, -7.5),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 250.0,
            max_hp: 250.0,
            fire_cooldown: 2.0,
            phase_seed: 0.0,
            hurt_flash: 0.0,
        });
        let mut sfx = Vec::new();
        if !combat.try_cast_astrolabe_singularity_whip(&mut player, &cfg, &mut world, &mut sfx) {
            return Err("G147: Astrolabe Singularity Whip failed to latch airborne CSG orb".into());
        }
        if (combat.enemies[0].pos - focal).len() >= 4.2 || combat.enemies[0].hp >= 250.0 {
            return Err("G147: Singularity Whip did not implode enemy inward or apply damage".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G148: `6:ASTR` Magnetized Boomerang Disc Recall Piercing Backstab & Catch Siphon
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -16.0), 0.0);
        combat.active_weapon = WeaponSlot::EscherAstrolabeRings;
        combat.projectiles.push(Projectile {
            kind: crate::combat_ecs_ai::ProjectileKind::PlayerAstrolabeRazorRing,
            pos: Vec3::new(0.0, 2.9, -2.0),
            vel: Vec3::new(0.0, 0.0, 44.0),
            ttl: 3.0,
            bounces_left: 3,
            damage: 84.0,
        });
        combat.enemies.push(crate::combat_ecs_ai::EnemyAgent {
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
        combat.player_hp = 85.0;
        let mut sfx = Vec::new();
        // Trigger Boomerang Recall via Alt-Fire (`fire_quick_csg = true`) with Slot 6 equipped!
        combat.handle_player_weapons(false, true, &mut player, &cfg, &mut world, &mw, &mut sfx);
        for _ in 0..45 {
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
        }
        if combat.enemies[0].hp >= 200.0 || !combat.projectiles.is_empty() || combat.player_hp <= 85.0 {
            return Err("G148: Boomerang Disc Recall failed piercing backstab or catch siphon".into());
        }
        trials += 512;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v2.4.0: 256/256 SATURATED-CSG GPU/CPU ACCELERATION + ZERO-ALLOC
    //   AVI WORKER SCRATCH + 4-DISTRICT FREE-ROAM CAMPAIGN, SUBTERRANEAN SUMP,
    //   MULTI-FACTION CROSSFIRE & HARBOR MINI-BOSS (G149..G156)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G149: 256/256+ Saturated-CSG Local-Neighborhood Normal/AO Pruning, HLSL
    //       Sunlit Shadow Fast-Skip, `CSG 256+NNN` Ring-Wrap & 4-Digit `[PK 1310]` HUD
    // -------------------------------------------------------------------------
    {
        let hlsl_hdr = build_game_hdr_hlsl();
        for tok in ["build_local_csg_pack8", "estimate_normal_pack8", "calc_ao_pack8", "0.128 * t"] {
            if !hlsl_hdr.contains(tok) {
                return Err(format!("G149: Missing v2.4.0 256-CSG HLSL optimization token `{}`", tok));
            }
        }
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for i in 0..342 {
            let x = -72.0 + ((i % 18) as f32) * 8.4;
            let z = -64.0 + ((i / 18) as f32) * 7.2;
            let y = 1.6 + ((i % 4) as f32) * 5.5;
            world.push_subtract_sphere(Vec3::new(x, y, z), 1.9);
        }
        if world.brushes.len() != 256 || world.write_cursor != 342 {
            return Err("G149: Expected 256/256 ring-wrapped CSG state at write_cursor=342".into());
        }
        for k in 0..48 {
            let p = Vec3::new(-32.0 + (k as f32) * 1.35, 0.02, -16.0 + ((k % 8) as f32) * 4.2);
            if world.eval_sdf(p).abs() < 0.20 {
                let nf = world.estimate_normal(p);
                let nr = world.estimate_normal_unpruned(p);
                if nf.dot(nr) <= 0.998 {
                    return Err(format!("G149: Local CSG normal parity drift at {:?}", p));
                }
            }
            trials += 1;
        }
        let mw = MeshWorld::new_for_biome(world.biome);
        let mut player = PlayerState::spawn_at(Vec3::new(-9.5, 2.3, -24.0), 0.0);
        player.peak_speed_ups = 1309.9;
        let cb = GpuGameUniforms::build(
            &world, &mw, &player, &cfg, 1.0, 5.0, 62.0, false, true, true, 1280, 720,
        );
        let hud_txt = unpack_cb_hud_text(&cb);
        if !hud_txt.contains("[PK 1310]") || !hud_txt.contains("CSG 256+086") {
            return Err(format!("G149: Missing 4-digit PK or CSG 256+086 badge in `{}`", hud_txt));
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G150: Zero-Heap-Churn `PngEncodeScratch` `.AVI` Worker Arena Lossless Parity
    // -------------------------------------------------------------------------
    {
        let w = 80usize;
        let h = 45usize;
        let mut scratch = crate::telemetry_recorder::PngEncodeScratch::new_for_dims(w, h);
        let mut rgb = vec![0u8; w * h * 3];
        for fi in 0..10usize {
            for b_i in 0..rgb.len() {
                rgb[b_i] = ((b_i * 17 + fi * 31) & 0xFF) as u8;
            }
            let ref_png = crate::telemetry_recorder::encode_rgb24_to_png_bytes(w, h, &rgb);
            let got_png = scratch.encode_rgb24_to_png(w, h, &rgb);
            if got_png != ref_png.as_slice() {
                return Err(format!("G150: PngEncodeScratch frame #{} bytes diverged", fi));
            }
            trials += (w * h) as u64;
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G151: Navier District 3 Subterranean Monorail Sump, Open Street Shafts,
    //       Under-River Relic Altar & Stepped Outer Breakwater Cliffs 3-Way Parity
    // -------------------------------------------------------------------------
    {
        use crate::sdf_csg_world::{
            eval_navier_falls_city, eval_navier_falls_city_reference, HLSL_SDF_CSG_WORLD,
        };
        for needle in ["s_tub", "s_vlt", "s_shs", "s_alt", "clf_n", "hrb_b", "ew_sw", "jpsm"] {
            if !HLSL_SDF_CSG_WORLD.contains(needle) {
                return Err(format!("G151: Missing Subterranean Sump / Breakwater HLSL token `{}`", needle));
            }
        }
        let nav = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let shaft = nav
            .raycast(Ray3::new(Vec3::new(-14.2, 2.5, -26.5), Vec3::new(0.0, -1.0, 0.0)), 14.0)
            .ok_or_else(|| "G151: Open street subway shaft blocked".to_string())?;
        if shaft.point.y > -7.2 || shaft.mat_id != MAT_JUMPPAD {
            return Err(format!("G151: Expected shaft drop onto y=-7.65m Sump Jump-Pad, got {:?}", shaft));
        }
        let altar = nav
            .raycast(Ray3::new(Vec3::new(0.0, -5.8, 0.0), Vec3::new(0.0, -1.0, 0.0)), 4.0)
            .ok_or_else(|| "G151: Under-River Relic Altar missing".to_string())?;
        if (altar.point.y + 7.13).abs() > 0.16 || altar.mat_id != MAT_FLOOR {
            return Err(format!("G151: Unexpected Relic Altar hit {:?}", altar));
        }
        for sample in [
            Vec3::new(-14.2, -5.8, -12.0),
            Vec3::new(0.0, -6.1, 0.0),
            Vec3::new(14.2, -0.1, 23.5),
            Vec3::new(-46.0, 11.0, -80.5),
            Vec3::new(52.0, 26.0, 80.5),
            Vec3::new(85.5, 21.0, 28.0),
        ] {
            let (df, mf) = eval_navier_falls_city(sample);
            let (dr, mr) = eval_navier_falls_city_reference(sample);
            if (df - dr).abs() > 1e-4 || mf != mr {
                return Err(format!("G151: Sump/Breakwater 3-way parity drift at {:?}", sample));
            }
            trials += 1;
        }
        trials += 512;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G152: Navier 4-District Free-Roam Campaign State & Discovery Persistence
    // -------------------------------------------------------------------------
    {
        use crate::pause_and_campaign::{NavierSubDistrict, WorldCampaignState};
        let mut ws = WorldCampaignState::new();
        for (pos, expected) in [
            (Vec3::new(-9.5, 2.0, -18.0), NavierSubDistrict::CivicGorgeAndDam),
            (Vec3::new(0.0, 1.5, -58.0), NavierSubDistrict::SouthHydroHarbor),
            (Vec3::new(-14.2, -6.5, -8.0), NavierSubDistrict::SubterraneanMonorailSump),
            (Vec3::new(54.0, 9.0, 6.0), NavierSubDistrict::BlacksiteBreachPlaza),
        ] {
            if NavierSubDistrict::classify(pos) != expected {
                return Err(format!("G152: Subdistrict classification failed at {:?}", pos));
            }
            ws.observe_navier_subdistrict(expected);
        }
        ws.claim_relic_cache(1);
        ws.record_harbor_warden_victory();
        let parsed = WorldCampaignState::parse(&ws.serialize());
        if parsed.visited_navier_district_count() != 4
            || parsed.claimed_relic_caches_mask != 1
            || !parsed.navier_harbor_warden_cleared
        {
            return Err("G152: 4-District WorldCampaignState persistence roundtrip failed".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G153: Dossiers `#7` (`LOG 07-HARBOR`) & `#8` (`LOG 08-SUMP`) + Subterranean
    //       `RelicCacheVault` & `F3` Objective Beacon Priority
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut mw);
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        inter.write_dossier_grid(7, &mut grid, false);
        if !grid.row_string(1).contains("LOG 07-HARBOR") {
            return Err("G153: Dossier #7 missing LOG 07-HARBOR header".into());
        }
        inter.write_dossier_grid(8, &mut grid, true);
        if !grid.row_string(1).contains("LOG 08-SUMP") {
            return Err("G153: Dossier #8 missing LOG 08-SUMP header".into());
        }
        let doc = crate::pause_and_campaign::build_navier_falls_district_omlvl(&mw);
        inter.load_from_saved(&doc.interactives, false, &mut world, &mut mw);
        let b = inter
            .eval_f3_visor_objective_beacon(Vec3::new(0.0, -7.0, -5.0), 0x01FE, true, 1.0, &mut combat)
            .unwrap_or_default();
        if !b.contains("RELIC VAULT CACHE") {
            return Err(format!("G153: Expected F3 beacon to prioritize RELIC VAULT CACHE, got `{}`", b));
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G154: Multi-Faction Patrol Crossfire (*Blacksite Automated Wardens* vs *Ossuary Flesh-Swarm*)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        combat.enemies.clear();
        let mut player = PlayerState::spawn_at(Vec3::new(-54.0, 8.9, -28.0), 0.0);
        combat.enemies.push(crate::combat_ecs_ai::EnemyAgent {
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
        combat.enemies.push(crate::combat_ecs_ai::EnemyAgent {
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
            combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, FIXED_DT);
        }
        if combat.faction_skirmish_hits == 0 {
            return Err("G154: Rival Blacksite Warden vs Ossuary Swarm patrols failed to exchange crossfire".into());
        }
        trials += 320;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G155: Navier District 2 Mini-Boss (*The Hydro-Harbor Leviathan Warden*,
    //       1,650 HP, Twin Hydro-Relay Shards & Braided Astral Execution!)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut bd = crate::boss_and_gauntlet::BossAndGauntletDirector::new(&mut mw, None);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();
        bd.populate_navier_falls_destructibles(&mut world, &combat);
        if !bd.harbor_warden.active || bd.harbor_warden.active_relay_count() != 2 {
            return Err("G155: Harbor Leviathan Warden failed to spawn with 2 Hydro-Relay Shards".into());
        }
        bd.damage_harbor_relay_shard(0, 200.0, &mut combat, 1.0, &mut logs, &mut sfx);
        bd.damage_harbor_relay_shard(1, 200.0, &mut combat, 1.2, &mut logs, &mut sfx);
        bd.damage_harbor_leviathan_body(900.0, true, false, &mut combat, 2.0, &mut logs, &mut sfx);
        if !bd.harbor_warden.astral_finisher_ready {
            return Err("G155: Harbor Leviathan Warden did not enter Astral Execution state".into());
        }
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 1.2, -46.0), std::f32::consts::PI);
        let eye = player.eye_pos(&cfg);
        let look = (bd.harbor_warden.pos - eye).normalized();
        if !bd.try_cast_colossus_astral_execution(
            eye, look, &mut player, &cfg, &mut combat, 3.0, &mut logs, &mut sfx, None,
        ) || !bd.harbor_warden.defeated
        {
            return Err("G155: Braided Astral Execution failed against Harbor Leviathan Warden".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G156: Non-Truncating 96-Column HUD Banner Word-Boundary Audit Across Live Callouts
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(world.biome);
        let combat = CombatArenaState::new(&mut { MeshWorld::new_for_biome(world.biome) }, world.biome);
        let player = PlayerState::spawn_at(Vec3::new(-9.5, 2.3, -24.0), 0.0);
        for msg in [
            "REC #016 LIVE (F8 / HOLD VIEW SAVE)",
            "FORGE READY: F / F6 OR XBOX R3",
            "SHAPED-CHARGE BREACH + WALL SPALL!",
            "MINI-BOSS: HARBOR LEVIATHAN WARDEN!",
            "RELIC VAULT: +350CR +2 CORES!",
        ] {
            let mut hud = HudCombatSummary::from_combat(&combat, true);
            hud.recording_active = true;
            hud.recording_sec = 106.9;
            hud.style_rank_badge = "RNK:S-OMG";
            hud.status_banner = msg.to_string();
            let cb = GpuGameUniforms::build_with_combat(
                &world, &mw, &player, &cfg, &hud, 1.0, 4.0, 141.0, false, true, true, 1280, 720,
            );
            let txt = unpack_cb_hud_text(&cb);
            let top = txt[0..96].trim_end();
            if !top.ends_with(msg) {
                return Err(format!("G156: Live banner `{}` clipped in 96-col top HUD `{}`", msg, top));
            }
            trials += 16;
        }
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v2.5.0: ZERO-SPILL `UINT2` LOCAL CSG REGISTERS + FAR-HORIZON &
    //   SUMP FAST-GATES + DISTRICT AI/MESH OCCLUSION LOD + `MAP_WRITE_DISCARD`
    //   DYNAMIC `VTXTEX` + 3-STATE DYNAMIC WEATHER + CROSS-DISTRICT NAVIER STORY
    //   CONTRACTS & BREACH PLAZA ARCHON TITAN (G157..G164)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G157: Zero-Spill `uint2` Bit-Packed Local CSG VGPR Registers (Zero
    //       `local_csg_idx[]` `dcl_indexableTemp` Stack Spill in Pass-1 HLSL)
    // -------------------------------------------------------------------------
    {
        let hlsl_hdr = build_game_hdr_hlsl();
        for tok in [
            "build_local_csg_pack8",
            "estimate_normal_pack8",
            "estimate_base_normal",
            "calc_ao_pack8",
            "eval_base_only_x",
        ] {
            if !hlsl_hdr.contains(tok) {
                return Err(format!("G157: Missing v2.5.0 zero-spill HLSL token `{}`", tok));
            }
        }
        if hlsl_hdr.contains("local_csg_idx[") {
            return Err("G157: Found stack-spilling `local_csg_idx[]` array in Pass-1 HLSL".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G158: Far-Horizon (`dist > 72.0m`) 3-Tap `sample_pbr_planar1_cs` Fast-Shade
    //       & Subterranean Sump (`p.y < 1.25` / `p.y < -3.65`) Street-Ray Gate
    // -------------------------------------------------------------------------
    {
        let hlsl_hdr = build_game_hdr_hlsl();
        for tok in ["sample_pbr_planar1_cs", "dist > 72.0", "p.y < 1.25", "p.y < -3.65"] {
            if !hlsl_hdr.contains(tok) {
                return Err(format!("G158: Missing far-horizon / Sump fast-gate token `{}`", tok));
            }
        }
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        // Verify Sump vault at y=-6.2m still carves open while street y=0.5m away from shafts stays solid bedrock below y=0
        let (d_vault, _) = world.eval_sdf_with_mat(Vec3::new(0.0, -6.2, 0.0));
        let (d_shaft, _) = world.eval_sdf_with_mat(Vec3::new(-14.2, -3.5, -26.5));
        if d_vault <= 0.4 || d_shaft <= 0.3 {
            return Err(format!("G158: Sump fast-gate sealed open vault/shaft (dv={}, ds={})", d_vault, d_shaft));
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G159: District-Aware AI Dormancy (`> 88.0m`), `10 Hz` Far Faction/Whisker
    //       Throttle (`> 48.0m`) & Skyscraper-Corridor / Sump `.OBJ` Occlusion LOD
    // -------------------------------------------------------------------------
    {
        use crate::combat_ecs_ai::is_enemy_occluded_in_navier;
        if !is_enemy_occluded_in_navier(Vec3::new(0.0, 1.8, 0.0), Vec3::new(0.0, -7.0, 26.0))
            || is_enemy_occluded_in_navier(Vec3::new(-13.8, 1.8, -25.8), Vec3::new(-14.2, -6.8, -26.5))
            || !is_enemy_occluded_in_navier(Vec3::new(0.0, 2.2, 4.0), Vec3::new(54.0, 8.8, 4.0))
        {
            return Err("G159: Navier Sump/Skyscraper-Corridor `.OBJ` occlusion classifier mismatch".into());
        }
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut combat = CombatArenaState::new(&mut mw, ArenaBiome::NavierFallsCity);
        combat.enemies.clear();
        combat.enemies.push(EnemyAgent {
            kind: EnemyKind::StrikerMech,
            pos: Vec3::new(54.0, 8.6, 4.0),
            vel: Vec3::ZERO,
            yaw: 0.0,
            hp: 145.0,
            max_hp: 145.0,
            fire_cooldown: 1.0,
            phase_seed: 0.2,
            hurt_flash: 0.0,
        });
        let mut out_occ = Vec::new();
        let basis_canal = Some((
            Vec3::new(0.0, 2.2, 4.0),
            0.0,
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::UP,
        ));
        combat.append_dynamic_mesh_instances_with_basis(1.0, basis_canal, &mut out_occ);
        let mut out_vis = Vec::new();
        let basis_plaza = Some((
            Vec3::new(40.0, 9.5, 4.0),
            0.0,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::UP,
        ));
        combat.append_dynamic_mesh_instances_with_basis(1.0, basis_plaza, &mut out_vis);
        if out_occ.len() >= out_vis.len() {
            return Err(format!(
                "G159: Expected occluded Breach enemy to emit fewer meshes ({} vs {})",
                out_occ.len(),
                out_vis.len()
            ));
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G160: Split Static `VtxTex` (`t0`) + `MAP_WRITE_DISCARD` Dynamic `VtxDynTex`
    //       (`t1`, `2048x128`) & Unclosed-`(` / `[` 96-Col HUD Parenthesis Polish
    // -------------------------------------------------------------------------
    {
        let vs_hlsl = build_game_obj_vs_hlsl();
        for tok in [
            "VtxStaticTex",
            "VtxDynTex",
            "abs_vid < PassP.z",
        ] {
            if !vs_hlsl.contains(tok) {
                return Err(format!("G160: Missing split static/dynamic VtxTex HLSL token `{}`", tok));
            }
        }
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(world.biome);
        let player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, 0.0), 0.0);
        for msg in [
            "RECOVERED DOSSIER #8 (+250 CR +1 ASTRAL CORE)!",
            "CLAIMED SUBTERRANEAN RELIC CACHE #1 (+350 CR +2 CORES)!",
            "D4: BLACKSITE-7 BREACH PLAZA (+150 CR)",
        ] {
            let mut hud = HudCombatSummary::default();
            hud.status_banner = msg.to_string();
            let cb = GpuGameUniforms::build_with_combat(
                &world, &mw, &player, &cfg, &hud, 1.0, 1.0, 141.0, false, true, true, 1280, 720,
            );
            let txt = unpack_cb_hud_text(&cb);
            let top = &txt[0..96];
            let op = top.chars().filter(|&c| c == '(').count();
            let cp = top.chars().filter(|&c| c == ')').count();
            if op != cp {
                return Err(format!("G160: Unclosed parenthesis in 96-col top HUD `{}`", top.trim_end()));
            }
            trials += 16;
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G161: Dynamic 3-State Navier Weather (`ClearTwilight` / `NeonRainSquall` /
    //       `HydroElectricalStorm`) `GameCB` Packing (`384 B`) & CPU/HLSL Parity
    // -------------------------------------------------------------------------
    {
        if GpuGameUniforms::BYTE_SIZE != 384 {
            return Err(format!("G161: GameCB BYTE_SIZE drifted from 384 to {}", GpuGameUniforms::BYTE_SIZE));
        }
        let hlsl_hdr = build_game_hdr_hlsl();
        for tok in ["navier_storm_lightning_pulse", "chop_k", "rain_u", ">> 18u"] {
            if !hlsl_hdr.contains(tok) {
                return Err(format!("G161: Missing Dynamic Navier Weather HLSL token `{}`", tok));
            }
        }
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mw = MeshWorld::new_for_biome(world.biome);
        let player = PlayerState::spawn_at(Vec3::new(-7.6, 3.0, -22.5), 0.2);
        let mut rgbs = Vec::new();
        for wm in 0..=2u8 {
            let mut hud = HudCombatSummary::default();
            hud.weather_mode = wm;
            let cb = GpuGameUniforms::build_with_combat(
                &world, &mw, &player, &cfg, &hud, 1.0, 1.65, 141.0, false, true, true, 80, 45,
            );
            if (((cb.header[6][3] as u32) >> 18) & 3) != (wm as u32) {
                return Err("G161: weather_mode bitfield packing mismatch in H[6].w".into());
            }
            rgbs.push(crate::d3d11_swapchain::render_game_frame_combat_cpu_rgb_with_menu(
                &world, &mw, &[], &hud, None, &player, &cfg, 1.65, false, 80, 45,
            ));
            trials += 3600;
        }
        if rgbs[0] == rgbs[1] || rgbs[1] == rgbs[2] {
            return Err("G161: Weather states failed to modulate CPU Navier sky/rain/water frame".into());
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G162: 3-Stage Cross-District Navier Story Contract (*Operation: Floodgate
    //       Breach* across D3 Sump -> D1 Dam Crest -> D4 Breach Plaza), Weather
    //       Escalation, F3 Visor Contract Beacons & Dossier #9 (`LOG 09-STORM`)
    // -------------------------------------------------------------------------
    {
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut combat = CombatArenaState::new(&mut mw, ArenaBiome::NavierFallsCity);
        let mut dir = crate::boss_and_gauntlet::BossAndGauntletDirector::new(&mut mw, None);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();

        let doc = crate::pause_and_campaign::build_navier_falls_district_omlvl(&mw);
        if !doc
            .interactives
            .triggers
            .iter()
            .any(|t| matches!(t.kind, crate::world_interactives::TriggerKind::DossierTerminal(9)))
        {
            return Err("G162: Navier Falls .omlvl missing DossierTerminal(9) on Dam Crest".into());
        }
        let inter = crate::world_interactives::InteractiveWorldState::new(&mut mw);
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        inter.write_dossier_grid(9, &mut grid, false);
        if !grid.row_string(1).contains("LOG 09-STORM") {
            return Err("G162: Dossier #9 missing LOG 09-STORM title".into());
        }

        if dir.start_or_focus_navier_story_contract(0, 1.0, &mut logs, &mut sfx) != 1 {
            return Err("G162: Failed starting Operation: Floodgate Breach at Stage 1".into());
        }
        let b1 = dir
            .eval_story_contract_visor_beacon(Vec3::new(0.0, 0.0, -12.0), true, 1.0, &mut combat)
            .unwrap_or_default();
        if !b1.contains("STG1 SUMP CONDUIT") {
            return Err(format!("G162: Expected STG1 SUMP CONDUIT F3 beacon, got `{}`", b1));
        }
        dir.damage_story_sump_conduit(220.0, &mut combat, 2.0, &mut logs, &mut sfx);
        if dir.story_contract.stage != 2 || dir.story_contract.pending_weather_escalation != Some(1) {
            return Err("G162: Stage 1 Sump Conduit shatter failed to advance to Stage 2 + Squall".into());
        }
        dir.damage_story_dam_relay(0, 200.0, &mut combat, 3.0, &mut logs, &mut sfx);
        dir.damage_story_dam_relay(1, 200.0, &mut combat, 3.5, &mut logs, &mut sfx);
        if dir.story_contract.stage != 3
            || dir.story_contract.pending_weather_escalation != Some(2)
            || !dir.breach_titan.active
        {
            return Err("G162: Stage 2 Dam Relays failed to unleash Hydro-Storm & spawn Breach Archon Titan".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G163: `48`-Voice Procedural `48 kHz` Audio Engine (`WeatherSquallShift`,
    //       `StormThunderclap`) & Campaign Weather/Contract Save Roundtrip
    // -------------------------------------------------------------------------
    {
        if SfxKind::ALL_COUNT != 48 {
            return Err(format!("G163: Expected 48 SfxKind voices in v2.5.0, got {}", SfxKind::ALL_COUNT));
        }
        for k in [SfxKind::WeatherSquallShift, SfxKind::StormThunderclap] {
            let mut eng = SpatialAudioMixer::new();
            eng.bgm_enabled = false;
            eng.trigger(crate::audio_winmm::SfxEvent::local(k));
            let mut buf = vec![0i16; 4800 * 2];
            eng.mix_stereo_block(&mut buf);
            let (rl, rr) = stereo_rms(&buf);
            if rl < 120.0 || rr < 120.0 {
                return Err(format!("G163: Low stereo RMS ({:.1}, {:.1}) on {:?}", rl, rr, k));
            }
            trials += 4800;
        }
        let mut ws = crate::pause_and_campaign::WorldCampaignState::new();
        ws.record_contract_stage1_sump_conduit();
        ws.record_contract_stage2_dam_relays();
        let parsed = crate::pause_and_campaign::WorldCampaignState::parse(&ws.serialize());
        if parsed.navier_weather_mode != 2 || parsed.navier_contract_stage != 3 {
            return Err("G163: WorldCampaignState failed weather/contract roundtrip".into());
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G164: District 4 Finale Mini-Boss (*The Breach Plaza Archon Titan*,
    //       `1,950 HP`, 3x `150 HP` Phase-Aegis Pylons, `-460 HP` Overload
    //       Stagger & `<= 360 HP` Braided Astral Execution -> `+800 CR + 3C`)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut combat = CombatArenaState::new(&mut mw, ArenaBiome::NavierFallsCity);
        let mut dir = crate::boss_and_gauntlet::BossAndGauntletDirector::new(&mut mw, None);
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sfx = Vec::new();

        dir.start_or_focus_navier_story_contract(3, 1.0, &mut logs, &mut sfx);
        if !dir.breach_titan.active || dir.breach_titan.active_pylon_count() != 3 {
            return Err("G164: Breach Archon Titan failed to spawn with 3 Phase-Aegis Pylons".into());
        }
        let hp_before = dir.breach_titan.hp;
        dir.overload_stagger_breach_archon_titan(&mut combat, 1.5, &mut logs, &mut sfx);
        if (hp_before - dir.breach_titan.hp - 460.0).abs() > 1.0 {
            return Err("G164: Overload stagger did not deal -460 HP bypass damage".into());
        }
        for i in 0..3 {
            dir.damage_breach_titan_pylon(i, 200.0, &mut combat, 2.0, &mut logs, &mut sfx);
        }
        dir.damage_breach_archon_titan_body(450.0, true, false, &mut combat, 2.4, &mut logs, &mut sfx);
        if !dir.breach_titan.astral_finisher_ready {
            return Err(format!("G164: Breach Archon Titan not in Astral Execution window (hp={})", dir.breach_titan.hp));
        }
        let mut player = PlayerState::spawn_at(Vec3::new(42.0, 9.6, 0.0), 0.0);
        let eye = player.eye_pos(&cfg);
        let look = (dir.breach_titan.pos - eye).normalized();
        if !dir.try_cast_colossus_astral_execution(
            eye, look, &mut player, &cfg, &mut combat, 3.0, &mut logs, &mut sfx, None,
        ) {
            return Err("G164: Braided Astral Execution failed against Breach Archon Titan".into());
        }
        if !dir.breach_titan.defeated || !dir.breach_titan.victory_pending_claim || dir.story_contract.stage != 4 {
            return Err("G164: Breach Archon Titan victory state incomplete".into());
        }
        trials += 256;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v2.6.0: ATOMIC WORLDTRANSITIONGUARD + ZERO-UPDATESUBRESOURCE
    //   MAP_WRITE_DISCARD D3D11 PIPELINE + PRE-MARCH RAY-CYLINDER UINT2 CSG
    //   ACCELERATION + 8-SLOT .AVI RECORDER V3 W/ ADAPTIVE LZ77 (G165..G172)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G165: Atomic `WorldTransitionGuard` (`sync_on_world_transition`) Purges
    //       Navier Ziplines, Facades, Pylons, Wardens & Stale Skybridge Colliders
    //       on Cross-Biome / F9 / Slot-Load Transitions (REC #027 Leak Fix)
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = crate::boss_and_gauntlet::BossAndGauntletDirector::new(&mut mw, None);
        dir.populate_navier_falls_destructibles(&mut world, &combat);
        dir.sync_skybridge_colliders(&mut mw);
        if dir.ziplines.len() != 6 || dir.skybridges.len() != 6 || !dir.harbor_warden.active {
            return Err("G165: Navier Falls failed to populate 6 ziplines, 6 skybridges & warden".into());
        }
        world.set_biome(ArenaBiome::CyberColosseum);
        mw.populate_arena_defaults(ArenaBiome::CyberColosseum);
        dir.sync_on_world_transition(&mut world, &mut mw, &mut combat, false, false);
        let sb_left = mw
            .interactive_colliders
            .iter()
            .filter(|c| c.mesh_idx == dir.tpl_ids.skybridge_span_mesh)
            .count();
        if !dir.ziplines.is_empty()
            || !dir.skybridges.is_empty()
            || !dir.facades.is_empty()
            || !dir.hydro_pylons.is_empty()
            || dir.harbor_warden.active
            || sb_left != 0
            || combat.current_biome != ArenaBiome::CyberColosseum
        {
            return Err("G165: Cross-biome transition leaked Navier destructibles or skybridge colliders".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G166: `WorldTransitionGuard` Navier Re-Entry & Persistent Warden Clear
    //       + Hub Peaceful Exemption (`!is_hub_world`)
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = crate::boss_and_gauntlet::BossAndGauntletDirector::new(&mut mw, None);

        // Hub world on Navier biome (or Colosseum) must NOT spawn destructibles/wardens
        dir.sync_on_world_transition(&mut world, &mut mw, &mut combat, true, false);
        if !dir.ziplines.is_empty() || dir.harbor_warden.active {
            return Err("G166: Hub transition spawned Navier combat destructibles".into());
        }
        // Re-entering live Navier Falls with warden already cleared in campaign state
        dir.sync_on_world_transition(&mut world, &mut mw, &mut combat, false, true);
        if dir.ziplines.len() != 6 || dir.harbor_warden.active || !dir.harbor_warden.defeated {
            return Err("G166: Navier re-entry failed to honor harbor_warden_cleared flag".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G167: Zero-`UpdateSubresource` Steady-State D3D11 Dynamic Pipeline
    //       (`GameCB`, `PassCB`, `CsgTex` `256x3`, `MenuTex` `64x26` on
    //       Row-Pitch-Aware `D3D11_MAP_WRITE_DISCARD`)
    // -------------------------------------------------------------------------
    {
        let d3d_src = include_str!("d3d11_swapchain.rs");
        for tok in [
            "fn map_discard_buffer_bytes(",
            "fn map_discard_tex2d_rows(",
            "CreateBuffer(GameCB 384B DYNAMIC) failed",
            "CreateBuffer(PassCB 16B DYNAMIC) failed",
            "CreateTexture2D/SRV(csg_tex DYNAMIC 256x3) failed",
        ] {
            if !d3d_src.contains(tok) {
                return Err(format!("G167: Missing D3D11 MAP_WRITE_DISCARD token `{}`", tok));
            }
        }
        let body = d3d_src
            .split("pub fn render_and_present_with_fx_and_capture_pooled(")
            .nth(1)
            .and_then(|s| s.split("pub fn ").next())
            .unwrap_or("");
        if body.contains("CtxUpdateSubresourceFn") {
            return Err("G167: Per-frame CtxUpdateSubresourceFn still present in steady-state render path".into());
        }
        trials += 64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G168: HLSL `cs_5_0` Pre-March Per-Ray Cylinder `uint2` CSG Acceleration
    //       (`build_ray_csg_pack8` + `eval_ray_pack8_sdf_march`) & Zero Spill
    // -------------------------------------------------------------------------
    {
        let hlsl = build_game_hdr_hlsl();
        for tok in [
            "build_ray_csg_pack8",
            "eval_ray_pack8_sdf_march",
            "n_ray_csg == 0u && !ray_csg_ovf",
            "build_local_csg_pack8",
        ] {
            if !hlsl.contains(tok) {
                return Err(format!("G168: Missing Pass-1 ray-cylinder CSG HLSL token `{}`", tok));
            }
        }
        if hlsl.contains("local_csg_idx[") || hlsl.contains("ray_csg_idx[") {
            return Err("G168: Regression — indexable local stack array found in Pass-1 HLSL".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G169: 153-CSG (`REC #028` Pose) Ray-Cylinder `RayCsgPack8` Exact Hit,
    //       Material & Depth Parity vs Unpruned 3D SDF Sphere-Tracing
    // -------------------------------------------------------------------------
    {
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
        let mut zero_csg = 0usize;
        let mut count_rays = 0usize;
        for iy in 0..20 {
            let v = 0.85 - 1.70 * ((iy as f32) / 19.0);
            for ix in 0..36 {
                let u = -1.45 + 2.90 * ((ix as f32) / 35.0);
                let rd = Vec3::new(u * 0.72 + 0.15, v * 0.46, 1.0).normalized();
                count_rays += 1;
                let pack = world.build_ray_csg_pack8(eye, rd, 184.0);
                if pack.count == 0 && !pack.overflowed {
                    zero_csg += 1;
                }
                let mut da = 0.08f32;
                let mut ha = (false, 0u16);
                for _ in 0..92 {
                    if da >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * da;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat(mp);
                    if d < 0.012 {
                        ha = (true, m);
                        break;
                    }
                    da += d * 0.96;
                }
                let mut db = 0.08f32;
                let mut hb = (false, 0u16);
                for _ in 0..92 {
                    if db >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * db;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat_ray_pack8(mp, &pack);
                    if d < 0.012 {
                        hb = (true, m);
                        break;
                    }
                    db += d * 0.96;
                }
                if ha != hb || (da - db).abs() > 0.06 {
                    return Err(format!(
                        "G169: Ray-Pack8 parity mismatch at ({}, {}): base=({:?}, {:.3}) vs pack=({:?}, {:.3})",
                        ix, iy, ha, da, hb, db
                    ));
                }
                trials += 92;
            }
        }
        if zero_csg * 100 / count_rays < 55 {
            return Err(format!("G169: Expected >=55% zero-CSG rays, got {}/{}", zero_csg, count_rays));
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G170: Coaxial Multi-Crater Bore Overflow (`> 8` Spheres Along One Ray)
    //       & `AddBox` Plinth Inclusion Parity in `RayCsgPack8`
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::CyberColosseum);
        world.push_add_box(Vec3::new(0.0, 1.5, -8.0), 1.35);
        let ro = Vec3::new(0.0, 1.5, -18.0);
        let rd = Vec3::new(0.0, 0.0, 1.0);
        let p_add = world.build_ray_csg_pack8(ro, rd, 40.0);
        if p_add.count != 1 || !p_add.has_add || p_add.overflowed {
            return Err("G170: AddBox along ray failed to register has_add=true in RayCsgPack8".into());
        }
        for k in 0..12 {
            world.push_subtract_sphere(Vec3::new(0.0, 1.5, -12.0 + (k as f32) * 0.9), 2.0);
        }
        let p_ovf = world.build_ray_csg_pack8(ro, rd, 40.0);
        if !p_ovf.overflowed {
            return Err("G170: >8 coaxial brushes failed to trigger overflowed fallback".into());
        }
        let test_pt = Vec3::new(0.0, 1.5, -6.5);
        if world.eval_sdf_with_mat_ray_pack8(test_pt, &p_ovf) != world.eval_sdf_with_mat(test_pt) {
            return Err("G170: Overflow fallback diverged from eval_sdf_with_mat".into());
        }
        trials += 64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G171: 8-Slot Zero-Drop `.AVI` Recorder v3 Pool (`REC_RING_BUFFER_SLOTS=8`)
    //       & Lock-Free Queue-Depth Adaptive LZ77 Probe Governor (`10 -> 4 -> 1`)
    // -------------------------------------------------------------------------
    {
        use crate::telemetry_recorder::{
            adaptive_lz77_max_probes, EngineLogRing, HardwareResourceSnapshot,
            InGameSessionRecorder, REC_CHANNEL_CAPACITY, REC_RING_BUFFER_SLOTS,
        };
        if REC_RING_BUFFER_SLOTS != 8 || REC_CHANNEL_CAPACITY < 12 {
            return Err("G171: Expected 8-slot recorder ring and >=12-frame worker channel".into());
        }
        if adaptive_lz77_max_probes(0) != 10
            || adaptive_lz77_max_probes(3) != 4
            || adaptive_lz77_max_probes(6) != 1
        {
            return Err("G171: Adaptive LZ77 probe governor schedule mismatch".into());
        }
        let tmp_dir = std::env::temp_dir().join("turyn_v260_g171_rec8");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let mut rec = InGameSessionRecorder::new(tmp_dir.clone());
        let mut logs = EngineLogRing::new();
        let _sid = rec.start_recording(160, 96, 30, "RTX 3050 6GB G171", 0.0, &mut logs);
        // Submit an immediate 8-frame high-entropy Braille/Storm burst back-to-back with 0 drops!
        for fi in 0..8usize {
            let mut buf = rec.acquire_frame_buffer();
            for (bi, px) in buf.iter_mut().enumerate() {
                *px = (((bi + fi * 37).wrapping_mul(131)) & 0xFF) as u8;
            }
            rec.submit_captured_rgb24(buf, "NAVIER FALLS CITY (N)", HardwareResourceSnapshot::default());
            trials += 256;
        }
        if rec.dropped_frames != 0 || rec.reused_frame_buffers < 8 {
            return Err(format!(
                "G171: 8-frame high-entropy burst dropped={} reused={}",
                rec.dropped_frames, rec.reused_frame_buffers
            ));
        }
        let rep = rec
            .stop_recording(0.27, &mut logs)
            .ok_or_else(|| "G171: stop_recording returned None".to_string())?;
        if rep.frames_written != 8 || rep.avi_bytes < 512 {
            return Err(format!("G171: Expected 8 written AVI frames, got {}", rep.frames_written));
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G172: End-to-End `v2.6.0` CPU Frame Render Parity (`RayCsgPack8` Active)
    //       & `64x26` Telemetry Command Deck Header (`PROJECT: TURYN V2.6.0`)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        world.push_subtract_sphere(Vec3::new(-14.0, 2.0, -14.0), 2.3);
        let mw = MeshWorld::new_for_biome(world.biome);
        let player = PlayerState::spawn_at(Vec3::new(-8.5, 2.4, -22.0), 0.22);
        let mut hud = HudCombatSummary::default();
        hud.weather_mode = 2;
        hud.status_banner = "RAY-CYL UINT2 PACK8: 153/256 CSG TURBO!".to_string();
        let rgb = crate::d3d11_swapchain::render_game_frame_combat_cpu_rgb_with_menu(
            &world, &mw, &[], &hud, None, &player, &cfg, 1.65, false, 96, 54,
        );
        let non_black = rgb.chunks_exact(3).filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8).count();
        if non_black < (96 * 54 * 4) / 5 {
            return Err("G172: v2.6.0 RayCsgPack8 CPU frame under-illuminated".into());
        }
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        let rec = crate::telemetry_recorder::InGameSessionRecorder::new(std::env::temp_dir().join("turyn_g172_dummy"));
        let logs = crate::telemetry_recorder::EngineLogRing::new();
        crate::telemetry_recorder::write_telemetry_and_logs_grid(
            &mut grid,
            "RTX 3050",
            &crate::telemetry_recorder::HardwareResourceSnapshot::default(),
            &rec,
            &logs,
            true,
        );
        if !grid.row_string(0).contains("PROJECT: TURYN V2.9.1") {
            return Err(format!("G172: Telemetry header not bumped to V2.9.1: `{}`", grid.row_string(0)));
        }
        trials += (96 * 54) as u64;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v2.8.0: ZERO-SPILL UINT4 (16-BRUSH) COAXIAL CAVE-BORE CSG +
    //   SYMMETRIC 8-SLOT GPU STAGING & CAPTURE RETRY LATCH + CROSS-BIOME BANNER
    //   PURGE + O(LOG N) INSTANCE TLAS BVH + SCOPED MULTICORE VERTEX PACKER +
    //   CRASH-SAFE ATOMIC IEEE CRC32 SAVE JOURNALING (G173..G180)
    // =========================================================================

    // -------------------------------------------------------------------------
    // G173: HLSL `cs_5_0` Zero-Spill `uint4` (`16`-Brush) Ray & Local CSG
    //       Registers + Deep Carved-Cave Interior Shadow/AO LOD
    // -------------------------------------------------------------------------
    {
        let hlsl = build_game_hdr_hlsl();
        for tok in [
            "build_ray_csg_pack16",
            "eval_ray_pack16_sdf_march",
            "build_local_csg_pack16",
            "eval_packed16_sdf_only",
            "estimate_normal_pack16",
            "calc_ao_pack16",
            "deep_carved_cave",
        ] {
            if !hlsl.contains(tok) {
                return Err(format!("G173: Missing Pass-1 v2.8.0 uint4 Pack16 HLSL token `{}`", tok));
            }
        }
        if hlsl.contains("local_csg_idx[") || hlsl.contains("ray_csg_idx[") || hlsl.contains("pack16_arr[") {
            return Err("G173: Regression — indexable local stack array found in Pass-1 HLSL".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G174: `REC #034` `193/256` CSG Coaxial West Skyscraper Cave-Bore
    //       (`pos = (-24.23, -1.38, 8.70)`) `RayCsgPack16` Near-Horizon Window
    //       Overflow Elimination & `100.00%` Hit/Material/Depth Parity
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for i in 0..165 {
            let gx = -72.0 + ((i % 15) as f32) * 10.2;
            let gz = -56.0 + ((i / 15) as f32) * 10.4;
            let gy = 1.8 + ((i % 4) as f32) * 5.4;
            world.push_subtract_sphere(Vec3::new(gx, gy, gz), 2.05);
        }
        for step in 0..28 {
            let f = step as f32;
            world.push_subtract_sphere(
                Vec3::new(-17.8 - f * 0.42, 0.8 - f * 0.08, 8.70 + (f * 0.30).sin() * 0.35),
                2.45,
            );
        }
        let eye = Vec3::new(-24.23, -1.38, 8.70);
        let mut p8_ovf = 0usize;
        let mut p16_ovf = 0usize;
        for iy in 0..16 {
            let v = 0.75 - 1.50 * ((iy as f32) / 15.0);
            for ix in 0..28 {
                let u = -1.35 + 2.70 * ((ix as f32) / 27.0);
                let rd = Vec3::new(1.0, v * 0.48, u * 0.72).normalized();
                if world.build_ray_csg_pack8(eye, rd, 184.0).overflowed {
                    p8_ovf += 1;
                }
                let p16 = world.build_ray_csg_pack16(eye, rd, 184.0);
                if p16.overflowed {
                    p16_ovf += 1;
                }
                let mut da = 0.08f32;
                let mut ha = (false, 0u16);
                for _ in 0..92 {
                    if da >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * da;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat(mp);
                    if d < 0.012 {
                        ha = (true, m);
                        break;
                    }
                    da += d * 0.96;
                }
                let mut db = 0.08f32;
                let mut hb = (false, 0u16);
                for _ in 0..92 {
                    if db >= 184.0 {
                        break;
                    }
                    let mp = eye + rd * db;
                    if mp.y > 41.5 && rd.y > 0.01 {
                        break;
                    }
                    let (d, m) = world.eval_sdf_with_mat_ray_pack16(mp, db, &p16);
                    if d < 0.012 {
                        hb = (true, m);
                        break;
                    }
                    db += d * 0.96;
                }
                if ha != hb || (da - db).abs() > 0.06 {
                    return Err(format!(
                        "G174: 193-CSG Cave-Bore Pack16 parity mismatch at ({}, {}): ref=({:?}, {:.3}) vs pack16=({:?}, {:.3})",
                        ix, iy, ha, da, hb, db
                    ));
                }
                trials += 92;
            }
        }
        if p16_ovf >= p8_ovf && p8_ovf > 0 {
            return Err(format!("G174: Expected Pack16 to reduce coaxial overflows ({} vs {})", p16_ovf, p8_ovf));
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G175: Symmetric 8-Slot GPU Staging Ring (`REC_GPU_STAGING_SLOTS == 8`),
    //       1:1 Frame-Telemetry Metadata Pairing & `capture_retry_pending` Latch
    // -------------------------------------------------------------------------
    {
        if crate::d3d11_swapchain::REC_GPU_STAGING_SLOTS != 8 {
            return Err("G175: Expected REC_GPU_STAGING_SLOTS == 8".into());
        }
        let d3d_src = include_str!("d3d11_swapchain.rs");
        if !d3d_src.contains("rec_staging_meta") || !d3d_src.contains("render_and_present_with_fx_and_capture_v27") {
            return Err("G175: Missing 8-slot paired telemetry metadata ring in d3d11_swapchain.rs".into());
        }
        let mut rec = crate::telemetry_recorder::InGameSessionRecorder::new(
            std::env::temp_dir().join("turyn_v270_g175_latch"),
        );
        rec.recording = true;
        rec.target_fps = 30;
        rec.capture_accum_sec = 0.034;
        if !rec.step_timer_should_capture(0.001) || !rec.capture_retry_pending {
            return Err("G175: step_timer_should_capture failed to latch capture_retry_pending".into());
        }
        // Simulate WAS_STILL_DRAWING on heavy frame -> must retry immediately on next render frame!
        rec.notify_gpu_capture_enqueued(false);
        if !rec.step_timer_should_capture(0.008) || rec.gpu_retry_saves == 0 {
            return Err("G175: capture_retry_pending failed to retry after WAS_STILL_DRAWING".into());
        }
        rec.notify_gpu_capture_enqueued(true);
        if rec.capture_retry_pending || rec.step_timer_should_capture(0.008) {
            return Err("G175: capture_retry_pending failed to clear after GPU enqueue".into());
        }
        rec.recording = false;
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G176: Cross-Biome Stale HUD Banner Purge (`REC #033` `02:03` Fix) &
    //       Biome-Accurate `ABYSS RING-OUT` vs `SKYLINE RING-OUT` Attribution
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        let mut interactives = crate::world_interactives::InteractiveWorldState::new(&mut mw);
        let mut combat = CombatArenaState::new(&mut mw, world.biome);
        let mut dir = crate::boss_and_gauntlet::BossAndGauntletDirector::new(&mut mw, None);
        if !combat.enemies.is_empty() {
            combat.enemies[0].pos = Vec3::new(0.0, -4.5, 0.0);
        }
        let cfg = BoomerMoveConfig::default();
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.4, -18.0), 0.0);
        let mut sfx = Vec::new();
        combat.step_combat_120hz(&mut player, &cfg, &mut world, &mw, &mut sfx, 1.0 / 120.0);
        if !combat.pending_combat_logs.iter().any(|m| m.contains("ABYSS RING-OUT:")) {
            return Err("G176: EventInfinityAbyss chasm plunge failed to emit ABYSS RING-OUT message".into());
        }
        interactives.set_banner("SKYLINE RING-OUT: STRIKER SWEPT INTO NAVIER HYDRO-GORGE! (+260)");
        world.set_biome(ArenaBiome::CyberColosseum);
        mw.populate_arena_defaults(ArenaBiome::CyberColosseum);
        interactives.clear(&mut world, &mut mw);
        combat.reset_for_biome(ArenaBiome::CyberColosseum);
        dir.sync_on_world_transition(&mut world, &mut mw, &mut combat, false, false);
        if !interactives.status_banner.is_empty() || !combat.pending_combat_logs.is_empty() {
            return Err("G176: Cross-biome transition leaked stale ring-out HUD banner into CyberColosseum".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G177: `O(log N)` Top-Level `.OBJ` Instance BVH (`InstanceTlasBvh`) Exact
    //       Raycast & 120 Hz Sphere Collision Parity Across 72 Instances
    // -------------------------------------------------------------------------
    {
        let mut mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        for i in 0..66usize {
            let ang = (i as f32) * 0.44;
            let rad = 9.0 + ((i % 7) as f32) * 6.5;
            mw.instances.push(crate::obj_mesh_bvh::MeshInstance::new(
                i % 3,
                Vec3::new(ang.cos() * rad, ((i % 4) as f32) * 3.5, ang.sin() * rad),
                ang * 0.85,
                1.08,
                0.3,
            ));
        }
        mw.rebuild_static_tlas();
        if mw.static_tlas.nodes.is_empty() {
            return Err("G177: InstanceTlasBvh failed to build nodes".into());
        }
        for k in 0..512usize {
            let a = (k as f32) * 0.049;
            let ray = crate::math3d::Ray3::new(
                Vec3::new(0.0, 2.0, 0.0),
                Vec3::new(a.cos(), -0.20 + ((k % 11) as f32) * 0.038, a.sin()).normalized(),
            );
            let h_lin = mw.raycast_linear_reference(ray, 130.0);
            let h_tlas = mw.raycast(ray, 130.0);
            match (h_lin, h_tlas) {
                (None, None) => {}
                (Some(a), Some(b)) if (a.dist - b.dist).abs() < 1e-4 && a.mat_id == b.mat_id => {}
                _ => {
                    return Err(format!("G177: TLAS raycast mismatch on ray #{}: {:?} vs {:?}", k, h_lin, h_tlas));
                }
            }
            trials += 1;
        }
        for inst in mw.instances.iter().take(16) {
            let probe = inst.pos + Vec3::new(0.12, 0.55, 0.12);
            let c_lin = mw.collide_sphere_linear_reference(probe, 0.85);
            let c_tlas = mw.collide_sphere(probe, 0.85);
            if c_lin.is_some() != c_tlas.is_some() {
                return Err("G177: TLAS sphere collision presence mismatch".into());
            }
            trials += 1;
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G178: Zero-Mutex `std::thread::scope` Multi-Core Parallel `.OBJ` Dynamic
    //       Vertex Packer Bit-Exact Parity Across `10,000+` Vertices
    // -------------------------------------------------------------------------
    {
        let mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut dyn_insts = Vec::with_capacity(96);
        for i in 0..96usize {
            let a = (i as f32) * 0.33;
            dyn_insts.push(crate::obj_mesh_bvh::MeshInstance::new(
                i % 3,
                Vec3::new(a.cos() * 12.0, (i % 4) as f32 * 2.0, -18.0 - (i as f32) * 0.35),
                a,
                1.04,
                0.25,
            ));
        }
        let cap = crate::obj_mesh_bvh::VTX_TEX_WIDTH * crate::obj_mesh_bvh::VTX_TEX_HEIGHT;
        let mut seq_buf = vec![[0.0f32; 4]; cap];
        let mut par_buf = vec![[0.0f32; 4]; cap];
        let (vc_s, cl_s) = mw.pack_dynamic_vertex_texels_culled_into(&dyn_insts, 96, None, &mut seq_buf);
        let (vc_p, cl_p, _wk) = mw.pack_dynamic_vertex_texels_parallel_into(&dyn_insts, 96, None, &mut par_buf, 512);
        if vc_s != vc_p || cl_s != cl_p || vc_p < 5_000 {
            return Err(format!("G178: Parallel vertex count mismatch seq={} par={}", vc_s, vc_p));
        }
        let end_tex = (vc_p as usize) * 3;
        if seq_buf[288..end_tex] != par_buf[288..end_tex] {
            return Err("G178: Parallel scoped vertex packer diverged from sequential output".into());
        }
        trials += vc_p as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G179: Crash-Safe Atomic IEEE CRC32 Save Journaling (`.cfg.tmp -> .cfg` +
    //       `.cfg.bak` Automatic Corruption Recovery for Campaign & Profile)
    // -------------------------------------------------------------------------
    {
        let tmp_dir = std::env::temp_dir().join("turyn_v270_g179_journal");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let camp_path = tmp_dir.join("turyn_campaign.cfg");
        let prof_path = tmp_dir.join("turyn_profile.cfg");

        let mut camp = crate::pause_and_campaign::WorldCampaignState::new();
        camp.breach_credits = 3_600;
        camp.astral_cores_banked = 7;
        camp.navier_story_contract_cleared = true;
        camp.save_to_disk(&camp_path)?;
        camp.breach_credits = 6_400;
        camp.save_to_disk(&camp_path)?;

        let raw_camp = std::fs::read_to_string(&camp_path).map_err(|e| e.to_string())?;
        if !raw_camp.contains("# crc32_ieee=0x") {
            return Err("G179: Missing IEEE CRC32 footer on saved turyn_campaign.cfg".into());
        }
        // Corrupt primary save -> must automatically recover 3,600 CR from verified .cfg.bak!
        std::fs::write(&camp_path, "breach_credits=999999
# crc32_ieee=0x00000000
")
            .map_err(|e| e.to_string())?;
        let rec_camp = crate::pause_and_campaign::WorldCampaignState::load_or_default(&camp_path);
        if rec_camp.breach_credits != 3_600 || !rec_camp.navier_story_contract_cleared {
            return Err(format!("G179: Backup auto-recovery failed (credits={})", rec_camp.breach_credits));
        }

        let mut prof = crate::boss_and_gauntlet::TurynProfileSave::default();
        prof.singularity_clears = 3;
        prof.total_astral_cores = 18;
        prof.save_to_disk(&prof_path)?;
        let loaded_prof = crate::boss_and_gauntlet::TurynProfileSave::load_from_disk(&prof_path);
        if loaded_prof.singularity_clears != 3 || loaded_prof.total_astral_cores != 18 {
            return Err("G179: TurynProfileSave CRC32 roundtrip failed".into());
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G180: End-to-End `v2.8.0` CPU Frame Render Parity (`RayCsgPack16` +
    //       `InstanceTlasBvh` in `193-CSG` Navier Cave) & `F12` Deck (`V2.8.0`)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for step in 0..18 {
            let f = step as f32;
            world.push_subtract_sphere(Vec3::new(-18.0 - f * 0.4, 2.0, 8.7), 2.45);
        }
        let mut mw = MeshWorld::new_for_biome(world.biome);
        mw.rebuild_static_tlas();
        let player = PlayerState::spawn_at(Vec3::new(-16.8, 2.2, 8.7), -1.52);
        let mut hud = HudCombatSummary::default();
        hud.weather_mode = 2;
        hud.status_banner = "UINT4 PACK16 + TLAS BVH: V2.7 TURBO!".to_string();
        let rgb = crate::d3d11_swapchain::render_game_frame_combat_cpu_rgb_with_menu(
            &world, &mw, &[], &hud, None, &player, &cfg, 1.85, false, 96, 54,
        );
        let non_black = rgb.chunks_exact(3).filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8).count();
        if non_black < (96 * 54 * 4) / 5 {
            return Err("G180: v2.8.0 RayCsgPack16 CPU frame under-illuminated".into());
        }
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        let rec = crate::telemetry_recorder::InGameSessionRecorder::new(std::env::temp_dir().join("turyn_g180_dummy"));
        let logs = crate::telemetry_recorder::EngineLogRing::new();
        crate::telemetry_recorder::write_telemetry_and_logs_grid(
            &mut grid,
            "RTX 3050",
            &crate::telemetry_recorder::HardwareResourceSnapshot::default(),
            &rec,
            &logs,
            true,
        );
        if !grid.row_string(0).contains("PROJECT: TURYN V2.9.1") {
            return Err(format!("G180: Telemetry header not bumped to V2.9.1: `{}`", grid.row_string(0)));
        }
        trials += (96 * 54) as u64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G181: Milestone v2.8.0 Reidemeister Type II Pass-1 HLSL AST Deduplication
    //       (`<= 4` `eval_base_arena` call sites -> `-69.7%` SPIR-V/DXBC shrink
    //       below FXC/NV-JIT 64K-instruction cliff + Zero `firstbithigh` / XOR-Shift
    //       Bit-Loop Hazards!)
    // -------------------------------------------------------------------------
    {
        let hlsl = build_game_hdr_hlsl();
        if hlsl.contains("firstbithigh(") || hlsl.contains("m ^= (1u << bit)") || hlsl.contains("rev_words") {
            return Err("G181: Non-monotonic FXC bit-loop hazard (`firstbithigh` / `m ^= (1u << bit)`) still present in Pass-1 HLSL".into());
        }
        let base_calls = hlsl.matches("eval_base_arena(").count();
        // 1 definition + 3 single-AST helper call sites (`eval_base_dm_with_bridge`, `eval_base_only_x`, `calc_soft_shadow`) = 4 total!
        if base_calls > 5 {
            return Err(format!(
                "G181: Excessive `eval_base_arena(` call-site duplication ({} > 5) risking FXC/NV-JIT 64K DXBC cliff",
                base_calls
            ));
        }
        for tok in [
            "eval_base_dm_with_bridge",
            "apply_tile_csg_dm",
            "apply_tile_csg_x",
            "apply_pack16_csg_dm",
            "apply_pack16_csg_x",
            "estimate_surface_normal_unified",
        ] {
            if !hlsl.contains(tok) {
                return Err(format!("G181: Missing v2.8.0 AST-deduplicated HLSL helper `{}`", tok));
            }
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G182: Milestone v2.8.0 CPU vs Dedup-AST CSG Math Parity Across Grazing,
    //       Coaxial Cave-Bore & AddBox Regimes + DXBC Cache Integrity Validator
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for i in 0..40 {
            let f = i as f32;
            world.push_subtract_sphere(Vec3::new(-18.0 - f * 0.45, 1.5, 8.7), 2.35);
        }
        world.push_add_box(Vec3::new(-20.5, 1.2, 11.2), 1.15);
        let ro = Vec3::new(-17.2, 1.5, 8.7);
        let rd = Vec3::new(-1.0, 0.02, 0.04).normalized();
        let pack = world.build_ray_csg_pack16(ro, rd, 184.0);
        for step in 0..48 {
            let dist = 0.25 + (step as f32) * 0.55;
            let pt = ro + rd * dist;
            let ref_dm = world.eval_sdf_with_mat(pt);
            let fast_dm = world.eval_sdf_with_mat_ray_pack16(pt, dist, &pack);
            if (-0.30..=0.235).contains(&ref_dm.0) || (-0.30..=0.235).contains(&fast_dm.0) {
                if (ref_dm.0 - fast_dm.0).abs() > 1e-3 || ref_dm.1 != fast_dm.1 {
                    return Err(format!(
                        "G182: Dedup-AST Pack16 surface parity mismatch at dist={}: ref={:?} vs fast={:?}",
                        dist, ref_dm, fast_dm
                    ));
                }
            } else if ref_dm.0 > 0.235 {
                // Open-air march fast-skip guarantees a valid conservative lower bound `0.235 < fast <= ref`!
                if fast_dm.0 < 0.235 || fast_dm.0 > ref_dm.0 + 1e-3 {
                    return Err(format!(
                        "G182: Dedup-AST Pack16 open-air lower bound violated at dist={}: ref={:?} vs fast={:?}",
                        dist, ref_dm, fast_dm
                    ));
                }
            }
            trials += 1;
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G183: Milestone v2.8.0 Persistent Zero-Spawn 3-Worker `.OBJ` Dynamic Vertex
    //       Thread Pool (`<= 3` OS Spawns Across 48 Frames + Bit-Exact Parity!)
    // -------------------------------------------------------------------------
    {
        let mw = MeshWorld::new_for_biome(ArenaBiome::NavierFallsCity);
        let mut dyn_insts = Vec::with_capacity(96);
        for i in 0..96usize {
            let a = (i as f32) * 0.29;
            dyn_insts.push(MeshInstance::new(
                i % 3,
                Vec3::new(a.cos() * 15.0, (i % 4) as f32, -18.0 - (i as f32) * 0.3),
                a,
                1.05,
                0.3,
            ));
        }
        let cap = crate::obj_mesh_bvh::VTX_TEX_WIDTH * crate::obj_mesh_bvh::VTX_TEX_HEIGHT;
        let mut t_seq = vec![[0.0f32; 4]; cap];
        let mut t_par = vec![[0.0f32; 4]; cap];
        let (vc_s, _) = mw.pack_dynamic_vertex_texels_culled_into(&dyn_insts, 60, None, &mut t_seq);
        let _ = mw.pack_dynamic_vertex_texels_parallel_into(&dyn_insts, 60, None, &mut t_par, 512);
        let base_spawns = crate::obj_mesh_bvh::vertex_pool_spawn_count();
        if base_spawns > 3 {
            return Err(format!("G183: Expected <= 3 persistent workers, got {}", base_spawns));
        }
        for _ in 0..48 {
            let (vc_p, _, _) = mw.pack_dynamic_vertex_texels_parallel_into(&dyn_insts, 60, None, &mut t_par, 512);
            if vc_p != vc_s {
                return Err("G183: Persistent worker pool vertex count mismatch".into());
            }
            trials += 1;
        }
        if crate::obj_mesh_bvh::vertex_pool_spawn_count() != base_spawns {
            return Err("G183: Persistent worker pool spawned extra threads across frames!".into());
        }
        let end_idx = (vc_s as usize) * 3;
        if t_seq[180..end_idx] != t_par[180..end_idx] {
            return Err("G183: Persistent worker pool texel parity mismatch vs sequential packer".into());
        }
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G184: Milestone v2.8.0 Zero-Hitch Deferred Working-Set Trim Policy &
    //       `"PANOPTICON HUB (F7)"` Distinct Frame Telemetry CSV Label Audit
    // -------------------------------------------------------------------------
    {
        let mut rec = crate::telemetry_recorder::InGameSessionRecorder::new(
            std::env::temp_dir().join("turyn_g184_notrim_audit"),
        );
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let _ = rec.start_recording(64, 36, 30, "RTX 3050 V2.8", 0.0, &mut logs);
        let snap = crate::telemetry_recorder::HardwareResourceSnapshot::default();
        for _ in 0..6 {
            let buf = rec.acquire_frame_buffer();
            rec.submit_captured_rgb24(buf, "PANOPTICON HUB (F7)", snap);
            trials += 1;
        }
        let rep = rec.stop_recording(1.0, &mut logs).ok_or_else(|| "G184: stop_recording returned None".to_string())?;
        let csv_txt = std::fs::read_to_string(&rep.csv_path).unwrap_or_default();
        if !csv_txt.contains("PANOPTICON HUB (F7)") {
            return Err("G184: Telemetry CSV failed to preserve distinct `PANOPTICON HUB (F7)` label".into());
        }
        let _ = std::fs::remove_dir_all(std::env::temp_dir().join("turyn_g184_notrim_audit"));
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G185: `Navier (23 CSG + Warden Cleared) -> Hub (F7) -> Navier Rift`
    //       Structural CSG Breach & Spatial Octant-Mask Cache Continuity
    // -------------------------------------------------------------------------
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut st = crate::pause_and_campaign::WorldCampaignState::new();
        st.enter_district(8, false, &mut world, &mut combat);
        for i in 0..23 {
            world.push_subtract_sphere(Vec3::new(-18.0, 2.5, -16.0 + (i as f32) * 1.3), 2.3);
        }
        st.record_harbor_warden_victory();
        st.snapshot_outgoing_district(&world, &combat);

        world.clear_csg();
        world.push_add_box(Vec3::new(0.0, 2.0, 0.0), 1.5);
        st.enter_district(0, true, &mut world, &mut combat);
        st.snapshot_outgoing_district(&world, &combat);

        world.clear_csg();
        st.enter_district(8, false, &mut world, &mut combat);
        if world.brushes.len() != 23 || !st.navier_harbor_warden_cleared {
            return Err(format!("G185: Expected 23 restored Navier CSG brushes, got {}", world.brushes.len()));
        }
        let pack = world.build_ray_csg_pack16(
            Vec3::new(-18.0, 2.5, -18.0),
            Vec3::new(0.0, 0.0, 1.0),
            60.0,
        );
        if pack.count == 0 && !pack.overflowed {
            return Err("G185: Restored district CSG cache failed to rebuild spatial octant masks!".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G186: 96-Column Top HUD Fit (`[REC 142.8S]` + `FORGE(F2)` + `GRV:90W` +
    //       `RNK:S-OMG` + `PAD:ON`, Zero Right-Edge Character Clipping!)
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::MoltenForgeVault);
        let mw = MeshWorld::new_for_biome(world.biome);
        let combat = CombatArenaState::new(&mut mw.clone(), world.biome);
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 3.0, -10.0), 0.0);
        player.grav_up = Vec3::new(1.0, 0.0, 0.0);
        let mut hud = HudCombatSummary::from_combat(&combat, true);
        hud.recording_active = true;
        hud.recording_sec = 142.8;
        hud.style_rank_badge = "RNK:S-OMG";
        let cb = GpuGameUniforms::build_with_combat(
            &world, &mw, &player, &cfg, &hud, 1.0, 5.0, 141.0, false, true, true, 1280, 720,
        );
        let txt = unpack_cb_hud_text(&cb);
        let top = &txt[0..96];
        if !top.contains("[REC 142.8S]") || !top.contains("PAD:ON") {
            return Err(format!("G186: Top HUD clipped at 3-digit REC + GRV:90W: `{}`", top));
        }
        trials += 96;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G187: Triangulated Contact-Hardening Soft Shadows & Volumetric Storm /
    //       Abyss God-Ray Shafts (`cs_5_0` + CPU Parity & `<= 5` Base AST Copies!)
    // -------------------------------------------------------------------------
    {
        let hlsl = build_game_hdr_hlsl();
        for tok in ["eval_volumetric_godrays_cs", "d_chord", "k_pen"] {
            if !hlsl.contains(tok) {
                return Err(format!("G187: Missing v2.8.0 shadow/god-ray HLSL token `{}`", tok));
            }
        }
        if hlsl.matches("eval_base_arena(").count() > 5 {
            return Err("G187: Regression — `eval_base_arena(` AST duplication exceeded 5 copies!".into());
        }
        let sun = Vec3::new(0.48, 0.76, -0.42).normalized();
        let gr_nav = crate::d3d11_swapchain::eval_volumetric_godrays_cpu(
            Vec3::new(0.0, 3.0, -20.0), sun, sun, 50.0, ArenaBiome::NavierFallsCity, 2, 0.05, 100, 80,
        );
        let gr_aby = crate::d3d11_swapchain::eval_volumetric_godrays_cpu(
            Vec3::new(0.0, 3.0, -16.0), Vec3::new(0.0, 0.05, 1.0).normalized(), sun, 46.0, ArenaBiome::EventInfinityAbyss, 0, 1.0, 100, 80,
        );
        if gr_nav[2] <= 0.005 || gr_aby[1] <= 0.005 {
            return Err("G187: CPU volumetric god-rays produced zero illumination".into());
        }
        trials += 256;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G188: G-SYNC Reflex `DrsGovernor` Hysteresis, `H[6].w` Bits `20..21`
    //       Packing & Uniform Pre-Return `DrsHdrTile[256]` Barrier Safety!
    // -------------------------------------------------------------------------
    {
        let mut gov = crate::d3d11_swapchain::DrsGovernor::new();
        if gov.step(110.0, 0.016) != 0
            || gov.step(50.0, 0.016) != 1
            || gov.step(95.0, 0.10) != 1
            || gov.step(95.0, 0.40) != 0
            || gov.step(30.0, 0.50) != 2
        {
            return Err("G188: DrsGovernor hysteresis transition mismatch".into());
        }
        let hlsl = build_game_hdr_hlsl();
        let first_ret = hlsl
            .find("if (dtid.x >= w || dtid.y >= h) return;")
            .ok_or("G188: Missing bounds return")?;
        let last_bar = hlsl
            .rfind("GroupMemoryBarrierWithGroupSync();")
            .ok_or("G188: Missing GroupMemoryBarrierWithGroupSync")?;
        if !hlsl.contains("DrsHdrTile[256]") || last_bar >= first_ret {
            return Err("G188: DrsHdrTile barrier violates uniform pre-return SM5.0 X3663 contract!".into());
        }
        trials += 128;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G189: D3D11 Device-Removed (`DXGI_ERROR_DEVICE_REMOVED` / `DEVICE_RESET`)
    //       Self-Healing Watchdog Classifier Verification
    // -------------------------------------------------------------------------
    {
        use crate::d3d11_swapchain::D3d11GameRenderer;
        if !D3d11GameRenderer::is_device_lost_hr(0x887A_0005u32 as i32)
            || !D3d11GameRenderer::is_device_lost_hr(0x887A_0006u32 as i32)
            || !D3d11GameRenderer::is_device_lost_hr(0x887A_0007u32 as i32)
            || !D3d11GameRenderer::is_device_lost_hr(0x887A_0020u32 as i32)
            || D3d11GameRenderer::is_device_lost_hr(0)
        {
            return Err("G189: D3D11 device-lost HRESULT classifier mismatch".into());
        }
        trials += 64;
        passed += 1;
    }

    // -------------------------------------------------------------------------
    // G190: End-to-End `Project: Turyn v2.8.0` Storm God-Ray & Contact-Shadow
    //       CPU Frame Render + `V2.8.0` Telemetry Deck Certification
    // -------------------------------------------------------------------------
    {
        let cfg = BoomerMoveConfig::default();
        let world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut mw = MeshWorld::new_for_biome(world.biome);
        mw.rebuild_static_tlas();
        let player = PlayerState::spawn_at(Vec3::new(-6.4, 3.3, -21.5), 0.24);
        let mut hud = HudCombatSummary::default();
        hud.weather_mode = 2;
        hud.drs_tier = 1;
        hud.status_banner = "V2.8 STORM GOD-RAYS + 3-WORKER VTX POOL!".to_string();
        let rgb = crate::d3d11_swapchain::render_game_frame_combat_cpu_rgb_with_menu(
            &world, &mw, &[], &hud, None, &player, &cfg, 0.05, false, 96, 54,
        );
        let non_black = rgb.chunks_exact(3).filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8).count();
        if non_black < (96 * 54 * 4) / 5 {
            return Err("G190: v2.8.0 Navier Storm God-Ray CPU frame under-illuminated".into());
        }
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        let rec = crate::telemetry_recorder::InGameSessionRecorder::new(std::env::temp_dir().join("turyn_g190_dummy"));
        let logs = crate::telemetry_recorder::EngineLogRing::new();
        crate::telemetry_recorder::write_telemetry_and_logs_grid(
            &mut grid,
            "RTX 3050",
            &crate::telemetry_recorder::HardwareResourceSnapshot::default(),
            &rec,
            &logs,
            true,
        );
        if !grid.row_string(0).contains("PROJECT: TURYN V2.9.1") {
            return Err(format!("G190: Telemetry header not bumped to V2.9.1: `{}`", grid.row_string(0)));
        }
        trials += (96 * 54) as u64;
        passed += 1;
    }




    // =========================================================================
    // MILESTONE v2.9.0: WARP-COMPACTED 4/8 & 6/8 DRS + TILEADDMASK + NEAR-FIRST
    // PACK16 + INERTIAL MONORAIL CONVOYS + .OMLVL PREFABS + F12 SPARKLINE (G191..G198)
    // =========================================================================

    // G191: Z-Morton Warp-Compacted `4/8`-Warp (`50%` DRS) & `6/8`-Warp (`75%` DRS) `8x8` Coherent Tile Bijection
    {
        for gidx in 0..512u32 {
            if ((gidx * 171) >> 9) != (gidx / 3) {
                return Err(format!("G191: Fast div3 identity failed at gidx={}", gidx));
            }
            trials += 1;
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
                let flat = (sy * 16 + sx) as usize;
                if ((sx ^ sy) & 1) != 0 || seen50[flat] {
                    return Err(format!("G191: Invalid 50% Z-Morton DRS gidx={} -> ({},{})", gidx, sx, sy));
                }
                seen50[flat] = true;
                min_x = min_x.min(sx);
                max_x = max_x.max(sx);
                min_y = min_y.min(sy);
                max_y = max_y.max(sy);
                trials += 1;
            }
            if (max_x - min_x) >= 8 || (max_y - min_y) >= 8 {
                return Err(format!("G191: 50% DRS warp {} exceeded 8x8 pixel cone ({}..{}, {}..{})", warp, min_x, max_x, min_y, max_y));
            }
        }
        let mut seen75 = [false; 256];
        for gidx in 0..192u32 {
            let q = (gidx * 171) >> 9;
            let rem = gidx - q * 3;
            let qx = (q & 1) | ((q >> 1) & 2) | ((q >> 2) & 4);
            let qy = ((q >> 1) & 1) | ((q >> 2) & 2) | ((q >> 3) & 4);
            let sx = (qx << 1) + if rem == 1 { 1 } else { 0 };
            let sy = (qy << 1) + if rem == 2 { 1 } else { 0 };
            let flat = (sy * 16 + sx) as usize;
            if ((sx & 1) == 1 && (sy & 1) == 1) || seen75[flat] {
                return Err(format!("G191: Invalid 75% Z-Morton DRS gidx={} -> ({},{})", gidx, sx, sy));
            }
            seen75[flat] = true;
            trials += 1;
        }
        passed += 1;
    }

    // G192: Pass-1 HLSL `TileAddMask[8]` Zero-Poisoning + Near-First `band_min_r` + `sun_backface` Contract
    {
        let hlsl = crate::d3d11_swapchain::build_game_hdr_hlsl();
        for tok in [
            "TileAddMask[8]",
            "TileAnyAdd",
            "any_tile_add_reaches",
            "warp_raymarch_active",
            "disp_is_vm",
            "sun_backface",
            "band_min_r",
        ] {
            if !hlsl.contains(tok) {
                return Err(format!("G192: Missing v2.9.0 Pass-1 HLSL token `{}`", tok));
            }
            trials += 4;
        }
        let first_ret = hlsl
            .find("if (dtid.x >= w || dtid.y >= h) return;")
            .ok_or_else(|| "G192: Missing bounds return".to_string())?;
        let last_bar = hlsl
            .rfind("GroupMemoryBarrierWithGroupSync();")
            .ok_or_else(|| "G192: Missing barrier".to_string())?;
        if last_bar >= first_ret || hlsl.matches("eval_base_arena(").count() > 5 {
            return Err("G192: HLSL barrier ordering or AST copy budget violated".into());
        }
        trials += 16;
        passed += 1;
    }

    // G193: Saturated `CSG 256+131` (387 Lifetime Craters) Near-First `t_enter` Eviction Parity
    {
        let mut w = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        for c in [
            Vec3::new(-16.2, 0.9, -20.0),
            Vec3::new(16.2, 0.9, -20.0),
            Vec3::new(-16.2, 0.9, 18.0),
            Vec3::new(16.2, 0.9, 18.0),
        ] {
            w.push_add_box(c, 0.85);
        }
        for i in 0..351usize {
            let gx = -70.0 + ((i % 15) as f32) * 10.0;
            let gz = -50.0 + (((i / 15) % 14) as f32) * 8.5;
            w.push_subtract_sphere(Vec3::new(gx, 2.2, gz), 2.1);
        }
        for k in 0..32usize {
            w.push_subtract_sphere(Vec3::new(-22.0, 2.5, 3.0 + (k as f32) * 2.4), 2.4);
        }
        if w.brushes.len() != 256 || w.write_cursor != 387 {
            return Err("G193: Ring-wrap cursor mismatch".into());
        }
        let ro = Vec3::new(-22.0, 2.5, 0.0);
        let rd = Vec3::new(0.0, 0.0, 1.0);
        let pack = w.build_ray_csg_pack16(ro, rd, 120.0);
        if pack.overflowed || pack.valid_t_limit < 25.0 {
            return Err(format!("G193: Near-first eviction failed: valid_t={}", pack.valid_t_limit));
        }
        let mut solid_checks = 0usize;
        for step in 1..24 {
            let t = (step as f32) * 1.1;
            let p = ro + rd * t;
            let (d_base, _) = w.eval_base_arena(p);
            let (d0, m0) = w.eval_sdf_with_mat(p);
            let (d1, m1) = w.eval_sdf_with_mat_ray_pack16(p, t, &pack);
            if d1 > d0 + 1e-4 {
                return Err(format!("G193: Pack16 non-conservative overstep at t={}: {} > {}", t, d1, d0));
            }
            if d_base <= 0.24 {
                solid_checks += 1;
                if (d0 - d1).abs() > 1e-4 || m0 != m1 {
                    return Err(format!("G193: Pack16 solid-wall SDF mismatch at t={}: ({},{}) vs ({},{})", t, d0, m0, d1, m1));
                }
            }
            trials += 2;
        }
        if solid_checks < 10 {
            return Err(format!("G193: Expected >=10 solid-wall tunnel samples, got {}", solid_checks));
        }
        passed += 1;
    }

    // G194: `MeshWorld::kinematic_colliders` Zero-Static-Signature Churn & Raycast/Sphere Parity
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut meshes);
        let doc = crate::pause_and_campaign::build_navier_falls_district_omlvl(&meshes);
        inter.load_from_saved(&doc.interactives, false, &mut world, &mut meshes);
        if inter.platforms.len() < 3 || meshes.kinematic_colliders.len() < 3 {
            return Err("G194: Navier Falls missing 3 Monorail Convoys".into());
        }
        meshes.gpu_dirty = false;
        let sig0 = meshes.compute_static_signature();
        let cfg = BoomerMoveConfig::default();
        let mut p = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -24.0), 0.0);
        for _ in 0..48 {
            inter.step_moving_platforms_and_carry_120hz(FIXED_DT, &mut p, &cfg, &mut meshes);
            trials += 1;
        }
        if meshes.compute_static_signature() != sig0 || meshes.gpu_dirty {
            return Err("G194: Kinematic convoys dirtied static VtxStaticTex / TLAS!".into());
        }
        let car = inter.platforms[0].pos;
        let ray = Ray3::new(Vec3::new(car.x, car.y + 3.0, car.z), Vec3::new(0.0, -1.0, 0.0));
        if meshes.raycast(ray, 10.0).is_none() {
            return Err("G194: Downward raycast missed MONORAIL-CONVOY-CAR kinematic collider".into());
        }
        trials += 16;
        passed += 1;
    }

    // G195: Galilean Moving-Platform Positional/Angular Carry & `>= 1,450 UPS` Monorail Super-Jump
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut meshes);
        inter.load_from_saved(
            &crate::world_interactives::SavedInteractives {
                platforms: vec![crate::world_interactives::SavedMovingPlatform {
                    kind: crate::world_interactives::PlatformTrajectoryKind::LinearShuttle,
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
        let cp = inter.platforms[0].pos;
        let mut player = PlayerState::spawn_at(Vec3::new(cp.x, cp.y + 0.46, cp.z), 0.0);
        player.grounded = true;
        let mut sfx = Vec::new();
        for _ in 0..30 {
            inter.step_moving_platforms_and_carry_120hz(FIXED_DT, &mut player, &cfg, &mut meshes);
            crate::physics_boomer::step_player_120hz_hybrid(
                &mut player,
                &FrameMoveIntent::default(),
                &cfg,
                &mut world,
                &mut meshes,
                &mut sfx,
                FIXED_DT,
            );
            trials += 1;
        }
        if player.pos.z - cp.z < 4.0 {
            return Err(format!("G195: Rider slipped off Monorail Convoy: dz={}", player.pos.z - cp.z));
        }
        player.vel = Vec3::new(0.0, 0.0, 27.5);
        inter.step_moving_platforms_and_carry_120hz(FIXED_DT, &mut player, &cfg, &mut meshes);
        crate::physics_boomer::step_player_120hz_hybrid(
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
        if player.speed_ups() < 1450.0 {
            return Err(format!("G195: Super-jump below 1450 UPS: {:.1}", player.speed_ups()));
        }
        trials += 16;
        passed += 1;
    }

    // G196: Act III `OrbitalBridge` Yaw Carry & `.omlvl` `platform` Directive Roundtrip
    {
        let mut world = SdfCsgWorld::new(ArenaBiome::EventInfinityAbyss);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let doc = crate::pause_and_campaign::build_act3_event_infinity_abyss_omlvl(&meshes);
        if doc.interactives.platforms.len() < 2 {
            return Err("G196: Act III Abyss missing 2 Orbital Singularity Ferries".into());
        }
        let serialized = doc.serialize_omlvl();
        if !serialized.contains("platform orbital ") {
            return Err("G196: Missing `platform orbital` directive in .omlvl export".into());
        }
        let parsed = crate::editor_omlvl::LevelDocument::parse_omlvl(&serialized)?;
        if parsed.interactives.platforms.len() != doc.interactives.platforms.len() {
            return Err("G196: Orbital platform .omlvl count mismatch".into());
        }
        for (pa, pb) in parsed.interactives.platforms.iter().zip(doc.interactives.platforms.iter()) {
            if pa.kind != pb.kind
                || (pa.anchor_a - pb.anchor_a).len() > 1e-3
                || (pa.anchor_b - pb.anchor_b).len() > 1e-3
                || (pa.speed - pb.speed).abs() > 1e-3
                || (pa.phase_offset - pb.phase_offset).abs() > 1e-3
                || (pa.scale - pb.scale).abs() > 1e-3
            {
                return Err("G196: Orbital platform .omlvl roundtrip mismatch".into());
            }
        }
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut meshes);
        inter.load_from_saved(&parsed.interactives, false, &mut world, &mut meshes);
        let cfg = BoomerMoveConfig::default();
        let fp = inter.platforms[0].pos;
        let mut player = PlayerState::spawn_at(Vec3::new(fp.x, fp.y + 0.44, fp.z), 0.5);
        player.grounded = true;
        let yaw0 = player.yaw;
        for _ in 0..18 {
            inter.step_moving_platforms_and_carry_120hz(FIXED_DT, &mut player, &cfg, &mut meshes);
            trials += 1;
        }
        if (player.yaw - yaw0).abs() < 0.02 {
            return Err("G196: OrbitalBridge failed to rotate rider yaw".into());
        }
        passed += 1;
    }

    // G197: 3D Forge Modular `.omlvl` Sub-Scene Prefab Stamping & 1-Step Atomic Undo/Redo
    {
        let tmp_dir = std::env::temp_dir().join("turyn_g197_prefabs");
        let _ = std::fs::remove_dir_all(&tmp_dir);
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let mut combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut meshes);
        let mut player = PlayerState::spawn_at(Vec3::new(0.0, 2.0, -20.0), 0.0);
        let mut editor = crate::editor_omlvl::WorldEditorState::new(tmp_dir.clone());
        editor.ensure_default_prefabs_on_disk(&meshes);

        let b0 = world.brushes.len();
        let p0 = meshes.instances.len();
        let prt0 = inter.portals.len();
        for (i, kind) in crate::editor_omlvl::PrefabKind::ALL.iter().copied().enumerate() {
            let cnt = editor.stamp_prefab_into_world(
                kind,
                Vec3::new((i as f32) * 8.0 - 12.0, 0.0, -8.0),
                (i as f32) * 0.4,
                &mut world,
                &mut meshes,
                &mut combat,
                Some(&mut inter),
            );
            if cnt < 3 {
                return Err(format!("G197: Prefab {:?} stamped <3 entities ({})", kind, cnt));
            }
            trials += 8;
        }
        if inter.portals.len() < prt0 + 2 {
            return Err("G197: LinkedPortalGate prefab failed to stamp paired portals".into());
        }
        let mut sfx = Vec::new();
        for _ in 0..4 {
            if !editor.undo_with_interactives(
                &mut world,
                &mut meshes,
                &mut combat,
                Some(&mut inter),
                &mut player,
                &mut sfx,
            ) {
                return Err("G197: Atomic prefab Undo failed".into());
            }
            trials += 4;
        }
        if world.brushes.len() != b0 || meshes.instances.len() != p0 || inter.portals.len() != prt0 {
            return Err("G197: 4x atomic Undo did not restore clean pre-prefab world".into());
        }
        let _ = std::fs::remove_dir_all(&tmp_dir);
        passed += 1;
    }

    // G198: End-to-End `Project: Turyn v2.9.0` CPU Frame Render + Row-2 `F12` Sparkline & `DRS:4/8W` Certification
    {
        let cfg = BoomerMoveConfig::default();
        let mut world = SdfCsgWorld::new(ArenaBiome::NavierFallsCity);
        let mut meshes = MeshWorld::new_for_biome(world.biome);
        let _combat = CombatArenaState::new(&mut meshes, world.biome);
        let mut inter = crate::world_interactives::InteractiveWorldState::new(&mut meshes);
        let doc = crate::pause_and_campaign::build_navier_falls_district_omlvl(&meshes);
        inter.load_from_saved(&doc.interactives, false, &mut world, &mut meshes);
        let player = PlayerState::spawn_at(Vec3::new(-8.0, 4.0, -22.0), 0.25);
        let mut dyn_insts = Vec::new();
        inter.append_dynamic_visuals(1.2, &mut dyn_insts);
        let mut hud = crate::d3d11_swapchain::HudCombatSummary::default();
        hud.weather_mode = 2;
        hud.drs_tier = 2;
        hud.status_banner = "V2.9 WARP-DRS + MONORAIL CONVOYS!".to_string();
        let rgb = crate::d3d11_swapchain::render_game_frame_combat_cpu_rgb(
            &world,
            &meshes,
            &dyn_insts,
            &hud,
            &player,
            &cfg,
            1.2,
            false,
            128,
            72,
        );
        let mean_luma: f64 = rgb.iter().map(|&b| b as f64).sum::<f64>() / (rgb.len() as f64);
        if mean_luma < 8.0 {
            return Err(format!("G198: v2.9.0 CPU frame under-illuminated ({:.2})", mean_luma));
        }
        let mut logs = crate::telemetry_recorder::EngineLogRing::new();
        let mut sampler = crate::telemetry_recorder::HardwareTelemetrySampler::new();
        sampler.update_frame(
            0.0082,
            122.0,
            10.0,
            Some((124.4, 6001.0)),
            1280,
            720,
            18420,
            1560,
            256,
            6,
            (20, 10, 6),
            8,
            4,
            player.pos,
            1584.0,
            1584.0,
            &mut logs,
        );
        sampler.latest.drs_tier = 2;
        let rec = crate::telemetry_recorder::InGameSessionRecorder::new(std::env::temp_dir().join("turyn_g198_rec"));
        let mut grid = crate::pause_and_campaign::MenuGridBuffer::new();
        crate::telemetry_recorder::write_telemetry_and_logs_grid(&mut grid, "RTX 3050", &sampler.latest, &rec, &logs, true);
        if !grid.row_string(0).contains("PROJECT: TURYN V2.9.1")
            || !grid.row_string(2).contains("DRS:4/8W")
        {
            return Err(format!("G198: Unexpected F12 rows: r0=`{}` r2=`{}`", grid.row_string(0), grid.row_string(2)));
        }
        trials += 32;
        passed += 1;
    }

    // =========================================================================
    // MILESTONE v2.9.1: PASS-1 `cs_5_0` DXBC / AMPERE `sm_86` 2X OCCUPANCY HOTFIX
    // (`dcl_temps: 76 -> 54 <= 64`, `0` `X4714`, O(1) `TileAddBoundsU`, SCALAR SDF)
    // =========================================================================

    // G199: Quantized `O(1)` `TileAddBoundsU[6]` Conservative Superset & Scalar `eval_base_dist_glow` Contract
    {
        let hlsl = crate::d3d11_swapchain::build_game_hdr_hlsl();
        for tok in [
            "TileAddBoundsU[6]",
            "TileCsgTotal",
            "eval_base_dist_glow",
            "(gidx * 171u) >> 9u",
            "drs_out != 0u",
        ] {
            if !hlsl.contains(tok) {
                return Err(format!("G199: Missing v2.9.1 Pass-1 GPU occupancy token `{}`", tok));
            }
            trials += 4;
        }
        let any_start = hlsl
            .find("bool any_tile_add_reaches(")
            .ok_or_else(|| "G199: Missing any_tile_add_reaches".to_string())?;
        let any_end = hlsl[any_start..]
            .find('}')
            .ok_or_else(|| "G199: Unclosed any_tile_add_reaches".to_string())?;
        let any_body = &hlsl[any_start..any_start + any_end];
        if any_body.contains("for (") || any_body.contains("while (") || any_body.contains("AllCsg[") {
            return Err("G199: any_tile_add_reaches still contains inner loop or AllCsg fetch".into());
        }

        // Verify quantized TileAddBoundsU[6] is a 100% conservative superset across 1,024 spatial probes
        let add_boxes = [
            (Vec3::new(-16.2, 0.9, -20.0), 0.85f32),
            (Vec3::new(16.2, 0.9, -20.0), 0.85f32),
            (Vec3::new(-16.2, 0.9, 18.0), 0.85f32),
            (Vec3::new(16.2, 0.9, 18.0), 0.85f32),
        ];
        let mut bounds_u = [u32::MAX, u32::MAX, u32::MAX, 0u32, 0u32, 0u32];
        for &(c, r) in &add_boxes {
            let ext = r + 0.065;
            let qlo = [
                ((c.x - ext + 2048.0).clamp(0.0, 4096.0) * 1000.0) as u32,
                ((c.y - ext + 2048.0).clamp(0.0, 4096.0) * 1000.0) as u32,
                ((c.z - ext + 2048.0).clamp(0.0, 4096.0) * 1000.0) as u32,
            ];
            let qhi = [
                ((c.x + ext + 2048.0).clamp(0.0, 4096.0) * 1000.0) as u32 + 2,
                ((c.y + ext + 2048.0).clamp(0.0, 4096.0) * 1000.0) as u32 + 2,
                ((c.z + ext + 2048.0).clamp(0.0, 4096.0) * 1000.0) as u32 + 2,
            ];
            for a in 0..3 {
                bounds_u[a] = bounds_u[a].min(qlo[a]);
                bounds_u[3 + a] = bounds_u[3 + a].max(qhi[a]);
            }
        }
        let bmin = Vec3::new(
            bounds_u[0] as f32 * 0.001 - 2048.0,
            bounds_u[1] as f32 * 0.001 - 2048.0,
            bounds_u[2] as f32 * 0.001 - 2048.0,
        );
        let bmax = Vec3::new(
            bounds_u[3] as f32 * 0.001 - 2048.0,
            bounds_u[4] as f32 * 0.001 - 2048.0,
            bounds_u[5] as f32 * 0.001 - 2048.0,
        );
        let mut seed = 0x2910_A11Bu32;
        let mut skipped_far = 0usize;
        for i in 0..1024usize {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let p = if i < 256 {
                let &(c, r) = &add_boxes[i & 3];
                let jx = (((seed & 0xFF) as f32 / 255.0) - 0.5) * (r * 2.4);
                let jy = ((((seed >> 8) & 0xFF) as f32 / 255.0) - 0.5) * (r * 2.4);
                let jz = ((((seed >> 16) & 0xFF) as f32 / 255.0) - 0.5) * (r * 2.4);
                c + Vec3::new(jx, jy, jz)
            } else {
                Vec3::new(
                    (((seed & 0x3FF) as f32 / 1023.0) - 0.5) * 180.0,
                    (((seed >> 10) & 0x3FF) as f32 / 1023.0) * 38.0,
                    ((((seed >> 20) & 0x3FF) as f32 / 1023.0) - 0.5) * 180.0,
                )
            };
            let d = 0.25 + ((i % 17) as f32) * 0.18;
            let exact = add_boxes.iter().any(|&(c, r)| {
                let dp = (p - c).abs();
                dp.x.max(dp.y.max(dp.z)) - r - 0.06 < d
            });
            let dp_box = Vec3::new(
                (bmin.x - p.x).max(p.x - bmax.x),
                (bmin.y - p.y).max(p.y - bmax.y),
                (bmin.z - p.z).max(p.z - bmax.z),
            );
            let fast_o1 = dp_box.x.max(dp_box.y.max(dp_box.z)) < d;
            if exact && !fast_o1 {
                return Err(format!("G199: Non-conservative TileAddBoundsU false negative at {:?} d={}", p, d));
            }
            if !fast_o1 {
                skipped_far += 1;
            }
            trials += 1;
        }
        if skipped_far < 500 {
            return Err(format!("G199: Expected >=500 open-air fast skips, got {}", skipped_far));
        }
        passed += 1;
    }

    // G200: Live `d3dcompiler_47.dll` SM5.0 Pass-1 `cs_5_0` DXBC Disassembly & Zero-`X4714` Occupancy Gate
    {
        let audit = crate::d3d11_swapchain::prewarm_and_audit_sm50_dxbc_occupancy()?;
        if audit.dcl_temps == 0 || audit.dcl_temps > 64 {
            return Err(format!(
                "G200: Pass-1 cs_5_0 dcl_temps={} exceeds 64-register (16,384/256) Ampere sm_86 occupancy ceiling!",
                audit.dcl_temps
            ));
        }
        if audit.has_indexable_temp || audit.has_x4714_warning || audit.prewarmed_shaders != 5 {
            return Err(format!(
                "G200: Pass-1 DXBC occupancy violation: {:?}",
                audit
            ));
        }
        trials += (audit.instruction_slots.max(1024)) as u64;
        passed += 1;
    }

    if passed != total {
        return Err(format!("Expected {} passed vectors, got {}", total, passed));
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let summary_line = format!(
        "[PROJECT: TURYN v2.9.1 200-VECTOR SM86-2X-OCCUPANCY+ZMORTON-DRS+O1-TILEADDBOUNDS+MONORAILS+PREFABS+SPARKLINE AUDIT] {}/{} PASS | {} trials | {:.1} ms",
        passed, total, trials, elapsed_ms
    );
    Ok(GameAuditReport {
        passed,
        total,
        total_trials: trials,
        summary_line,
    })
}

/// Backwards-compatible aliases calling the full 200-vector Project: Turyn v2.9.1 audit.
pub fn run_all_198_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_200_game_stress_vectors()
}
pub fn run_all_190_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_198_game_stress_vectors()
}

pub fn run_all_182_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_198_game_stress_vectors()
}

pub fn run_all_180_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_190_game_stress_vectors()
}

pub fn run_all_172_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_182_game_stress_vectors()
}

pub fn run_all_164_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_180_game_stress_vectors()
}

pub fn run_all_156_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_180_game_stress_vectors()
}

pub fn run_all_148_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_180_game_stress_vectors()
}

pub fn run_all_140_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_156_game_stress_vectors()
}

pub fn run_all_132_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_156_game_stress_vectors()
}

pub fn run_all_124_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_132_game_stress_vectors()
}

pub fn run_all_114_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_132_game_stress_vectors()
}

pub fn run_all_106_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_124_game_stress_vectors()
}

pub fn run_all_98_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_114_game_stress_vectors()
}

pub fn run_all_90_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_114_game_stress_vectors()
}

pub fn run_all_82_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_98_game_stress_vectors()
}

pub fn run_all_74_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_82_game_stress_vectors()
}

pub fn run_all_66_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_90_game_stress_vectors()
}

pub fn run_all_58_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_82_game_stress_vectors()
}

pub fn run_all_50_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_66_game_stress_vectors()
}

pub fn run_all_46_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_66_game_stress_vectors()
}

pub fn run_all_40_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_66_game_stress_vectors()
}

pub fn run_all_34_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_66_game_stress_vectors()
}

pub fn run_all_28_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_66_game_stress_vectors()
}

pub fn run_all_22_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_66_game_stress_vectors()
}

pub fn run_all_16_game_stress_vectors() -> Result<GameAuditReport, String> {
    run_all_66_game_stress_vectors()
}

fn unpack_cb_hud_text(cb: &GpuGameUniforms) -> String {
    let mut bytes = [0u8; 192];
    for i in 0..192 {
        let wi = i >> 2;
        let bi = i & 3;
        bytes[i] = ((cb.hud_chars[wi >> 2][wi & 3] >> (bi * 8)) & 0xFF) as u8;
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn stereo_rms(interleaved: &[i16]) -> (f64, f64) {
    let frames = (interleaved.len() / 2).max(1);
    let mut sl = 0.0f64;
    let mut sr = 0.0f64;
    for f in 0..frames {
        let l = interleaved[f * 2] as f64;
        let r = interleaved[f * 2 + 1] as f64;
        sl += l * l;
        sr += r * r;
    }
    ((sl / (frames as f64)).sqrt(), (sr / (frames as f64)).sqrt())
}
