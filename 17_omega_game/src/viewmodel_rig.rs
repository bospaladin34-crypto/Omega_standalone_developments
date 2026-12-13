// =============================================================================
// viewmodel_rig.rs - Project Turyn (OmegaGame v1.2.0) Articulated First-Person
// Dual-Hand .OBJ Viewmodel Rig (Distortion-Free 1:1 UVs & Zero-Stump Framing):
//   - Right Hand Grip: Armored Operative Forearm, Cuff & 5-Finger Trigger Grip
//   - Right Slot 1: Mk.VII Gauss Breacher (Twin Cantilever Rails + Reciprocating Bolt)
//   - Right Slot 2: Rotary Flechette Scattergun (Hazard Shroud + Indexing 6-Chamber Drum)
//   - Right Slot 3: Escher Astrolabe / CSG Demolisher (Counter-Rotating Gimbals + Iridescent Core)
//   - Left Hand: Connected Multi-Phalanx Somatic Gauntlet + Levitating 20-Face Chrono-Shear Icosahedron
// Rendered in Depth-Partitioned Pass 0B (`PassCB.x = active_obj_verts`, `Viewport [0.00, 0.14]`)
// =============================================================================

use std::fs;
use std::path::Path;
use std::sync::Once;

use crate::combat_ecs_ai::WeaponSlot;
use crate::math3d::Vec3;
use crate::obj_mesh_bvh::{
    pack_vertex_mat_scalar, push_obj_box_mtl, ObjMesh, MAX_GPU_OBJ_VERTS, TEXELS_PER_GPU_VERT,
};
use crate::pbr_material_array::{
    PBR_CHRONO_CRYSTAL, PBR_ESCHER_LIMESTONE, PBR_HAZARD_STEEL, PBR_IRIDESCENT_CHROME,
    PBR_LAYER_NAMES, PBR_LEY_BASALT, PBR_OSSUARY_BONE, PBR_SENTIENT_OCULAR,
    PBR_SINGULARITY_HORIZON, PBR_STAIR_OBSIDIAN, PBR_TITAN_GEODESIC_STEEL, PBR_TRUSS_GRATING,
    PBR_TURYN_ARTIFACT_ALLOY,
};

pub struct TurynViewmodelLibrary {
    pub right_grip_hand: ObjMesh,
    pub gauss_chassis: ObjMesh,
    pub gauss_bolt: ObjMesh,
    pub scatter_chassis: ObjMesh,
    pub scatter_drum: ObjMesh,
    pub astrolabe_cradle: ObjMesh,
    pub astrolabe_ring_outer: ObjMesh,
    pub astrolabe_ring_inner: ObjMesh,
    pub astrolabe_core: ObjMesh,
    pub ocular_chalice: ObjMesh,
    pub ocular_iris_ring: ObjMesh,
    pub ocular_eye_core: ObjMesh,
    pub ward_censer_fork: ObjMesh,
    pub ward_geodesic_cage: ObjMesh,
    pub ward_singularity_core: ObjMesh,
    pub astro_disc_launcher: ObjMesh,
    pub astro_razor_disc: ObjMesh,
    pub left_gauntlet: ObjMesh,
    pub left_palm_icosa: ObjMesh,
}

#[derive(Copy, Clone, Debug)]
pub struct ViewmodelPoseParams {
    pub weapon: WeaponSlot,
    pub eye_pos: Vec3,
    pub cam_fwd: Vec3,
    pub cam_right: Vec3,
    pub cam_up: Vec3,
    pub time_sec: f32,
    pub bob_phase: f32,
    pub speed_ups: f32,
    pub weapon_recoil: f32,
    pub grapple_active: bool,
    pub csg_flash: f32,
    pub tk_holding_slab: bool,
    pub chrono_active: bool,
}

/// Transformed triangle emitted by `TurynViewmodelLibrary` for both GPU Pass-0B `VtxTex`
/// packing and 1:1 CPU software Pass-0B rasterization.
#[derive(Copy, Clone, Debug)]
pub struct TransformedViewmodelTri {
    pub wp: [Vec3; 3],
    pub wn: [Vec3; 3],
    pub wt: [Vec3; 3],
    pub uv: [[f32; 2]; 3],
    pub tan_sign: f32,
    pub pbr_layer: u8,
    pub tint_hue: f32,
}

static VM_LIB_INIT: Once = Once::new();
static mut VM_LIB_PTR: *const TurynViewmodelLibrary = std::ptr::null();

pub fn shared_viewmodel_library() -> &'static TurynViewmodelLibrary {
    unsafe {
        VM_LIB_INIT.call_once(|| {
            let b = Box::new(TurynViewmodelLibrary::build_all());
            VM_LIB_PTR = Box::into_raw(b);
        });
        &*VM_LIB_PTR
    }
}

impl TurynViewmodelLibrary {
    pub fn build_all() -> Self {
        Self {
            right_grip_hand: build_right_operative_grip_hand_obj(),
            gauss_chassis: build_gauss_breacher_chassis_obj(),
            gauss_bolt: build_gauss_breacher_bolt_obj(),
            scatter_chassis: build_scattergun_chassis_obj(),
            scatter_drum: build_scattergun_drum_obj(),
            astrolabe_cradle: build_astrolabe_cradle_obj(),
            astrolabe_ring_outer: build_astrolabe_ring_obj(
                "VM-ASTRO-RING-OUTER.OBJ",
                0.088,
                0.012,
                PBR_TURYN_ARTIFACT_ALLOY,
            ),
            astrolabe_ring_inner: build_astrolabe_ring_obj(
                "VM-ASTRO-RING-INNER.OBJ",
                0.063,
                0.010,
                PBR_ESCHER_LIMESTONE,
            ),
            astrolabe_core: build_icosahedron_obj(
                "VM-ASTRO-CORE.OBJ",
                0.035,
                PBR_IRIDESCENT_CHROME,
            ),
            ocular_chalice: build_ocular_reliquary_chalice_obj(),
            ocular_iris_ring: build_astrolabe_ring_obj(
                "VM-OCULAR-RING.OBJ",
                0.074,
                0.011,
                PBR_IRIDESCENT_CHROME,
            ),
            ocular_eye_core: build_icosahedron_obj(
                "VM-OCULAR-EYE.OBJ",
                0.044,
                PBR_SENTIENT_OCULAR,
            ),
            ward_censer_fork: build_ward_censer_fork_obj(),
            ward_geodesic_cage: build_astrolabe_ring_obj(
                "VM-WARD-RING.OBJ",
                0.082,
                0.012,
                PBR_TITAN_GEODESIC_STEEL,
            ),
            ward_singularity_core: build_icosahedron_obj(
                "VM-WARD-CORE.OBJ",
                0.042,
                PBR_SINGULARITY_HORIZON,
            ),
            astro_disc_launcher: build_escher_astrolabe_disc_launcher_obj(),
            astro_razor_disc: build_astrolabe_ring_obj(
                "VM-ASTRO-RAZOR-DISC.OBJ",
                0.096,
                0.014,
                PBR_IRIDESCENT_CHROME,
            ),
            left_gauntlet: build_left_somatic_gauntlet_obj(),
            left_palm_icosa: build_icosahedron_obj(
                "VM-LEFT-FOCUS-ICOSA.OBJ",
                0.036,
                PBR_CHRONO_CRYSTAL,
            ),
        }
    }

    pub fn total_library_triangles(&self) -> usize {
        self.right_grip_hand.tris.len()
            + self.gauss_chassis.tris.len()
            + self.gauss_bolt.tris.len()
            + self.scatter_chassis.tris.len()
            + self.scatter_drum.tris.len()
            + self.astrolabe_cradle.tris.len()
            + self.astrolabe_ring_outer.tris.len()
            + self.astrolabe_ring_inner.tris.len()
            + self.astrolabe_core.tris.len()
            + self.ocular_chalice.tris.len()
            + self.ocular_iris_ring.tris.len()
            + self.ocular_eye_core.tris.len()
            + self.ward_censer_fork.tris.len()
            + self.ward_geodesic_cage.tris.len()
            + self.ward_singularity_core.tris.len()
            + self.astro_disc_launcher.tris.len()
            + self.astro_razor_disc.tris.len()
            + self.left_gauntlet.tris.len()
            + self.left_palm_icosa.tris.len()
    }

    /// Exports all first-person `.OBJ` weapon, right grip hand & left spellhand viewmodel assets
    /// to `assets/viewmodels/` so they can be inspected or modded in Blender!
    pub fn export_disk_viewmodels(&self, assets_dir: &Path) {
        let vm_dir = assets_dir.join("viewmodels");
        let _ = fs::create_dir_all(&vm_dir);
        let items = [
            ("vm_turyn_right_grip_hand.obj", &self.right_grip_hand),
            ("vm_gauss_breacher_chassis.obj", &self.gauss_chassis),
            ("vm_gauss_breacher_bolt.obj", &self.gauss_bolt),
            ("vm_flechette_scattergun_chassis.obj", &self.scatter_chassis),
            ("vm_flechette_scattergun_drum.obj", &self.scatter_drum),
            ("vm_escher_astrolabe_cradle.obj", &self.astrolabe_cradle),
            ("vm_ocular_reliquary_chalice.obj", &self.ocular_chalice),
            ("vm_icosahedral_ward_censer.obj", &self.ward_censer_fork),
            ("vm_escher_astrolabe_disc_launcher.obj", &self.astro_disc_launcher),
            ("vm_turyn_left_spellhand.obj", &self.left_gauntlet),
            ("vm_turyn_focus_icosahedron.obj", &self.left_palm_icosa),
        ];
        for (fname, mesh) in items {
            let p = vm_dir.join(fname);
            let _ = fs::write(p, mesh.export_obj());
        }
    }

    /// Appends Pass-0B first-person dual-hand `.OBJ` vertices directly into `vtx_staging`
    /// starting at `start_vert`, returning `vm_vert_count`.
    pub fn pack_pass0b_vertices(
        &self,
        pose: &ViewmodelPoseParams,
        start_vert: u32,
        texels: &mut [[f32; 4]],
    ) -> u32 {
        let mut tris_buf = Vec::with_capacity(960);
        self.pack_pass0b_vertices_scratch(pose, start_vert, &mut tris_buf, texels)
    }

    /// Zero-allocation Pass-0B packer reusing caller-owned `tris_buf` scratch capacity every frame!
    pub fn pack_pass0b_vertices_scratch(
        &self,
        pose: &ViewmodelPoseParams,
        start_vert: u32,
        tris_buf: &mut Vec<TransformedViewmodelTri>,
        texels: &mut [[f32; 4]],
    ) -> u32 {
        let mut cursor = start_vert as usize;
        tris_buf.clear();
        self.collect_posed_triangles(pose, tris_buf);

        for tri in tris_buf.iter() {
            if cursor + 3 > MAX_GPU_OBJ_VERTS {
                break;
            }
            let p_mat = pack_vertex_mat_scalar(tri.pbr_layer, true, tri.tan_sign, tri.tint_hue);
            for k in 0..3 {
                let base = cursor * TEXELS_PER_GPU_VERT;
                texels[base] = [tri.wp[k].x, tri.wp[k].y, tri.wp[k].z, p_mat];
                texels[base + 1] = [tri.wn[k].x, tri.wn[k].y, tri.wn[k].z, tri.uv[k][0]];
                texels[base + 2] = [tri.wt[k].x, tri.wt[k].y, tri.wt[k].z, tri.uv[k][1]];
                cursor += 1;
            }
        }
        (cursor - (start_vert as usize)) as u32
    }

    /// Computes articulated local transforms for Turyn's active right-hand weapon + armored grip hand
    /// and left-hand somatic reality-warper gauntlet, lifting all triangles into camera-locked world space.
    pub fn collect_posed_triangles(
        &self,
        pose: &ViewmodelPoseParams,
        out: &mut Vec<TransformedViewmodelTri>,
    ) {
        let spd_norm = (pose.speed_ups / 720.0).clamp(0.0, 1.35);
        let sway_x = 0.011 * (pose.bob_phase * 0.5).cos() * (0.25 + 0.75 * spd_norm);
        let sway_y = -0.009 * pose.bob_phase.sin().abs() * (0.25 + 0.75 * spd_norm);
        let rec = pose.weapon_recoil.clamp(0.0, 1.4);

        // Right-hand base anchor in camera space (`+X` right, `+Y` up, `+Z` forward):
        // Angled slightly inward (`yaw = -0.082 rad`) so barrel converges toward crosshair!
        let r_origin = Vec3::new(
            0.236 + sway_x,
            -0.172 + sway_y - rec * 0.018,
            0.48 - rec * 0.070,
        );
        let r_pitch = -rec * 0.13;
        let r_yaw = -0.082;
        let r_rot = if pose.weapon == WeaponSlot::PulseShotgun {
            (r_pitch * 1.22, r_yaw, 0.0)
        } else {
            (r_pitch, r_yaw, 0.0)
        };

        // 0. Turyn's Right Armored Operative Forearm & 5-Finger Trigger Grip Hand
        emit_mesh_part(
            &self.right_grip_hand,
            Vec3::ZERO,
            (0.0, 0.0, 0.0),
            r_origin,
            r_rot,
            0.22,
            pose,
            out,
        );

        match pose.weapon {
            WeaponSlot::PlasmaRailgun => {
                emit_mesh_part(
                    &self.gauss_chassis,
                    Vec3::ZERO,
                    (0.0, 0.0, 0.0),
                    r_origin,
                    r_rot,
                    0.18,
                    pose,
                    out,
                );
                let bolt_slide_z = -rec * 0.095;
                emit_mesh_part(
                    &self.gauss_bolt,
                    Vec3::new(0.0, 0.0, bolt_slide_z),
                    (0.0, 0.0, 0.0),
                    r_origin,
                    r_rot,
                    0.52,
                    pose,
                    out,
                );
            }
            WeaponSlot::PulseShotgun => {
                emit_mesh_part(
                    &self.scatter_chassis,
                    Vec3::ZERO,
                    (0.0, 0.0, 0.0),
                    r_origin,
                    r_rot,
                    0.08,
                    pose,
                    out,
                );
                let drum_roll =
                    (pose.time_sec * 0.65 + rec * 2.1).rem_euclid(std::f32::consts::TAU);
                emit_mesh_part(
                    &self.scatter_drum,
                    Vec3::new(0.0, -0.008, 0.040),
                    (0.0, 0.0, drum_roll),
                    r_origin,
                    r_rot,
                    0.10,
                    pose,
                    out,
                );
            }
            WeaponSlot::CsgCraterLauncher => {
                emit_mesh_part(
                    &self.astrolabe_cradle,
                    Vec3::ZERO,
                    (0.0, 0.0, 0.0),
                    r_origin,
                    r_rot,
                    0.65,
                    pose,
                    out,
                );
                let spin_rate = 1.35 + spd_norm * 3.2 + rec * 4.0;
                let ang_a = pose.time_sec * spin_rate;
                let ang_b = -pose.time_sec * (spin_rate * 1.37);
                let gimbal_pivot = Vec3::new(0.0, 0.030, 0.145);
                emit_mesh_part(
                    &self.astrolabe_ring_outer,
                    gimbal_pivot,
                    (ang_a * 0.35, 0.0, ang_a),
                    r_origin,
                    r_rot,
                    0.15,
                    pose,
                    out,
                );
                emit_mesh_part(
                    &self.astrolabe_ring_inner,
                    gimbal_pivot,
                    (ang_b, ang_b * 0.5, 0.35),
                    r_origin,
                    r_rot,
                    0.78,
                    pose,
                    out,
                );
                emit_mesh_part(
                    &self.astrolabe_core,
                    gimbal_pivot,
                    (ang_a * 1.2, -ang_b * 1.1, ang_a * 0.7),
                    r_origin,
                    r_rot,
                    0.82,
                    pose,
                    out,
                );
            }
            WeaponSlot::OcularReliquaryGaze => {
                // Slot 4 (`4:GAZE`): Rune-Carved Escher Limestone & Brass Monstrance Chalice + Sentient Amber Eye!
                emit_mesh_part(
                    &self.ocular_chalice,
                    Vec3::ZERO,
                    (0.0, 0.0, 0.0),
                    r_origin,
                    r_rot,
                    0.34,
                    pose,
                    out,
                );
                let eye_pivot = Vec3::new(0.0, 0.044, 0.165);
                let iris_spin = pose.time_sec * (1.8 + rec * 5.5);
                emit_mesh_part(
                    &self.ocular_iris_ring,
                    eye_pivot,
                    (0.28 * (pose.time_sec * 2.1).sin(), 0.0, iris_spin),
                    r_origin,
                    r_rot,
                    0.18,
                    pose,
                    out,
                );
                emit_mesh_part(
                    &self.ocular_eye_core,
                    eye_pivot + Vec3::new(0.0, 0.005 * (pose.time_sec * 4.5).sin(), 0.0),
                    (rec * 0.35, (pose.time_sec * 1.9).sin() * 0.25, iris_spin * 0.35),
                    r_origin,
                    r_rot,
                    0.52,
                    pose,
                    out,
                );
            }
            WeaponSlot::IcosahedralWardCenser => {
                // Slot 5 (`5:WARD`): Geodesic Tuning-Fork Censer + Revolving 20-Face Polyhedral Singularity Lantern!
                emit_mesh_part(
                    &self.ward_censer_fork,
                    Vec3::ZERO,
                    (0.0, 0.0, 0.0),
                    r_origin,
                    r_rot,
                    0.56,
                    pose,
                    out,
                );
                let ward_pivot = Vec3::new(0.0, 0.048, 0.175);
                let w_ang = pose.time_sec * (2.4 + spd_norm * 2.5 + rec * 4.2);
                emit_mesh_part(
                    &self.ward_geodesic_cage,
                    ward_pivot,
                    (w_ang * 0.65, -w_ang * 0.85, w_ang),
                    r_origin,
                    r_rot,
                    0.62,
                    pose,
                    out,
                );
                emit_mesh_part(
                    &self.ward_singularity_core,
                    ward_pivot,
                    (-w_ang * 1.1, w_ang * 1.3, w_ang * 0.5),
                    r_origin,
                    r_rot,
                    0.86,
                    pose,
                    out,
                );
            }
            WeaponSlot::EscherAstrolabeRings => {
                // Slot 6 (`6:ASTR` — The Escher Astrolabe): Twin-Rail Magnetic Brass & Obsidian Launch Fork
                // + High-RPM Counter-Rotating Iridescent Razor Chakram Ready to Bank-Ricochet!
                emit_mesh_part(
                    &self.astro_disc_launcher,
                    Vec3::ZERO,
                    (0.0, 0.0, 0.0),
                    r_origin,
                    r_rot,
                    0.42,
                    pose,
                    out,
                );
                let disc_pivot = Vec3::new(0.0, 0.040, 0.185 - rec * 0.045);
                let d_spin = pose.time_sec * (7.5 + spd_norm * 4.5 + rec * 10.0);
                emit_mesh_part(
                    &self.astro_razor_disc,
                    disc_pivot,
                    (1.52, d_spin, 0.14 * (pose.time_sec * 3.0).sin()),
                    r_origin,
                    r_rot,
                    0.74,
                    pose,
                    out,
                );
                emit_mesh_part(
                    &self.astrolabe_ring_inner,
                    disc_pivot,
                    (0.35 * (pose.time_sec * 2.4).cos(), -d_spin * 0.72, d_spin * 0.5),
                    r_origin,
                    r_rot,
                    0.28,
                    pose,
                    out,
                );
                emit_mesh_part(
                    &self.astrolabe_core,
                    disc_pivot,
                    (d_spin * 0.8, -d_spin * 1.1, 0.0),
                    r_origin,
                    r_rot,
                    0.84,
                    pose,
                    out,
                );
            }
        }

        // 2. Left-Hand Somatic Reality-Warper Gauntlet + Floating Chrono-Shear Icosahedron!
        let grapple_thrust = if pose.grapple_active { 0.055 } else { 0.0 };
        let tk_lift = if pose.tk_holding_slab { 0.030 } else { 0.0 };
        let chrono_lift = if pose.chrono_active { 0.024 } else { 0.0 };
        let csg_lift = pose.csg_flash.clamp(0.0, 1.0) * 0.036;
        let breath_y = 0.007 * (pose.time_sec * 2.3).sin();
        let l_origin = Vec3::new(
            -0.242 - sway_x * 0.8 + if pose.tk_holding_slab { 0.018 } else { 0.0 },
            -0.176 + sway_y * 0.7 + breath_y + csg_lift + tk_lift + chrono_lift,
            0.48 + grapple_thrust + if pose.chrono_active { 0.028 } else { 0.0 },
        );
        let l_pitch = 0.14
            + if pose.grapple_active { 0.11 } else { 0.0 }
            + if pose.tk_holding_slab { 0.16 } else { 0.0 }
            + if pose.chrono_active { 0.20 } else { 0.0 }
            + csg_lift * 1.2;
        let l_yaw = 0.15 + if pose.tk_holding_slab { 0.10 } else { 0.0 };
        let l_roll = -0.14 + if pose.chrono_active { 0.18 } else if pose.tk_holding_slab { -0.12 } else { 0.0 };

        emit_mesh_part(
            &self.left_gauntlet,
            Vec3::ZERO,
            (0.0, 0.0, 0.0),
            l_origin,
            (l_pitch, l_yaw, l_roll),
            if pose.chrono_active { 0.88 } else { 0.42 },
            pose,
            out,
        );

        let spin_mul = if pose.chrono_active {
            11.5
        } else if pose.grapple_active {
            8.5
        } else if pose.tk_holding_slab {
            6.2
        } else {
            1.85
        };
        let crystal_spin = pose.time_sec * spin_mul + csg_lift * 6.0;
        let crystal_hover = Vec3::new(
            0.012,
            0.088 + 0.010 * (pose.time_sec * 3.6).cos() + if pose.chrono_active { 0.018 } else { 0.0 },
            0.072 + if pose.grapple_active || pose.tk_holding_slab { 0.028 } else { 0.0 },
        );
        let icosa_hue = if pose.chrono_active {
            0.94
        } else if pose.tk_holding_slab {
            0.28
        } else if pose.grapple_active {
            0.35
        } else {
            0.84
        };
        emit_mesh_part(
            &self.left_palm_icosa,
            crystal_hover,
            (crystal_spin * 0.7, crystal_spin, crystal_spin * 0.45),
            l_origin,
            (l_pitch, l_yaw, l_roll),
            icosa_hue,
            pose,
            out,
        );
    }
}

#[derive(Copy, Clone)]
struct PrecompEuler {
    sx: f32,
    cx: f32,
    sy: f32,
    cy: f32,
    sz: f32,
    cz: f32,
}

impl PrecompEuler {
    #[inline]
    fn new(angles: (f32, f32, f32)) -> Self {
        let (sx, cx) = angles.0.sin_cos();
        let (sy, cy) = angles.1.sin_cos();
        let (sz, cz) = angles.2.sin_cos();
        Self { sx, cx, sy, cy, sz, cz }
    }

    #[inline]
    fn apply(self, v: Vec3) -> Vec3 {
        let x1 = v.x * self.cz - v.y * self.sz;
        let y1 = v.x * self.sz + v.y * self.cz;
        let z1 = v.z;
        let y2 = y1 * self.cx - z1 * self.sx;
        let z2 = y1 * self.sx + z1 * self.cx;
        Vec3::new(x1 * self.cy + z2 * self.sy, y2, -x1 * self.sy + z2 * self.cy)
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_mesh_part(
    mesh: &ObjMesh,
    part_offset: Vec3,
    part_rot: (f32, f32, f32),
    hand_origin: Vec3,
    hand_rot: (f32, f32, f32),
    tint_hue: f32,
    pose: &ViewmodelPoseParams,
    out: &mut Vec<TransformedViewmodelTri>,
) {
    let rp = PrecompEuler::new(part_rot);
    let rh = PrecompEuler::new(hand_rot);
    let cam_to_world_pt = |cp: Vec3| -> Vec3 {
        pose.eye_pos + pose.cam_right * cp.x + pose.cam_up * cp.y + pose.cam_fwd * cp.z
    };
    let cam_to_world_dir = |cd: Vec3| -> Vec3 {
        (pose.cam_right * cd.x + pose.cam_up * cd.y + pose.cam_fwd * cd.z).normalized_or(pose.cam_fwd)
    };

    for tri in &mesh.tris {
        let lps = [tri.p0, tri.p1, tri.p2];
        let lns = [tri.n0, tri.n1, tri.n2];
        let lts = [tri.t0, tri.t1, tri.t2];

        let mut wp = [Vec3::ZERO; 3];
        let mut wn = [Vec3::ZERO; 3];
        let mut wt = [Vec3::ZERO; 3];
        for k in 0..3 {
            let p_sub = rp.apply(lps[k]) + part_offset;
            let p_cam = rh.apply(p_sub) + hand_origin;
            wp[k] = cam_to_world_pt(p_cam);

            let n_cam = rh.apply(rp.apply(lns[k]));
            let t_cam = rh.apply(rp.apply(lts[k]));
            wn[k] = cam_to_world_dir(n_cam);
            wt[k] = cam_to_world_dir(t_cam);
        }

        out.push(TransformedViewmodelTri {
            wp,
            wn,
            wt,
            uv: [tri.uv0, tri.uv1, tri.uv2],
            tan_sign: tri.tan_sign,
            pbr_layer: tri.pbr_layer,
            tint_hue,
        });
    }
}

// =============================================================================
// Hard-Surface & Somatic First-Person .OBJ Builders (1:1 UVs + 2D Radial Caps!)
// =============================================================================

/// Emits an angled or straight `Z`-axis prism connecting `c0` (radius `r0`) to `c1` (radius `r1`)
/// with 1:1 physical chord-to-length side UVs AND true 2D planar radial end-cap UVs!
#[allow(clippy::too_many_arguments)]
fn push_obj_tube_mtl(
    out: &mut String,
    v_base: &mut usize,
    vt_base: &mut usize,
    c0: Vec3,
    c1: Vec3,
    r0: f32,
    r1: f32,
    sides: usize,
    pbr_layer: u8,
    uv_tile: f32,
) {
    out.push_str(&format!("usemtl {}\n", PBR_LAYER_NAMES[(pbr_layer & 15) as usize]));
    let axis = (c1 - c0).normalized_or(Vec3::new(0.0, 0.0, 1.0));
    let helper = if axis.y.abs() < 0.90 {
        Vec3::UP
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let bx = helper.cross(axis).normalized_or(Vec3::new(1.0, 0.0, 0.0));
    let by = axis.cross(bx).normalized_or(Vec3::UP);

    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let p = c0 + (bx * c + by * s) * r0;
        out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
    }
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let p = c1 + (bx * c + by * s) * r1;
        out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
    }
    out.push_str(&format!("v {:.5} {:.5} {:.5}\n", c0.x, c0.y, c0.z));
    out.push_str(&format!("v {:.5} {:.5} {:.5}\n", c1.x, c1.y, c1.z));

    let b = *v_base;
    let back_c = b + 2 * sides;
    let front_c = b + 2 * sides + 1;
    *v_base += 2 * sides + 2;

    let r_avg = 0.5 * (r0 + r1);
    let chord = 2.0 * r_avg * (std::f32::consts::PI / (sides as f32)).sin();
    let seg_len = (c1 - c0).len().max(0.005);
    let u_step = (chord * uv_tile).max(0.02);
    let v_span = (seg_len * uv_tile).max(0.02);

    // 2D planar radial cap UVs (guaranteed non-zero triangle UV determinant!)
    let vt_back_c = *vt_base;
    let vt_front_c = *vt_base + 1;
    out.push_str("vt 0.50000 0.50000\nvt 0.50000 0.50000\n");
    *vt_base += 2;

    let vt_back_rim = *vt_base;
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let rad_uv = (r0 * uv_tile * 0.5).clamp(0.04, 0.48);
        out.push_str(&format!("vt {:.5} {:.5}\n", 0.5 + c * rad_uv, 0.5 + s * rad_uv));
    }
    *vt_base += sides;

    let vt_front_rim = *vt_base;
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let rad_uv = (r1 * uv_tile * 0.5).clamp(0.04, 0.48);
        out.push_str(&format!("vt {:.5} {:.5}\n", 0.5 + c * rad_uv, 0.5 + s * rad_uv));
    }
    *vt_base += sides;

    for i in 0..sides {
        let ni = (i + 1) % sides;
        let u0 = (i as f32) * u_step;
        let u1 = ((i + 1) as f32) * u_step;
        out.push_str(&format!(
            "vt {:.5} 0.00000\nvt {:.5} 0.00000\nvt {:.5} {:.5}\nvt {:.5} {:.5}\n",
            u0, u1, u1, v_span, u0, v_span
        ));
        let tb = *vt_base;
        *vt_base += 4;
        // Outward side quad
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{} {}/{}\n",
            b + i,
            tb,
            b + ni,
            tb + 1,
            b + sides + ni,
            tb + 2,
            b + sides + i,
            tb + 3
        ));
        // Back cap (outward `-axis`)
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{}\n",
            back_c,
            vt_back_c,
            b + ni,
            vt_back_rim + ni,
            b + i,
            vt_back_rim + i
        ));
        // Front cap (outward `+axis`)
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{}\n",
            front_c,
            vt_front_c,
            b + sides + i,
            vt_front_rim + i,
            b + sides + ni,
            vt_front_rim + ni
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn push_obj_prism_z_mtl(
    out: &mut String,
    v_base: &mut usize,
    vt_base: &mut usize,
    center_xy: (f32, f32),
    z0: f32,
    z1: f32,
    r0: f32,
    r1: f32,
    sides: usize,
    pbr_layer: u8,
) {
    push_obj_tube_mtl(
        out,
        v_base,
        vt_base,
        Vec3::new(center_xy.0, center_xy.1, z0),
        Vec3::new(center_xy.0, center_xy.1, z1),
        r0,
        r1,
        sides,
        pbr_layer,
        3.2,
    );
}

fn build_icosahedron_obj(name: &str, radius: f32, pbr_layer: u8) -> ObjMesh {
    let phi = 1.618_034_f32;
    let norm_k = radius / (1.0 + phi * phi).sqrt();
    let a = norm_k;
    let b = phi * norm_k;

    let verts = [
        Vec3::new(-a, b, 0.0),
        Vec3::new(a, b, 0.0),
        Vec3::new(-a, -b, 0.0),
        Vec3::new(a, -b, 0.0),
        Vec3::new(0.0, -a, b),
        Vec3::new(0.0, a, b),
        Vec3::new(0.0, -a, -b),
        Vec3::new(0.0, a, -b),
        Vec3::new(b, 0.0, -a),
        Vec3::new(b, 0.0, a),
        Vec3::new(-b, 0.0, -a),
        Vec3::new(-b, 0.0, a),
    ];
    let faces: [[usize; 3]; 20] = [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    let mut s = String::with_capacity(3072);
    s.push_str(&format!(
        "o {}\nusemtl {}\n",
        name,
        PBR_LAYER_NAMES[(pbr_layer & 15) as usize]
    ));
    for v in &verts {
        s.push_str(&format!("v {:.5} {:.5} {:.5}\n", v.x, v.y, v.z));
    }
    // Exact equilateral triangle UVs (1:1 aspect ratio on every icosahedral crystal facet!)
    s.push_str("vt 0.15000 0.15000\nvt 0.85000 0.15000\nvt 0.50000 0.75622\n");
    for f in &faces {
        let p0 = verts[f[0]];
        let p1 = verts[f[1]];
        let p2 = verts[f[2]];
        let centroid = (p0 + p1 + p2) * (1.0 / 3.0);
        if (p1 - p0).cross(p2 - p0).dot(centroid) >= 0.0 {
            s.push_str(&format!("f {}/1 {}/2 {}/3\n", f[0] + 1, f[1] + 1, f[2] + 1));
        } else {
            s.push_str(&format!("f {}/1 {}/3 {}/2\n", f[0] + 1, f[2] + 1, f[1] + 1));
        }
    }
    ObjMesh::parse_obj(name, &s).expect("valid icosahedron obj")
}

fn build_astrolabe_ring_obj(name: &str, major_r: f32, thickness: f32, pbr_layer: u8) -> ObjMesh {
    let segs = 12usize;
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    for i in 0..segs {
        let a0 = (i as f32) * std::f32::consts::TAU / (segs as f32);
        let a1 = ((i + 1) as f32) * std::f32::consts::TAU / (segs as f32);
        let p0 = Vec3::new(a0.cos() * major_r, a0.sin() * major_r, 0.0);
        let p1 = Vec3::new(a1.cos() * major_r, a1.sin() * major_r, 0.0);
        push_obj_tube_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            p0,
            p1,
            thickness,
            thickness,
            6,
            pbr_layer,
            4.2,
        );
    }
    ObjMesh::parse_obj(name, &s).expect("valid astrolabe ring obj")
}

fn build_right_operative_grip_hand_obj() -> ObjMesh {
    let mut s = String::with_capacity(14_000);
    let mut vb = 1usize;
    let mut tb = 1usize;

    // Angled armored right forearm entering from deep below bottom-right screen bezel (`ndc_y < -2.0` -> zero visible stump!)
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.082, -0.340, -0.220),
        Vec3::new(0.024, -0.145, -0.075),
        0.056,
        0.044,
        8,
        PBR_TRUSS_GRATING,
        3.4,
    );
    // Astral-brass & carbon-titanium wrist cuff + dorsal hand plate
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.024, -0.145, -0.075),
        Vec3::new(0.008, -0.088, -0.025),
        0.045,
        0.036,
        8,
        PBR_TURYN_ARTIFACT_ALLOY,
        3.8,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.018, -0.072, -0.005),
        Vec3::new(0.024, 0.020, 0.034),
        PBR_TITAN_GEODESIC_STEEL,
        4.0,
    );

    // Universal angled pistol grip + trigger guard frame beneath the weapon receiver
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, -0.122, -0.030),
        Vec3::new(0.0, -0.042, 0.004),
        0.019,
        0.018,
        6,
        PBR_STAIR_OBSIDIAN,
        4.5,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, -0.068, 0.036),
        Vec3::new(0.007, 0.016, 0.028),
        PBR_TURYN_ARTIFACT_ALLOY,
        4.0,
    );

    // Thumb wrapping over left side of receiver (`-X`) + Index finger extended onto trigger + 3 curled grip fingers
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.016, -0.060, -0.002),
        Vec3::new(-0.026, -0.042, 0.022),
        0.0095,
        0.0080,
        6,
        PBR_TURYN_ARTIFACT_ALLOY,
        4.5,
    );
    // Index trigger finger
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.022, -0.058, 0.014),
        Vec3::new(0.004, -0.058, 0.044),
        0.0080,
        0.0068,
        6,
        PBR_LEY_BASALT,
        4.5,
    );
    // Middle, Ring, Little fingers wrapped tightly around the pistol grip
    for fi in 0..3 {
        let fy = -0.076 - (fi as f32) * 0.016;
        let fz = 0.004 - (fi as f32) * 0.008;
        push_obj_tube_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(0.022, fy, fz),
            Vec3::new(-0.018, fy + 0.003, fz + 0.018),
            0.0078,
            0.0068,
            6,
            PBR_TITAN_GEODESIC_STEEL,
            4.5,
        );
    }

    ObjMesh::parse_obj("VM-TURYN-RIGHT-GRIP.OBJ", &s).expect("valid right operative grip hand")
}

fn build_gauss_breacher_chassis_obj() -> ObjMesh {
    let mut s = String::with_capacity(14_000);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Lower dark-titanium/astral-brass receiver & rear stock cheek-rest (cleanly stepped, non-coplanar!)
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, -0.026, -0.03), Vec3::new(0.042, 0.034, 0.18), PBR_TURYN_ARTIFACT_ALLOY, 3.2);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, -0.038, -0.14), Vec3::new(0.030, 0.028, 0.065), PBR_TRUSS_GRATING, 3.6);
    // Twin cantilevered magnetic accelerator rails (`-X` and `+X`)
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(-0.035, 0.005, 0.25), Vec3::new(0.011, 0.015, 0.27), PBR_TURYN_ARTIFACT_ALLOY, 3.6);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.035, 0.005, 0.25), Vec3::new(0.011, 0.015, 0.27), PBR_TURYN_ARTIFACT_ALLOY, 3.6);
    // Central glowing Ley-Basalt plasma core & 5 non-coplanar magnetic induction coil fins!
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.005), 0.05, 0.53, 0.012, 0.010, 8, PBR_LEY_BASALT);
    for c_i in 0..5 {
        let cz = 0.12 + (c_i as f32) * 0.085;
        push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.005, cz), Vec3::new(0.049, 0.022, 0.011), PBR_TITAN_GEODESIC_STEEL, 4.2);
    }
    // Raised holographic reflex optic bridge + glowing amber reticle lens!
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(-0.024, 0.036, -0.015), Vec3::new(0.005, 0.020, 0.052), PBR_TURYN_ARTIFACT_ALLOY, 3.5);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.024, 0.036, -0.015), Vec3::new(0.005, 0.020, 0.052), PBR_TURYN_ARTIFACT_ALLOY, 3.5);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.058, -0.015), Vec3::new(0.030, 0.005, 0.052), PBR_TURYN_ARTIFACT_ALLOY, 3.5);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.038, 0.024), Vec3::new(0.016, 0.012, 0.003), PBR_SENTIENT_OCULAR, 1.2);

    ObjMesh::parse_obj("VM-GAUSS-BREACHER.OBJ", &s).expect("valid gauss breacher chassis")
}

fn build_gauss_breacher_bolt_obj() -> ObjMesh {
    let mut s = String::with_capacity(4_096);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.017, -0.05), Vec3::new(0.032, 0.010, 0.072), PBR_TITAN_GEODESIC_STEEL, 3.8);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(-0.050, 0.017, -0.04), Vec3::new(0.017, 0.005, 0.011), PBR_TURYN_ARTIFACT_ALLOY, 3.5);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.029, -0.075), Vec3::new(0.018, 0.0035, 0.036), PBR_LEY_BASALT, 2.5);
    ObjMesh::parse_obj("VM-GAUSS-BOLT.OBJ", &s).expect("valid gauss bolt")
}

fn build_scattergun_chassis_obj() -> ObjMesh {
    let mut s = String::with_capacity(14_000);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Heavy Blacksite Sector-7 Receiver (turyn_alloy rear + upright hazard-striped fore-end shroud!)
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, -0.028, -0.08), Vec3::new(0.038, 0.032, 0.11), PBR_TURYN_ARTIFACT_ALLOY, 3.4);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, -0.020, 0.25), Vec3::new(0.052, 0.027, 0.155), PBR_HAZARD_STEEL, 3.0);
    // Twin side-by-side heavy octagonal flechette barrels + stepped muzzle brake crowns
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (-0.024, 0.014), 0.10, 0.48, 0.0185, 0.0185, 8, PBR_TURYN_ARTIFACT_ALLOY);
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.024, 0.014), 0.10, 0.48, 0.0185, 0.0185, 8, PBR_TURYN_ARTIFACT_ALLOY);
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (-0.024, 0.014), 0.485, 0.545, 0.022, 0.017, 8, PBR_TRUSS_GRATING);
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.024, 0.014), 0.485, 0.545, 0.022, 0.017, 8, PBR_TRUSS_GRATING);
    // Top vented rib + glowing amber front sight + under-barrel bone grapple fangs!
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.035, 0.27), Vec3::new(0.013, 0.005, 0.20), PBR_TRUSS_GRATING, 4.2);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, 0.044, 0.46), Vec3::new(0.0055, 0.0055, 0.008), PBR_SENTIENT_OCULAR, 1.2);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(-0.024, -0.046, 0.42), Vec3::new(0.005, 0.011, 0.045), PBR_OSSUARY_BONE, 3.5);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.024, -0.046, 0.42), Vec3::new(0.005, 0.011, 0.045), PBR_OSSUARY_BONE, 3.5);

    ObjMesh::parse_obj("VM-SCATTERGUN.OBJ", &s).expect("valid scattergun chassis")
}

fn build_scattergun_drum_obj() -> ObjMesh {
    let mut s = String::with_capacity(8_192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Central revolving cylinder hub (with crisp 2D radial cap UVs!) + 6 proud glowing amber thermal chambers!
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.0), -0.052, 0.052, 0.056, 0.056, 12, PBR_TITAN_GEODESIC_STEEL);
    for i in 0..6 {
        let ang = (i as f32) * std::f32::consts::TAU / 6.0;
        let (sn, cs) = ang.sin_cos();
        push_obj_prism_z_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            (cs * 0.047, sn * 0.047),
            -0.056,
            0.056,
            0.0145,
            0.0145,
            6,
            PBR_SENTIENT_OCULAR,
        );
    }
    ObjMesh::parse_obj("VM-SCATTER-DRUM.OBJ", &s).expect("valid scatter drum")
}

fn build_astrolabe_cradle_obj() -> ObjMesh {
    let mut s = String::with_capacity(12_000);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Ancient Escher Rune-Limestone + Astral Brass breach cradle (1:1 non-squished rune engravings!)
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, -0.036, -0.03), Vec3::new(0.050, 0.030, 0.175), PBR_ESCHER_LIMESTONE, 3.0);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(-0.068, 0.018, 0.16), Vec3::new(0.013, 0.021, 0.21), PBR_TURYN_ARTIFACT_ALLOY, 3.6);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.068, 0.018, 0.16), Vec3::new(0.013, 0.021, 0.21), PBR_TURYN_ARTIFACT_ALLOY, 3.6);
    // Forward twin tuning-fork emitter prongs + glowing violet event-horizon guide channel
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (-0.058, 0.020), 0.375, 0.51, 0.014, 0.006, 6, PBR_ESCHER_LIMESTONE);
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.058, 0.020), 0.375, 0.51, 0.014, 0.006, 6, PBR_ESCHER_LIMESTONE);
    push_obj_box_mtl(&mut s, &mut vb, &mut tb, Vec3::new(0.0, -0.014, 0.26), Vec3::new(0.025, 0.007, 0.175), PBR_SINGULARITY_HORIZON, 2.5);

    ObjMesh::parse_obj("VM-ASTROLABE-CRADLE.OBJ", &s).expect("valid astrolabe cradle")
}

fn build_left_somatic_gauntlet_obj() -> ObjMesh {
    let mut s = String::with_capacity(16_000);
    let mut vb = 1usize;
    let mut tb = 1usize;

    // 1. Steeply angled upper-to-forearm bracer entering cleanly from deep below bottom-left screen bezel (`ndc_y < -2.1`!)
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-0.095, -0.320, -0.220),
        Vec3::new(-0.032, -0.110, -0.070),
        0.058,
        0.046,
        8,
        PBR_TRUSS_GRATING,
        3.4,
    );
    // Forearm astral-brass & carbon-titanium bracer + glowing dorsal Ley-Basalt rune channel
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-0.032, -0.110, -0.070),
        Vec3::new(-0.004, -0.022, 0.032),
        0.047,
        0.036,
        8,
        PBR_TURYN_ARTIFACT_ALLOY,
        3.8,
    );
    push_obj_tube_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(-0.026, -0.068, -0.055),
        Vec3::new(-0.004, 0.008, 0.024),
        0.016,
        0.013,
        6,
        PBR_LEY_BASALT,
        4.2,
    );

    // 2. Sculpted armored palm & metacarpal block + glowing amber palm ocular ward!
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.004, -0.014, 0.062),
        Vec3::new(0.038, 0.015, 0.036),
        PBR_TITAN_GEODESIC_STEEL,
        4.0,
    );
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.006, 0.004, 0.060),
        Vec3::new(0.021, 0.004, 0.021),
        PBR_SENTIENT_OCULAR,
        1.2,
    );

    // 3. Five Connected Multi-Segment Articulated Somatic Fingers (Ghostwire Reality-Weaver Mudra!)
    // Thumb (inner right side `+X` of left hand: proximal + upward obsidian/bone claw)
    let th_base = Vec3::new(0.038, -0.010, 0.054);
    let th_mid = Vec3::new(0.054, 0.012, 0.078);
    let th_tip = Vec3::new(0.046, 0.046, 0.088);
    push_obj_tube_mtl(&mut s, &mut vb, &mut tb, th_base, th_mid, 0.0105, 0.0090, 6, PBR_TURYN_ARTIFACT_ALLOY, 4.5);
    push_obj_tube_mtl(&mut s, &mut vb, &mut tb, th_mid, th_tip, 0.0088, 0.0042, 6, PBR_OSSUARY_BONE, 4.5);

    // Index, Middle, Ring, Little connected 2-phalanx fingers curving upward around the hovering crystal
    let fingers: [(f32, Vec3, Vec3); 4] = [
        (0.028, Vec3::new(0.032, 0.016, 0.114), Vec3::new(0.026, 0.062, 0.118)),   // Index (tall ward)
        (0.008, Vec3::new(0.009, 0.020, 0.120), Vec3::new(0.008, 0.070, 0.122)),   // Middle (tallest seal)
        (-0.012, Vec3::new(-0.014, 0.010, 0.114), Vec3::new(-0.012, 0.046, 0.114)), // Ring (curved cradle)
        (-0.030, Vec3::new(-0.035, 0.005, 0.104), Vec3::new(-0.030, 0.036, 0.104)), // Little (outer ward)
    ];
    for (knuckle_x, pip_joint, claw_tip) in fingers {
        let knuckle = Vec3::new(knuckle_x, -0.010, 0.090);
        push_obj_tube_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            knuckle,
            pip_joint,
            0.0088,
            0.0076,
            6,
            PBR_TURYN_ARTIFACT_ALLOY,
            4.5,
        );
        push_obj_tube_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            pip_joint,
            claw_tip,
            0.0074,
            0.0034,
            6,
            PBR_LEY_BASALT,
            4.5,
        );
    }

    ObjMesh::parse_obj("VM-TURYN-LEFT-SPELLHAND.OBJ", &s).expect("valid left somatic gauntlet")
}

fn build_ocular_reliquary_chalice_obj() -> ObjMesh {
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Rune-carved Escher limestone scepter spine + brass monstrance base + 4 curved obsidian claw prongs!
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, -0.025, 0.045),
        Vec3::new(0.028, 0.024, 0.135),
        PBR_ESCHER_LIMESTONE,
        3.2,
    );
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.0, 0.008), -0.06, 0.12, 0.026, 0.036, 6, PBR_TURYN_ARTIFACT_ALLOY);
    for &(sx, sy) in &[(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -0.6), (1.0, -0.6)] {
        push_obj_tube_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.026, 0.008 + sy * 0.018, 0.105),
            Vec3::new(sx * 0.068, 0.044 + sy * 0.046, 0.215),
            0.012,
            0.005,
            5,
            PBR_STAIR_OBSIDIAN,
            3.6,
        );
    }
    ObjMesh::parse_obj("VM-OCULAR-CHALICE.OBJ", &s).expect("valid ocular reliquary chalice obj")
}

fn build_ward_censer_fork_obj() -> ObjMesh {
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Geodesic Titan-steel & ley-basalt tuning-fork censer staff cradling the floating polyhedral lantern!
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.0, -0.018), -0.08, 0.11, 0.028, 0.032, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.006, 0.060),
        Vec3::new(0.058, 0.014, 0.022),
        PBR_TURYN_ARTIFACT_ALLOY,
        3.4,
    );
    for sx in [-1.0f32, 1.0f32] {
        push_obj_tube_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.056, 0.010, 0.072),
            Vec3::new(sx * 0.078, 0.048, 0.255),
            0.014,
            0.009,
            6,
            PBR_LEY_BASALT,
            3.5,
        );
    }
    ObjMesh::parse_obj("VM-WARD-CENSER.OBJ", &s).expect("valid ward censer fork obj")
}


fn build_escher_astrolabe_disc_launcher_obj() -> ObjMesh {
    let mut s = String::with_capacity(8192);
    let mut vb = 1usize;
    let mut tb = 1usize;
    // Magnetic Brass-Alloy & Escher-Limestone Twin-Rail Chakram Launch Fork (`6:ASTR`)!
    push_obj_prism_z_mtl(&mut s, &mut vb, &mut tb, (0.0, -0.020), -0.08, 0.10, 0.026, 0.032, 6, PBR_TURYN_ARTIFACT_ALLOY);
    push_obj_box_mtl(
        &mut s,
        &mut vb,
        &mut tb,
        Vec3::new(0.0, 0.012, 0.055),
        Vec3::new(0.072, 0.012, 0.024),
        PBR_ESCHER_LIMESTONE,
        3.2,
    );
    for sx in [-1.0f32, 1.0f32] {
        push_obj_box_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.078, 0.036, 0.175),
            Vec3::new(0.010, 0.012, 0.115),
            PBR_TURYN_ARTIFACT_ALLOY,
            3.6,
        );
        push_obj_tube_mtl(
            &mut s,
            &mut vb,
            &mut tb,
            Vec3::new(sx * 0.068, 0.036, 0.070),
            Vec3::new(sx * 0.068, 0.038, 0.285),
            0.007,
            0.005,
            5,
            PBR_CHRONO_CRYSTAL,
            3.8,
        );
    }
    ObjMesh::parse_obj("VM-ESCHER-ASTROLABE-LAUNCHER.OBJ", &s)
        .expect("valid escher astrolabe disc launcher obj")
}
