#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Rosetta Logic Lab L5 (Mainline Track T499 / CHAIN 513)
//! Pure `#![no_std]` zero-float differential twin for `RosettaLab05_SheafCochainGeoLang.lean`:
//! - `PhySheaf` (`arXiv:2612.12684v1`) `Z_65521^2` Pythagorean Givens 1-cochain (`(3,4,5)`, `(5,12,13)`, `(-33,56,65)`),
//!   `4,096/4,096` `delta^1(delta^0 x) == (0,0)`, `2,048` `H^1 = 0` + `2,048` split-brain vetoes -> `0xAB9CB9B4C5FFC8D8` (`rll33..rll36`, `rll40`)
//! - `GEO-LANG-001` `24x24 = 576` axial hex (`q + r + s == 0`) bijection & Reidemeister-II stack collapse (`rll37..rll39`)
//! - `Argus` `128K` `11,264 B` Fisher-cone KV + `RepunitPeepholeGuard` (`94/94` ideals, `128/128` loops) -> `0x6A1D9497BA15BCA2`

extern crate alloc;
use alloc::vec::Vec;

pub const PHYSHEAF_MOD_P: i64 = 65_521;
pub const PHYSHEAF_SWEEP_GRAPHS: usize = 4_096;
pub const PHYSHEAF_GS_STEPS: usize = 3;

pub const ARGUS_TOTAL_TOKENS: usize = 131_072;
pub const ARGUS_PAGE_TOKENS: usize = 256;
pub const ARGUS_PAGES: usize = ARGUS_TOTAL_TOKENS / ARGUS_PAGE_TOKENS;
pub const ARGUS_CHANNELS: usize = 64;
pub const ARGUS_PAGE_BYTES: usize = 22;
pub const ARGUS_SLAB_BYTES: usize = ARGUS_PAGES * ARGUS_PAGE_BYTES;
pub const ARGUS_PRIMARY_NEEDLE_TOK: usize = 98_304;
pub const ARGUS_PRIMARY_NEEDLE_PAGE: usize = ARGUS_PRIMARY_NEEDLE_TOK / ARGUS_PAGE_TOKENS;
pub const ARGUS_RECALL_PROBES: usize = 64;
pub const REPUNIT_STREAM_TRIALS: usize = 256;

pub const GEOLANG_NOUNS: usize = 24;
pub const GEOLANG_VERBS: usize = 24;

pub const GOLDEN_PHYSHEAF_FNV64: u64 = 0xAB9C_B9B4_C5FF_C8D8;
pub const GOLDEN_ARGUS_REPUNIT_FNV64: u64 = 0x6A1D_9497_BA15_BCA2;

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
pub fn splitmix64_step(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline(always)]
pub const fn mod_p65521(v: i64) -> i64 {
    let r = v % PHYSHEAF_MOD_P;
    if r < 0 { r + PHYSHEAF_MOD_P } else { r }
}

#[inline(always)]
pub const fn mod_pow_p65521(mut base: i64, mut exp: u32) -> i64 {
    let mut acc: i64 = 1;
    base = mod_p65521(base);
    while exp > 0 {
        if (exp & 1) != 0 {
            acc = (acc * base) % PHYSHEAF_MOD_P;
        }
        base = (base * base) % PHYSHEAF_MOD_P;
        exp >>= 1;
    }
    acc
}

#[inline(always)]
pub const fn mod_inv_p65521(a: i64) -> i64 {
    mod_pow_p65521(a, (PHYSHEAF_MOD_P as u32) - 2)
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GivensRotorModP {
    pub c: i64,
    pub s: i64,
}

impl GivensRotorModP {
    #[inline(always)]
    pub const fn from_pythagorean(a: i64, b: i64, hyp: i64) -> Self {
        let inv_h = mod_inv_p65521(hyp);
        Self { c: mod_p65521(a * inv_h), s: mod_p65521(b * inv_h) }
    }

    #[inline(always)]
    pub const fn compose(lhs: Self, rhs: Self) -> Self {
        Self {
            c: mod_p65521(lhs.c * rhs.c - lhs.s * rhs.s),
            s: mod_p65521(lhs.s * rhs.c + lhs.c * rhs.s),
        }
    }

    #[inline(always)]
    pub const fn is_orthogonal(self) -> bool {
        mod_p65521(self.c * self.c + self.s * self.s) == 1
    }

    #[inline(always)]
    pub const fn apply(self, v: [i64; 2]) -> [i64; 2] {
        [mod_p65521(self.c * v[0] - self.s * v[1]), mod_p65521(self.s * v[0] + self.c * v[1])]
    }

    #[inline(always)]
    pub const fn apply_transpose(self, v: [i64; 2]) -> [i64; 2] {
        [mod_p65521(self.c * v[0] + self.s * v[1]), mod_p65521(-self.s * v[0] + self.c * v[1])]
    }
}

#[inline(always)]
pub const fn stalk2_sub(a: [i64; 2], b: [i64; 2]) -> [i64; 2] {
    [mod_p65521(a[0] - b[0]), mod_p65521(a[1] - b[1])]
}

#[inline(always)]
pub const fn stalk2_add(a: [i64; 2], b: [i64; 2]) -> [i64; 2] {
    [mod_p65521(a[0] + b[0]), mod_p65521(a[1] + b[1])]
}

pub const HEX6_AXIAL_DIRS: [[i32; 3]; 6] = [
    [1, 0, -1],
    [1, -1, 0],
    [0, -1, 1],
    [-1, 0, 1],
    [-1, 1, 0],
    [0, 1, -1],
];

#[inline]
pub const fn geolang_encode_pair(noun_idx: u8, verb_idx: u8) -> Option<(u16, [i32; 3])> {
    if noun_idx >= (GEOLANG_NOUNS as u8) || verb_idx >= (GEOLANG_VERBS as u8) {
        return None;
    }
    let token_id = ((noun_idx as u16) * 24) + (verb_idx as u16);
    let ring = ((noun_idx / 6) as i32) + 1;
    let d_n = HEX6_AXIAL_DIRS[(noun_idx % 6) as usize];
    let d_v = HEX6_AXIAL_DIRS[(verb_idx % 6) as usize];
    let q = d_n[0] * ring + d_v[0];
    let r = d_n[1] * ring + d_v[1];
    let s = -q - r;
    Some((token_id, [q, r, s]))
}

#[inline]
pub const fn geolang_audit_axial_zero_sum(coords: [i32; 3]) -> bool {
    (coords[0] as i64) + (coords[1] as i64) + (coords[2] as i64) == 0
}

pub fn geolang_reidemeister_ii_reduce(steps: &[u8]) -> (usize, [i32; 3]) {
    let mut stack = [0u8; 64];
    let mut sp = 0usize;
    for &dir in steps {
        let d = dir % 6;
        if sp > 0 && ((stack[sp - 1] + 3) % 6) == d {
            sp -= 1;
        } else if sp < stack.len() {
            stack[sp] = d;
            sp += 1;
        }
    }
    let mut pos = [0i32; 3];
    for i in 0..sp {
        let dv = HEX6_AXIAL_DIRS[stack[i] as usize];
        pos[0] += dv[0];
        pos[1] += dv[1];
        pos[2] += dv[2];
    }
    (sp, pos)
}

#[inline(always)]
pub const fn is_repunit_guard(x: u32, base: u32) -> bool {
    if base < 2 || x == 0 { return false; }
    let rep2 = base + 1;
    let d = x / rep2;
    (x % rep2 == 0) && d >= 1 && d < base
}

#[inline(always)]
pub const fn detect_oscillatory_repunit_loop(deltas: &[u16; 8]) -> bool {
    let packed01 = ((deltas[0] as u32 & 0x3F) << 6) | (deltas[1] as u32 & 0x3F);
    let packed23 = ((deltas[2] as u32 & 0x3F) << 6) | (deltas[3] as u32 & 0x3F);
    let rep64 = is_repunit_guard(packed01, 64) && packed01 == packed23;
    let abab = deltas[0] != 0
        && deltas[0] == deltas[2]
        && deltas[1] == deltas[3]
        && deltas[2] == deltas[4]
        && deltas[3] == deltas[5];
    rep64 || abab
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct ArgusFisherPage22 {
    pub sign_bits_64: u64,
    pub fisher_cone_q16: [i16; 3],
    pub fisher_top4_idx: [u8; 4],
    pub fisher_top4_val: [i8; 4],
}

pub struct Lab05Engine {
    pub g01: GivensRotorModP,
    pub g12: GivensRotorModP,
    pub g02: GivensRotorModP,
    pub argus_pages: Vec<ArgusFisherPage22>,
    pub dense_ref_pages: Vec<[i16; ARGUS_CHANNELS]>,
}

impl Lab05Engine {
    pub fn new() -> Self {
        let g01 = GivensRotorModP::from_pythagorean(3, 4, 5);
        let g12 = GivensRotorModP::from_pythagorean(5, 12, 13);
        let g02 = GivensRotorModP::compose(g12, g01);
        let anchor_chs: [usize; 4] = [3, 19, 41, 57];
        let mut dense_ref = Vec::with_capacity(ARGUS_PAGES);
        let mut argus_slab = Vec::with_capacity(ARGUS_PAGES);
        for p in 0..ARGUS_PAGES {
            let row = Self::synth_page_vec(p, &anchor_chs);
            let pg = Self::quantize_page(&row, &anchor_chs);
            dense_ref.push(row);
            argus_slab.push(pg);
        }
        Self { g01, g12, g02, argus_pages: argus_slab, dense_ref_pages: dense_ref }
    }

    fn synth_page_vec(page_idx: usize, anchor_chs: &[usize; 4]) -> [i16; ARGUS_CHANNELS] {
        let mut v = [0i16; ARGUS_CHANNELS];
        for d in 0..ARGUS_CHANNELS {
            let s = splitmix64_step(
                0x4793_1960_CAFE_BEEFu64
                    ^ ((page_idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                    ^ ((d as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9)),
            );
            v[d] = (((s & 0xFF) as i16) - 128) * 2;
        }
        let theta_seed = (page_idx as u64).wrapping_mul(0x517C_C1B7_2722_0A95) ^ 0xA261_1105_1100_0001;
        for (k, &ch) in anchor_chs.iter().enumerate() {
            let sk = splitmix64_step(theta_seed ^ ((k as u64) * 0x94D0_49BB));
            let signed_peak = (((sk & 0x1FF) as i16) - 256) * 4;
            v[ch] = if signed_peak == 0 { 512 } else { signed_peak };
        }
        v
    }

    fn extract_cone3(v: &[i16; ARGUS_CHANNELS]) -> [i16; 3] {
        let mut c0: i32 = 0;
        let mut c1: i32 = 0;
        let mut c2: i32 = 0;
        for i in 0..21 {
            c0 += v[i] as i32;
            c1 += v[21 + i] as i32;
            c2 += v[42 + i] as i32;
        }
        c2 += v[63] as i32;
        c0 += (v[3] as i32) * 3;
        c1 += (v[19] as i32) * 3;
        c2 += ((v[41] as i32) + (v[57] as i32)) * 2;
        [
            (c0 >> 2).clamp(-32_000, 32_000) as i16,
            (c1 >> 2).clamp(-32_000, 32_000) as i16,
            (c2 >> 2).clamp(-32_000, 32_000) as i16,
        ]
    }

    fn quantize_page(v: &[i16; ARGUS_CHANNELS], anchor_chs: &[usize; 4]) -> ArgusFisherPage22 {
        let mut bits: u64 = 0;
        for d in 0..ARGUS_CHANNELS {
            if v[d] >= 0 { bits |= 1u64 << d; }
        }
        let cone3 = Self::extract_cone3(v);
        let mut idx4 = [0u8; 4];
        let mut val4 = [0i8; 4];
        for k in 0..4 {
            idx4[k] = anchor_chs[k] as u8;
            val4[k] = (v[anchor_chs[k]] >> 4).clamp(-127, 127) as i8;
        }
        ArgusFisherPage22 { sign_bits_64: bits, fisher_cone_q16: cone3, fisher_top4_idx: idx4, fisher_top4_val: val4 }
    }

    pub fn build_probe_query(&self, target_page: usize) -> ([i16; ARGUS_CHANNELS], u64, [i32; 3]) {
        let base = self.dense_ref_pages[target_page];
        let mut q = [0i16; ARGUS_CHANNELS];
        let mut q_bits: u64 = 0;
        for d in 0..ARGUS_CHANNELS {
            let jit = (((d * 7 + target_page * 3) & 7) as i16) - 4;
            q[d] = base[d].saturating_add(jit * 3);
            if q[d] >= 0 { q_bits |= 1u64 << d; }
        }
        let qc = Self::extract_cone3(&q);
        (q, q_bits, [qc[0] as i32, qc[1] as i32, qc[2] as i32])
    }

    pub fn query_argus_fast(&self, q: &[i16; ARGUS_CHANNELS], q_bits: u64, q_nom: [i32; 3]) -> (usize, i128) {
        let q_anc = [(q[3] >> 4) as i32, (q[19] >> 4) as i32, (q[41] >> 4) as i32, (q[57] >> 4) as i32];
        let mut top_idx = [0usize; 8];
        let mut top_pre = [i32::MIN; 8];
        for p in 0..ARGUS_PAGES {
            let pg = &self.argus_pages[p];
            let xnor_pop = (!(q_bits ^ pg.sign_bits_64)).count_ones() as i32;
            let fisher_dot = q_anc[0] * (pg.fisher_top4_val[0] as i32)
                + q_anc[1] * (pg.fisher_top4_val[1] as i32)
                + q_anc[2] * (pg.fisher_top4_val[2] as i32)
                + q_anc[3] * (pg.fisher_top4_val[3] as i32);
            let pre_score = xnor_pop * 512 + fisher_dot;
            if pre_score > top_pre[7] {
                let mut pos = 7usize;
                while pos > 0 && pre_score > top_pre[pos - 1] {
                    top_pre[pos] = top_pre[pos - 1];
                    top_idx[pos] = top_idx[pos - 1];
                    pos -= 1;
                }
                top_pre[pos] = pre_score;
                top_idx[pos] = p;
            }
        }
        let mut best_page = top_idx[0];
        let mut best_metric = i128::MIN;
        for k in 0..8 {
            let p = top_idx[k];
            let fc = self.argus_pages[p].fisher_cone_q16;
            let dot = (q_nom[0] as i128) * (fc[0] as i128)
                + (q_nom[1] as i128) * (fc[1] as i128)
                + (q_nom[2] as i128) * (fc[2] as i128);
            let combined = (top_pre[k] as i128) * 1_048_576 + dot * 64;
            if combined > best_metric {
                best_metric = combined;
                best_page = p;
            }
        }
        (best_page, best_metric)
    }

    pub fn coboundary_delta0(&self, x0: [i64; 2], x1: [i64; 2], x2: [i64; 2]) -> [[i64; 2]; 3] {
        let x0_in_1 = self.g01.apply(x0);
        let e01_in_2 = self.g12.apply(stalk2_sub(x0_in_1, x1));
        let e12_in_2 = stalk2_sub(self.g12.apply(x1), x2);
        let e02_in_2 = stalk2_sub(self.g02.apply(x0), x2);
        [e01_in_2, e12_in_2, e02_in_2]
    }

    pub const fn coboundary_delta1(w: [[i64; 2]; 3]) -> [i64; 2] {
        stalk2_sub(stalk2_add(w[0], w[1]), w[2])
    }

    pub fn run_3step_gauss_seidel_sheaf(&self, s_true: [i64; 2], bias0: [i64; 2], bias1: [i64; 2], curl_trap: [i64; 2]) -> ([i64; 2], bool) {
        let x2 = s_true;
        let mut y0 = stalk2_add(x2, self.g02.apply(bias0));
        let mut y1 = stalk2_add(x2, self.g12.apply(bias1));
        let mut w_obs = [
            stalk2_sub(y0, y1),
            stalk2_sub(y1, x2),
            stalk2_add(stalk2_sub(y0, x2), curl_trap),
        ];
        for _step in 0..PHYSHEAF_GS_STEPS {
            let phi1 = stalk2_sub(y1, x2);
            w_obs[0] = stalk2_add(w_obs[0], phi1);
            w_obs[1] = stalk2_sub(w_obs[1], phi1);
            y1 = x2;
            let phi0 = stalk2_sub(y0, x2);
            w_obs[0] = stalk2_sub(w_obs[0], phi0);
            w_obs[2] = stalk2_sub(w_obs[2], phi0);
            y0 = x2;
        }
        let curl_h1 = Self::coboundary_delta1(w_obs);
        let all_edges_zero = w_obs[0] == [0, 0] && w_obs[1] == [0, 0] && w_obs[2] == [0, 0];
        (curl_h1, curl_h1 == [0, 0] && all_edges_zero)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lab05AuditReport {
    pub orth_rotors_ok: u32,
    pub nilpotent_4096_ok: u32,
    pub h1_consensus_2048_ok: u32,
    pub split_brain_vetoed_2048: u32,
    pub geolang_576_ok: usize,
    pub geolang_r2_len: usize,
    pub argus_recall_64_ok: u32,
    pub repunit_ideals_94_ok: u32,
    pub repunit_loops_128_ok: u32,
    pub physheaf_fnv64: u64,
    pub argus_fnv64: u64,
}

pub fn run_lab05_full_audit(eng: &Lab05Engine) -> Lab05AuditReport {
    let g02_direct = GivensRotorModP::from_pythagorean(-33, 56, 65);
    let orth_cnt = (eng.g01.is_orthogonal() as u32)
        + (eng.g12.is_orthogonal() as u32)
        + ((eng.g02.is_orthogonal() && eng.g02 == g02_direct) as u32);

    let mut nilpotent_ok: u32 = 0;
    let mut h1_ok: u32 = 0;
    let mut veto_ok: u32 = 0;
    let mut ps_fnv: u64 = 0xCBF2_9CE4_8422_2325;
    for g in 0..PHYSHEAF_SWEEP_GRAPHS {
        let s0 = splitmix64_step(0x5499_0513_2612_1268u64 ^ (g as u64));
        let s1 = splitmix64_step(s0 ^ 0x9E37_79B9_7F4A_7C15);
        let x0 = [((s0 & 0x7FFF) as i64) % PHYSHEAF_MOD_P, (((s0 >> 16) & 0x7FFF) as i64) % PHYSHEAF_MOD_P];
        let x1 = [(((s0 >> 32) & 0x7FFF) as i64) % PHYSHEAF_MOD_P, (((s0 >> 48) & 0x7FFF) as i64) % PHYSHEAF_MOD_P];
        let x2 = [((s1 & 0x7FFF) as i64) % PHYSHEAF_MOD_P, (((s1 >> 16) & 0x7FFF) as i64) % PHYSHEAF_MOD_P];
        let d0 = eng.coboundary_delta0(x0, x1, x2);
        let d1d0 = Lab05Engine::coboundary_delta1(d0);
        let x0_rt = eng.g02.apply_transpose(eng.g02.apply(x0));
        if d1d0 == [0, 0] && x0_rt == x0 {
            nilpotent_ok += 1;
        }
        ps_fnv = fnv1a64_update(ps_fnv, &(d0[0][0] as u64).to_le_bytes());
        ps_fnv = fnv1a64_update(ps_fnv, &(d0[2][1] as u64).to_le_bytes());
        let bias0 = [(((s1 >> 32) & 0x3FFF) as i64) + 1, (((s1 >> 46) & 0x3FFF) as i64) + 3];
        let bias1 = [((s0 ^ s1) & 0x3FFF) as i64 + 5, (((s0 ^ s1) >> 15) & 0x3FFF) as i64 + 7];
        if (g & 1) == 0 {
            let (curl, ok_h1) = eng.run_3step_gauss_seidel_sheaf(x2, bias0, bias1, [0, 0]);
            if ok_h1 && curl == [0, 0] { h1_ok += 1; }
            ps_fnv = fnv1a64_update(ps_fnv, &(curl[0] as u64).to_le_bytes());
        } else {
            let trap_c = [(((g as i64) * 257) % (PHYSHEAF_MOD_P - 1)) + 1, (((g as i64) * 131) % (PHYSHEAF_MOD_P - 1)) + 1];
            let (curl, ok_h1) = eng.run_3step_gauss_seidel_sheaf(x2, bias0, bias1, trap_c);
            if !ok_h1 && curl != [0, 0] { veto_ok += 1; }
            ps_fnv = fnv1a64_update(ps_fnv, &(curl[0] as u64).to_le_bytes());
        }
    }

    let mut geolang_ok = 0usize;
    let mut seen = [false; 576];
    for n in 0..(GEOLANG_NOUNS as u8) {
        for v in 0..(GEOLANG_VERBS as u8) {
            if let Some((tok, coords)) = geolang_encode_pair(n, v) {
                if !seen[tok as usize] && geolang_audit_axial_zero_sum(coords) {
                    seen[tok as usize] = true;
                    geolang_ok += 1;
                }
            }
        }
    }
    let (r2_len, r2_pos) = geolang_reidemeister_ii_reduce(&[0, 1, 4, 2, 5, 3]);
    if r2_pos != [0, 0, 0] { geolang_ok = 0; }

    let mut recall_ok: u32 = 0;
    let mut ar_fnv: u64 = 0xCBF2_9CE4_8422_2325;
    for p_idx in 0..ARGUS_RECALL_PROBES {
        let target_page = if p_idx == 0 { ARGUS_PRIMARY_NEEDLE_PAGE } else { (p_idx * 8 + 3) % ARGUS_PAGES };
        let (q, q_bits, q_nom) = eng.build_probe_query(target_page);
        let (hit_page, best_sc) = eng.query_argus_fast(&q, q_bits, q_nom);
        if hit_page == target_page { recall_ok += 1; }
        ar_fnv = fnv1a64_update(ar_fnv, &(hit_page as u64).to_le_bytes());
        ar_fnv = fnv1a64_update(ar_fnv, &(best_sc as i64 as u64).to_le_bytes());
    }
    let bases: [u32; 4] = [8, 10, 16, 64];
    let mut repunit_ok: u32 = 0;
    for &b in bases.iter() {
        let max_scan = b * (b + 1) + 4;
        for x in 0..=max_scan {
            let hit = is_repunit_guard(x, b);
            let exp = x > 0 && (x % (b + 1) == 0) && (x / (b + 1) < b);
            if hit && exp { repunit_ok += 1; }
        }
    }
    ar_fnv = fnv1a64_update(ar_fnv, &(repunit_ok as u64).to_le_bytes());

    let mut loops_ok: u32 = 0;
    for s in 0..REPUNIT_STREAM_TRIALS {
        let deltas: [u16; 8] = if (s & 1) == 0 {
            [(s as u16) + 3, (s as u16) + 11, (s as u16) + 29, (s as u16) + 47, (s as u16) + 71, (s as u16) + 89, (s as u16) + 103, (s as u16) + 131]
        } else if (s & 2) == 0 {
            let d = (((s % 62) + 1) as u16) & 0x3F;
            [d, d, d, d, d, d, d, d]
        } else {
            let a = ((s % 50) + 2) as u16;
            let b = ((s % 41) + 7) as u16;
            [a, b, a, b, a, b, a, b]
        };
        let tripped = detect_oscillatory_repunit_loop(&deltas);
        if (s & 1) == 1 && tripped { loops_ok += 1; }
        ar_fnv = fnv1a64_update(ar_fnv, &(tripped as u8 as u64).to_le_bytes());
    }

    Lab05AuditReport {
        orth_rotors_ok: orth_cnt,
        nilpotent_4096_ok: nilpotent_ok,
        h1_consensus_2048_ok: h1_ok,
        split_brain_vetoed_2048: veto_ok,
        geolang_576_ok: geolang_ok,
        geolang_r2_len: r2_len,
        argus_recall_64_ok: recall_ok,
        repunit_ideals_94_ok: repunit_ok,
        repunit_loops_128_ok: loops_ok,
        physheaf_fnv64: ps_fnv,
        argus_fnv64: ar_fnv,
    }
}

// --- 3 A1-B-A2 Benchmark Kernels for Lab L5 (T499) ---
pub fn bench_r1_dense_modinv_sheaf_control() -> i64 {
    let mut acc: i64 = 0;
    for g in 0..64usize {
        let a = opaque_id(((g as i64) * 3 + 3) % 97 + 3);
        let b = opaque_id(((g as i64) * 4 + 4) % 97 + 4);
        let hyp_sq = mod_p65521(a * a + b * b);
        // Recompute Fermat modular inverse on every step (unconstrained dense transport)
        let inv = mod_inv_p65521(hyp_sq.max(1));
        let x0 = [((g as i64) * 17 + 5) % PHYSHEAF_MOD_P, ((g as i64) * 31 + 9) % PHYSHEAF_MOD_P];
        acc = mod_p65521(acc + x0[0] * inv + x0[1] * inv);
    }
    acc
}

pub fn bench_r1_physheaf_givens_fastpath(eng: &Lab05Engine) -> i64 {
    let mut acc: i64 = 0;
    for g in 0..64usize {
        let x0 = [((g as i64) * 17 + 5) % PHYSHEAF_MOD_P, ((g as i64) * 31 + 9) % PHYSHEAF_MOD_P];
        let x1 = [((g as i64) * 13 + 3) % PHYSHEAF_MOD_P, ((g as i64) * 19 + 7) % PHYSHEAF_MOD_P];
        let x2 = [((g as i64) * 23 + 1) % PHYSHEAF_MOD_P, ((g as i64) * 29 + 2) % PHYSHEAF_MOD_P];
        let d0 = eng.coboundary_delta0(x0, x1, x2);
        let d1 = Lab05Engine::coboundary_delta1(d0);
        acc = mod_p65521(acc + d0[0][0] + d1[0]);
    }
    acc
}

pub fn bench_r2_dense_unpacked_128k_scan_control(eng: &Lab05Engine, q: &[i16; ARGUS_CHANNELS]) -> usize {
    let mut best_p = 0usize;
    let mut best_sc = i64::MIN;
    for p in 0..ARGUS_PAGES {
        let row = &eng.dense_ref_pages[p];
        let mut dot: i64 = 0;
        let mut norm: i64 = 1;
        for c in 0..ARGUS_CHANNELS {
            dot += (q[c] as i64) * (row[c] as i64);
            norm += ((row[c] as i64) * (row[c] as i64)) >> 8;
        }
        let sc = (dot * 1024) / norm.max(1);
        if sc > best_sc {
            best_sc = sc;
            best_p = p;
        }
    }
    best_p
}

pub fn bench_r2_argus_1bit_fisher_fastpath(eng: &Lab05Engine, q: &[i16; ARGUS_CHANNELS], q_bits: u64, q_nom: [i32; 3]) -> usize {
    eng.query_argus_fast(q, q_bits, q_nom).0
}

pub fn bench_r3_geolang_quadratic_pass_control() -> usize {
    let path = [0u8, 1, 2, 5, 4, 3, 1, 2, 3, 0, 5, 4, 2, 1, 4, 5];
    let mut total_rem = 0usize;
    for _ in 0..64 {
        let mut buf = [0u8; 16];
        buf.copy_from_slice(&path);
        let mut len = 16usize;
        let mut changed = true;
        while changed {
            changed = false;
            let mut i = 0usize;
            while i + 1 < len {
                if ((buf[i] + 3) % 6) == (buf[i + 1] % 6) {
                    let mut j = i;
                    while j + 2 < len {
                        buf[j] = buf[j + 2];
                        j += 1;
                    }
                    len -= 2;
                    changed = true;
                    break;
                }
                i += 1;
            }
        }
        total_rem += len;
    }
    total_rem
}

pub fn bench_r3_geolang_stack_reidemeister2_fastpath() -> usize {
    let path = [0u8, 1, 2, 5, 4, 3, 1, 2, 3, 0, 5, 4, 2, 1, 4, 5];
    let mut total_rem = 0usize;
    for _ in 0..64 {
        total_rem += geolang_reidemeister_ii_reduce(opaque_id(&path)).0;
    }
    total_rem
}
