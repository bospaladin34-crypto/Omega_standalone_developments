// =============================================================================
// obj_mesh_bvh.rs - Project Turyn (OmegaGame v1.1.1) Full Wavefront .OBJ
// (`v / vt / vn` + 16-Layer Semantic `usemtl` + Distortion-Free 1:1 Box/Prism
// Planar Cap UVs + Lengyel Orthonormal Tangents), 3-Texel `2048x96 RGBA32F`
// GPU Vertex Pull Packer, Stackless 32-Byte SAH `BvhNode32` & Sphere Collider
// =============================================================================

use std::fs;
use std::path::Path;

use crate::math3d::{Aabb3, Ray3, Vec3};
use crate::pbr_material_array::{
    resolve_usemtl_to_pbr_layer, PBR_ESCHER_LIMESTONE, PBR_HAZARD_STEEL, PBR_LAYER_NAMES,
    PBR_LEY_BASALT, PBR_OSSUARY_BONE, PBR_SENTIENT_OCULAR, PBR_TITAN_GEODESIC_STEEL,
    PBR_TRUSS_GRATING,
};
use crate::sdf_csg_world::{ArenaBiome, SdfRayHit};

pub const MAT_OBJ_HULL: u16 = 8;
pub const MAT_OBJ_TRIM_EMIS: u16 = 9;

/// `2048 x 96` `RGBA32F` D3D11 vertex SRV texture (`3` texels per vertex =>
/// `2048 * 96 / 3 = 65,536` vertices = `21,845` triangles per frame = `3.0 MB` VRAM!).
pub const VTX_TEX_WIDTH: usize = 2048;
pub const VTX_TEX_HEIGHT: usize = 192; // Milestone v2.1: Doubled to 131,072 GPU vertices for Free-Roam!
pub const TEXELS_PER_GPU_VERT: usize = 3;
pub const MAX_GPU_OBJ_VERTS: usize = (VTX_TEX_WIDTH * VTX_TEX_HEIGHT) / TEXELS_PER_GPU_VERT;

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct MeshTri {
    pub p0: Vec3,
    pub p1: Vec3,
    pub p2: Vec3,
    pub n0: Vec3,
    pub n1: Vec3,
    pub n2: Vec3,
    pub uv0: [f32; 2],
    pub uv1: [f32; 2],
    pub uv2: [f32; 2],
    pub t0: Vec3,
    pub t1: Vec3,
    pub t2: Vec3,
    pub tan_sign: f32,
    pub face_normal: Vec3,
    pub centroid: Vec3,
    pub aabb: Aabb3,
    pub mat_id: u16,
    pub pbr_layer: u8,
}

#[inline]
pub fn auto_box_project_uv(p: Vec3, face_normal: Vec3, scale: f32) -> [f32; 2] {
    let an = face_normal.abs();
    if an.y >= an.x && an.y >= an.z {
        [p.x * scale, p.z * scale]
    } else if an.x >= an.z {
        [p.z * scale, p.y * scale]
    } else {
        [p.x * scale, p.y * scale]
    }
}

#[inline]
fn fallback_orthogonal_tangent(n: Vec3) -> Vec3 {
    let helper = if n.y.abs() < 0.92 {
        Vec3::UP
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    helper.cross(n).normalized_or(Vec3::new(1.0, 0.0, 0.0))
}

/// Computes Lengyel / MikkTSpace-style per-vertex orthonormal tangents `(t0, t1, t2, tan_sign)`
/// guaranteed perpendicular to `(n0, n1, n2)` (`|n_i . t_i| < 1e-5`).
pub fn compute_triangle_tangents(
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    n0: Vec3,
    n1: Vec3,
    n2: Vec3,
    uv0: [f32; 2],
    uv1: [f32; 2],
    uv2: [f32; 2],
) -> (Vec3, Vec3, Vec3, f32) {
    let dp1 = p1 - p0;
    let dp2 = p2 - p0;
    let du1 = uv1[0] - uv0[0];
    let dv1 = uv1[1] - uv0[1];
    let du2 = uv2[0] - uv0[0];
    let dv2 = uv2[1] - uv0[1];

    let det = du1 * dv2 - du2 * dv1;
    let (raw_t, raw_b) = if det.abs() > 1e-7 {
        let inv = 1.0 / det;
        let t = (dp1 * dv2 - dp2 * dv1) * inv;
        let b = (dp2 * du1 - dp1 * du2) * inv;
        (t, b)
    } else {
        let ft = fallback_orthogonal_tangent(n0);
        let fb = n0.cross(ft);
        (ft, fb)
    };

    let ortho = |n: Vec3| -> Vec3 {
        let proj = raw_t - n * n.dot(raw_t);
        if proj.len_sq() > 1e-8 {
            proj.normalized()
        } else {
            fallback_orthogonal_tangent(n)
        }
    };

    let t0 = ortho(n0);
    let t1 = ortho(n1);
    let t2 = ortho(n2);
    let sign = if n0.cross(t0).dot(raw_b) < 0.0 {
        -1.0
    } else {
        1.0
    };
    (t0, t1, t2, sign)
}

/// Encodes `(pbr_layer 0..15, is_viewmodel, tan_sign +/-1, tint_hue 0..1)` into `Texel0.w`
/// without any `-0.0 / +0.0` sign ambiguity (`|packed| >= 1.0`).
#[inline]
pub fn pack_vertex_mat_scalar(pbr_layer: u8, is_viewmodel: bool, tan_sign: f32, tint_hue: f32) -> f32 {
    let code = ((pbr_layer & 15) as u32) | (if is_viewmodel { 32u32 } else { 0u32 });
    let mag = 1.0 + (code as f32) + tint_hue.rem_euclid(1.0).clamp(0.0, 0.94);
    if tan_sign < 0.0 {
        -mag
    } else {
        mag
    }
}

#[inline]
pub fn unpack_vertex_mat_scalar(raw: f32) -> (u8, bool, f32, f32) {
    let tan_sign = if raw < 0.0 { -1.0 } else { 1.0 };
    let abs_m = (raw.abs() - 1.0).max(0.0);
    let code = (abs_m.floor() as u32) & 63;
    let layer = (code & 15) as u8;
    let is_vm = (code & 32) != 0;
    let hue = abs_m - abs_m.floor();
    (layer, is_vm, tan_sign, hue)
}

impl MeshTri {
    pub fn new(p0: Vec3, p1: Vec3, p2: Vec3, n0: Vec3, n1: Vec3, n2: Vec3, mat_id: u16) -> Self {
        let fnrm = (p1 - p0).cross(p2 - p0).normalized_or(Vec3::UP);
        let uv0 = auto_box_project_uv(p0, fnrm, 0.55);
        let uv1 = auto_box_project_uv(p1, fnrm, 0.55);
        let uv2 = auto_box_project_uv(p2, fnrm, 0.55);
        let layer = if mat_id == MAT_OBJ_TRIM_EMIS {
            PBR_LEY_BASALT
        } else {
            PBR_TITAN_GEODESIC_STEEL
        };
        Self::new_full(p0, p1, p2, n0, n1, n2, uv0, uv1, uv2, mat_id, layer)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_full(
        p0: Vec3,
        p1: Vec3,
        p2: Vec3,
        n0: Vec3,
        n1: Vec3,
        n2: Vec3,
        uv0: [f32; 2],
        uv1: [f32; 2],
        uv2: [f32; 2],
        mat_id: u16,
        pbr_layer: u8,
    ) -> Self {
        let face_normal = (p1 - p0).cross(p2 - p0).normalized_or(Vec3::UP);
        let centroid = (p0 + p1 + p2) * (1.0 / 3.0);
        let pad = Vec3::splat(0.002);
        let min = p0.min_with(p1).min_with(p2) - pad;
        let max = p0.max_with(p1).max_with(p2) + pad;
        let un0 = n0.normalized_or(face_normal);
        let un1 = n1.normalized_or(face_normal);
        let un2 = n2.normalized_or(face_normal);
        let (t0, t1, t2, tan_sign) =
            compute_triangle_tangents(p0, p1, p2, un0, un1, un2, uv0, uv1, uv2);
        Self {
            p0,
            p1,
            p2,
            n0: un0,
            n1: un1,
            n2: un2,
            uv0,
            uv1,
            uv2,
            t0,
            t1,
            t2,
            tan_sign,
            face_normal,
            centroid,
            aabb: Aabb3::new(min, max),
            mat_id,
            pbr_layer: pbr_layer & 15,
        }
    }
}

/// Exact 32-byte cache-aligned flat stackless BVH node (`size_of::<BvhNode32>() == 32`).
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct BvhNode32 {
    pub min: Vec3,
    pub left_or_first: u32,
    pub max: Vec3,
    pub tri_count: u32,
}

#[derive(Clone, Debug)]
pub struct ObjMesh {
    pub name: String,
    pub tris: Vec<MeshTri>,
    pub bvh: Vec<BvhNode32>,
    pub local_aabb: Aabb3,
    pub local_bound_center: Vec3,
    pub local_bound_radius: f32,
}

impl ObjMesh {
    pub fn from_triangles(name: &str, mut tris: Vec<MeshTri>) -> Result<Self, String> {
        if tris.is_empty() {
            return Err(format!("ObjMesh '{}' contains 0 triangles", name));
        }
        let mut bvh = Vec::with_capacity(tris.len() * 2);
        let count = tris.len();
        build_bvh_recursive(&mut tris, 0, count, &mut bvh);
        let root_aabb = Aabb3::new(bvh[0].min, bvh[0].max);
        let local_bound_center = (root_aabb.min + root_aabb.max) * 0.5;
        let local_bound_radius = ((root_aabb.max - root_aabb.min) * 0.5).len().max(0.05);
        Ok(Self {
            name: name.to_string(),
            tris,
            bvh,
            local_aabb: root_aabb,
            local_bound_center,
            local_bound_radius,
        })
    }

    /// Zero-crate Wavefront `.OBJ` parser supporting `v`, `vt`, `vn`, `usemtl`, and `f`
    /// (triangles, quads, N-gon fans, positive & negative indices, `v`, `v/vt`, `v//vn`, `v/vt/vn`),
    /// auto-box UV projection when `vt` is omitted, and Lengyel orthonormal tangent generation!
    pub fn parse_obj(name: &str, text: &str) -> Result<Self, String> {
        let mut positions: Vec<Vec3> = Vec::new();
        let mut texcoords: Vec<[f32; 2]> = Vec::new();
        let mut normals: Vec<Vec3> = Vec::new();
        #[allow(clippy::type_complexity)]
        let mut raw_faces: Vec<(
            [usize; 3],
            [Option<usize>; 3],
            [Option<usize>; 3],
            u16,
            u8,
        )> = Vec::new();
        let mut cur_mat: u16 = MAT_OBJ_HULL;
        let mut cur_layer: u8 = PBR_TITAN_GEODESIC_STEEL;

        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let mut parts = trimmed.split_whitespace();
            let tag = match parts.next() {
                Some(t) => t,
                None => continue,
            };
            match tag {
                "v" => {
                    let x: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let y: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let z: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    positions.push(Vec3::new(x, y, z));
                }
                "vt" => {
                    let u: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let v: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    texcoords.push([u, v]);
                }
                "vn" => {
                    let x: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    let y: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(1.0);
                    let z: f32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
                    normals.push(Vec3::new(x, y, z).normalized_or(Vec3::UP));
                }
                "usemtl" | "g" | "o" => {
                    if let Some(mname) = parts.next() {
                        if tag == "usemtl" {
                            let (layer, is_emis) = resolve_usemtl_to_pbr_layer(mname);
                            cur_layer = layer;
                            cur_mat = if is_emis {
                                MAT_OBJ_TRIM_EMIS
                            } else {
                                MAT_OBJ_HULL
                            };
                        } else {
                            let low = mname.to_ascii_lowercase();
                            if low.contains("emis")
                                || low.contains("trim")
                                || low.contains("visor")
                                || low.contains("glow")
                            {
                                cur_mat = MAT_OBJ_TRIM_EMIS;
                                cur_layer = PBR_LEY_BASALT;
                            }
                        }
                    }
                }
                "f" => {
                    let mut fv: Vec<(usize, Option<usize>, Option<usize>)> = Vec::with_capacity(6);
                    for tok in parts {
                        let mut sp = tok.split('/');
                        let v_str = match sp.next() {
                            Some(vs) => vs,
                            None => continue,
                        };
                        let vi = match resolve_obj_index(v_str, positions.len()) {
                            Some(idx) => idx,
                            None => continue,
                        };
                        let ti = sp.next().and_then(|ts| {
                            if ts.is_empty() {
                                None
                            } else {
                                resolve_obj_index(ts, texcoords.len())
                            }
                        });
                        let ni = sp.next().and_then(|ns| {
                            if ns.is_empty() {
                                None
                            } else {
                                resolve_obj_index(ns, normals.len())
                            }
                        });
                        fv.push((vi, ti, ni));
                    }
                    if fv.len() >= 3 {
                        for k in 1..(fv.len() - 1) {
                            raw_faces.push((
                                [fv[0].0, fv[k].0, fv[k + 1].0],
                                [fv[0].1, fv[k].1, fv[k + 1].1],
                                [fv[0].2, fv[k].2, fv[k + 1].2],
                                cur_mat,
                                cur_layer,
                            ));
                        }
                    }
                }
                _ => {}
            }
        }

        if raw_faces.is_empty() {
            return Err(format!("No valid 'f' faces found in .OBJ '{}'", name));
        }

        let mut tris = Vec::with_capacity(raw_faces.len());
        for (vi, ti, ni, mat, layer) in raw_faces {
            let p0 = positions[vi[0]];
            let p1 = positions[vi[1]];
            let p2 = positions[vi[2]];
            let fnrm = (p1 - p0).cross(p2 - p0).normalized_or(Vec3::UP);
            let n0 = ni[0].and_then(|i| normals.get(i).copied()).unwrap_or(fnrm);
            let n1 = ni[1].and_then(|i| normals.get(i).copied()).unwrap_or(fnrm);
            let n2 = ni[2].and_then(|i| normals.get(i).copied()).unwrap_or(fnrm);
            let uv0 = ti[0]
                .and_then(|i| texcoords.get(i).copied())
                .unwrap_or_else(|| auto_box_project_uv(p0, fnrm, 0.55));
            let uv1 = ti[1]
                .and_then(|i| texcoords.get(i).copied())
                .unwrap_or_else(|| auto_box_project_uv(p1, fnrm, 0.55));
            let uv2 = ti[2]
                .and_then(|i| texcoords.get(i).copied())
                .unwrap_or_else(|| auto_box_project_uv(p2, fnrm, 0.55));
            tris.push(MeshTri::new_full(
                p0, p1, p2, n0, n1, n2, uv0, uv1, uv2, mat, layer,
            ));
        }
        Self::from_triangles(name, tris)
    }

    /// Serializes this mesh to clean standard Wavefront `.OBJ` ASCII text with full `v`, `vt`, `vn`,
    /// semantic 16-layer `usemtl`, and `f v/vt/vn` faces!
    pub fn export_obj(&self) -> String {
        let mut s = String::with_capacity(self.tris.len() * 240 + 160);
        s.push_str(&format!(
            "# Project Turyn (OmegaGame v1.1.1) Full PBR .OBJ Asset: {} ({} tris)\n",
            self.name,
            self.tris.len()
        ));
        s.push_str(&format!("o {}\n", self.name));
        for t in &self.tris {
            for p in [t.p0, t.p1, t.p2] {
                s.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
            }
            for uv in [t.uv0, t.uv1, t.uv2] {
                s.push_str(&format!("vt {:.5} {:.5}\n", uv[0], uv[1]));
            }
            for n in [t.n0, t.n1, t.n2] {
                s.push_str(&format!("vn {:.5} {:.5} {:.5}\n", n.x, n.y, n.z));
            }
        }
        let mut active_layer: Option<u8> = None;
        for i in 0..self.tris.len() {
            let l = self.tris[i].pbr_layer & 15;
            if active_layer != Some(l) {
                active_layer = Some(l);
                s.push_str(&format!("usemtl {}\n", PBR_LAYER_NAMES[l as usize]));
            }
            let b = i * 3 + 1;
            s.push_str(&format!(
                "f {}/{}/{} {}/{}/{} {}/{}/{}\n",
                b,
                b,
                b,
                b + 1,
                b + 1,
                b + 1,
                b + 2,
                b + 2,
                b + 2
            ));
        }
        s
    }

    /// Brute-force reference raycast (used by stress vector G18 to prove 100% BVH exactness).
    pub fn raycast_bruteforce(&self, local_ray: Ray3, max_t: f32) -> Option<(f32, Vec3, u16)> {
        let mut best_t = max_t;
        let mut best_hit: Option<(f32, Vec3, u16)> = None;
        for tri in &self.tris {
            if let Some((t, u, v)) = intersect_ray_tri(&local_ray, tri, best_t) {
                best_t = t;
                let w = 1.0 - u - v;
                let n = (tri.n0 * w + tri.n1 * u + tri.n2 * v).normalized_or(tri.face_normal);
                best_hit = Some((t, n, tri.mat_id));
            }
        }
        best_hit
    }

    /// Allocation-free stackless `BvhNode32` raycast in mesh-local coordinates.
    pub fn raycast_bvh(&self, local_ray: Ray3, max_t: f32) -> Option<(f32, Vec3, u16)> {
        if self.bvh.is_empty() {
            return None;
        }
        self.local_aabb.intersect_ray(&local_ray, max_t)?;

        let mut best_t = max_t;
        let mut best_hit: Option<(f32, Vec3, u16)> = None;
        let mut stack = [0u32; 32];
        let mut sp = 1usize;
        stack[0] = 0;

        while sp > 0 {
            sp -= 1;
            let idx = stack[sp] as usize;
            let node = &self.bvh[idx];
            let node_aabb = Aabb3::new(node.min, node.max);
            let t_box = match node_aabb.intersect_ray(&local_ray, best_t) {
                Some(tb) => tb,
                None => continue,
            };
            if t_box > best_t {
                continue;
            }
            if node.tri_count > 0 {
                let first = node.left_or_first as usize;
                let end = first + (node.tri_count as usize);
                for tri in &self.tris[first..end] {
                    if let Some((t, u, v)) = intersect_ray_tri(&local_ray, tri, best_t) {
                        best_t = t;
                        let w = 1.0 - u - v;
                        let n =
                            (tri.n0 * w + tri.n1 * u + tri.n2 * v).normalized_or(tri.face_normal);
                        best_hit = Some((t, n, tri.mat_id));
                    }
                }
            } else {
                let left_i = (idx + 1) as u32;
                let right_i = node.left_or_first;
                let l_node = &self.bvh[left_i as usize];
                let r_node = &self.bvh[right_i as usize];
                let tl = Aabb3::new(l_node.min, l_node.max).intersect_ray(&local_ray, best_t);
                let tr = Aabb3::new(r_node.min, r_node.max).intersect_ray(&local_ray, best_t);
                match (tl, tr) {
                    (Some(dl), Some(dr)) => {
                        if sp + 2 <= stack.len() {
                            if dl <= dr {
                                stack[sp] = right_i;
                                stack[sp + 1] = left_i;
                            } else {
                                stack[sp] = left_i;
                                stack[sp + 1] = right_i;
                            }
                            sp += 2;
                        }
                    }
                    (Some(_), None) => {
                        if sp < stack.len() {
                            stack[sp] = left_i;
                            sp += 1;
                        }
                    }
                    (None, Some(_)) => {
                        if sp < stack.len() {
                            stack[sp] = right_i;
                            sp += 1;
                        }
                    }
                    (None, None) => {}
                }
            }
        }
        best_hit
    }

    /// Exact Voronoi sphere-vs-BVH collision query in mesh-local space.
    pub fn collide_sphere_bvh(
        &self,
        local_center: Vec3,
        local_radius: f32,
    ) -> Option<(Vec3, f32, u16)> {
        if self.bvh.is_empty() {
            return None;
        }
        let r_pad = Vec3::splat(local_radius);
        let q_min = local_center - r_pad;
        let q_max = local_center + r_pad;
        if !aabb_overlap(q_min, q_max, self.local_aabb.min, self.local_aabb.max) {
            return None;
        }

        let r2 = local_radius * local_radius;
        let mut best_pen = 0.0f32;
        let mut best_out: Option<(Vec3, f32, u16)> = None;

        let mut stack = [0u32; 32];
        let mut sp = 1usize;
        stack[0] = 0;

        while sp > 0 {
            sp -= 1;
            let idx = stack[sp] as usize;
            let node = &self.bvh[idx];
            if !aabb_overlap(q_min, q_max, node.min, node.max) {
                continue;
            }
            if node.tri_count > 0 {
                let first = node.left_or_first as usize;
                let end = first + (node.tri_count as usize);
                for tri in &self.tris[first..end] {
                    if !aabb_overlap(q_min, q_max, tri.aabb.min, tri.aabb.max) {
                        continue;
                    }
                    let cp = closest_point_on_triangle(local_center, tri.p0, tri.p1, tri.p2);
                    let diff = local_center - cp;
                    let d2 = diff.len_sq();
                    if d2 < r2 {
                        let d = d2.sqrt();
                        let pen = local_radius - d;
                        if pen > best_pen {
                            best_pen = pen;
                            let push_n = if d > 1e-5 {
                                diff * (1.0 / d)
                            } else {
                                tri.face_normal
                            };
                            best_out = Some((push_n, pen, tri.mat_id));
                        }
                    }
                }
            } else if sp + 2 <= stack.len() {
                stack[sp] = node.left_or_first;
                stack[sp + 1] = (idx + 1) as u32;
                sp += 2;
            }
        }
        best_out
    }
}

#[derive(Copy, Clone, Debug)]
pub struct MeshInstance {
    pub mesh_idx: usize,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub tint_hue: f32,
}

impl MeshInstance {
    pub fn new(mesh_idx: usize, pos: Vec3, yaw: f32, scale: f32, tint_hue: f32) -> Self {
        Self {
            mesh_idx,
            pos,
            yaw,
            scale: scale.max(0.05),
            tint_hue,
        }
    }

    #[inline]
    pub fn world_to_local_point(&self, wp: Vec3) -> Vec3 {
        let d = (wp - self.pos) * (1.0 / self.scale);
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(d.x * c - d.z * s, d.y, d.x * s + d.z * c)
    }

    #[inline]
    pub fn world_to_local_dir(&self, wd: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(wd.x * c - wd.z * s, wd.y, wd.x * s + wd.z * c)
    }

    #[inline]
    pub fn local_to_world_point(&self, lp: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        let rx = lp.x * c + lp.z * s;
        let rz = -lp.x * s + lp.z * c;
        self.pos + Vec3::new(rx, lp.y, rz) * self.scale
    }

    #[inline]
    pub fn local_to_world_dir(&self, ld: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(ld.x * c + ld.z * s, ld.y, -ld.x * s + ld.z * c).normalized_or(Vec3::UP)
    }
}

/// Milestone v2.1 Exact Clip-Plane View-Frustum Bounding-Sphere Culler (`O(1)` per `.OBJ` instance).
/// Uses the exact camera basis (`fwd`, `right`, `up`), `zoom`, and `aspect` from `GameCB` so rotated
/// 90°/180° Escher gravity rolls and wide-FOV speed boosts never clip a single visible pixel!
#[derive(Copy, Clone, Debug)]
pub struct CameraFrustumCull {
    pub origin: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub kx: f32,
    pub ky: f32,
    pub plane_nx: f32,
    pub plane_ny: f32,
    pub z_near: f32,
    pub z_far: f32,
}

impl CameraFrustumCull {
    #[inline]
    pub fn new(
        origin: Vec3,
        fwd: Vec3,
        right: Vec3,
        up: Vec3,
        zoom: f32,
        aspect: f32,
        z_near: f32,
        z_far: f32,
    ) -> Self {
        let z = zoom.max(0.15);
        let asp = aspect.max(0.15);
        let kx = z / asp;
        let ky = z;
        Self {
            origin,
            fwd,
            right,
            up,
            kx,
            ky,
            plane_nx: (kx * kx + 1.0).sqrt(),
            plane_ny: (ky * ky + 1.0).sqrt(),
            z_near,
            z_far,
        }
    }

    #[inline]
    pub fn sphere_visible(&self, center: Vec3, radius: f32) -> bool {
        let rel = center - self.origin;
        let cz = rel.dot(self.fwd);
        if cz + radius < self.z_near || cz - radius > self.z_far {
            return false;
        }
        let cx = rel.dot(self.right).abs();
        if cx * self.kx - cz > radius * self.plane_nx {
            return false;
        }
        let cy = rel.dot(self.up).abs();
        if cy * self.ky - cz > radius * self.plane_ny {
            return false;
        }
        true
    }
}

#[derive(Clone, Debug)]
pub struct MeshWorld {
    pub templates: Vec<ObjMesh>,
    pub instances: Vec<MeshInstance>,
    pub interactive_colliders: Vec<MeshInstance>,
    /// Milestone v2.9.0 120 Hz Inertial Moving-Platform & Monorail Convoy Colliders:
    /// Excluded from `VtxStaticTex` (`compute_static_signature()`) and `static_tlas` so moving
    /// convoys render via `VtxDynTex` `MAP_WRITE_DISCARD` with 0 static GPU uploads/rebuilds per frame!
    pub kinematic_colliders: Vec<MeshInstance>,
    pub active_template: usize,
    pub user_template_count: usize,
    pub gpu_dirty: bool,
    pub static_tlas: InstanceTlasBvh,
}

/// Milestone v2.7.0 Cache-Aligned 32-Byte Top-Level `.OBJ` Instance BVH Node (`O(log N)` TLAS)!
#[repr(C)]
#[derive(Copy, Clone, Debug, Default)]
pub struct TlasNode32 {
    pub min: Vec3,
    pub left_or_first: u32,
    pub max: Vec3,
    pub inst_count: u32, // >0 => leaf into `order[left_or_first .. +inst_count]`; 0 => internal (`left = idx + 1`, `right = left_or_first`)
}

#[derive(Clone, Debug, Default)]
pub struct InstanceTlasBvh {
    pub nodes: Vec<TlasNode32>,
    pub order: Vec<u32>,
    pub covered_static: usize,
    pub covered_interactive: usize,
    pub built_sig: u64,
}

#[derive(Copy, Clone)]
struct TlasBuildItem {
    orig_idx: u32,
    bmin: Vec3,
    bmax: Vec3,
    centroid: Vec3,
}

#[inline]
pub fn compute_instance_world_aabb(mesh: &ObjMesh, inst: &MeshInstance) -> (Vec3, Vec3) {
    let (sy, cy) = inst.yaw.sin_cos();
    let sc = inst.scale;
    let ip = inst.pos;
    let lmin = mesh.local_aabb.min;
    let lmax = mesh.local_aabb.max;
    let xs = [lmin.x, lmax.x];
    let zs = [lmin.z, lmax.z];
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_z = f32::MAX;
    let mut max_z = f32::MIN;
    for &lx in &xs {
        for &lz in &zs {
            let wx = ip.x + (lx * cy + lz * sy) * sc;
            let wz = ip.z + (-lx * sy + lz * cy) * sc;
            min_x = min_x.min(wx);
            max_x = max_x.max(wx);
            min_z = min_z.min(wz);
            max_z = max_z.max(wz);
        }
    }
    let y0 = ip.y + lmin.y * sc;
    let y1 = ip.y + lmax.y * sc;
    let pad = 0.015f32;
    (
        Vec3::new(min_x - pad, y0.min(y1) - pad, min_z - pad),
        Vec3::new(max_x + pad, y0.max(y1) + pad, max_z + pad),
    )
}

fn build_tlas_recursive(
    items: &mut [TlasBuildItem],
    start: usize,
    count: usize,
    nodes: &mut Vec<TlasNode32>,
) {
    let my_idx = nodes.len();
    nodes.push(TlasNode32::default());
    let mut bmin = items[start].bmin;
    let mut bmax = items[start].bmax;
    let mut cmin = items[start].centroid;
    let mut cmax = items[start].centroid;
    for it in &items[start..start + count] {
        bmin = bmin.min_with(it.bmin);
        bmax = bmax.max_with(it.bmax);
        cmin = cmin.min_with(it.centroid);
        cmax = cmax.max_with(it.centroid);
    }
    if count <= 2 {
        nodes[my_idx] = TlasNode32 {
            min: bmin,
            left_or_first: start as u32,
            max: bmax,
            inst_count: count as u32,
        };
        return;
    }
    let ext = cmax - cmin;
    let axis = if ext.x >= ext.y && ext.x >= ext.z {
        0
    } else if ext.y >= ext.z {
        1
    } else {
        2
    };
    let axis_v = |v: Vec3| match axis {
        0 => v.x,
        1 => v.y,
        _ => v.z,
    };
    items[start..start + count].sort_by(|a, b| {
        axis_v(a.centroid)
            .partial_cmp(&axis_v(b.centroid))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mid = start + count / 2;
    build_tlas_recursive(items, start, mid - start, nodes);
    let right_idx = nodes.len() as u32;
    build_tlas_recursive(items, mid, (start + count) - mid, nodes);
    nodes[my_idx] = TlasNode32 {
        min: bmin,
        left_or_first: right_idx,
        max: bmax,
        inst_count: 0,
    };
}

#[inline]
fn ray_aabb_near_t(origin: Vec3, inv_dir: Vec3, bmin: Vec3, bmax: Vec3, max_t: f32) -> Option<f32> {
    let tx1 = (bmin.x - origin.x) * inv_dir.x;
    let tx2 = (bmax.x - origin.x) * inv_dir.x;
    let mut tmin = tx1.min(tx2);
    let mut tmax = tx1.max(tx2);

    let ty1 = (bmin.y - origin.y) * inv_dir.y;
    let ty2 = (bmax.y - origin.y) * inv_dir.y;
    tmin = tmin.max(ty1.min(ty2));
    tmax = tmax.min(ty1.max(ty2));

    let tz1 = (bmin.z - origin.z) * inv_dir.z;
    let tz2 = (bmax.z - origin.z) * inv_dir.z;
    tmin = tmin.max(tz1.min(tz2));
    tmax = tmax.min(tz1.max(tz2));

    if tmax >= tmin.max(0.0) && tmin <= max_t {
        Some(tmin.max(0.0))
    } else {
        None
    }
}

impl InstanceTlasBvh {
    pub fn build_for_slice(templates: &[ObjMesh], slice: &[MeshInstance]) -> Self {
        let mut tlas = Self::default();
        tlas.rebuild_from_chains(templates, slice, &[], 0);
        tlas
    }

    pub fn rebuild_from_chains(
        &mut self,
        templates: &[ObjMesh],
        static_insts: &[MeshInstance],
        interactive_insts: &[MeshInstance],
        sig: u64,
    ) {
        self.nodes.clear();
        self.order.clear();
        self.covered_static = static_insts.len();
        self.covered_interactive = interactive_insts.len();
        self.built_sig = sig;
        let total = static_insts.len() + interactive_insts.len();
        if total == 0 {
            return;
        }
        let mut items = Vec::with_capacity(total);
        for (idx, inst) in static_insts.iter().chain(interactive_insts.iter()).enumerate() {
            if let Some(mesh) = templates.get(inst.mesh_idx) {
                let (bmin, bmax) = compute_instance_world_aabb(mesh, inst);
                items.push(TlasBuildItem {
                    orig_idx: idx as u32,
                    bmin,
                    bmax,
                    centroid: (bmin + bmax) * 0.5,
                });
            }
        }
        if items.is_empty() {
            return;
        }
        self.nodes.reserve(items.len() * 2);
        let n_items = items.len();
        build_tlas_recursive(&mut items, 0, n_items, &mut self.nodes);
        self.order.extend(items.iter().map(|it| it.orig_idx));
    }

    pub fn raycast_slice(
        &self,
        templates: &[ObjMesh],
        slice: &[MeshInstance],
        world_ray: Ray3,
        max_dist: f32,
    ) -> Option<SdfRayHit> {
        self.raycast_chains(templates, slice, &[], world_ray, max_dist)
    }

    pub fn raycast_chains(
        &self,
        templates: &[ObjMesh],
        static_insts: &[MeshInstance],
        interactive_insts: &[MeshInstance],
        world_ray: Ray3,
        max_dist: f32,
    ) -> Option<SdfRayHit> {
        if self.nodes.is_empty() {
            return None;
        }
        let safe_rcp = |d: f32| -> f32 {
            if d.abs() > 1e-8 {
                1.0 / d
            } else if d >= 0.0 {
                1.0e8
            } else {
                -1.0e8
            }
        };
        let inv_dir = Vec3::new(
            safe_rcp(world_ray.dir.x),
            safe_rcp(world_ray.dir.y),
            safe_rcp(world_ray.dir.z),
        );
        let mut best_dist = max_dist;
        let mut best: Option<SdfRayHit> = None;
        let s_len = static_insts.len();

        if ray_aabb_near_t(world_ray.origin, inv_dir, self.nodes[0].min, self.nodes[0].max, best_dist).is_none() {
            return None;
        }
        let mut stack = [(0u32, 0.0f32); 64];
        let mut sp = 1usize;
        while sp > 0 {
            sp -= 1;
            let (ni, entry_t) = stack[sp];
            if entry_t >= best_dist {
                continue;
            }
            let node = self.nodes[ni as usize];
            if node.inst_count > 0 {
                let first = node.left_or_first as usize;
                let end = (first + node.inst_count as usize).min(self.order.len());
                for &ord_idx in &self.order[first..end] {
                    let idx = ord_idx as usize;
                    let inst = if idx < s_len {
                        &static_insts[idx]
                    } else if let Some(ii) = interactive_insts.get(idx - s_len) {
                        ii
                    } else {
                        continue;
                    };
                    let mesh = match templates.get(inst.mesh_idx) {
                        Some(m) => m,
                        None => continue,
                    };
                    let loc_o = inst.world_to_local_point(world_ray.origin);
                    let loc_d = inst.world_to_local_dir(world_ray.dir);
                    let loc_ray = Ray3::new(loc_o, loc_d);
                    let loc_max = best_dist / inst.scale;
                    if let Some((lt, ln, mat_id)) = mesh.raycast_bvh(loc_ray, loc_max) {
                        let wd = lt * inst.scale;
                        if wd < best_dist && wd > 0.03 {
                            best_dist = wd;
                            best = Some(SdfRayHit {
                                dist: wd,
                                point: world_ray.at(wd),
                                normal: inst.local_to_world_dir(ln),
                                mat_id,
                            });
                        }
                    }
                }
            } else {
                let left_i = ni + 1;
                let right_i = node.left_or_first;
                let ln = &self.nodes[left_i as usize];
                let rn = &self.nodes[right_i as usize];
                let lt = ray_aabb_near_t(world_ray.origin, inv_dir, ln.min, ln.max, best_dist);
                let rt = ray_aabb_near_t(world_ray.origin, inv_dir, rn.min, rn.max, best_dist);
                match (lt, rt) {
                    (Some(tl), Some(tr)) => {
                        if tl <= tr {
                            if sp + 2 <= stack.len() {
                                stack[sp] = (right_i, tr);
                                stack[sp + 1] = (left_i, tl);
                                sp += 2;
                            }
                        } else if sp + 2 <= stack.len() {
                            stack[sp] = (left_i, tl);
                            stack[sp + 1] = (right_i, tr);
                            sp += 2;
                        }
                    }
                    (Some(tl), None) => {
                        if sp < stack.len() {
                            stack[sp] = (left_i, tl);
                            sp += 1;
                        }
                    }
                    (None, Some(tr)) => {
                        if sp < stack.len() {
                            stack[sp] = (right_i, tr);
                            sp += 1;
                        }
                    }
                    (None, None) => {}
                }
            }
        }
        best
    }
}

pub fn detected_worker_threads() -> usize {
    static WORKERS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let cached = WORKERS.load(std::sync::atomic::Ordering::Relaxed);
    if cached > 0 {
        return cached;
    }
    let det = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 4))
        .unwrap_or(2);
    WORKERS.store(det, std::sync::atomic::Ordering::Relaxed);
    det
}

impl Default for MeshWorld {
    fn default() -> Self {
        Self::new_for_biome(ArenaBiome::CyberColosseum)
    }
}

impl MeshWorld {
    pub fn new_for_biome(biome: ArenaBiome) -> Self {
        let templates = vec![
            build_procedural_sentinel_mech_obj(),
            build_procedural_hex_crate_obj(),
            build_procedural_booster_arch_obj(),
        ];
        let mut mw = Self {
            templates,
            instances: Vec::with_capacity(64),
            interactive_colliders: Vec::with_capacity(32),
            kinematic_colliders: Vec::with_capacity(16),
            active_template: 0,
            user_template_count: 3,
            gpu_dirty: true,
            static_tlas: InstanceTlasBvh::default(),
        };
        mw.populate_arena_defaults(biome);
        mw
    }

    pub fn active_template_label(&self) -> &str {
        self.templates
            .get(self.active_template)
            .map(|m| m.name.as_str())
            .unwrap_or("NONE")
    }

    pub fn select_template(&mut self, idx: usize) {
        let cap = self.user_template_count.max(1).min(self.templates.len().max(1));
        if !self.templates.is_empty() {
            self.active_template = idx % cap;
        }
    }

    pub fn cycle_user_template(&mut self, delta: isize) {
        let cap = self.user_template_count.max(1).min(self.templates.len().max(1));
        if cap > 0 {
            let cur = self.active_template as isize;
            self.active_template = (cur + delta).rem_euclid(cap as isize) as usize;
        }
    }

    /// Writes the 3 procedural `.OBJ` assets (with full `v/vt/vn` + semantic 16-layer `usemtl`)
    /// to `assets/` on disk, and loads `assets/custom.obj` (or `--load-obj`) as template #4!
    pub fn sync_disk_assets(&mut self, assets_dir: &Path, extra_obj_path: Option<&Path>) {
        let _ = fs::create_dir_all(assets_dir);
        let filenames = [
            "sentinel_mech.obj",
            "hex_cover_crate.obj",
            "booster_arch_gate.obj",
        ];
        for (i, fname) in filenames.iter().enumerate() {
            if let Some(m) = self.templates.get(i) {
                let p = assets_dir.join(fname);
                let _ = fs::write(&p, m.export_obj());
            }
        }
        let custom_candidate = extra_obj_path
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| assets_dir.join("custom.obj"));
        if custom_candidate.exists() {
            if let Ok(txt) = fs::read_to_string(&custom_candidate) {
                if let Ok(cm) = ObjMesh::parse_obj("CUSTOM.OBJ", &txt) {
                    let ins_idx = self.user_template_count.min(self.templates.len());
                    self.templates.insert(ins_idx, cm);
                    self.user_template_count += 1;
                    self.active_template = ins_idx;
                    self.gpu_dirty = true;
                }
            }
        }
    }

    pub fn populate_arena_defaults(&mut self, biome: ArenaBiome) {
        self.instances.clear();
        self.interactive_colliders.clear();
        self.kinematic_colliders.clear();
        match biome {
            ArenaBiome::CyberColosseum => {
                self.instances.push(MeshInstance::new(0, Vec3::new(-6.2, 0.0, -7.5), 0.35, 1.15, 0.0));
                self.instances.push(MeshInstance::new(0, Vec3::new(6.2, 0.0, -7.5), -0.35, 1.15, 0.25));
                self.instances.push(MeshInstance::new(2, Vec3::new(0.0, 0.0, -11.0), 0.0, 1.05, 0.55));
                self.instances.push(MeshInstance::new(1, Vec3::new(-4.8, 0.0, -13.2), 0.4, 1.0, 0.15));
                self.instances.push(MeshInstance::new(1, Vec3::new(4.8, 0.0, -13.2), -0.4, 1.0, 0.75));
            }
            ArenaBiome::MoltenForgeVault => {
                self.instances.push(MeshInstance::new(0, Vec3::new(-3.4, 4.2, 2.8), 0.45, 1.25, 0.10));
                self.instances.push(MeshInstance::new(0, Vec3::new(3.4, 4.2, 2.8), -0.45, 1.25, 0.10));
                self.instances.push(MeshInstance::new(2, Vec3::new(0.0, 1.5, -8.5), 0.0, 0.95, 0.08));
                self.instances.push(MeshInstance::new(1, Vec3::new(-1.8, 1.5, -11.8), 0.2, 0.85, 0.12));
            }
            ArenaBiome::InfiniteDysonTrenches => {
                self.instances.push(MeshInstance::new(2, Vec3::new(0.0, 0.0, -3.5), 0.0, 1.10, 0.35));
                self.instances.push(MeshInstance::new(0, Vec3::new(-3.5, 0.0, 3.2), 0.25, 1.10, 0.45));
                self.instances.push(MeshInstance::new(0, Vec3::new(3.5, 0.0, 3.2), -0.25, 1.10, 0.45));
                self.instances.push(MeshInstance::new(1, Vec3::new(2.6, 0.0, -6.5), 0.5, 0.95, 0.20));
            }
            ArenaBiome::NavierFallsCity => {
                // South Civic Bridge Archway, Mid-Town Overpass Toll Gate & Boulevard Transit Barricades
                self.instances.push(MeshInstance::new(2, Vec3::new(0.0, 0.0, -13.0), 1.5708, 1.18, 0.52));
                self.instances.push(MeshInstance::new(2, Vec3::new(0.0, 5.2, 1.0), 0.0, 1.12, 0.16));
                self.instances.push(MeshInstance::new(0, Vec3::new(-7.4, 0.0, -8.5), 0.42, 1.12, 0.56));
                self.instances.push(MeshInstance::new(0, Vec3::new(7.4, 0.0, -8.5), -0.42, 1.12, 0.18));
                self.instances.push(MeshInstance::new(1, Vec3::new(-11.2, 0.0, -18.5), 0.30, 1.02, 0.14));
                self.instances.push(MeshInstance::new(1, Vec3::new(10.8, 0.0, 6.5), -0.35, 1.02, 0.58));
            }
            ArenaBiome::EventInfinityAbyss => {
                // Blacksite-7 Singularity Containment Gates & Monolith Reliquary Sentinels
                self.instances.push(MeshInstance::new(2, Vec3::new(0.0, 0.0, -14.2), 0.0, 1.24, 0.38));
                self.instances.push(MeshInstance::new(2, Vec3::new(0.0, 0.0, 14.2), 3.1416, 1.24, 0.72));
                self.instances.push(MeshInstance::new(0, Vec3::new(-11.5, 0.0, 0.0), 1.5708, 1.18, 0.44));
                self.instances.push(MeshInstance::new(0, Vec3::new(11.5, 0.0, 0.0), -1.5708, 1.18, 0.82));
                self.instances.push(MeshInstance::new(1, Vec3::new(-3.8, 0.0, -19.5), 0.35, 1.0, 0.32));
            }
        }
        self.gpu_dirty = true;
        self.rebuild_static_tlas();
    }

    /// Rebuilds the `O(log N)` Top-Level `.OBJ` Instance BVH (`static_tlas`) over all static props
    /// and interactive colliders (`skybridges`, `doors`, `bulkheads`) in `< 10 us`!
    pub fn rebuild_static_tlas(&mut self) {
        let sig = self.compute_static_signature();
        self.static_tlas.rebuild_from_chains(
            &self.templates,
            &self.instances,
            &self.interactive_colliders,
            sig,
        );
    }

    /// Spawns the active `.OBJ` prop at `pos`; if an existing prop already occupies the same
    /// footprint (`< 0.45m` XY & `< 0.45m` Y), stacks cleanly on top of its AABB to prevent
    /// coplanar duplicate-instance z-fighting!
    pub fn spawn_prop(&mut self, mut pos: Vec3, facing_yaw: f32) {
        if self.templates.is_empty() {
            return;
        }
        for _pass in 0..4 {
            let mut bumped = false;
            for inst in self.instances.iter().chain(self.interactive_colliders.iter()) {
                let dx = pos.x - inst.pos.x;
                let dz = pos.z - inst.pos.z;
                if (dx * dx + dz * dz) < 0.20 && (pos.y - inst.pos.y).abs() < 0.45 {
                    let h = self
                        .templates
                        .get(inst.mesh_idx)
                        .map(|m| (m.local_aabb.max.y - m.local_aabb.min.y).max(0.5) * inst.scale)
                        .unwrap_or(1.4);
                    pos.y = inst.pos.y + h + 0.025;
                    bumped = true;
                }
            }
            if !bumped {
                break;
            }
        }
        if self.instances.len() >= 96 {
            self.instances.remove(0);
        }
        let hue = ((self.instances.len() as f32) * 0.23).fract().min(0.82);
        self.instances.push(MeshInstance::new(
            self.active_template,
            pos,
            facing_yaw,
            1.0,
            hue,
        ));
        self.gpu_dirty = true;
        self.rebuild_static_tlas();
    }

    pub fn total_world_triangles(&self) -> usize {
        self.instances
            .iter()
            .filter_map(|inst| self.templates.get(inst.mesh_idx))
            .map(|m| m.tris.len())
            .sum()
    }

    #[inline]
    fn raycast_kinematic_slice(&self, world_ray: Ray3, mut best_dist: f32) -> Option<SdfRayHit> {
        let mut best: Option<SdfRayHit> = None;
        for inst in &self.kinematic_colliders {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            let loc_o = inst.world_to_local_point(world_ray.origin);
            let loc_d = inst.world_to_local_dir(world_ray.dir);
            let loc_ray = Ray3::new(loc_o, loc_d);
            let loc_max = best_dist / inst.scale;
            if let Some((lt, ln, mat_id)) = mesh.raycast_bvh(loc_ray, loc_max) {
                let wd = lt * inst.scale;
                if wd < best_dist && wd > 0.03 {
                    best_dist = wd;
                    best = Some(SdfRayHit {
                        dist: wd,
                        point: world_ray.at(wd),
                        normal: inst.local_to_world_dir(ln),
                        mat_id,
                    });
                }
            }
        }
        best
    }

    #[inline]
    fn collide_sphere_kinematic_slice(
        &self,
        world_center: Vec3,
        world_radius: f32,
        mut best_pen: f32,
    ) -> Option<(Vec3, f32, u16)> {
        let mut best: Option<(Vec3, f32, u16)> = None;
        for inst in &self.kinematic_colliders {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            let loc_c = inst.world_to_local_point(world_center);
            let loc_r = world_radius / inst.scale;
            if let Some((ln, lpen, mat_id)) = mesh.collide_sphere_bvh(loc_c, loc_r) {
                let wpen = lpen * inst.scale;
                if wpen > best_pen {
                    best_pen = wpen;
                    best = Some((inst.local_to_world_dir(ln), wpen, mat_id));
                }
            }
        }
        best
    }

    pub fn raycast_linear_reference(&self, world_ray: Ray3, max_dist: f32) -> Option<SdfRayHit> {
        let mut best_dist = max_dist;
        let mut best: Option<SdfRayHit> = None;

        for inst in self
            .instances
            .iter()
            .chain(self.interactive_colliders.iter())
            .chain(self.kinematic_colliders.iter())
        {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            let loc_o = inst.world_to_local_point(world_ray.origin);
            let loc_d = inst.world_to_local_dir(world_ray.dir);
            let loc_ray = Ray3::new(loc_o, loc_d);
            let loc_max = best_dist / inst.scale;
            if let Some((lt, ln, mat_id)) = mesh.raycast_bvh(loc_ray, loc_max) {
                let wd = lt * inst.scale;
                if wd < best_dist && wd > 0.03 {
                    best_dist = wd;
                    best = Some(SdfRayHit {
                        dist: wd,
                        point: world_ray.at(wd),
                        normal: inst.local_to_world_dir(ln),
                        mat_id,
                    });
                }
            }
        }
        best
    }

    pub fn raycast(&self, world_ray: Ray3, max_dist: f32) -> Option<SdfRayHit> {
        let total = self.instances.len() + self.interactive_colliders.len();
        if total == 0 {
            return self.raycast_kinematic_slice(world_ray, max_dist);
        }
        if total >= 6
            && !self.static_tlas.nodes.is_empty()
            && self.static_tlas.covered_static == self.instances.len()
            && self.static_tlas.covered_interactive == self.interactive_colliders.len()
            && self.static_tlas.built_sig == self.compute_static_signature()
        {
            let static_hit = self.static_tlas.raycast_chains(
                &self.templates,
                &self.instances,
                &self.interactive_colliders,
                world_ray,
                max_dist,
            );
            if self.kinematic_colliders.is_empty() {
                return static_hit;
            }
            let cap = static_hit.map(|h| h.dist).unwrap_or(max_dist);
            return self.raycast_kinematic_slice(world_ray, cap).or(static_hit);
        }
        self.raycast_linear_reference(world_ray, max_dist)
    }

    pub fn collide_sphere_linear_reference(
        &self,
        world_center: Vec3,
        world_radius: f32,
    ) -> Option<(Vec3, f32, u16)> {
        let mut best_pen = 0.0f32;
        let mut best: Option<(Vec3, f32, u16)> = None;

        for inst in self
            .instances
            .iter()
            .chain(self.interactive_colliders.iter())
            .chain(self.kinematic_colliders.iter())
        {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            let loc_c = inst.world_to_local_point(world_center);
            let loc_r = world_radius / inst.scale;
            if let Some((ln, lpen, mat_id)) = mesh.collide_sphere_bvh(loc_c, loc_r) {
                let wpen = lpen * inst.scale;
                if wpen > best_pen {
                    best_pen = wpen;
                    best = Some((inst.local_to_world_dir(ln), wpen, mat_id));
                }
            }
        }
        best
    }

    pub fn collide_sphere(&self, world_center: Vec3, world_radius: f32) -> Option<(Vec3, f32, u16)> {
        let total = self.instances.len() + self.interactive_colliders.len();
        if total == 0 {
            return self.collide_sphere_kinematic_slice(world_center, world_radius, 0.0);
        }
        if total >= 6
            && !self.static_tlas.nodes.is_empty()
            && self.static_tlas.covered_static == self.instances.len()
            && self.static_tlas.covered_interactive == self.interactive_colliders.len()
            && self.static_tlas.built_sig == self.compute_static_signature()
        {
            let smin = world_center - Vec3::splat(world_radius);
            let smax = world_center + Vec3::splat(world_radius);
            let mut best_pen = 0.0f32;
            let mut best: Option<(Vec3, f32, u16)> = None;
            if aabb_overlap(smin, smax, self.static_tlas.nodes[0].min, self.static_tlas.nodes[0].max) {
                let s_len = self.instances.len();
                let mut stack = [0u32; 64];
                let mut sp = 1usize;
                while sp > 0 {
                    sp -= 1;
                    let ni = stack[sp];
                    let node = self.static_tlas.nodes[ni as usize];
                    if !aabb_overlap(smin, smax, node.min, node.max) {
                        continue;
                    }
                    if node.inst_count > 0 {
                        let first = node.left_or_first as usize;
                        let end = (first + node.inst_count as usize).min(self.static_tlas.order.len());
                        for &ord_idx in &self.static_tlas.order[first..end] {
                            let idx = ord_idx as usize;
                            let inst = if idx < s_len {
                                &self.instances[idx]
                            } else if let Some(ii) = self.interactive_colliders.get(idx - s_len) {
                                ii
                            } else {
                                continue;
                            };
                            if let Some(mesh) = self.templates.get(inst.mesh_idx) {
                                let loc_c = inst.world_to_local_point(world_center);
                                let loc_r = world_radius / inst.scale;
                                if let Some((ln, lpen, mat_id)) = mesh.collide_sphere_bvh(loc_c, loc_r) {
                                    let wpen = lpen * inst.scale;
                                    if wpen > best_pen {
                                        best_pen = wpen;
                                        best = Some((inst.local_to_world_dir(ln), wpen, mat_id));
                                    }
                                }
                            }
                        }
                    } else if sp + 2 <= stack.len() {
                        stack[sp] = node.left_or_first;
                        stack[sp + 1] = ni + 1;
                        sp += 2;
                    }
                }
            }
            if !self.kinematic_colliders.is_empty() {
                if let Some(kh) = self.collide_sphere_kinematic_slice(world_center, world_radius, best_pen) {
                    best = Some(kh);
                }
            }
            return best;
        }
        self.collide_sphere_linear_reference(world_center, world_radius)
    }

    /// Packs all world-transformed `.OBJ` triangle vertices into the `2048 x 96` `RGBA32F` D3D11
    /// vertex pull texture (`3` `float4` texels per vertex: `[pos.xyz, packed_mat]`,
    /// `[nrm.xyz, uv.x]`, `[tan.xyz, uv.y]`), returning `(texel_buffer, vertex_count)`.
    pub fn pack_gpu_vertex_texels(&self) -> (Vec<[f32; 4]>, u32) {
        self.pack_gpu_vertex_texels_with_dynamic(&[])
    }

    pub fn pack_gpu_vertex_texels_with_dynamic(
        &self,
        dynamic_instances: &[MeshInstance],
    ) -> (Vec<[f32; 4]>, u32) {
        let mut texels = vec![[0.0f32; 4]; VTX_TEX_WIDTH * VTX_TEX_HEIGHT];
        let vc = self.pack_gpu_vertex_texels_into(dynamic_instances, &mut texels);
        (texels, vc)
    }

    /// Zero-allocation 3-texel vertex packer writing Pass-0A world `.OBJ` vertices into `texels`.
    /// Milestone v1.7 Optimization: Hoists `(sy, cy) = inst.yaw.sin_cos()` once per `MeshInstance`
    /// (cutting ~66,492 per-vertex `sin_cos()` calls/frame down to ~30 and preserving unit normals!).
    pub fn pack_gpu_vertex_texels_into(
        &self,
        dynamic_instances: &[MeshInstance],
        texels: &mut [[f32; 4]],
    ) -> u32 {
        assert!(texels.len() >= VTX_TEX_WIDTH * VTX_TEX_HEIGHT);
        let mut v_cursor = 0usize;

        'outer: for inst in self
            .instances
            .iter()
            .chain(self.interactive_colliders.iter())
            .chain(dynamic_instances.iter())
        {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            let (sy, cy) = inst.yaw.sin_cos();
            let sc = inst.scale;
            let ip = inst.pos;
            let uv_scale = sc.sqrt().clamp(0.6, 2.5);
            let hue = inst.tint_hue;
            for tri in &mesh.tris {
                if v_cursor + 3 > MAX_GPU_OBJ_VERTS {
                    break 'outer;
                }
                let p_mat = pack_vertex_mat_scalar(tri.pbr_layer, false, tri.tan_sign, hue);
                let verts = [
                    (tri.p0, tri.n0, tri.t0, tri.uv0),
                    (tri.p1, tri.n1, tri.t1, tri.uv1),
                    (tri.p2, tri.n2, tri.t2, tri.uv2),
                ];
                for (lp, ln, lt, uv) in verts {
                    let wpx = ip.x + (lp.x * cy + lp.z * sy) * sc;
                    let wpy = ip.y + lp.y * sc;
                    let wpz = ip.z + (-lp.x * sy + lp.z * cy) * sc;

                    let wnx = ln.x * cy + ln.z * sy;
                    let wny = ln.y;
                    let wnz = -ln.x * sy + ln.z * cy;

                    let wtx = lt.x * cy + lt.z * sy;
                    let wty = lt.y;
                    let wtz = -lt.x * sy + lt.z * cy;

                    let base = v_cursor * TEXELS_PER_GPU_VERT;
                    texels[base] = [wpx, wpy, wpz, p_mat];
                    texels[base + 1] = [wnx, wny, wnz, uv[0] * uv_scale];
                    texels[base + 2] = [wtx, wty, wtz, uv[1] * uv_scale];
                    v_cursor += 1;
                }
            }
        }
        v_cursor as u32
    }

    /// 64-bit FNV-1a signature over static props + interactive colliders (`~80 ns`) so the GPU
    /// static `VtxTex` cache automatically invalidates even if mutated without `gpu_dirty = true`.
    pub fn compute_static_signature(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix_u32 = |v: u32| {
            h ^= v as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        };
        mix_u32(self.templates.len() as u32);
        mix_u32(self.instances.len() as u32);
        mix_u32(self.interactive_colliders.len() as u32);
        for inst in self.instances.iter().chain(self.interactive_colliders.iter()) {
            mix_u32(inst.mesh_idx as u32);
            mix_u32(inst.pos.x.to_bits());
            mix_u32(inst.pos.y.to_bits());
            mix_u32(inst.pos.z.to_bits());
            mix_u32(inst.yaw.to_bits());
            mix_u32(inst.scale.to_bits());
            mix_u32(inst.tint_hue.to_bits());
        }
        h
    }

    /// Packs ONLY static `instances` + `interactive_colliders` into `[0 .. static_verts * 3]`.
    pub fn pack_static_vertex_texels_into(&self, texels: &mut [[f32; 4]]) -> u32 {
        assert!(texels.len() >= VTX_TEX_WIDTH * VTX_TEX_HEIGHT);
        let mut v_cursor = 0usize;
        'outer: for inst in self.instances.iter().chain(self.interactive_colliders.iter()) {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            v_cursor = pack_single_instance_tris(mesh, inst, v_cursor, texels);
            if v_cursor + 3 > MAX_GPU_OBJ_VERTS {
                break 'outer;
            }
        }
        v_cursor as u32
    }

    /// Milestone v2.1 View-Frustum & Distance-LOD Culled Dynamic `.OBJ` Packer!
    /// Appends visible `dynamic_instances` starting at `start_vert`, returning `(total_world_verts, culled_instances)`.
    pub fn pack_dynamic_vertex_texels_culled_into(
        &self,
        dynamic_instances: &[MeshInstance],
        start_vert: u32,
        frustum: Option<&CameraFrustumCull>,
        texels: &mut [[f32; 4]],
    ) -> (u32, u32) {
        assert!(texels.len() >= VTX_TEX_WIDTH * VTX_TEX_HEIGHT);
        let mut v_cursor = (start_vert as usize).min(MAX_GPU_OBJ_VERTS);
        let mut culled = 0u32;

        'outer: for inst in dynamic_instances {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            if let Some(fr) = frustum {
                let wc = inst.local_to_world_point(mesh.local_bound_center);
                let raw_r = mesh.local_bound_radius * inst.scale;
                let wr = raw_r + 0.38;
                if !fr.sphere_visible(wc, wr) {
                    culled += 1;
                    continue;
                }
                // Sub-0.55m micro-debris shards beyond 72m subtend < 2 pixels; cull cleanly!
                if raw_r < 0.55 && (wc - fr.origin).dot(fr.fwd) > 72.0 {
                    culled += 1;
                    continue;
                }
            }
            if v_cursor + 3 > MAX_GPU_OBJ_VERTS {
                break 'outer;
            }
            v_cursor = pack_single_instance_tris(mesh, inst, v_cursor, texels);
        }
        (v_cursor as u32, culled)
    }

    /// Milestone v2.7.0 Zero-Mutex `std::thread::scope` Multi-Core Parallel `.OBJ` Dynamic Vertex Packer!
    /// Pre-culls `dynamic_instances` on the main thread to assign exact deterministic vertex ranges, then
    /// partitions disjoint `&mut texels[..]` output slices across up to 4 worker threads whenever visible
    /// dynamic vertices `>= min_parallel_verts` (`6,144` in live play), producing bit-exact texel parity!
    pub fn pack_dynamic_vertex_texels_parallel_into(
        &self,
        dynamic_instances: &[MeshInstance],
        start_vert: u32,
        frustum: Option<&CameraFrustumCull>,
        texels: &mut [[f32; 4]],
        min_parallel_verts: usize,
    ) -> (u32, u32, usize) {
        assert!(texels.len() >= VTX_TEX_WIDTH * VTX_TEX_HEIGHT);
        let base_vert = (start_vert as usize).min(MAX_GPU_OBJ_VERTS);
        let mut v_cursor = base_vert;
        let mut culled = 0u32;
        let mut jobs: Vec<(usize, usize, usize)> = Vec::with_capacity(dynamic_instances.len());

        for (i, inst) in dynamic_instances.iter().enumerate() {
            let mesh = match self.templates.get(inst.mesh_idx) {
                Some(m) => m,
                None => continue,
            };
            if let Some(fr) = frustum {
                let wc = inst.local_to_world_point(mesh.local_bound_center);
                let raw_r = mesh.local_bound_radius * inst.scale;
                let wr = raw_r + 0.38;
                if !fr.sphere_visible(wc, wr) {
                    culled += 1;
                    continue;
                }
                if raw_r < 0.55 && (wc - fr.origin).dot(fr.fwd) > 72.0 {
                    culled += 1;
                    continue;
                }
            }
            if v_cursor + 3 > MAX_GPU_OBJ_VERTS {
                break;
            }
            let max_tris = (MAX_GPU_OBJ_VERTS - v_cursor) / 3;
            let use_tris = mesh.tris.len().min(max_tris);
            if use_tris == 0 {
                break;
            }
            let v_cnt = use_tris * 3;
            jobs.push((i, v_cursor, v_cnt));
            v_cursor += v_cnt;
        }

        let total_dyn_verts = v_cursor - base_vert;
        let max_workers = detected_worker_threads();
        if total_dyn_verts < min_parallel_verts || max_workers <= 1 || jobs.len() < 2 {
            for &(inst_idx, v_off, _v_cnt) in &jobs {
                let inst = &dynamic_instances[inst_idx];
                let mesh = &self.templates[inst.mesh_idx];
                let _ = pack_single_instance_tris(mesh, inst, v_off, texels);
            }
            return (v_cursor as u32, culled, 1);
        }

        let n_workers = max_workers.min(jobs.len());
        let target_verts_per_worker = (total_dyn_verts + n_workers - 1) / n_workers;
        let mut ranges: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(n_workers);
        let mut j0 = 0usize;
        while j0 < jobs.len() {
            let start_v = jobs[j0].1;
            let mut end_v = start_v;
            let mut j1 = j0;
            while j1 < jobs.len() {
                end_v = jobs[j1].1 + jobs[j1].2;
                j1 += 1;
                if end_v - start_v >= target_verts_per_worker && ranges.len() + 1 < n_workers {
                    break;
                }
            }
            ranges.push((j0, j1, start_v, end_v));
            j0 = j1;
        }

        let active_workers = dispatch_persistent_vertex_pool(
            &self.templates,
            dynamic_instances,
            &jobs,
            &ranges,
            texels,
        );

        (v_cursor as u32, culled, active_workers)
    }
}

#[inline]
fn pack_single_instance_tris_slice(
    mesh: &ObjMesh,
    inst: &MeshInstance,
    mut local_v_cursor: usize,
    chunk_texels: &mut [[f32; 4]],
) -> usize {
    let (sy, cy) = inst.yaw.sin_cos();
    let sc = inst.scale;
    let ip = inst.pos;
    let uv_scale = sc.sqrt().clamp(0.6, 2.5);
    let hue = inst.tint_hue;
    let max_local_verts = chunk_texels.len() / TEXELS_PER_GPU_VERT;
    for tri in &mesh.tris {
        if local_v_cursor + 3 > max_local_verts {
            break;
        }
        let p_mat = pack_vertex_mat_scalar(tri.pbr_layer, false, tri.tan_sign, hue);
        let verts = [
            (tri.p0, tri.n0, tri.t0, tri.uv0),
            (tri.p1, tri.n1, tri.t1, tri.uv1),
            (tri.p2, tri.n2, tri.t2, tri.uv2),
        ];
        for (lp, ln, lt, uv) in verts {
            let wpx = ip.x + (lp.x * cy + lp.z * sy) * sc;
            let wpy = ip.y + lp.y * sc;
            let wpz = ip.z + (-lp.x * sy + lp.z * cy) * sc;
            let wnx = ln.x * cy + ln.z * sy;
            let wny = ln.y;
            let wnz = -ln.x * sy + ln.z * cy;
            let wtx = lt.x * cy + lt.z * sy;
            let wty = lt.y;
            let wtz = -lt.x * sy + lt.z * cy;
            let base = local_v_cursor * TEXELS_PER_GPU_VERT;
            chunk_texels[base] = [wpx, wpy, wpz, p_mat];
            chunk_texels[base + 1] = [wnx, wny, wnz, uv[0] * uv_scale];
            chunk_texels[base + 2] = [wtx, wty, wtz, uv[1] * uv_scale];
            local_v_cursor += 1;
        }
    }
    local_v_cursor
}

#[inline]
fn pack_single_instance_tris(
    mesh: &ObjMesh,
    inst: &MeshInstance,
    mut v_cursor: usize,
    texels: &mut [[f32; 4]],
) -> usize {
    let (sy, cy) = inst.yaw.sin_cos();
    let sc = inst.scale;
    let ip = inst.pos;
    let uv_scale = sc.sqrt().clamp(0.6, 2.5);
    let hue = inst.tint_hue;
    for tri in &mesh.tris {
        if v_cursor + 3 > MAX_GPU_OBJ_VERTS {
            break;
        }
        let p_mat = pack_vertex_mat_scalar(tri.pbr_layer, false, tri.tan_sign, hue);
        let verts = [
            (tri.p0, tri.n0, tri.t0, tri.uv0),
            (tri.p1, tri.n1, tri.t1, tri.uv1),
            (tri.p2, tri.n2, tri.t2, tri.uv2),
        ];
        for (lp, ln, lt, uv) in verts {
            let wpx = ip.x + (lp.x * cy + lp.z * sy) * sc;
            let wpy = ip.y + lp.y * sc;
            let wpz = ip.z + (-lp.x * sy + lp.z * cy) * sc;

            let wnx = ln.x * cy + ln.z * sy;
            let wny = ln.y;
            let wnz = -ln.x * sy + ln.z * cy;

            let wtx = lt.x * cy + lt.z * sy;
            let wty = lt.y;
            let wtz = -lt.x * sy + lt.z * cy;

            let base = v_cursor * TEXELS_PER_GPU_VERT;
            texels[base] = [wpx, wpy, wpz, p_mat];
            texels[base + 1] = [wnx, wny, wnz, uv[0] * uv_scale];
            texels[base + 2] = [wtx, wty, wtz, uv[1] * uv_scale];
            v_cursor += 1;
        }
    }
    v_cursor
}

// =============================================================================
// Internal BVH Builder, Ray-Triangle & Voronoi Closest-Point-on-Triangle Math
// =============================================================================

fn resolve_obj_index(tok: &str, len: usize) -> Option<usize> {
    let raw: isize = tok.parse().ok()?;
    if raw > 0 {
        let idx = (raw as usize) - 1;
        if idx < len { Some(idx) } else { None }
    } else if raw < 0 {
        let abs = (-raw) as usize;
        if abs <= len { Some(len - abs) } else { None }
    } else {
        None
    }
}

fn build_bvh_recursive(
    tris: &mut [MeshTri],
    start: usize,
    count: usize,
    nodes: &mut Vec<BvhNode32>,
) {
    let my_idx = nodes.len();
    nodes.push(BvhNode32 {
        min: Vec3::ZERO,
        left_or_first: 0,
        max: Vec3::ZERO,
        tri_count: 0,
    });

    let mut bmin = tris[start].aabb.min;
    let mut bmax = tris[start].aabb.max;
    let mut cmin = tris[start].centroid;
    let mut cmax = tris[start].centroid;
    for t in &tris[start..start + count] {
        bmin = bmin.min_with(t.aabb.min);
        bmax = bmax.max_with(t.aabb.max);
        cmin = cmin.min_with(t.centroid);
        cmax = cmax.max_with(t.centroid);
    }

    if count <= 4 {
        nodes[my_idx] = BvhNode32 {
            min: bmin,
            left_or_first: start as u32,
            max: bmax,
            tri_count: count as u32,
        };
        return;
    }

    let ext = cmax - cmin;
    let axis = if ext.x >= ext.y && ext.x >= ext.z {
        0
    } else if ext.y >= ext.z {
        1
    } else {
        2
    };
    let axis_val = |v: Vec3| -> f32 {
        match axis {
            0 => v.x,
            1 => v.y,
            _ => v.z,
        }
    };

    let axis_span = axis_val(ext);
    let mut mid = start + count / 2;
    if axis_span > 1e-4 {
        let mut best_cost = f32::MAX;
        let mut best_split_val = 0.5 * (axis_val(cmin) + axis_val(cmax));
        for b in 1..8 {
            let frac = (b as f32) / 8.0;
            let split_v = axis_val(cmin) + axis_span * frac;
            let mut l_cnt = 0usize;
            let mut r_cnt = 0usize;
            let mut l_min = Vec3::splat(1e9);
            let mut l_max = Vec3::splat(-1e9);
            let mut r_min = Vec3::splat(1e9);
            let mut r_max = Vec3::splat(-1e9);
            for t in &tris[start..start + count] {
                if axis_val(t.centroid) < split_v {
                    l_cnt += 1;
                    l_min = l_min.min_with(t.aabb.min);
                    l_max = l_max.max_with(t.aabb.max);
                } else {
                    r_cnt += 1;
                    r_min = r_min.min_with(t.aabb.min);
                    r_max = r_max.max_with(t.aabb.max);
                }
            }
            if l_cnt > 0 && r_cnt > 0 {
                let le = (l_max - l_min).max_elem(0.0);
                let re = (r_max - r_min).max_elem(0.0);
                let la = le.x * le.y + le.y * le.z + le.z * le.x;
                let ra = re.x * re.y + re.y * re.z + re.z * re.x;
                let cost = la * (l_cnt as f32) + ra * (r_cnt as f32);
                if cost < best_cost {
                    best_cost = cost;
                    best_split_val = split_v;
                }
            }
        }

        let mut i = start;
        let mut j = start + count - 1;
        while i <= j {
            if axis_val(tris[i].centroid) < best_split_val {
                i += 1;
            } else {
                tris.swap(i, j);
                if j == 0 {
                    break;
                }
                j -= 1;
            }
        }
        if i > start && i < start + count {
            mid = i;
        }
    } else {
        tris[start..start + count].sort_by(|a, b| {
            axis_val(a.centroid)
                .partial_cmp(&axis_val(b.centroid))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    let left_cnt = mid - start;
    let right_cnt = (start + count) - mid;
    build_bvh_recursive(tris, start, left_cnt, nodes);
    let right_node_idx = nodes.len() as u32;
    build_bvh_recursive(tris, mid, right_cnt, nodes);

    nodes[my_idx] = BvhNode32 {
        min: bmin,
        left_or_first: right_node_idx,
        max: bmax,
        tri_count: 0,
    };
}

#[inline]
fn aabb_overlap(amin: Vec3, amax: Vec3, bmin: Vec3, bmax: Vec3) -> bool {
    amin.x <= bmax.x
        && amax.x >= bmin.x
        && amin.y <= bmax.y
        && amax.y >= bmin.y
        && amin.z <= bmax.z
        && amax.z >= bmin.z
}

#[inline]
fn intersect_ray_tri(ray: &Ray3, tri: &MeshTri, max_t: f32) -> Option<(f32, f32, f32)> {
    let e1 = tri.p1 - tri.p0;
    let e2 = tri.p2 - tri.p0;
    let h = ray.dir.cross(e2);
    let a = e1.dot(h);
    if a.abs() < 1e-7 {
        return None;
    }
    let f = 1.0 / a;
    let s = ray.origin - tri.p0;
    let u = f * s.dot(h);
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = f * ray.dir.dot(q);
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = f * e2.dot(q);
    if t > 0.02 && t < max_t {
        Some((t, u, v))
    } else {
        None
    }
}

#[inline]
pub fn closest_point_on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }

    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }

    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }

    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }

    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }

    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }

    let denom = 1.0 / (va + vb + vc).max(1e-8);
    let v = vb * denom;
    let w = vc * denom;
    a + ab * v + ac * w
}

// =============================================================================
// Distortion-Free 1:1 Aspect-Ratio Wavefront .OBJ Builders (`v / vt / vn`)
// =============================================================================

/// Emits a closed outward-wound 3D box whose 6 faces map `U` strictly along edge `q[0] -> q[1]`
/// and `V` strictly along edge `q[0] -> q[3]` (`+Y` upright on all 4 vertical sides!) with
/// exact 1:1 physical world-to-UV aspect ratio (zero edge-squishing or swapped-axis smearing!).
pub fn push_obj_box_mtl(
    out: &mut String,
    v_base: &mut usize,
    vt_base: &mut usize,
    center: Vec3,
    half: Vec3,
    pbr_layer: u8,
    uv_tile: f32,
) {
    out.push_str(&format!("usemtl {}\n", PBR_LAYER_NAMES[(pbr_layer & 15) as usize]));
    let corners = [
        Vec3::new(-half.x, -half.y, -half.z),
        Vec3::new(half.x, -half.y, -half.z),
        Vec3::new(half.x, half.y, -half.z),
        Vec3::new(-half.x, half.y, -half.z),
        Vec3::new(-half.x, -half.y, half.z),
        Vec3::new(half.x, -half.y, half.z),
        Vec3::new(half.x, half.y, half.z),
        Vec3::new(-half.x, half.y, half.z),
    ];
    for c in corners {
        let p = center + c;
        out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
    }
    let b = *v_base;
    *v_base += 8;

    let faces: [([usize; 4], f32, f32); 6] = [
        ([1, 0, 3, 2], half.x * 2.0, half.y * 2.0), // -Z (outward (0,0,-1), U along -X, V along +Y)
        ([4, 5, 6, 7], half.x * 2.0, half.y * 2.0), // +Z (outward (0,0,+1), U along +X, V along +Y)
        ([0, 4, 7, 3], half.z * 2.0, half.y * 2.0), // -X (outward (-1,0,0), U along +Z, V along +Y)
        ([5, 1, 2, 6], half.z * 2.0, half.y * 2.0), // +X (outward (+1,0,0), U along -Z, V along +Y)
        ([7, 6, 2, 3], half.x * 2.0, half.z * 2.0), // +Y (outward (0,+1,0), U along +X, V along -Z)
        ([0, 1, 5, 4], half.x * 2.0, half.z * 2.0), // -Y (outward (0,-1,0), U along +X, V along +Z)
    ];
    for (q, su, sv) in faces {
        let u_max = (su * uv_tile).max(0.015);
        let v_max = (sv * uv_tile).max(0.015);
        out.push_str(&format!(
            "vt 0.0000 0.0000\nvt {:.5} 0.0000\nvt {:.5} {:.5}\nvt 0.0000 {:.5}\n",
            u_max, u_max, v_max, v_max
        ));
        let tb = *vt_base;
        *vt_base += 4;
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{} {}/{}\n",
            b + q[0],
            tb,
            b + q[1],
            tb + 1,
            b + q[2],
            tb + 2,
            b + q[3],
            tb + 3
        ));
    }
}

/// Emits a vertical (`Y`-axis) frustum/cylinder prism with 1:1 perimeter-to-height side UVs
/// AND true 2D planar radial end-cap UVs (eliminating 1D collapsed cap stripes!).
#[allow(clippy::too_many_arguments)]
pub fn push_obj_prism_y_mtl(
    out: &mut String,
    v_base: &mut usize,
    vt_base: &mut usize,
    center_xz: (f32, f32),
    y0: f32,
    y1: f32,
    r0: f32,
    r1: f32,
    sides: usize,
    pbr_layer: u8,
) {
    out.push_str(&format!("usemtl {}\n", PBR_LAYER_NAMES[(pbr_layer & 15) as usize]));
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        out.push_str(&format!(
            "v {:.5} {:.5} {:.5}\n",
            center_xz.0 + c * r0,
            y0,
            center_xz.1 + s * r0
        ));
    }
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        out.push_str(&format!(
            "v {:.5} {:.5} {:.5}\n",
            center_xz.0 + c * r1,
            y1,
            center_xz.1 + s * r1
        ));
    }
    out.push_str(&format!("v {:.5} {:.5} {:.5}\n", center_xz.0, y0, center_xz.1));
    out.push_str(&format!("v {:.5} {:.5} {:.5}\n", center_xz.0, y1, center_xz.1));

    let b = *v_base;
    let bot_c = b + 2 * sides;
    let top_c = b + 2 * sides + 1;
    *v_base += 2 * sides + 2;

    let uv_density = 0.72f32;
    let r_avg = 0.5 * (r0 + r1);
    let chord = 2.0 * r_avg * (std::f32::consts::PI / (sides as f32)).sin();
    let u_step = (chord * uv_density).max(0.02);
    let v_span = ((y1 - y0).abs() * uv_density).max(0.02);

    // 1. Planar 2D radial UVs for bottom & top polygon caps (`vt_bot_c`, `vt_top_c`, + `2 * sides` rim UVs)
    let vt_bot_c = *vt_base;
    let vt_top_c = *vt_base + 1;
    out.push_str("vt 0.50000 0.50000\nvt 0.50000 0.50000\n");
    *vt_base += 2;

    let vt_bot_rim = *vt_base;
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let cu = 0.5 + c * (r0 * uv_density * 0.5).max(0.02);
        let cv = 0.5 + s * (r0 * uv_density * 0.5).max(0.02);
        out.push_str(&format!("vt {:.5} {:.5}\n", cu, cv));
    }
    *vt_base += sides;

    let vt_top_rim = *vt_base;
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let cu = 0.5 + c * (r1 * uv_density * 0.5).max(0.02);
        let cv = 0.5 + s * (r1 * uv_density * 0.5).max(0.02);
        out.push_str(&format!("vt {:.5} {:.5}\n", cu, cv));
    }
    *vt_base += sides;

    // 2. Side quads + non-degenerate radial cap triangles (outward normals verified!)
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
        // Side quad (outward normal)
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{} {}/{}\n",
            b + ni,
            tb + 1,
            b + i,
            tb,
            b + sides + i,
            tb + 3,
            b + sides + ni,
            tb + 2
        ));
        // Bottom cap (outward normal `(0, -1, 0)`)
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{}\n",
            bot_c,
            vt_bot_c,
            b + i,
            vt_bot_rim + i,
            b + ni,
            vt_bot_rim + ni
        ));
        // Top cap (outward normal `(0, +1, 0)`)
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{}\n",
            top_c,
            vt_top_c,
            b + sides + ni,
            vt_top_rim + ni,
            b + sides + i,
            vt_top_rim + i
        ));
    }
}


/// Emits an arbitrarily oriented 3D frustum / bone / tendon / scythe-blade / curved-rib segment
/// from `a` (radius `r_a`) to `b` (radius `r_b`) with 1:1 cylindrical UVs and 2D planar end-caps!
#[allow(clippy::too_many_arguments)]
pub fn push_obj_tube_ab_mtl(
    out: &mut String,
    v_base: &mut usize,
    vt_base: &mut usize,
    a: Vec3,
    b_pt: Vec3,
    r_a: f32,
    r_b: f32,
    sides: usize,
    pbr_layer: u8,
) {
    let sides = sides.max(3);
    let axis = b_pt - a;
    let seg_len = axis.len().max(1e-4);
    let n_ax = axis * (1.0 / seg_len);
    let ref_up = if n_ax.y.abs() < 0.92 {
        Vec3::UP
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u_ax = ref_up.cross(n_ax).normalized_or(Vec3::new(1.0, 0.0, 0.0));
    let v_ax = n_ax.cross(u_ax).normalized_or(Vec3::new(0.0, 0.0, 1.0));

    out.push_str(&format!("usemtl {}\n", PBR_LAYER_NAMES[(pbr_layer & 15) as usize]));
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let p = a + (u_ax * c + v_ax * s) * r_a;
        out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
    }
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        let p = b_pt + (u_ax * c + v_ax * s) * r_b;
        out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
    }
    out.push_str(&format!("v {:.5} {:.5} {:.5}\n", a.x, a.y, a.z));
    out.push_str(&format!("v {:.5} {:.5} {:.5}\n", b_pt.x, b_pt.y, b_pt.z));
    let b = *v_base;
    let v_bot_c = b + 2 * sides;
    let v_top_c = b + 2 * sides + 1;
    *v_base += 2 * sides + 2;

    let r_avg = 0.5 * (r_a + r_b);
    let perim_tile = (std::f32::consts::TAU * r_avg * 0.85).max(0.30);
    let h_tile = (seg_len * 0.85).max(0.18);
    let vt_side = *vt_base;
    for row in 0..=1 {
        let vv = (row as f32) * h_tile;
        for i in 0..=sides {
            let uu = ((i as f32) / (sides as f32)) * perim_tile;
            out.push_str(&format!("vt {:.5} {:.5}\n", uu, vv));
        }
    }
    *vt_base += 2 * (sides + 1);

    let vt_cap = *vt_base;
    out.push_str("vt 0.50000 0.50000\n");
    for i in 0..sides {
        let ang = (i as f32) * std::f32::consts::TAU / (sides as f32);
        let (s, c) = ang.sin_cos();
        out.push_str(&format!("vt {:.5} {:.5}\n", 0.5 + 0.45 * c, 0.5 + 0.45 * s));
    }
    *vt_base += 1 + sides;

    let stride = sides + 1;
    for i in 0..sides {
        let ni = (i + 1) % sides;
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{} {}/{}\n",
            b + i,
            vt_side + i,
            b + sides + i,
            vt_side + stride + i,
            b + sides + ni,
            vt_side + stride + ni,
            b + ni,
            vt_side + i + 1
        ));
        if r_a > 0.015 {
            out.push_str(&format!(
                "f {}/{} {}/{} {}/{}\n",
                v_bot_c,
                vt_cap,
                b + i,
                vt_cap + 1 + i,
                b + ni,
                vt_cap + 1 + ni
            ));
        }
        if r_b > 0.015 {
            out.push_str(&format!(
                "f {}/{} {}/{} {}/{}\n",
                v_top_c,
                vt_cap,
                b + sides + ni,
                vt_cap + 1 + ni,
                b + sides + i,
                vt_cap + 1 + i
            ));
        }
    }
}

/// Emits a yaw-oriented 8-facet polyhedral geodesic crystal / skull / carapace jewel!
#[allow(clippy::too_many_arguments)]
pub fn push_obj_octa_jewel_mtl(
    out: &mut String,
    v_base: &mut usize,
    vt_base: &mut usize,
    center: Vec3,
    half: Vec3,
    yaw: f32,
    pbr_layer: u8,
    uv_tile: f32,
) {
    let (sy, cy) = yaw.sin_cos();
    let rot = |v: Vec3| -> Vec3 {
        center + Vec3::new(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy)
    };
    out.push_str(&format!("usemtl {}\n", PBR_LAYER_NAMES[(pbr_layer & 15) as usize]));
    let pts = [
        rot(Vec3::new(0.0, half.y, 0.0)),   // 0 top
        rot(Vec3::new(half.x, 0.0, 0.0)),   // 1 +X
        rot(Vec3::new(0.0, 0.0, half.z)),   // 2 +Z
        rot(Vec3::new(-half.x, 0.0, 0.0)),  // 3 -X
        rot(Vec3::new(0.0, 0.0, -half.z)),  // 4 -Z
        rot(Vec3::new(0.0, -half.y, 0.0)),  // 5 bot
    ];
    for p in pts {
        out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
    }
    let b = *v_base;
    *v_base += 6;

    let su = ((half.x + half.z) * 0.85 * uv_tile).max(0.22);
    let sv = (half.y * 1.25 * uv_tile).max(0.22);
    out.push_str(&format!(
        "vt {:.5} {:.5}\nvt 0.05000 0.05000\nvt {:.5} 0.05000\n",
        0.5 * su,
        sv,
        su
    ));
    let tb = *vt_base;
    *vt_base += 3;

    let tris = [
        [0, 1, 2],
        [0, 2, 3],
        [0, 3, 4],
        [0, 4, 1],
        [5, 2, 1],
        [5, 3, 2],
        [5, 4, 3],
        [5, 1, 4],
    ];
    for t in tris {
        out.push_str(&format!(
            "f {}/{} {}/{} {}/{}\n",
            b + t[0],
            tb,
            b + t[1],
            tb + 1,
            b + t[2],
            tb + 2
        ));
    }
}

/// Emits a true 3D polygonal torus / Ophanim gimbal ring / containment halo oriented around `axis_n`!
#[allow(clippy::too_many_arguments)]
pub fn push_obj_ring_torus_mtl(
    out: &mut String,
    v_base: &mut usize,
    vt_base: &mut usize,
    center: Vec3,
    axis_n: Vec3,
    major_r: f32,
    tube_r: f32,
    ring_segs: usize,
    tube_sides: usize,
    pbr_layer: u8,
) {
    let rs = ring_segs.max(6);
    let ts = tube_sides.max(4);
    let n_ax = axis_n.normalized_or(Vec3::UP);
    let ref_up = if n_ax.y.abs() < 0.92 {
        Vec3::UP
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u_ax = ref_up.cross(n_ax).normalized_or(Vec3::new(1.0, 0.0, 0.0));
    let v_ax = n_ax.cross(u_ax).normalized_or(Vec3::new(0.0, 0.0, 1.0));

    out.push_str(&format!("usemtl {}\n", PBR_LAYER_NAMES[(pbr_layer & 15) as usize]));
    let b = *v_base;
    let tb = *vt_base;

    let u_scale = (std::f32::consts::TAU * major_r * 0.65).max(1.0);
    let v_scale = (std::f32::consts::TAU * tube_r * 1.35).max(0.35);

    for i in 0..=rs {
        let phi = ((i % rs) as f32) * std::f32::consts::TAU / (rs as f32);
        let (sp, cp) = phi.sin_cos();
        let radial = u_ax * cp + v_ax * sp;
        let ring_c = center + radial * major_r;
        let uu = ((i as f32) / (rs as f32)) * u_scale;
        for j in 0..=ts {
            let th = ((j % ts) as f32) * std::f32::consts::TAU / (ts as f32);
            let (st, ct) = th.sin_cos();
            let p = ring_c + (radial * ct + n_ax * st) * tube_r;
            let vv = ((j as f32) / (ts as f32)) * v_scale;
            out.push_str(&format!("v {:.5} {:.5} {:.5}\n", p.x, p.y, p.z));
            out.push_str(&format!("vt {:.5} {:.5}\n", uu, vv));
        }
    }
    let ring_stride = ts + 1;
    let total_v = (rs + 1) * ring_stride;
    *v_base += total_v;
    *vt_base += total_v;

    for i in 0..rs {
        for j in 0..ts {
            let i0 = i * ring_stride + j;
            let i1 = (i + 1) * ring_stride + j;
            let i2 = (i + 1) * ring_stride + (j + 1);
            let i3 = i * ring_stride + (j + 1);
            out.push_str(&format!(
                "f {}/{} {}/{} {}/{} {}/{}\n",
                b + i0,
                tb + i0,
                b + i1,
                tb + i1,
                b + i2,
                tb + i2,
                b + i3,
                tb + i3
            ));
        }
    }
}

pub fn build_procedural_sentinel_mech_obj() -> ObjMesh {
    // Sector-7 Geodesic Ossuary Guardian Statue: Non-coplanar stepped volumes + watching amber ocular core!
    let mut obj = String::with_capacity(18_000);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.0), 0.0, 0.35, 1.36, 1.18, 8, PBR_ESCHER_LIMESTONE);
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.0), 0.365, 0.465, 1.14, 1.08, 8, PBR_LEY_BASALT);
    // Twin geodesic steel + proud ossuary bone knee guards
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(-0.46, 1.18, 0.0), Vec3::new(0.24, 0.70, 0.28), PBR_TITAN_GEODESIC_STEEL, 0.85);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.46, 1.18, 0.0), Vec3::new(0.24, 0.70, 0.28), PBR_TITAN_GEODESIC_STEEL, 0.85);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(-0.46, 1.25, 0.31), Vec3::new(0.18, 0.16, 0.05), PBR_OSSUARY_BONE, 1.1);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.46, 1.25, 0.31), Vec3::new(0.18, 0.16, 0.05), PBR_OSSUARY_BONE, 1.1);
    // Ossuary rib-pelvis + geodesic chest cage + proud sentient amber ocular reactor
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.0, 2.02, 0.0), Vec3::new(0.68, 0.18, 0.34), PBR_OSSUARY_BONE, 0.95);
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.04), 2.22, 3.24, 0.62, 0.88, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.0, 2.75, 0.84), Vec3::new(0.28, 0.22, 0.09), PBR_SENTIENT_OCULAR, 1.0);
    // Shoulder truss pods & twin rail-cannons (cleanly separated in X and Z!)
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(-1.08, 3.10, -0.05), Vec3::new(0.26, 0.35, 0.42), PBR_TRUSS_GRATING, 0.85);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(1.08, 3.10, -0.05), Vec3::new(0.26, 0.35, 0.42), PBR_TRUSS_GRATING, 0.85);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(-1.14, 2.52, 0.48), Vec3::new(0.14, 0.16, 0.58), PBR_TITAN_GEODESIC_STEEL, 0.85);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(1.14, 2.52, 0.48), Vec3::new(0.14, 0.16, 0.58), PBR_TITAN_GEODESIC_STEEL, 0.85);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(-1.14, 2.52, 1.14), Vec3::new(0.09, 0.09, 0.07), PBR_LEY_BASALT, 1.2);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(1.14, 2.52, 1.14), Vec3::new(0.09, 0.09, 0.07), PBR_LEY_BASALT, 1.2);
    // Polyhedral geodesic head + amber eye visor + dorsal crest
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.05), 3.26, 3.78, 0.38, 0.30, 6, PBR_TITAN_GEODESIC_STEEL);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.0, 3.54, 0.38), Vec3::new(0.24, 0.08, 0.06), PBR_SENTIENT_OCULAR, 1.0);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.0, 3.98, -0.02), Vec3::new(0.06, 0.20, 0.26), PBR_OSSUARY_BONE, 1.1);

    ObjMesh::parse_obj("MECH-STATUE.OBJ", &obj).expect("valid procedural sentinel_mech.obj")
}

pub fn build_procedural_hex_crate_obj() -> ObjMesh {
    // Blacksite-7 Containment Hazard Crate: Non-coplanar stepped bands + crisp 2D hex cap UVs!
    let mut obj = String::with_capacity(6_144);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.0), 0.0, 0.57, 1.46, 1.54, 6, PBR_HAZARD_STEEL);
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.0), 0.585, 0.785, 1.59, 1.59, 6, PBR_LEY_BASALT);
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.0), 0.80, 1.38, 1.54, 1.36, 6, PBR_HAZARD_STEEL);
    ObjMesh::parse_obj("HEX-CRATE.OBJ", &obj).expect("valid procedural hex_cover_crate.obj")
}

pub fn build_procedural_booster_arch_obj() -> ObjMesh {
    // Escher Rune-Carved Monolith Gate with Sentient Ocular Keystone & Non-Coplanar Ley Conduits!
    let mut obj = String::with_capacity(12_288);
    let mut vb = 1usize;
    let mut tb = 1usize;
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (-3.1, 0.0), 0.0, 0.54, 0.94, 0.76, 6, PBR_ESCHER_LIMESTONE);
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (3.1, 0.0), 0.0, 0.54, 0.94, 0.76, 6, PBR_ESCHER_LIMESTONE);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(-3.1, 2.84, 0.0), Vec3::new(0.46, 2.28, 0.56), PBR_ESCHER_LIMESTONE, 0.60);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(3.1, 2.84, 0.0), Vec3::new(0.46, 2.28, 0.56), PBR_ESCHER_LIMESTONE, 0.60);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(-2.56, 2.84, 0.0), Vec3::new(0.07, 2.12, 0.34), PBR_LEY_BASALT, 0.90);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(2.56, 2.84, 0.0), Vec3::new(0.07, 2.12, 0.34), PBR_LEY_BASALT, 0.90);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.0, 5.58, 0.0), Vec3::new(3.68, 0.44, 0.64), PBR_ESCHER_LIMESTONE, 0.55);
    push_obj_box_mtl(&mut obj, &mut vb, &mut tb, Vec3::new(0.0, 5.04, 0.0), Vec3::new(2.50, 0.09, 0.40), PBR_SENTIENT_OCULAR, 0.75);
    push_obj_prism_y_mtl(&mut obj, &mut vb, &mut tb, (0.0, 0.0), 6.04, 6.78, 0.64, 0.10, 6, PBR_LEY_BASALT);
    ObjMesh::parse_obj("ARCH-GATE.OBJ", &obj).expect("valid procedural booster_arch_gate.obj")
}


// =============================================================================
// Milestone v2.8.0 Persistent Zero-Spawn 3-Worker `.OBJ` Vertex Thread Pool
// Eliminates ~440 Win32 `CreateThread`/`CloseHandle` kernel syscalls/sec from
// per-frame `std::thread::scope` in Navier Falls (`REC #035-#036` 37% -> ~9% CPU fix!).
// =============================================================================

static VTX_POOL_SPAWNED_THREADS: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

#[inline]
pub fn vertex_pool_spawn_count() -> usize {
    VTX_POOL_SPAWNED_THREADS.load(std::sync::atomic::Ordering::Relaxed)
}

#[derive(Copy, Clone, Default)]
struct RawVertexWorkerTask {
    templates_ptr: usize,
    templates_len: usize,
    instances_ptr: usize,
    instances_len: usize,
    jobs_ptr: usize,
    jobs_len: usize,
    sv: usize,
    out_ptr: usize,
    out_len: usize,
}

impl RawVertexWorkerTask {
    #[inline]
    unsafe fn execute(self) {
        if self.out_ptr == 0 || self.out_len == 0 || self.jobs_len == 0 {
            return;
        }
        let templates = std::slice::from_raw_parts(self.templates_ptr as *const ObjMesh, self.templates_len);
        let instances = std::slice::from_raw_parts(self.instances_ptr as *const MeshInstance, self.instances_len);
        let jobs = std::slice::from_raw_parts(self.jobs_ptr as *const (usize, usize, usize), self.jobs_len);
        let chunk_out = std::slice::from_raw_parts_mut(self.out_ptr as *mut [f32; 4], self.out_len);
        for &(inst_idx, v_off, _v_cnt) in jobs {
            let inst = &instances[inst_idx];
            let mesh = &templates[inst.mesh_idx];
            let local_v_off = v_off - self.sv;
            let _ = pack_single_instance_tris_slice(mesh, inst, local_v_off, chunk_out);
        }
    }
}

struct VertexPoolState {
    epoch: u64,
    active_bg_workers: usize,
    tasks: [RawVertexWorkerTask; 3],
}

struct PersistentVertexWorkerPool {
    bg_count: usize,
    state: std::sync::Mutex<VertexPoolState>,
    work_cv: std::sync::Condvar,
    pending: std::sync::atomic::AtomicUsize,
    done_lock: std::sync::Mutex<()>,
    done_cv: std::sync::Condvar,
}

struct WorkerDoneDropGuard<'a> {
    pool: &'a PersistentVertexWorkerPool,
}

impl<'a> Drop for WorkerDoneDropGuard<'a> {
    fn drop(&mut self) {
        if self.pool.pending.fetch_sub(1, std::sync::atomic::Ordering::AcqRel) == 1 {
            let _g = self.pool.done_lock.lock().unwrap_or_else(|e| e.into_inner());
            self.pool.done_cv.notify_all();
        }
    }
}

fn shared_persistent_vertex_pool() -> &'static PersistentVertexWorkerPool {
    static INIT: std::sync::Once = std::sync::Once::new();
    static POOL_PTR: std::sync::atomic::AtomicPtr<PersistentVertexWorkerPool> =
        std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

    INIT.call_once(|| {
        let total_w = detected_worker_threads().clamp(1, 4);
        let bg_count = total_w.saturating_sub(1).min(3);
        let boxed = Box::new(PersistentVertexWorkerPool {
            bg_count,
            state: std::sync::Mutex::new(VertexPoolState {
                epoch: 0,
                active_bg_workers: 0,
                tasks: [RawVertexWorkerTask::default(); 3],
            }),
            work_cv: std::sync::Condvar::new(),
            pending: std::sync::atomic::AtomicUsize::new(0),
            done_lock: std::sync::Mutex::new(()),
            done_cv: std::sync::Condvar::new(),
        });
        let raw_ptr = Box::into_raw(boxed);
        POOL_PTR.store(raw_ptr, std::sync::atomic::Ordering::Release);
        let pool_ref: &'static PersistentVertexWorkerPool = unsafe { &*raw_ptr };
        for wid in 0..bg_count {
            VTX_POOL_SPAWNED_THREADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let _ = std::thread::Builder::new()
                .name(format!("turyn-vtx-w{}", wid + 1))
                .spawn(move || {
                    let mut seen_epoch = 0u64;
                    loop {
                        let maybe_task = {
                            let mut st = pool_ref.state.lock().unwrap_or_else(|e| e.into_inner());
                            while st.epoch == seen_epoch {
                                st = pool_ref.work_cv.wait(st).unwrap_or_else(|e| e.into_inner());
                            }
                            seen_epoch = st.epoch;
                            if wid < st.active_bg_workers {
                                Some(st.tasks[wid])
                            } else {
                                None
                            }
                        };
                        if let Some(task) = maybe_task {
                            let _done_guard = WorkerDoneDropGuard { pool: pool_ref };
                            unsafe {
                                task.execute();
                            }
                        }
                    }
                });
        }
    });
    let ptr = POOL_PTR.load(std::sync::atomic::Ordering::Acquire);
    assert!(!ptr.is_null());
    unsafe { &*ptr }
}

fn dispatch_persistent_vertex_pool(
    templates: &[ObjMesh],
    dynamic_instances: &[MeshInstance],
    jobs: &[(usize, usize, usize)],
    ranges: &[(usize, usize, usize, usize)],
    texels: &mut [[f32; 4]],
) -> usize {
    if ranges.is_empty() {
        return 1;
    }
    let pool = shared_persistent_vertex_pool();
    let total_chunks = ranges.len().min(pool.bg_count + 1);
    if total_chunks <= 1 || pool.bg_count == 0 {
        for &(rj0, rj1, sv, ev) in ranges {
            let ts = sv * TEXELS_PER_GPU_VERT;
            let te = ev * TEXELS_PER_GPU_VERT;
            let chunk_out = &mut texels[ts..te];
            for &(inst_idx, v_off, _v_cnt) in &jobs[rj0..rj1] {
                let inst = &dynamic_instances[inst_idx];
                let mesh = &templates[inst.mesh_idx];
                let _ = pack_single_instance_tris_slice(mesh, inst, v_off - sv, chunk_out);
            }
        }
        return 1;
    }

    let bg_used = total_chunks - 1;
    let tex_base_ptr = texels.as_mut_ptr();
    let tex_total_len = texels.len();
    pool.pending.store(bg_used, std::sync::atomic::Ordering::Release);
    {
        let mut st = pool.state.lock().unwrap_or_else(|e| e.into_inner());
        st.active_bg_workers = bg_used;
        for b in 0..bg_used {
            let (rj0, rj1, sv, ev) = ranges[b + 1];
            let ts = sv * TEXELS_PER_GPU_VERT;
            let te = ev * TEXELS_PER_GPU_VERT;
            assert!(ts <= te && te <= tex_total_len);
            let sub_jobs = &jobs[rj0..rj1];
            st.tasks[b] = RawVertexWorkerTask {
                templates_ptr: templates.as_ptr() as usize,
                templates_len: templates.len(),
                instances_ptr: dynamic_instances.as_ptr() as usize,
                instances_len: dynamic_instances.len(),
                jobs_ptr: sub_jobs.as_ptr() as usize,
                jobs_len: sub_jobs.len(),
                sv,
                out_ptr: unsafe { tex_base_ptr.add(ts) } as usize,
                out_len: te - ts,
            };
        }
        st.epoch = st.epoch.wrapping_add(1);
        if bg_used == 1 {
            pool.work_cv.notify_one();
        } else {
            pool.work_cv.notify_all();
        }
    }

    // Main render thread executes chunk 0 directly in parallel with background workers `1..=bg_used`!
    {
        let (rj0, rj1, sv, ev) = ranges[0];
        let ts = sv * TEXELS_PER_GPU_VERT;
        let te = ev * TEXELS_PER_GPU_VERT;
        assert!(ts <= te && te <= tex_total_len);
        let main_task = RawVertexWorkerTask {
            templates_ptr: templates.as_ptr() as usize,
            templates_len: templates.len(),
            instances_ptr: dynamic_instances.as_ptr() as usize,
            instances_len: dynamic_instances.len(),
            jobs_ptr: jobs[rj0..rj1].as_ptr() as usize,
            jobs_len: rj1 - rj0,
            sv,
            out_ptr: unsafe { tex_base_ptr.add(ts) } as usize,
            out_len: te - ts,
        };
        unsafe {
            main_task.execute();
        }
    }
    // If ranges had any remainder beyond `total_chunks` (never happens when `n_workers <= 4`, defensive guard):
    for &(rj0, rj1, sv, ev) in ranges.iter().skip(total_chunks) {
        let ts = sv * TEXELS_PER_GPU_VERT;
        let te = ev * TEXELS_PER_GPU_VERT;
        let rem_task = RawVertexWorkerTask {
            templates_ptr: templates.as_ptr() as usize,
            templates_len: templates.len(),
            instances_ptr: dynamic_instances.as_ptr() as usize,
            instances_len: dynamic_instances.len(),
            jobs_ptr: jobs[rj0..rj1].as_ptr() as usize,
            jobs_len: rj1 - rj0,
            sv,
            out_ptr: unsafe { tex_base_ptr.add(ts) } as usize,
            out_len: te - ts,
        };
        unsafe {
            rem_task.execute();
        }
    }

    for _ in 0..64 {
        if pool.pending.load(std::sync::atomic::Ordering::Acquire) == 0 {
            return total_chunks;
        }
        std::hint::spin_loop();
    }
    let mut dg = pool.done_lock.lock().unwrap_or_else(|e| e.into_inner());
    while pool.pending.load(std::sync::atomic::Ordering::Acquire) != 0 {
        dg = pool.done_cv.wait(dg).unwrap_or_else(|e| e.into_inner());
    }
    total_chunks
}
