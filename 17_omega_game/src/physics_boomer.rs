// =============================================================================
// physics_boomer.rs - 120 Hz Fixed-Timestep Quake / Ultrakill Boomer-Shooter
// Unified Hybrid Physics: Swept Capsule Collide-and-Slide & Raycasts Against
// Analytic 3D SDF + 256-Slot CSG, `.OBJ` Flat-BVH Meshes, 90/180-Degree M.C.
// Escher Arbitrary Gravity Frames & Non-Euclidean Portal Ray-Teleportation!
// =============================================================================

use crate::audio_winmm::{SfxEvent, SfxKind};
use crate::math3d::{
    camera_basis_from_gravity_frame, minimal_arc_rotate, Ray3, Vec3,
};
use crate::obj_mesh_bvh::MeshWorld;
use crate::sdf_csg_world::{SdfCsgWorld, SdfRayHit, MAT_JUMPPAD, MAT_LAVA_HAZARD};

pub const FIXED_HZ: f32 = 120.0;
pub const FIXED_DT: f32 = 1.0 / FIXED_HZ;
pub const QUAKE_UNITS_PER_METER: f32 = 32.0;

#[derive(Copy, Clone, Debug)]
pub struct BoomerMoveConfig {
    pub capsule_radius: f32,
    pub eye_height: f32,
    pub gravity: f32,
    pub ground_max_speed: f32,
    pub ground_accel: f32,
    pub ground_friction: f32,
    pub air_wish_cap: f32,
    pub air_accel: f32,
    pub max_total_horiz_speed: f32,
    pub jump_speed: f32,
    pub dash_speed: f32,
    pub grapple_max_range: f32,
    pub grapple_pull_accel: f32,
}

impl Default for BoomerMoveConfig {
    fn default() -> Self {
        Self {
            capsule_radius: 0.44,
            eye_height: 1.62,
            gravity: 24.5,
            ground_max_speed: 11.8,      // 377.6 u/s base sprint
            ground_accel: 11.5,
            ground_friction: 7.2,
            air_wish_cap: 3.4,           // Classic Quake air-strafe wish cap
            air_accel: 36.0,             // Snappy air-strafe curve gain
            max_total_horiz_speed: 30.0, // 960 u/s speed ceiling!
            jump_speed: 9.6,
            dash_speed: 22.8,
            grapple_max_range: 52.0,
            grapple_pull_accel: 42.0,
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct FrameMoveIntent {
    pub move_forward: f32,
    pub move_right: f32,
    pub jump_held: bool,
    pub jump_pressed: bool,
    pub dash_pressed: bool,
    pub grapple_held: bool,
    pub grapple_pressed: bool,
    pub fire_rail_pressed: bool,
    pub carve_csg_pressed: bool,
    pub build_csg_pressed: bool,
    pub spawn_obj_pressed: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct RailBeamVisual {
    pub start: Vec3,
    pub end: Vec3,
    pub timer: f32,
}

#[derive(Clone, Debug)]
pub struct PlayerState {
    pub pos: Vec3,
    pub prev_pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub grounded: bool,
    pub coyote_timer: f32,
    pub jump_buffer_timer: f32,
    pub dash_charges: f32,
    pub dash_active_timer: f32,
    pub grapple_anchor: Option<Vec3>,
    pub grapple_rope_len: f32,
    pub grapple_target_valid: bool,
    pub rail_cooldown: f32,
    pub csg_cooldown: f32,
    pub rail_beam: Option<RailBeamVisual>,
    pub weapon_recoil: f32,
    pub bob_phase: f32,
    pub dynamic_fov_deg: f32,
    pub footstep_accum: f32,
    pub peak_speed_ups: f32,
    // Milestone v1.3 Arbitrary 3D M.C. Escher Gravity Frame & Portal Traversal State
    pub grav_up: Vec3,
    pub target_grav_up: Vec3,
    pub grav_north: Vec3,
    pub manual_grav_timer: f32,
    pub portal_cooldown: f32,
    // Milestone v2.9.0 Inertial Moving-Platform & Navier Monorail Convoy State
    pub platform_vel: Vec3,
    pub platform_coyote_timer: f32,
    pub platform_launch_timer: f32,
}

impl PlayerState {
    pub fn spawn_at(pos: Vec3, yaw: f32) -> Self {
        Self {
            pos,
            prev_pos: pos,
            vel: Vec3::ZERO,
            yaw,
            pitch: 0.0,
            grounded: false,
            coyote_timer: 0.0,
            jump_buffer_timer: 0.0,
            dash_charges: 2.0,
            dash_active_timer: 0.0,
            grapple_anchor: None,
            grapple_rope_len: 0.0,
            grapple_target_valid: false,
            rail_cooldown: 0.0,
            csg_cooldown: 0.0,
            rail_beam: None,
            weapon_recoil: 0.0,
            bob_phase: 0.0,
            dynamic_fov_deg: 95.0,
            footstep_accum: 0.0,
            peak_speed_ups: 0.0,
            grav_up: Vec3::UP,
            target_grav_up: Vec3::UP,
            grav_north: Vec3::new(0.0, 0.0, 1.0),
            manual_grav_timer: 0.0,
            portal_cooldown: 0.0,
            platform_vel: Vec3::ZERO,
            platform_coyote_timer: 0.0,
            platform_launch_timer: 0.0,
        }
    }

    #[inline]
    pub fn camera_basis(&self) -> (Vec3, Vec3, Vec3) {
        let (f, r, u, _, _) =
            camera_basis_from_gravity_frame(self.yaw, self.pitch, self.grav_up, self.grav_north);
        (f, r, u)
    }

    #[inline]
    pub fn camera_basis_with_pitch(&self, pitch_override: f32) -> (Vec3, Vec3, Vec3) {
        let (f, r, u, _, _) = camera_basis_from_gravity_frame(
            self.yaw,
            pitch_override,
            self.grav_up,
            self.grav_north,
        );
        (f, r, u)
    }

    #[inline]
    pub fn tangent_speed(&self) -> f32 {
        let u = self.grav_up.normalized_or(Vec3::UP);
        (self.vel - u * self.vel.dot(u)).len()
    }

    #[inline]
    pub fn eye_pos(&self, cfg: &BoomerMoveConfig) -> Vec3 {
        self.pos + self.grav_up * cfg.eye_height
    }

    #[inline]
    pub fn interpolated_eye_pos(&self, cfg: &BoomerMoveConfig, alpha: f32) -> Vec3 {
        let p = self.prev_pos.lerp(self.pos, alpha.clamp(0.0, 1.0));
        let bob = if self.grounded {
            (self.bob_phase.sin()) * 0.035 * (self.tangent_speed() / 11.8).min(1.2)
        } else {
            0.0
        };
        p + self.grav_up * (cfg.eye_height + bob)
    }

    #[inline]
    pub fn speed_ups(&self) -> f32 {
        let u = self.grav_up.normalized_or(Vec3::UP);
        let v_tan = self.vel - u * self.vel.dot(u);
        let eff_tan = if self.grounded && self.platform_coyote_timer > 0.04 {
            let p_tan = self.platform_vel - u * self.platform_vel.dot(u);
            v_tan + p_tan
        } else {
            v_tan
        };
        eff_tan.len() * QUAKE_UNITS_PER_METER
    }

    pub fn apply_mouse_look(&mut self, dx_counts: f32, dy_counts: f32, sensitivity: f32) {
        self.yaw += dx_counts * sensitivity;
        self.pitch = (self.pitch - dy_counts * sensitivity).clamp(-1.50, 1.50);
    }

    pub fn set_target_gravity(&mut self, new_up: Vec3) {
        let nu = new_up.normalized_or(Vec3::UP);
        self.target_grav_up = nu;
    }

    /// Instantaneously re-anchors Turyn's local gravity up-vector while parallel-transporting
    /// `grav_north` (used when exiting a 90-degree rotated Non-Euclidean Escher Portal!).
    pub fn snap_gravity_instant(&mut self, new_up: Vec3) {
        let nu = new_up.normalized_or(Vec3::UP);
        self.grav_north = minimal_arc_rotate(self.grav_north, self.grav_up, nu);
        self.grav_north = (self.grav_north - nu * self.grav_north.dot(nu))
            .normalized_or(Vec3::new(0.0, 0.0, 1.0));
        self.grav_up = nu;
        self.target_grav_up = nu;
    }

    pub fn step_gravity_reorientation(&mut self, dt: f32) {
        let target = self.target_grav_up.normalized_or(Vec3::UP);
        let cur = self.grav_up.normalized_or(Vec3::UP);
        let dot = cur.dot(target).clamp(-1.0, 1.0);
        if dot > 0.9998 {
            if dot < 0.99999 {
                self.grav_north = minimal_arc_rotate(self.grav_north, cur, target);
                self.grav_up = target;
            }
            return;
        }
        // Smooth ~8.5 rad/s angular transition (~0.18s for a crisp 90-deg Escher wall transition!)
        let angle = dot.acos();
        let max_step = 8.5 * dt;
        let next_up = if angle <= max_step {
            target
        } else {
            let t = (max_step / angle).clamp(0.0, 1.0);
            // Safe chord nudge even across 180-deg ceiling inversions
            let nudged = if dot < -0.98 {
                let ortho = cur
                    .cross(self.grav_north)
                    .normalized_or(Vec3::new(1.0, 0.0, 0.0));
                (cur + ortho * 0.25).normalized()
            } else {
                cur
            };
            nudged.lerp(target, t).normalized_or(target)
        };
        self.grav_north = minimal_arc_rotate(self.grav_north, cur, next_up);
        self.grav_north = (self.grav_north - next_up * self.grav_north.dot(next_up))
            .normalized_or(Vec3::new(0.0, 0.0, 1.0));
        self.grav_up = next_up;
    }

    /// Milestone v1.3 Active Escher Gravity-Fold Ability (`Z` Key / Xbox `D-Pad Left`):
    /// Aim at any wall or ceiling within `42m` to fold Turyn's local gravity vector onto that
    /// surface for `10.0s` (or press again while folded to restore standard `+Y` floor gravity!).
    pub fn cast_escher_gravity_fold(
        &mut self,
        cfg: &BoomerMoveConfig,
        world: &SdfCsgWorld,
        meshes: &MeshWorld,
        sfx_out: &mut Vec<SfxEvent>,
    ) -> bool {
        if self.target_grav_up.dot(Vec3::UP) < 0.92 {
            self.set_target_gravity(Vec3::UP);
            self.manual_grav_timer = 0.0;
            self.grounded = false;
            sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
            return true;
        }
        let eye = self.eye_pos(cfg);
        let (cam_fwd, _, _) = self.camera_basis();
        let ray = Ray3::new(eye, cam_fwd);
        let next_up = if let Some(hit) = hybrid_raycast(world, meshes, ray, 44.0) {
            // Snap close-to-cardinal normals cleanly to exact cardinal Escher axes for crisp wall-running!
            snap_to_clean_escher_axis(hit.normal)
        } else {
            // Open-air fallback: 90-degree lateral Escher wall fold toward nearest cardinal look direction!
            snap_to_clean_escher_axis(-cam_fwd)
        };
        if next_up.dot(self.target_grav_up) > 0.94 {
            // Looking at standard floor -> invert 180 degrees onto the Escher ceiling!
            self.set_target_gravity(Vec3::new(0.0, -1.0, 0.0));
        } else {
            self.set_target_gravity(next_up);
        }
        self.manual_grav_timer = 10.0;
        // Crisp detach hop off current surface so capsule glides smoothly into the new gravity well
        self.pos += self.grav_up * 0.18;
        self.vel += self.grav_up * 3.2;
        self.grounded = false;
        sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
        true
    }

    /// Human-readable HUD tag for Turyn's active gravity orientation (`+Y`, `90W`, `180C`).
    pub fn gravity_hud_badge(&self) -> &'static str {
        let d = self.grav_up.dot(Vec3::UP);
        if d > 0.85 {
            "GRV:0D"
        } else if d < -0.70 {
            "GRV:180C"
        } else {
            "GRV:90W"
        }
    }
}

#[inline]
pub fn snap_to_clean_escher_axis(n: Vec3) -> Vec3 {
    let u = n.normalized_or(Vec3::UP);
    let ax = u.x.abs();
    let ay = u.y.abs();
    let az = u.z.abs();
    if ax >= ay && ax >= az && ax > 0.65 {
        Vec3::new(u.x.signum(), 0.0, 0.0)
    } else if ay >= ax && ay >= az && ay > 0.65 {
        Vec3::new(0.0, u.y.signum(), 0.0)
    } else if az > 0.65 {
        Vec3::new(0.0, 0.0, u.z.signum())
    } else {
        u
    }
}

/// Raw single-segment Euclidean raycast against 3D SDF+CSG + `.OBJ` BVH meshes.
#[inline]
pub fn hybrid_raycast_euclidean(
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    ray: Ray3,
    max_dist: f32,
) -> Option<SdfRayHit> {
    let sdf_hit = world.raycast(ray, max_dist);
    let mesh_max = sdf_hit.map(|h| h.dist).unwrap_or(max_dist);
    if let Some(m_hit) = meshes.raycast(ray, mesh_max) {
        Some(m_hit)
    } else {
        sdf_hit
    }
}

/// Portal-aware Non-Euclidean raycast returning:
/// `(final_hit, Option<(portal_entry_pt, warped_exit_ray, t_before_portal)>)`.
pub fn hybrid_raycast_portal_aware(
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    ray: Ray3,
    max_dist: f32,
) -> (Option<SdfRayHit>, Option<(Vec3, Ray3, f32)>) {
    let euc_hit = hybrid_raycast_euclidean(world, meshes, ray, max_dist);
    let first_limit = euc_hit.map(|h| h.dist).unwrap_or(max_dist);
    if !world.active_portals.is_empty() {
        if let Some((t_p, _nx, _ny, Some(warped_ray), _cm)) =
            world.intersect_portal_aperture(ray, first_limit)
        {
            let rem = (max_dist - t_p).max(0.5);
            let entry_pt = ray.at(t_p);
            let far_hit = hybrid_raycast_euclidean(world, meshes, warped_ray, rem).map(|mut fh| {
                fh.dist += t_p;
                fh
            });
            return (far_hit, Some((entry_pt, warped_ray, t_p)));
        }
    }
    (euc_hit, None)
}

/// Unified exact raycast against 3D SDF + 256-CSG, `.OBJ` BVH meshes, AND Non-Euclidean Portals!
pub fn hybrid_raycast(
    world: &SdfCsgWorld,
    meshes: &MeshWorld,
    ray: Ray3,
    max_dist: f32,
) -> Option<SdfRayHit> {
    hybrid_raycast_portal_aware(world, meshes, ray, max_dist).0
}

/// Backwards-compatible SDF-only wrapper (passes an empty `MeshWorld`).
pub fn step_player_120hz(
    player: &mut PlayerState,
    intent: &FrameMoveIntent,
    cfg: &BoomerMoveConfig,
    world: &mut SdfCsgWorld,
    sfx_out: &mut Vec<SfxEvent>,
    dt: f32,
) {
    let mut empty_meshes = MeshWorld {
        templates: Vec::new(),
        instances: Vec::new(),
        interactive_colliders: Vec::new(),
        kinematic_colliders: Vec::new(),
        active_template: 0,
        user_template_count: 0,
        gpu_dirty: false,
        static_tlas: Default::default(),
    };
    step_player_120hz_hybrid(player, intent, cfg, world, &mut empty_meshes, sfx_out, dt);
}

/// Advances one deterministic `120 Hz` Hybrid `.OBJ` + 3D SDF/CSG + Arbitrary Escher-Gravity tick!
pub fn step_player_120hz_hybrid(
    player: &mut PlayerState,
    intent: &FrameMoveIntent,
    cfg: &BoomerMoveConfig,
    world: &mut SdfCsgWorld,
    meshes: &mut MeshWorld,
    sfx_out: &mut Vec<SfxEvent>,
    dt: f32,
) {
    player.prev_pos = player.pos;

    // 1. Timers, cooldowns & smooth Escher gravity-frame reorientation
    player.coyote_timer = (player.coyote_timer - dt).max(0.0);
    player.jump_buffer_timer = (player.jump_buffer_timer - dt).max(0.0);
    player.dash_active_timer = (player.dash_active_timer - dt).max(0.0);
    player.rail_cooldown = (player.rail_cooldown - dt).max(0.0);
    player.csg_cooldown = (player.csg_cooldown - dt).max(0.0);
    player.portal_cooldown = (player.portal_cooldown - dt).max(0.0);
    player.weapon_recoil = (player.weapon_recoil - dt * 4.5).max(0.0);
    player.dash_charges = (player.dash_charges + dt * 0.72).min(2.0);
    if player.manual_grav_timer > 0.0 {
        player.manual_grav_timer = (player.manual_grav_timer - dt).max(0.0);
        if player.manual_grav_timer <= 0.0 && player.target_grav_up.dot(Vec3::UP) < 0.95 {
            player.set_target_gravity(Vec3::UP);
            sfx_out.push(SfxEvent::local(SfxKind::GravityFoldShift));
        }
    }
    player.step_gravity_reorientation(dt);

    if let Some(ref mut rb) = player.rail_beam {
        rb.timer -= dt;
        if rb.timer <= 0.0 {
            player.rail_beam = None;
        }
    }

    let had_platform_coyote = player.platform_coyote_timer > 0.0;
    player.platform_coyote_timer = (player.platform_coyote_timer - dt).max(0.0);
    player.platform_launch_timer = (player.platform_launch_timer - dt).max(0.0);
    if player.platform_coyote_timer <= 0.0 && player.platform_launch_timer <= 0.0 {
        player.platform_vel = Vec3::ZERO;
    }

    if intent.jump_pressed {
        player.jump_buffer_timer = 0.12;
    }

    let u = player.grav_up.normalized_or(Vec3::UP);
    let (cam_fwd, cam_right, _cam_up, flat_fwd, flat_right) =
        camera_basis_from_gravity_frame(player.yaw, player.pitch, u, player.grav_north);

    let wish_raw = flat_fwd * intent.move_forward + flat_right * intent.move_right;
    let wish_len = wish_raw.len();
    let wish_dir = if wish_len > 1e-4 {
        wish_raw * (1.0 / wish_len)
    } else {
        Vec3::ZERO
    };
    let wish_mag = wish_len.min(1.0);

    // Unified reticle grapple check (hits 3D SDF rings/pillars, `.OBJ` meshes, AND through Portals!)
    let eye = player.eye_pos(cfg);
    let aim_ray = Ray3::new(eye, cam_fwd);
    let aim_hit = hybrid_raycast(world, meshes, aim_ray, cfg.grapple_max_range);
    player.grapple_target_valid = aim_hit.is_some();

    // 2. Directional Dash (`Left Shift` / Xbox `B` or `L3`, 2 regenerating charges in local gravity plane!)
    let mut injected_platform_inertia = false;
    if intent.dash_pressed && player.dash_charges >= 1.0 {
        player.dash_charges -= 1.0;
        player.dash_active_timer = 0.16;
        let dash_dir = if wish_len > 0.1 { wish_dir } else { flat_fwd };
        let v_up = player.vel.dot(u);
        let v_tan_len = (player.vel - u * v_up).len();
        let keep_speed = v_tan_len.max(cfg.dash_speed);
        player.vel = dash_dir * keep_speed + u * v_up.max(2.2);
        if had_platform_coyote && player.platform_vel.len_sq() > 0.25 {
            let p_vu = player.platform_vel.dot(u).max(0.0);
            let p_tan = player.platform_vel - u * player.platform_vel.dot(u);
            player.vel += p_tan + u * p_vu;
            player.platform_launch_timer = 3.2;
            player.platform_coyote_timer = 0.0;
            injected_platform_inertia = true;
        }
        player.grounded = false;
        sfx_out.push(SfxEvent::local(SfxKind::Dash));
    }

    // 3. Bunny-Hop / Coyote Jump along local `grav_up` (processed BEFORE ground friction!)
    let can_jump = player.grounded || player.coyote_timer > 0.0 || had_platform_coyote;
    let wants_jump = player.jump_buffer_timer > 0.0 || (player.grounded && intent.jump_held);
    if can_jump && wants_jump {
        let v_up = player.vel.dot(u);
        let mut v_tan = player.vel - u * v_up;
        let mut lift = cfg.jump_speed;
        if had_platform_coyote && !injected_platform_inertia && player.platform_vel.len_sq() > 0.25 {
            let p_vu = player.platform_vel.dot(u).max(0.0);
            let p_tan = player.platform_vel - u * player.platform_vel.dot(u);
            v_tan += p_tan;
            lift += p_vu;
            player.platform_launch_timer = 3.2;
        }
        player.vel = v_tan + u * lift;
        player.grounded = false;
        player.coyote_timer = 0.0;
        player.platform_coyote_timer = 0.0;
        player.jump_buffer_timer = 0.0;
        sfx_out.push(SfxEvent::local(SfxKind::Jump));
    }

    // 4. Local-Tangent Ground Friction & Quake Air-Strafe Accel (works on floors, 90-deg walls & 180-deg ceilings!)
    if player.grounded {
        let v_up = player.vel.dot(u);
        let mut v_tan = player.vel - u * v_up;
        let spd = v_tan.len();
        if spd > 1e-4 {
            let control = spd.max(3.5);
            let drop = control * cfg.ground_friction * dt;
            let scale = (spd - drop).max(0.0) / spd;
            v_tan = v_tan * scale;
        }
        player.vel = v_tan + u * v_up;
        let wish_spd = cfg.ground_max_speed * wish_mag;
        accelerate_quake_3d(&mut player.vel, wish_dir, wish_spd, cfg.ground_accel, dt);
    } else {
        let wish_spd = cfg.air_wish_cap * wish_mag;
        accelerate_quake_3d(&mut player.vel, wish_dir, wish_spd, cfg.air_accel, dt);
    }

    // 5. Physical 3D SDF + `.OBJ` BVH Grapple Hook (`RMB`/`E` or Xbox `LT`)
    if intent.grapple_pressed && player.grapple_anchor.is_none() {
        if let Some(hit) = aim_hit {
            player.grapple_anchor = Some(hit.point);
            let to_hit = hit.point - eye;
            let d_hit = to_hit.len().max(2.5);
            player.grapple_rope_len = d_hit;
            let g_dir = to_hit * (1.0 / d_hit);
            player.vel += g_dir * 7.5;
            let v_up = player.vel.dot(u);
            if v_up < 4.5 {
                player.vel += u * (4.5 - v_up);
            }
            player.grounded = false;
            sfx_out.push(SfxEvent::at(SfxKind::GrappleLatch, hit.point));
        }
    } else if !intent.grapple_held && player.grapple_anchor.is_some() {
        player.grapple_anchor = None;
        sfx_out.push(SfxEvent::local(SfxKind::GrappleRelease));
    }

    if let Some(anchor) = player.grapple_anchor {
        let to_anchor = anchor - player.eye_pos(cfg);
        let dist = to_anchor.len();
        if dist < 1.8 || dist > cfg.grapple_max_range * 1.25 {
            player.grapple_anchor = None;
        } else {
            let dir = to_anchor * (1.0 / dist);
            player.grapple_rope_len = (player.grapple_rope_len - 11.0 * dt).max(2.2);
            player.vel += dir * (cfg.grapple_pull_accel * dt);
            if dist > player.grapple_rope_len {
                let radial_v = player.vel.dot(dir);
                if radial_v < 0.0 {
                    player.vel -= dir * (radial_v * 0.92);
                }
            }
            player.vel += wish_dir * (9.5 * dt);
        }
    }

    // 6. Local Gravity along `-grav_up` & 960 UPS Tangent Speed Ceiling
    let grav_scale = if player.dash_active_timer > 0.0 {
        0.25
    } else if player.grapple_anchor.is_some() {
        0.55
    } else {
        1.0
    };
    player.vel -= u * (cfg.gravity * grav_scale * dt);

    let v_up_now = player.vel.dot(u);
    let v_tan_now = player.vel - u * v_up_now;
    let h_spd = v_tan_now.len();
    let eff_horiz_cap = if player.platform_launch_timer > 0.0 {
        (cfg.max_total_horiz_speed + player.platform_vel.len() + 6.0).min(56.0) // up to ~1,792 UPS Super-Jump!
    } else {
        cfg.max_total_horiz_speed
    };
    if h_spd > eff_horiz_cap {
        let sc = eff_horiz_cap / h_spd;
        player.vel = v_tan_now * sc + u * v_up_now;
    }

    // 7. Swept 3-Sphere Capsule Collide-and-Slide Oriented Along `grav_up`!
    let was_grounded = player.grounded;
    let pre_fall_vu = player.vel.dot(u);
    let mut hit_mat = 0u16;
    let mut grounded_now = false;

    let substeps = 2;
    let sub_dt = dt / (substeps as f32);
    let offsets = [cfg.capsule_radius, 0.92, cfg.eye_height + 0.12];
    let has_mesh_colliders = !meshes.instances.is_empty()
        || !meshes.interactive_colliders.is_empty()
        || !meshes.kinematic_colliders.is_empty();

    for _ in 0..substeps {
        player.pos += player.vel * sub_dt;
        for _iter in 0..3 {
            // 7a. Analytic 3D SDF + 256-Brush CSG collision
            for (idx, &oy) in offsets.iter().enumerate() {
                let sp = player.pos + u * oy;
                let (d, mat) = world.eval_sdf_with_mat(sp);
                let pen = cfg.capsule_radius - d;
                if pen > 0.0 {
                    let n = world.estimate_normal(sp);
                    player.pos += n * pen;
                    let vn = player.vel.dot(n);
                    if vn < 0.0 {
                        player.vel -= n * vn;
                    }
                    if idx == 0 && n.dot(u) > 0.62 {
                        grounded_now = true;
                        hit_mat = mat;
                    } else if hit_mat == 0 {
                        hit_mat = mat;
                    }
                }
            }

            // 7b. Exact Voronoi Sphere-vs-BVH `.OBJ` + Interactive Airlock/Bulkhead collision!
            if has_mesh_colliders {
                for (idx, &oy) in offsets.iter().enumerate() {
                    let sp = player.pos + u * oy;
                    if let Some((n, pen, mat)) = meshes.collide_sphere(sp, cfg.capsule_radius) {
                        player.pos += n * pen;
                        let vn = player.vel.dot(n);
                        if vn < 0.0 {
                            player.vel -= n * vn;
                        }
                        if idx == 0 && n.dot(u) > 0.58 {
                            grounded_now = true;
                            if hit_mat == 0 {
                                hit_mat = mat;
                            }
                        } else if hit_mat == 0 {
                            hit_mat = mat;
                        }
                    }
                }
            }
        }
    }

    // Milestone v1.8/v1.9 Open-Sky Astral Canopy Guard: Raises ceiling to 48.0m in expanded 4-Stratum Navier Falls!
    let max_canopy_y = if matches!(
        world.biome,
        crate::sdf_csg_world::ArenaBiome::NavierFallsCity
            | crate::sdf_csg_world::ArenaBiome::EventInfinityAbyss
    ) {
        48.0
    } else {
        42.0
    };
    if player.pos.y > max_canopy_y {
        player.pos.y = max_canopy_y;
        if player.vel.y > 0.0 {
            player.vel.y = 0.0;
        }
        if u.y < -0.5 {
            grounded_now = true;
        }
    }

    // Ground snap check along `-grav_up` for smooth down-ramp & `.OBJ` sticking
    if !grounded_now && was_grounded && player.vel.dot(u) <= 0.2 {
        let probe = player.pos + u * (cfg.capsule_radius - 0.14);
        let (d, mat) = world.eval_sdf_with_mat(probe);
        if d < cfg.capsule_radius {
            let n = world.estimate_normal(probe);
            if n.dot(u) > 0.65 {
                player.pos += u * (cfg.capsule_radius - d).min(0.16);
                let vu = player.vel.dot(u);
                if vu > 0.0 {
                    player.vel -= u * vu;
                }
                grounded_now = true;
                hit_mat = mat;
            }
        } else if let Some((n, pen, mat)) = meshes.collide_sphere(probe, cfg.capsule_radius) {
            if n.dot(u) > 0.62 {
                player.pos += u * pen.min(0.16);
                let vu = player.vel.dot(u);
                if vu > 0.0 {
                    player.vel -= u * vu;
                }
                grounded_now = true;
                hit_mat = mat;
            }
        }
    }

    player.grounded = grounded_now;
    if grounded_now {
        player.coyote_timer = 0.11;
        if !was_grounded && pre_fall_vu < -4.5 {
            sfx_out.push(SfxEvent::local(SfxKind::Land));
        }
        let hs = player.tangent_speed();
        if hs > 1.5 {
            player.bob_phase += hs * dt * 1.45;
            player.footstep_accum += hs * dt;
            if player.footstep_accum > 3.1 {
                player.footstep_accum = 0.0;
                let step_sfx = if player.grav_up.y < 0.72 {
                    SfxKind::EscherWallStep
                } else {
                    SfxKind::Footstep
                };
                sfx_out.push(SfxEvent::local(step_sfx));
            }
        }
    }

    // 8. Jump-Pad & Molten Lava Hazard Triggers along local `grav_up`
    if hit_mat == MAT_JUMPPAD {
        let vt = player.vel - u * player.vel.dot(u);
        let jp_v = match world.biome {
            crate::sdf_csg_world::ArenaBiome::NavierFallsCity => 25.4,
            crate::sdf_csg_world::ArenaBiome::EventInfinityAbyss => 23.4,
            _ => 19.2,
        };
        player.vel = vt + u * jp_v;
        player.grounded = false;
        player.coyote_timer = 0.0;
        sfx_out.push(SfxEvent::at(SfxKind::JumpPad, player.pos));
    } else if hit_mat == MAT_LAVA_HAZARD {
        let vt = player.vel - u * player.vel.dot(u);
        player.vel = vt + u * 16.5;
        player.grounded = false;
        sfx_out.push(SfxEvent::at(SfxKind::CsgCarveBlast, player.pos));
    }

    // 9. Weapons, Real-Time 256-Slot CSG & Live `.OBJ` Prop Spawning!
    let eye_now = player.eye_pos(cfg);
    let fire_ray = Ray3::new(eye_now, cam_fwd);

    if intent.fire_rail_pressed && player.rail_cooldown <= 0.0 {
        player.rail_cooldown = 0.26;
        player.weapon_recoil = 1.0;
        let muzzle = eye_now + cam_right * 0.24 - u * 0.18 + cam_fwd * 0.55;
        let end_pt = if let Some(hit) = hybrid_raycast(world, meshes, fire_ray, 85.0) {
            sfx_out.push(SfxEvent::at(SfxKind::RailgunImpact, hit.point));
            hit.point
        } else {
            fire_ray.at(80.0)
        };
        player.rail_beam = Some(RailBeamVisual {
            start: muzzle,
            end: end_pt,
            timer: 0.22,
        });
        sfx_out.push(SfxEvent::local(SfxKind::RailgunFire));
    }

    if intent.carve_csg_pressed && player.csg_cooldown <= 0.0 {
        player.csg_cooldown = 0.16;
        player.weapon_recoil = 0.85;
        if let Some(hit) = world.raycast(fire_ray, 65.0) {
            let to_player = eye_now - hit.point;
            let blast_d = to_player.len();
            if blast_d < 5.2 && blast_d > 1e-3 {
                if to_player.dot(u) > 0.3 {
                    let vu = player.vel.dot(u);
                    if vu < 0.0 {
                        player.vel -= u * vu;
                    }
                }
                let impulse = (1.0 - blast_d / 5.2) * 17.5;
                player.vel += to_player.normalized() * impulse;
                player.grounded = false;
            }
            world.push_subtract_sphere(hit.point, 1.95);
            sfx_out.push(SfxEvent::at(SfxKind::CsgCarveBlast, hit.point));
        }
    }

    if intent.build_csg_pressed && player.csg_cooldown <= 0.0 {
        player.csg_cooldown = 0.18;
        let place_pt = if let Some(hit) = hybrid_raycast(world, meshes, fire_ray, 16.0) {
            hit.point + hit.normal * 1.10
        } else {
            fire_ray.at(5.5)
        };
        if (place_pt - eye_now).len() > 1.85 {
            world.push_add_box(place_pt, 1.15);
            sfx_out.push(SfxEvent::at(SfxKind::CsgBuildBlock, place_pt));
        }
    }

    if intent.spawn_obj_pressed && player.csg_cooldown <= 0.0 && !meshes.templates.is_empty() {
        player.csg_cooldown = 0.20;
        let spawn_pt = if let Some(hit) = hybrid_raycast(world, meshes, fire_ray, 26.0) {
            hit.point
        } else {
            let p = fire_ray.at(8.0);
            Vec3::new(p.x, p.y.max(0.0), p.z)
        };
        if (spawn_pt - player.pos).len() > 2.05 {
            let face_yaw = player.yaw + std::f32::consts::PI;
            meshes.spawn_prop(spawn_pt, face_yaw);
            sfx_out.push(SfxEvent::at(SfxKind::CsgBuildBlock, spawn_pt));
        }
    }

    // 10. Dynamic Speed-FOV & Peak Record
    let ups = player.speed_ups();
    if ups > player.peak_speed_ups {
        player.peak_speed_ups = ups;
    }
    let target_fov = 95.0
        + ((ups - 350.0).max(0.0) / 550.0).min(1.0) * 15.0
        + if player.dash_active_timer > 0.0 { 4.0 } else { 0.0 };
    player.dynamic_fov_deg += (target_fov - player.dynamic_fov_deg) * (10.0 * dt).min(1.0);
}

#[inline]
fn accelerate_quake_3d(vel: &mut Vec3, wish_dir: Vec3, wish_speed: f32, accel: f32, dt: f32) {
    if wish_speed <= 1e-5 {
        return;
    }
    // Note: `wish_dir` already lies strictly in the tangent plane perpendicular to `grav_up`!
    let current_speed = vel.dot(wish_dir);
    let add_speed = wish_speed - current_speed;
    if add_speed <= 0.0 {
        return;
    }
    let accel_speed = (accel * wish_speed * dt).min(add_speed);
    *vel += wish_dir * accel_speed;
}
