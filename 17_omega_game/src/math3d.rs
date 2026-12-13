// =============================================================================
// math3d.rs - Zero-Crate 3D Vector, Matrix, Ray & Fast Rational Math Primitives
// =============================================================================

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub const UP: Self = Self { x: 0.0, y: 1.0, z: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub const fn splat(v: f32) -> Self {
        Self { x: v, y: v, z: v }
    }

    #[inline]
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    #[inline]
    pub fn from_array(a: [f32; 3]) -> Self {
        Self { x: a[0], y: a[1], z: a[2] }
    }

    #[inline]
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    #[inline]
    pub fn cross(self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    #[inline]
    pub fn len_sq(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn len(self) -> f32 {
        self.len_sq().sqrt()
    }

    #[inline]
    pub fn horiz_len(self) -> f32 {
        self.x.hypot(self.z)
    }

    #[inline]
    pub fn normalized_or(self, fallback: Self) -> Self {
        let l2 = self.len_sq();
        if l2 > 1e-10 {
            let inv = 1.0 / l2.sqrt();
            Self::new(self.x * inv, self.y * inv, self.z * inv)
        } else {
            fallback
        }
    }

    #[inline]
    pub fn normalized(self) -> Self {
        self.normalized_or(Self::new(0.0, 0.0, 1.0))
    }

    #[inline]
    pub fn lerp(self, rhs: Self, t: f32) -> Self {
        self + (rhs - self) * t
    }

    #[inline]
    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs(), self.z.abs())
    }

    #[inline]
    pub fn max_elem(self, v: f32) -> Self {
        Self::new(self.x.max(v), self.y.max(v), self.z.max(v))
    }

    #[inline]
    pub fn min_with(self, rhs: Self) -> Self {
        Self::new(self.x.min(rhs.x), self.y.min(rhs.y), self.z.min(rhs.z))
    }

    #[inline]
    pub fn max_with(self, rhs: Self) -> Self {
        Self::new(self.x.max(rhs.x), self.y.max(rhs.y), self.z.max(rhs.z))
    }
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y, self.z + r.z)
    }
}

impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, r: Self) {
        self.x += r.x;
        self.y += r.y;
        self.z += r.z;
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y, self.z - r.z)
    }
}

impl SubAssign for Vec3 {
    #[inline]
    fn sub_assign(&mut self, r: Self) {
        self.x -= r.x;
        self.y -= r.y;
        self.z -= r.z;
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Ray3 {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray3 {
    #[inline]
    pub fn new(origin: Vec3, dir: Vec3) -> Self {
        Self {
            origin,
            dir: dir.normalized(),
        }
    }

    #[inline]
    pub fn at(&self, t: f32) -> Vec3 {
        self.origin + self.dir * t
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Aabb3 {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb3 {
    #[inline]
    pub const fn new(min: Vec3, max: Vec3) -> Self {
        Self { min, max }
    }

    #[inline]
    pub fn intersect_ray(&self, ray: &Ray3, max_t: f32) -> Option<f32> {
        let mut tmin = 0.0f32;
        let mut tmax = max_t;
        let o = [ray.origin.x, ray.origin.y, ray.origin.z];
        let d = [ray.dir.x, ray.dir.y, ray.dir.z];
        let bmin = [self.min.x, self.min.y, self.min.z];
        let bmax = [self.max.x, self.max.y, self.max.z];
        for i in 0..3 {
            if d[i].abs() < 1e-7 {
                if o[i] < bmin[i] || o[i] > bmax[i] {
                    return None;
                }
            } else {
                let inv = 1.0 / d[i];
                let mut t1 = (bmin[i] - o[i]) * inv;
                let mut t2 = (bmax[i] - o[i]) * inv;
                if t1 > t2 {
                    std::mem::swap(&mut t1, &mut t2);
                }
                tmin = tmin.max(t1);
                tmax = tmax.min(t2);
                if tmin > tmax {
                    return None;
                }
            }
        }
        Some(tmin)
    }
}

/// Column-major 4x4 matrix ready for Phase-2 D3D11 left-handed `[0, 1]` `.OBJ` rasterization.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Mat4 {
    pub cols: [[f32; 4]; 4],
}

impl Mat4 {
    pub fn identity() -> Self {
        Self {
            cols: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
        }
    }

    pub fn perspective_lh_zo(fov_y_rad: f32, aspect: f32, z_near: f32, z_far: f32) -> Self {
        let h = 1.0 / (0.5 * fov_y_rad).tan().max(1e-4);
        let w = h / aspect.max(0.1);
        let r = z_far / (z_far - z_near).max(1e-4);
        Self {
            cols: [
                [w, 0.0, 0.0, 0.0],
                [0.0, h, 0.0, 0.0],
                [0.0, 0.0, r, 1.0],
                [0.0, 0.0, -r * z_near, 0.0],
            ],
        }
    }

    pub fn look_to_lh(eye: Vec3, dir: Vec3, up_hint: Vec3) -> Self {
        let z = dir.normalized();
        let x = up_hint.cross(z).normalized_or(Vec3::new(1.0, 0.0, 0.0));
        let y = z.cross(x);
        Self {
            cols: [
                [x.x, y.x, z.x, 0.0],
                [x.y, y.y, z.y, 0.0],
                [x.z, y.z, z.z, 0.0],
                [-x.dot(eye), -y.dot(eye), -z.dot(eye), 1.0],
            ],
        }
    }
}

/// Forward, Right, Up basis from FPS `(yaw_rad, pitch_rad)` where `yaw=0` looks along `+Z`.
#[inline]
pub fn camera_basis_from_yaw_pitch(yaw: f32, pitch: f32) -> (Vec3, Vec3, Vec3) {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let fwd = Vec3::new(sy * cp, sp, cy * cp).normalized();
    let right = Vec3::new(cy, 0.0, -sy).normalized();
    let up = fwd.cross(right).normalized();
    (fwd, right, up)
}

#[inline]
pub fn fast_exp_neg(x: f32) -> f32 {
    let c = x.max(0.0);
    let d = 1.0 + c * 0.25 + c * c * 0.03125;
    let d2 = d * d;
    1.0 / (d2 * d2)
}

#[inline]
pub fn sd_box3(p: Vec3, b: Vec3) -> f32 {
    let q = p.abs() - b;
    q.max_elem(0.0).len() + q.x.max(q.y.max(q.z)).min(0.0)
}

#[inline]
pub fn sd_torus_xz(p: Vec3, r_major: f32, r_minor: f32) -> f32 {
    (p.x.hypot(p.z) - r_major).hypot(p.y) - r_minor
}

#[inline]
pub fn sd_capsule(p: Vec3, a: Vec3, b: Vec3, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = (pa.dot(ba) / ba.len_sq().max(1e-8)).clamp(0.0, 1.0);
    (pa - ba * h).len() - r
}

#[inline]
pub fn smin_poly(a: f32, b: f32, k: f32) -> f32 {
    let kk = k.max(1e-4);
    let h = (0.5 + 0.5 * (b - a) / kk).clamp(0.0, 1.0);
    b * (1.0 - h) + a * h - kk * h * (1.0 - h)
}

/// Smooth CSG subtraction `max(d_world, -d_brush)` with smooth lipchamfer `k`.
#[inline]
pub fn smax_sub(d_world: f32, d_brush: f32, k: f32) -> f32 {
    let kk = k.max(1e-4);
    let h = (0.5 - 0.5 * (d_world + d_brush) / kk).clamp(0.0, 1.0);
    d_world * (1.0 - h) + (-d_brush) * h + kk * h * (1.0 - h)
}

/// Division-safe Rodrigues minimal-arc parallel transport rotating `v` by the shortest
/// rotation taking unit vector `from_unit` onto unit vector `to_unit`.
#[inline]
pub fn minimal_arc_rotate(v: Vec3, from_unit: Vec3, to_unit: Vec3) -> Vec3 {
    let f = from_unit.normalized_or(Vec3::UP);
    let t = to_unit.normalized_or(Vec3::UP);
    let d = f.dot(t);
    if d > 0.99995 {
        return v;
    }
    if d < -0.99995 {
        // 180-degree inversion around an arbitrary deterministic axis orthogonal to `f`
        let helper = if f.x.abs() < 0.8 {
            Vec3::new(1.0, 0.0, 0.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        let axis = helper.cross(f).normalized();
        return axis * (2.0 * axis.dot(v)) - v;
    }
    let c = f.cross(t);
    v * d + c.cross(v) + c * (c.dot(v) / (1.0 + d))
}

/// Orthonormal FPS `(cam_fwd, cam_right, cam_up, flat_fwd, flat_right)` basis inside an
/// arbitrary M.C. Escher gravity frame `(grav_up, grav_north)`.
/// When `grav_up == (0, 1, 0)` and `grav_north == (0, 0, 1)`, this is bit-identical to
/// `camera_basis_from_yaw_pitch(yaw, pitch)`!
#[inline]
pub fn camera_basis_from_gravity_frame(
    yaw: f32,
    pitch: f32,
    grav_up: Vec3,
    grav_north: Vec3,
) -> (Vec3, Vec3, Vec3, Vec3, Vec3) {
    let u = grav_up.normalized_or(Vec3::UP);
    let fallback_n = if u.z.abs() < 0.9 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let n = (grav_north - u * grav_north.dot(u)).normalized_or(
        (fallback_n - u * fallback_n.dot(u)).normalized_or(Vec3::new(1.0, 0.0, 0.0)),
    );
    let e = u.cross(n).normalized_or(Vec3::new(1.0, 0.0, 0.0));
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let flat_fwd = (n * cy + e * sy).normalized();
    let flat_right = (e * cy - n * sy).normalized();
    let cam_fwd = (flat_fwd * cp + u * sp).normalized();
    let cam_right = flat_right;
    let cam_up = cam_fwd.cross(cam_right).normalized_or(u);
    (cam_fwd, cam_right, cam_up, flat_fwd, flat_right)
}
