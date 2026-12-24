#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Rosetta Logic Lab L2 (Mainline Track T496 / CHAIN 510)
//! Pure `#![no_std]` zero-float differential twin for `RosettaLab02_Sl2MonoidParallelScan.lean`:
//! - Non-commutative `Sl2BraidHash<const M: u16>` in `SL_2(Z_M)` across `M in {8, 9, 251}` (`rll09..rll15`)
//! - 4-way & 8-way parallel prefix tree-scan == sequential left-fold (`rll11`, `rll12`)
//! - Unimodular `det == 1` & division-free `inv_sl2` `O(1)` Reidemeister-II suffix rollback (`rll13..rll15`)
//! - Anagram collision immunity (`LISTEN != SILENT` while Abelian byte sum collides at `463`) (`rll16`)

pub const SL2_PRIME_M251: u16 = 251;
pub const R18_STREAM_LEN: usize = 4_096;

#[inline(never)]
pub fn opaque_id<T>(v: T) -> T { v }

#[inline(always)]
pub const fn fnv1a64_update(mut h: u64, bytes: &[u8]) -> u64 {
    let mut i = 0usize;
    while i < bytes.len() {
        h ^= bytes[i] as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01B3);
        i += 1;
    }
    h
}

#[inline(always)]
pub const fn mod251_barrett(x: u32) -> u16 {
    let q = (((x as u64) * 2_190_262_206u64) >> 39) as u32;
    let r = x - q * 251;
    (if r >= 251 { r - 251 } else { r }) as u16
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sl2BraidHash<const M: u16>(pub [[u16; 2]; 2]);

impl<const M: u16> Sl2BraidHash<M> {
    pub const IDENTITY: Self = Self([[1, 0], [0, 1]]);

    #[inline]
    pub const fn from_symbol(v: u16) -> Self {
        let r = v % M;
        Self([[1 % M, r], [1 % M, (r + 1) % M]])
    }

    #[inline]
    pub const fn mul_exact_mod(self, rhs: Self) -> Self {
        let (a, b) = (self.0, rhs.0);
        let m = M as u32;
        Self([
            [
                ((a[0][0] as u32 * b[0][0] as u32 + a[0][1] as u32 * b[1][0] as u32) % m) as u16,
                ((a[0][0] as u32 * b[0][1] as u32 + a[0][1] as u32 * b[1][1] as u32) % m) as u16,
            ],
            [
                ((a[1][0] as u32 * b[0][0] as u32 + a[1][1] as u32 * b[1][0] as u32) % m) as u16,
                ((a[1][0] as u32 * b[0][1] as u32 + a[1][1] as u32 * b[1][1] as u32) % m) as u16,
            ],
        ])
    }

    #[inline]
    pub const fn inv_sl2(self) -> Self {
        let m = self.0;
        Self([
            [m[1][1] % M, (M - (m[0][1] % M)) % M],
            [(M - (m[1][0] % M)) % M, m[0][0] % M],
        ])
    }

    #[inline]
    pub const fn det(self) -> u16 {
        let m = self.0;
        let md = M as u32;
        let pos = (m[0][0] as u32 * m[1][1] as u32) % md;
        let neg = (m[0][1] as u32 * m[1][0] as u32) % md;
        ((pos + md - neg) % md) as u16
    }

    #[inline]
    pub const fn pack_u32(self) -> u32 {
        (self.0[0][0] as u32)
            | ((self.0[0][1] as u32) << 8)
            | ((self.0[1][0] as u32) << 16)
            | ((self.0[1][1] as u32) << 24)
    }
}

#[inline(always)]
pub const fn sl2_mul_barrett251(lhs: Sl2BraidHash<251>, rhs: Sl2BraidHash<251>) -> Sl2BraidHash<251> {
    let (a, b) = (lhs.0, rhs.0);
    Sl2BraidHash::<251>([
        [
            mod251_barrett(a[0][0] as u32 * b[0][0] as u32 + a[0][1] as u32 * b[1][0] as u32),
            mod251_barrett(a[0][0] as u32 * b[0][1] as u32 + a[0][1] as u32 * b[1][1] as u32),
        ],
        [
            mod251_barrett(a[1][0] as u32 * b[0][0] as u32 + a[1][1] as u32 * b[1][0] as u32),
            mod251_barrett(a[1][0] as u32 * b[0][1] as u32 + a[1][1] as u32 * b[1][1] as u32),
        ],
    ])
}

#[inline(always)]
pub const fn sl2_step_shear251(lhs: Sl2BraidHash<251>, r: u16) -> Sl2BraidHash<251> {
    let a = lhs.0;
    let s0 = a[0][0] + a[0][1];
    let n00 = if s0 >= 251 { s0 - 251 } else { s0 };
    let s1 = a[1][0] + a[1][1];
    let n10 = if s1 >= 251 { s1 - 251 } else { s1 };
    let n01 = mod251_barrett((n00 as u32) * (r as u32) + (a[0][1] as u32));
    let n11 = mod251_barrett((n10 as u32) * (r as u32) + (a[1][1] as u32));
    Sl2BraidHash::<251>([[n00, n01], [n10, n11]])
}

pub fn build_mod251_byte_lut() -> [u16; 256] {
    let mut lut = [0u16; 256];
    let mut i = 0usize;
    while i < 256 {
        lut[i] = (i as u16) % SL2_PRIME_M251;
        i += 1;
    }
    lut
}

pub fn build_canonical_r18_stream() -> [u8; R18_STREAM_LEN] {
    let mut stream = [0u8; R18_STREAM_LEN];
    let mut seed: u64 = 0x5109_0495_9009_0251;
    let mut i = 0usize;
    while i < R18_STREAM_LEN {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let b = (seed & 0x7F) as u8;
        stream[i] = if b == 0 { 1 } else { b };
        i += 1;
    }
    stream
}

pub fn sl2_sequential_fold_251(bytes: &[u8]) -> Sl2BraidHash<251> {
    let mut acc = Sl2BraidHash::<251>::IDENTITY;
    for &b in bytes {
        acc = acc.mul_exact_mod(Sl2BraidHash::<251>::from_symbol((b as u16) % SL2_PRIME_M251));
    }
    acc
}

pub fn sl2_tree_reduce_4way_251(bytes: &[u8], mod251_byte_lut: &[u16; 256]) -> Sl2BraidHash<251> {
    let n = bytes.len();
    if n < 16 {
        let mut acc = Sl2BraidHash::<251>::IDENTITY;
        for &b in bytes {
            acc = sl2_step_shear251(acc, mod251_byte_lut[b as usize]);
        }
        return acc;
    }
    let q = n / 4;
    let mut c0 = Sl2BraidHash::<251>::IDENTITY;
    let mut c1 = Sl2BraidHash::<251>::IDENTITY;
    let mut c2 = Sl2BraidHash::<251>::IDENTITY;
    let mut c3 = Sl2BraidHash::<251>::IDENTITY;
    for i in 0..q {
        c0 = sl2_step_shear251(c0, mod251_byte_lut[bytes[i] as usize]);
        c1 = sl2_step_shear251(c1, mod251_byte_lut[bytes[q + i] as usize]);
        c2 = sl2_step_shear251(c2, mod251_byte_lut[bytes[2 * q + i] as usize]);
        c3 = sl2_step_shear251(c3, mod251_byte_lut[bytes[3 * q + i] as usize]);
    }
    for i in (4 * q)..n {
        c3 = sl2_step_shear251(c3, mod251_byte_lut[bytes[i] as usize]);
    }
    let left = sl2_mul_barrett251(c0, c1);
    let right = sl2_mul_barrett251(c2, c3);
    sl2_mul_barrett251(left, right)
}

pub fn sl2_tree_reduce_8way_generic<const M: u16>(bytes: &[u8]) -> Sl2BraidHash<M> {
    let n = bytes.len();
    let chunk = n / 8;
    let mut c = [Sl2BraidHash::<M>::IDENTITY; 8];
    for k in 0..8usize {
        let start = k * chunk;
        let end = if k == 7 { n } else { (k + 1) * chunk };
        let mut acc = Sl2BraidHash::<M>::IDENTITY;
        for &b in &bytes[start..end] {
            acc = acc.mul_exact_mod(Sl2BraidHash::<M>::from_symbol(b as u16));
        }
        c[k] = acc;
    }
    let l0 = c[0].mul_exact_mod(c[1]);
    let l1 = c[2].mul_exact_mod(c[3]);
    let r0 = c[4].mul_exact_mod(c[5]);
    let r1 = c[6].mul_exact_mod(c[7]);
    (l0.mul_exact_mod(l1)).mul_exact_mod(r0.mul_exact_mod(r1))
}

#[derive(Clone, Copy, Debug)]
pub struct Lab02AuditReport {
    pub stream_4096_pack32: u32,
    pub listen_pack32: u32,
    pub silent_pack32: u32,
    pub unwound_pack32: u32,
    pub tree4_eq_seq_251: bool,
    pub tree8_eq_seq_m8_m9_m251: bool,
    pub unimodular_all_det_one: bool,
    pub anagram_separated: bool,
    pub rollback_32_trials_exact: usize,
    pub lab02_core_fnv64: u64,
}

pub fn run_lab02_full_audit() -> Lab02AuditReport {
    let lut = build_mod251_byte_lut();
    let stream = build_canonical_r18_stream();

    let h_tree = sl2_tree_reduce_4way_251(&stream, &lut);
    let h_seq = sl2_sequential_fold_251(&stream);
    let tree4_ok = (h_tree == h_seq) && (h_tree.det() == 1);

    // Verify 8-way parallel scan == sequential fold across M in {8, 9, 251}
    let mut seq8 = Sl2BraidHash::<8>::IDENTITY;
    let mut seq9 = Sl2BraidHash::<9>::IDENTITY;
    for &b in stream.iter() {
        seq8 = seq8.mul_exact_mod(Sl2BraidHash::<8>::from_symbol(b as u16));
        seq9 = seq9.mul_exact_mod(Sl2BraidHash::<9>::from_symbol(b as u16));
    }
    let tree8_m8 = sl2_tree_reduce_8way_generic::<8>(&stream);
    let tree8_m9 = sl2_tree_reduce_8way_generic::<9>(&stream);
    let tree8_m251 = sl2_tree_reduce_8way_generic::<251>(&stream);
    let tree8_ok = (tree8_m8 == seq8)
        && (tree8_m9 == seq9)
        && (tree8_m251 == h_seq)
        && (tree8_m8.det() == 1)
        && (tree8_m9.det() == 1);

    let h_listen = sl2_sequential_fold_251(b"LISTEN");
    let h_silent = sl2_sequential_fold_251(b"SILENT");
    let mut sum_l = 0u32;
    let mut sum_s = 0u32;
    for &b in b"LISTEN" {
        sum_l += b as u32;
    }
    for &b in b"SILENT" {
        sum_s += b as u32;
    }
    let anagram_ok = (h_listen != h_silent) && (sum_l == sum_s) && (sum_l == 463);

    // Canonical M=4 unwind component for V10
    let h_drft4 = sl2_sequential_fold_251(&stream[R18_STREAM_LEN - 4..]);
    let h_unw4 = sl2_mul_barrett251(h_tree, h_drft4.inv_sl2());
    let h_pref4 = sl2_tree_reduce_4way_251(&stream[..R18_STREAM_LEN - 4], &lut);
    let mut rollbacks_ok = 0usize;
    if h_unw4 == h_pref4 && h_unw4.det() == 1 {
        rollbacks_ok += 1;
    }
    for k in 1..32usize {
        let cut = R18_STREAM_LEN - 4 - k;
        let hp = sl2_tree_reduce_4way_251(&stream[..cut], &lut);
        let hd = sl2_sequential_fold_251(&stream[cut..]);
        let hu = sl2_mul_barrett251(h_tree, hd.inv_sl2());
        if hu == hp && hu.det() == 1 {
            rollbacks_ok += 1;
        }
    }

    let mut fnv: u64 = 0xCBF2_9CE4_8422_2325;
    fnv = fnv1a64_update(fnv, &h_tree.pack_u32().to_le_bytes());
    fnv = fnv1a64_update(fnv, &h_listen.pack_u32().to_le_bytes());
    fnv = fnv1a64_update(fnv, &h_silent.pack_u32().to_le_bytes());
    fnv = fnv1a64_update(fnv, &h_unw4.pack_u32().to_le_bytes());

    Lab02AuditReport {
        stream_4096_pack32: h_tree.pack_u32(),
        listen_pack32: h_listen.pack_u32(),
        silent_pack32: h_silent.pack_u32(),
        unwound_pack32: h_unw4.pack_u32(),
        tree4_eq_seq_251: tree4_ok,
        tree8_eq_seq_m8_m9_m251: tree8_ok,
        unimodular_all_det_one: h_tree.det() == 1 && h_listen.det() == 1 && h_silent.det() == 1,
        anagram_separated: anagram_ok,
        rollback_32_trials_exact: rollbacks_ok,
        lab02_core_fnv64: fnv,
    }
}

// --- 3 A1-B-A2 Benchmark Kernels for Lab L2 (T496) ---
pub fn bench_r1_sl2_div_seq_control(stream: &[u8; R18_STREAM_LEN]) -> u32 {
    sl2_sequential_fold_251(stream).pack_u32()
}

pub fn bench_r1_sl2_barrett_tree4_fastpath(stream: &[u8; R18_STREAM_LEN], lut: &[u16; 256]) -> u32 {
    sl2_tree_reduce_4way_251(stream, lut).pack_u32()
}

pub fn bench_r2_prefix_rescan_32_control(stream: &[u8; R18_STREAM_LEN]) -> u32 {
    let mut x: u32 = 0;
    for t in 0..32usize {
        let cut = R18_STREAM_LEN - 4 - (t % 12);
        x ^= sl2_sequential_fold_251(&stream[..cut]).pack_u32();
    }
    x
}

pub fn bench_r2_o1_inv_sl2_rollback_32_fastpath(
    full_hash: Sl2BraidHash<251>,
    stream: &[u8; R18_STREAM_LEN],
    lut: &[u16; 256],
) -> u32 {
    let mut x: u32 = 0;
    for t in 0..32usize {
        let cut = R18_STREAM_LEN - 4 - (t % 12);
        let mut tail = Sl2BraidHash::<251>::IDENTITY;
        for &b in &stream[cut..] {
            tail = sl2_step_shear251(tail, lut[b as usize]);
        }
        let unw = sl2_mul_barrett251(full_hash, tail.inv_sl2());
        x ^= unw.pack_u32();
    }
    x
}

pub fn bench_r3_sl2_mod8_div_control(stream: &[u8; R18_STREAM_LEN]) -> u32 {
    let mut acc = Sl2BraidHash::<8>::IDENTITY;
    for &b in stream.iter() {
        let sym = Sl2BraidHash::<8>::from_symbol(opaque_id(b as u16));
        acc = acc.mul_exact_mod(sym);
    }
    acc.pack_u32()
}

#[inline(always)]
fn sl2_step_mask7(lhs: Sl2BraidHash<8>, r7: u16) -> Sl2BraidHash<8> {
    let a = lhs.0;
    let n00 = (a[0][0] + a[0][1]) & 7;
    let n10 = (a[1][0] + a[1][1]) & 7;
    let n01 = (n00 * r7 + a[0][1]) & 7;
    let n11 = (n10 * r7 + a[1][1]) & 7;
    Sl2BraidHash::<8>([[n00, n01], [n10, n11]])
}

pub fn bench_r3_sl2_mod8_mask_tree4_fastpath(stream: &[u8; R18_STREAM_LEN]) -> u32 {
    let q = R18_STREAM_LEN / 4;
    let mut c0 = Sl2BraidHash::<8>::IDENTITY;
    let mut c1 = Sl2BraidHash::<8>::IDENTITY;
    let mut c2 = Sl2BraidHash::<8>::IDENTITY;
    let mut c3 = Sl2BraidHash::<8>::IDENTITY;
    for i in 0..q {
        c0 = sl2_step_mask7(c0, (stream[i] & 7) as u16);
        c1 = sl2_step_mask7(c1, (stream[q + i] & 7) as u16);
        c2 = sl2_step_mask7(c2, (stream[2 * q + i] & 7) as u16);
        c3 = sl2_step_mask7(c3, (stream[3 * q + i] & 7) as u16);
    }
    c0.mul_exact_mod(c1).mul_exact_mod(c2.mul_exact_mod(c3)).pack_u32()
}
