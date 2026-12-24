#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Rosetta Logic Lab L1 (Mainline Track T495 / CHAIN 509)
//! Pure `#![no_std]` zero-float differential twin for `RosettaLab01_RingsIdealsCrt9009.lean`:
//! - Base-2^16 (`mod 65535`) RFC-1071 SWAR digital-root homomorphism (`rll07`)
//! - `Z_9` (`6` OoO units `0xfc` + `2` `3Z_9` prime-ideal lanes `0x03`) & `Z_15` (`8` units) (`rll05`, `rll06`)
//! - `RnsWord9009` (`[7, 9, 11, 13]`, `M = 9,009`) orthogonal CRT idempotents `[7722, 5005, 7371, 6930]` (`rll01..rll04`)
//! - `LoShuGrid3x3` toroidal 8-line magic-square (`H^1 = 0`) single & non-collinear dual erasure healer (`rll08`)

pub const RNS9009_MODULUS: u16 = 9_009;
pub const LOSHU_ERASURE_TRIALS: usize = 16_384;
pub const GOLDEN_V9_LAB01_FNV64: u64 = 0x7AED_0394_C195_9046;

pub const CRT_MODULI_9009: [u16; 4] = [7, 9, 11, 13];
pub const CRT_IDEMPOTENTS_9009: [u32; 4] = [7_722, 5_005, 7_371, 6_930];

pub const LO_SHU_BASE_3X3: [[i32; 3]; 3] = [
    [4, 9, 2],
    [3, 5, 7],
    [8, 1, 6],
];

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

#[inline]
pub fn fold_mod65535_swar(words: &[u16]) -> u16 {
    let mut acc: u64 = 0;
    let mut i: usize = 0;
    while i + 4 <= words.len() {
        acc += (words[i] as u64)
            + (words[i + 1] as u64)
            + (words[i + 2] as u64)
            + (words[i + 3] as u64);
        i += 4;
    }
    while i < words.len() {
        acc += words[i] as u64;
        i += 1;
    }
    acc = (acc & 0xFFFF) + ((acc >> 16) & 0xFFFF) + ((acc >> 32) & 0xFFFF) + (acc >> 48);
    acc = (acc & 0xFFFF) + (acc >> 16);
    acc = (acc & 0xFFFF) + (acc >> 16);
    (acc as u16) % 65_535
}

#[inline]
pub fn fold_mod65535_naive_div_control(words: &[u16]) -> u16 {
    let mut rem: u64 = 0;
    for &w in words {
        rem = (rem + (w as u64)) % 65_535;
    }
    rem as u16
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RingLane {
    UnitWorker(u8),
    PrimeIdeal3(u8),
    PrimeIdeal5(u8),
    ZeroSink,
}

#[inline]
pub const fn classify_z9_lane(x: u8) -> RingLane {
    let r = x % 9;
    if r == 0 {
        RingLane::ZeroSink
    } else if (r % 3) == 0 {
        RingLane::PrimeIdeal3(r)
    } else {
        RingLane::UnitWorker(r)
    }
}

#[inline]
pub const fn classify_z15_lane(x: u8) -> RingLane {
    let r = x % 15;
    if r == 0 {
        RingLane::ZeroSink
    } else if (r % 3) == 0 {
        RingLane::PrimeIdeal3(r)
    } else if (r % 5) == 0 {
        RingLane::PrimeIdeal5(r)
    } else {
        RingLane::UnitWorker(r)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RnsWord9009(pub [u8; 4]);

impl RnsWord9009 {
    #[inline]
    pub const fn encode(x: u16) -> Self {
        Self([
            (x % 7) as u8,
            (x % 9) as u8,
            (x % 11) as u8,
            (x % 13) as u8,
        ])
    }

    #[inline]
    pub const fn add(self, rhs: Self) -> Self {
        Self([
            (self.0[0] + rhs.0[0]) % 7,
            (self.0[1] + rhs.0[1]) % 9,
            (self.0[2] + rhs.0[2]) % 11,
            (self.0[3] + rhs.0[3]) % 13,
        ])
    }

    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        Self([
            ((self.0[0] as u16 * rhs.0[0] as u16) % 7) as u8,
            ((self.0[1] as u16 * rhs.0[1] as u16) % 9) as u8,
            ((self.0[2] as u16 * rhs.0[2] as u16) % 11) as u8,
            ((self.0[3] as u16 * rhs.0[3] as u16) % 13) as u8,
        ])
    }

    #[inline]
    pub const fn decode_crt(self) -> u16 {
        let acc: u32 = (self.0[0] as u32) * 7_722
            + (self.0[1] as u32) * 5_005
            + (self.0[2] as u32) * 7_371
            + (self.0[3] as u32) * 6_930;
        let q = (((acc as u64) * 7_627_869u64) >> 36) as u32;
        let rem = acc - q * 9_009;
        (if rem >= 9_009 { rem - 9_009 } else { rem }) as u16
    }

    #[inline(always)]
    pub fn fma_lut(self, m: Self, a: Self, mod_lut: &[[u8; 256]; 4]) -> Self {
        let p0 = (self.0[0] as usize) * (m.0[0] as usize) + (a.0[0] as usize);
        let p1 = (self.0[1] as usize) * (m.0[1] as usize) + (a.0[1] as usize);
        let p2 = (self.0[2] as usize) * (m.0[2] as usize) + (a.0[2] as usize);
        let p3 = (self.0[3] as usize) * (m.0[3] as usize) + (a.0[3] as usize);
        Self([
            mod_lut[0][p0],
            mod_lut[1][p1],
            mod_lut[2][p2],
            mod_lut[3][p3],
        ])
    }
}

pub fn build_rns9009_fma_lut() -> [[u8; 256]; 4] {
    let mods = [7usize, 9, 11, 13];
    let mut lut = [[0u8; 256]; 4];
    let mut s = 0usize;
    while s < 4 {
        let mut v = 0usize;
        while v < 256 {
            lut[s][v] = (v % mods[s]) as u8;
            v += 1;
        }
        s += 1;
    }
    lut
}

pub fn build_canonical_r18_words() -> [u16; 4096] {
    let mut words = [0u16; 4096];
    let mut seed: u64 = 0x5109_0495_9009_0251;
    let mut i = 0usize;
    while i < 4096 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        words[i] = ((seed >> 16) as u16) % RNS9009_MODULUS;
        i += 1;
    }
    words
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct LoShuGrid3x3(pub [[i32; 3]; 3]);

impl LoShuGrid3x3 {
    #[inline]
    pub const fn from_offset(delta: i32) -> (Self, i32) {
        let mut g = [[0i32; 3]; 3];
        let mut r = 0;
        while r < 3 {
            let mut c = 0;
            while c < 3 {
                g[r][c] = LO_SHU_BASE_3X3[r][c] + delta;
                c += 1;
            }
            r += 1;
        }
        (Self(g), 15 + 3 * delta)
    }

    #[inline]
    pub fn syndrome_8line(&self, line_target: i32) -> u8 {
        let g = &self.0;
        let mut mask: u8 = 0;
        for r in 0..3 {
            if g[r][0] + g[r][1] + g[r][2] != line_target {
                mask |= 1u8 << r;
            }
        }
        for c in 0..3 {
            if g[0][c] + g[1][c] + g[2][c] != line_target {
                mask |= 1u8 << (3 + c);
            }
        }
        if g[0][0] + g[1][1] + g[2][2] != line_target {
            mask |= 1u8 << 6;
        }
        if g[0][2] + g[1][1] + g[2][0] != line_target {
            mask |= 1u8 << 7;
        }
        mask
    }

    #[inline]
    pub fn heal_erasures(
        mut self,
        line_target: i32,
        e1: (usize, usize),
        e2: Option<(usize, usize)>,
    ) -> Self {
        match e2 {
            None => {
                let r = e1.0;
                let mut sum_other = 0i32;
                for c in 0..3 {
                    if c != e1.1 {
                        sum_other += self.0[r][c];
                    }
                }
                self.0[r][e1.1] = line_target - sum_other;
                self
            }
            Some(p2) => {
                if e1.0 != p2.0 {
                    for &(er, ec) in &[e1, p2] {
                        let mut sum_other = 0i32;
                        for c in 0..3 {
                            if c != ec {
                                sum_other += self.0[er][c];
                            }
                        }
                        self.0[er][ec] = line_target - sum_other;
                    }
                } else if e1.1 != p2.1 {
                    for &(er, ec) in &[e1, p2] {
                        let mut sum_other = 0i32;
                        for r in 0..3 {
                            if r != er {
                                sum_other += self.0[r][ec];
                            }
                        }
                        self.0[er][ec] = line_target - sum_other;
                    }
                }
                self
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lab01AuditReport {
    pub rns_bijection_ok: usize,
    pub rns_homomorphism_ok: bool,
    pub digital_root_u16: u16,
    pub digital_root_tamper_caught: bool,
    pub z9_units: usize,
    pub z9_ideals: usize,
    pub z15_units: usize,
    pub ideal_topology_bijected: bool,
    pub loshu_healed_ok: usize,
    pub v9_fnv64: u64,
}

pub fn run_lab01_full_audit() -> Lab01AuditReport {
    let words = build_canonical_r18_words();
    let fma_lut = build_rns9009_fma_lut();

    let dr_clean = fold_mod65535_swar(&words[..256]);
    let mut tampered = [0u16; 256];
    tampered.copy_from_slice(&words[..256]);
    tampered[77] = tampered[77].wrapping_add(13);
    let dr_tampered = fold_mod65535_swar(&tampered);
    let dr_caught = (dr_clean != dr_tampered) && (dr_clean == fold_mod65535_naive_div_control(&words[..256]));

    let mut z9_units = 0usize;
    let mut z9_ideals = 0usize;
    let mut z9_unit_closure_ok = true;
    let mut z9_ideal_absorb_ok = true;
    for a in 0u8..9 {
        match classify_z9_lane(a) {
            RingLane::UnitWorker(_) => z9_units += 1,
            RingLane::PrimeIdeal3(_) => z9_ideals += 1,
            _ => {}
        }
        for b in 0u8..9 {
            let prod = (a * b) % 9;
            if matches!(classify_z9_lane(a), RingLane::UnitWorker(_))
                && matches!(classify_z9_lane(b), RingLane::UnitWorker(_))
                && !matches!(classify_z9_lane(prod), RingLane::UnitWorker(_))
            {
                z9_unit_closure_ok = false;
            }
            if matches!(classify_z9_lane(b), RingLane::PrimeIdeal3(_) | RingLane::ZeroSink)
                && !matches!(classify_z9_lane(prod), RingLane::PrimeIdeal3(_) | RingLane::ZeroSink)
            {
                z9_ideal_absorb_ok = false;
            }
        }
    }
    let mut z15_units = 0usize;
    for a in 0u8..15 {
        if matches!(classify_z15_lane(a), RingLane::UnitWorker(_)) {
            z15_units += 1;
        }
    }
    let ideal_topology_bijected = z9_units == 6
        && z9_ideals == 2
        && z15_units == 8
        && (0xfcu32.count_ones() as usize) == z9_units
        && (0x03u32.count_ones() as usize) == z9_ideals
        && z9_unit_closure_ok
        && z9_ideal_absorb_ok;

    let mut rns_bij_ok = 0usize;
    let mut rns_hom_ok = true;
    let mut rns_fnv: u64 = 0xCBF2_9CE4_8422_2325;
    for x in 0u16..RNS9009_MODULUS {
        let w = RnsWord9009::encode(x);
        if w.decode_crt() == x {
            rns_bij_ok += 1;
        }
        let y = ((x as u32 * 37 + 19) % (RNS9009_MODULUS as u32)) as u16;
        let z = ((x as u32 * 11 + 5) % (RNS9009_MODULUS as u32)) as u16;
        let wy = RnsWord9009::encode(y);
        let wz = RnsWord9009::encode(z);
        let fma_w = w.fma_lut(wy, wz, &fma_lut);
        let expected = (((x as u32) * (y as u32) + (z as u32)) % (RNS9009_MODULUS as u32)) as u16;
        if fma_w.decode_crt() != expected || w.mul(wy).add(wz) != fma_w {
            rns_hom_ok = false;
        }
        rns_fnv = (rns_fnv ^ (fma_w.decode_crt() as u64)).wrapping_mul(0x1000_0000_01B3);
    }

    let mut loshu_healed = 0usize;
    for t in 0..LOSHU_ERASURE_TRIALS {
        let delta = ((t as i32) % 512) - 128;
        let (orig, line_target) = LoShuGrid3x3::from_offset(delta);
        let e1 = (t % 3, (t / 3) % 3);
        let mut damaged = orig;
        damaged.0[e1.0][e1.1] = -99_999;
        let e2 = if (t & 1) == 1 {
            let p2 = ((e1.0 + 1) % 3, (e1.1 + 2) % 3);
            damaged.0[p2.0][p2.1] = 88_888;
            Some(p2)
        } else {
            None
        };
        let bad_syn = damaged.syndrome_8line(line_target);
        let healed = damaged.heal_erasures(line_target, e1, e2);
        if bad_syn != 0 && healed == orig && healed.syndrome_8line(line_target) == 0 {
            loshu_healed += 1;
        }
    }
    rns_fnv = fnv1a64_update(rns_fnv, &(loshu_healed as u64).to_le_bytes());
    rns_fnv = fnv1a64_update(rns_fnv, &dr_clean.to_le_bytes());

    Lab01AuditReport {
        rns_bijection_ok: rns_bij_ok,
        rns_homomorphism_ok: rns_hom_ok,
        digital_root_u16: dr_clean,
        digital_root_tamper_caught: dr_caught,
        z9_units,
        z9_ideals,
        z15_units,
        ideal_topology_bijected,
        loshu_healed_ok: loshu_healed,
        v9_fnv64: rns_fnv,
    }
}

// --- 3 A1-B-A2 Benchmark Kernels for Lab L1 (T495) ---
pub fn bench_r1_rns_div_chain_control(words: &[u16; 4096]) -> u16 {
    let mut acc: u64 = 1;
    for i in 0..1024usize {
        let m = (opaque_id(words[i]) as u64) + 1;
        let a = opaque_id(words[i + 1024]) as u64;
        // Multi-step sequential dependent UDIV chain mod 7, 9, 11, 13, 9009
        let r7 = (acc * m + a) % 7;
        let r9 = (acc * m + a) % 9;
        let r11 = (acc * m + a) % 11;
        let r13 = (acc * m + a) % 13;
        acc = (r7 * 7_722 + r9 * 5_005 + r11 * 7_371 + r13 * 6_930) % 9_009;
    }
    acc as u16
}

pub fn bench_r1_rns_lut_fastpath(rns_m: &[RnsWord9009; 1024], rns_a: &[RnsWord9009; 1024], lut: &[[u8; 256]; 4]) -> u16 {
    let mut acc = RnsWord9009::encode(1);
    for i in 0..1024usize {
        acc = acc.fma_lut(rns_m[i], rns_a[i], lut);
    }
    acc.decode_crt()
}

pub fn bench_r2_swar65535_naive_control(words: &[u16; 4096]) -> u16 {
    let mut total: u64 = 0;
    for &w in words.iter() {
        let b0 = (opaque_id(w) & 0xFF) as u64;
        let b1 = ((opaque_id(w) >> 8) & 0xFF) as u64;
        total = (total + b0 + (b1 << 8)) % 65_535;
    }
    total as u16
}

pub fn bench_r2_swar65535_fastpath(words: &[u16; 4096]) -> u16 {
    fold_mod65535_swar(words)
}

pub fn bench_r3_loshu_search_control() -> i32 {
    let mut checksum: i32 = 0;
    for t in 0..512usize {
        let delta = ((t as i32) & 63) - 32;
        let (orig, target) = LoShuGrid3x3::from_offset(delta);
        let er = t % 3;
        let ec = (t / 3) % 3;
        let mut g = orig;
        g.0[er][ec] = -9999;
        for cand in -64i32..=64i32 {
            g.0[er][ec] = cand;
            if g.syndrome_8line(target) == 0 {
                checksum = checksum.wrapping_add(cand);
                break;
            }
        }
    }
    checksum
}

pub fn bench_r3_loshu_o1_healer_fastpath() -> i32 {
    let mut checksum: i32 = 0;
    for t in 0..512usize {
        let delta = ((t as i32) & 63) - 32;
        let (orig, target) = LoShuGrid3x3::from_offset(delta);
        let er = t % 3;
        let ec = (t / 3) % 3;
        let mut g = orig;
        g.0[er][ec] = -9999;
        let healed = g.heal_erasures(target, (er, ec), None);
        checksum = checksum.wrapping_add(healed.0[er][ec]);
    }
    checksum
}
