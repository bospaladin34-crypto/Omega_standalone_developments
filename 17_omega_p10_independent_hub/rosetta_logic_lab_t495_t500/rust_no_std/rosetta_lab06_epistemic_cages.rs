#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Rosetta Logic Lab L6 Finale (Mainline Milestone Track T500 / CHAIN 514 -> 1,723 QED)
//! Pure `#![no_std]` zero-float differential twin for `RosettaLab06_SubstrateFractalCaltaxCages.lean`:
//! - `SubstrateSpecDag16` (`Substrate Functionalism v1.0` `>= 3`-layer bitboard peel + Gates `0..4`,
//!   `2,048` deterministic DAGs: `1,024` Lucid receipts + `1,024/1,024 = 100.00%` fail-closed `ABSTAIN`) (`rll41..rll44`)
//! - `FRACTAL-COMP-001` contractive Lipschitz & 3-octave dyadic scaling (`64/64` admitted, `64/64` `ABSTAIN`) (`rll45..rll46`)
//! - `CALTAX-001` Vernier `[108, 364, 9009, 48]` modular period isomorphism (`64/64` admitted, `64/64` `ABSTAIN`) (`rll47..rll48`)
//! - Coupled `GEO-LANG-001` `576/576` axial hex cage -> `cages_fnv = 0x81C70F438A540D57`, `V12 = 0xA414D5715D0EA4B2`

extern crate alloc;
use alloc::vec::Vec;

pub const SF_DAG_SWEEP_TOTAL: usize = 2_048;
pub const FRACTAL_SWEEP_TOTAL: usize = 128;
pub const CALTAX_SWEEP_TOTAL: usize = 128;
pub const GEOLANG_NOUNS: usize = 24;
pub const GEOLANG_VERBS: usize = 24;

pub const GOLDEN_CAGES_FNV64: u64 = 0x81C7_0F43_8A54_0D57;
pub const GOLDEN_V12_L5_L6_FNV64: u64 = 0xA414_D571_5D0E_A4B2;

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

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum LucidDecision {
    LucidUse(u64),
    Abstain(u8),
}

#[derive(Copy, Clone)]
pub struct SubstrateSpecDag16 {
    pub node_count: usize,
    pub active_mask: u16,
    pub layer_of: [u8; 16],
    pub dep_mask_of: [u16; 16],
    pub breakage_bound: [u16; 16],
    pub l0_receipt_mask: u16,
}

impl SubstrateSpecDag16 {
    #[inline]
    pub fn audit_gates_0_to_4(&self) -> LucidDecision {
        let n = self.node_count.min(16);
        if n == 0 || self.active_mask == 0 {
            return LucidDecision::Abstain(0x1F);
        }
        let mut fail_bits: u8 = 0;

        let mut layer_bitmap: u8 = 0;
        for i in 0..n {
            if ((self.active_mask >> i) & 1) != 0 {
                layer_bitmap |= 1u8 << (self.layer_of[i].min(3));
            }
        }
        if layer_bitmap.count_ones() < 3 {
            fail_bits |= 1 << 0;
        }

        let mut resolved: u16 = 0;
        for _ in 0..n {
            let mut progress: u16 = 0;
            for i in 0..n {
                let bit = 1u16 << i;
                if (self.active_mask & bit) != 0 && (resolved & bit) == 0 {
                    let deps = self.dep_mask_of[i] & self.active_mask;
                    if (deps & !resolved) == 0 {
                        progress |= bit;
                    }
                }
            }
            if progress == 0 { break; }
            resolved |= progress;
        }
        if resolved != self.active_mask {
            fail_bits |= 1 << 1;
        }

        for i in 0..n {
            if ((self.active_mask >> i) & 1) != 0 {
                let li = self.layer_of[i];
                let deps = self.dep_mask_of[i] & self.active_mask;
                if li > 0 && deps == 0 {
                    fail_bits |= 1 << 2;
                }
                let mut m = deps;
                while m != 0 {
                    let j = m.trailing_zeros() as usize;
                    m &= m - 1;
                    if self.layer_of[j] >= li {
                        fail_bits |= 1 << 2;
                    }
                }
            }
        }

        for i in 0..n {
            if ((self.active_mask >> i) & 1) != 0 && self.layer_of[i] >= 2 && self.breakage_bound[i] == 0 {
                fail_bits |= 1 << 3;
            }
        }

        let mut grounded: u16 = self.l0_receipt_mask & self.active_mask;
        for i in 0..n {
            if ((grounded >> i) & 1) != 0 && self.layer_of[i] != 0 {
                grounded &= !(1u16 << i);
            }
        }
        for _ in 0..n {
            let mut next_g = grounded;
            for i in 0..n {
                let bit = 1u16 << i;
                if (self.active_mask & bit) != 0 && (next_g & bit) == 0 && self.layer_of[i] > 0 {
                    let deps = self.dep_mask_of[i] & self.active_mask;
                    if deps != 0 && (deps & !grounded) == 0 {
                        next_g |= bit;
                    }
                }
            }
            if next_g == grounded { break; }
            grounded = next_g;
        }
        if grounded != self.active_mask {
            fail_bits |= 1 << 4;
        }

        if fail_bits != 0 {
            LucidDecision::Abstain(fail_bits)
        } else {
            let mut h = 0xCBF2_9CE4_8422_2325u64;
            h = fnv1a64_update(h, &self.active_mask.to_le_bytes());
            h = fnv1a64_update(h, &self.layer_of[..n]);
            for i in 0..n {
                h = fnv1a64_update(h, &self.dep_mask_of[i].to_le_bytes());
                h = fnv1a64_update(h, &self.breakage_bound[i].to_le_bytes());
            }
            LucidDecision::LucidUse(h)
        }
    }
}

pub fn build_deterministic_dag(idx: usize) -> (SubstrateSpecDag16, bool) {
    let base_b = ((idx as u16) % 900) + 64;
    let mut dag = SubstrateSpecDag16 {
        node_count: 4,
        active_mask: 0b1111,
        layer_of: [0; 16],
        dep_mask_of: [0; 16],
        breakage_bound: [0; 16],
        l0_receipt_mask: 0b0001,
    };
    dag.layer_of[0] = 0;
    dag.layer_of[1] = 1;
    dag.layer_of[2] = 2;
    dag.layer_of[3] = 3;
    dag.dep_mask_of[1] = 0b0001;
    dag.dep_mask_of[2] = 0b0010;
    dag.dep_mask_of[3] = 0b0100;
    dag.breakage_bound[2] = base_b;
    dag.breakage_bound[3] = base_b + 32;

    if (idx & 1) == 0 {
        (dag, true)
    } else {
        match (idx >> 1) % 5 {
            0 => {
                dag.active_mask = 0b1001;
                dag.dep_mask_of[3] = 0b0001;
            }
            1 => { dag.dep_mask_of[1] = 0b0101; }
            2 => { dag.dep_mask_of[1] = 0b1001; }
            3 => { dag.breakage_bound[3] = 0; }
            _ => { dag.l0_receipt_mask = 0; }
        }
        (dag, false)
    }
}

#[inline]
pub const fn gcd_u64_exact(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[inline]
pub const fn lcm_u64_exact(a: u64, b: u64) -> u64 {
    if a == 0 || b == 0 { return 0; }
    (a / gcd_u64_exact(a, b)) * b
}

#[inline]
pub const fn audit_fractal_comp_001(lip_num: u64, lip_den: u64, oct_counts: [u64; 3]) -> bool {
    if lip_num == 0 || lip_den == 0 { return false; }
    let contractive = (lip_num as u128) * (lip_num as u128) < (lip_den as u128) * (lip_den as u128);
    let n1 = oct_counts[0]; let n2 = oct_counts[1]; let n3 = oct_counts[2];
    let self_similar = n1 >= 2 && n2 > n1 && (n2 as u128) * (n2 as u128) == (n1 as u128) * (n3 as u128);
    contractive && self_similar
}

#[inline]
pub const fn audit_caltax_001_vernier(p1: u64, p2: u64, claimed_period: u64, step: u64, r1: u64, r2: u64) -> bool {
    if p1 < 2 || p2 < 2 { return false; }
    lcm_u64_exact(p1, p2) == claimed_period && (step % p1) == (r1 % p1) && (step % p2) == (r2 % p2)
}

const HEX6_AXIAL_DIRS: [[i32; 3]; 6] = [
    [1, 0, -1], [1, -1, 0], [0, -1, 1], [-1, 0, 1], [-1, 1, 0], [0, 1, -1],
];

#[inline]
const fn geolang_encode_pair(noun_idx: u8, verb_idx: u8) -> Option<(u16, [i32; 3])> {
    if noun_idx >= 24 || verb_idx >= 24 { return None; }
    let token_id = ((noun_idx as u16) * 24) + (verb_idx as u16);
    let ring = ((noun_idx / 6) as i32) + 1;
    let d_n = HEX6_AXIAL_DIRS[(noun_idx % 6) as usize];
    let d_v = HEX6_AXIAL_DIRS[(verb_idx % 6) as usize];
    let q = d_n[0] * ring + d_v[0];
    let r = d_n[1] * ring + d_v[1];
    let s = -q - r;
    Some((token_id, [q, r, s]))
}

#[derive(Clone, Copy, Debug)]
pub struct Lab06AuditReport {
    pub sf_lucid_receipts: usize,
    pub sf_abstain_caught: usize,
    pub fractal_admitted: usize,
    pub fractal_abstained: usize,
    pub caltax_admitted: usize,
    pub caltax_abstained: usize,
    pub geolang_pairs_ok: usize,
    pub cages_fnv64: u64,
}

pub fn run_lab06_full_audit() -> Lab06AuditReport {
    let mut fnv = 0xCBF2_9CE4_8422_2325u64;
    let mut sf_lucid = 0usize;
    let mut sf_abstain = 0usize;
    for idx in 0..SF_DAG_SWEEP_TOTAL {
        let (dag, expect_lucid) = build_deterministic_dag(idx);
        match dag.audit_gates_0_to_4() {
            LucidDecision::LucidUse(rh) => {
                if expect_lucid { sf_lucid += 1; }
                fnv = fnv1a64_update(fnv, &rh.to_le_bytes());
            }
            LucidDecision::Abstain(mask) => {
                if !expect_lucid && mask != 0 { sf_abstain += 1; }
                fnv = fnv1a64_update(fnv, &[mask]);
            }
        }
    }

    let mut fractal_admit = 0usize;
    let mut fractal_abstain = 0usize;
    for k in 0..FRACTAL_SWEEP_TOTAL {
        if (k & 1) == 0 {
            let mult = ((k / 2) % 5) as u64 + 2;
            if audit_fractal_comp_001(1, mult, [mult, mult * mult, mult * mult * mult]) {
                fractal_admit += 1;
            }
            fnv = fnv1a64_update(fnv, &mult.to_le_bytes());
        } else {
            let bad = if (k & 2) == 0 {
                audit_fractal_comp_001(5, 4, [3, 9, 27])
            } else {
                audit_fractal_comp_001(1, 3, [3, 7, 19])
            };
            if !bad { fractal_abstain += 1; }
        }
    }

    let canonical_verniers: [(u64, u64, u64); 4] = [
        (12, 27, 108),
        (28, 91, 364),
        (63, 143, 9009),
        (16, 24, 48),
    ];
    let mut caltax_admit = 0usize;
    let mut caltax_abstain = 0usize;
    for k in 0..CALTAX_SWEEP_TOTAL {
        let (p1, p2, lcm_exp) = canonical_verniers[(k / 2) % 4];
        let step = (k as u64) * 37 + 11;
        if (k & 1) == 0 {
            if audit_caltax_001_vernier(p1, p2, lcm_exp, step, step % p1, step % p2) {
                caltax_admit += 1;
            }
            fnv = fnv1a64_update(fnv, &lcm_exp.to_le_bytes());
        } else if !audit_caltax_001_vernier(p1, p2, lcm_exp + 1, step, step % p1, step % p2) {
            caltax_abstain += 1;
        }
    }

    let mut geolang_ok = 0usize;
    let mut seen_tokens = [false; 576];
    for n in 0..(GEOLANG_NOUNS as u8) {
        for v in 0..(GEOLANG_VERBS as u8) {
            if let Some((tok, coords)) = geolang_encode_pair(n, v) {
                if !seen_tokens[tok as usize] && ((coords[0] as i64) + (coords[1] as i64) + (coords[2] as i64) == 0) {
                    seen_tokens[tok as usize] = true;
                    geolang_ok += 1;
                    fnv = fnv1a64_update(fnv, &tok.to_le_bytes());
                }
            }
        }
    }

    Lab06AuditReport {
        sf_lucid_receipts: sf_lucid,
        sf_abstain_caught: sf_abstain,
        fractal_admitted: fractal_admit,
        fractal_abstained: fractal_abstain,
        caltax_admitted: caltax_admit,
        caltax_abstained: caltax_abstain,
        geolang_pairs_ok: geolang_ok,
        cages_fnv64: fnv,
    }
}

pub fn compute_v12_continuum(ps_fnv: u64, ar_fnv: u64, cages_fnv: u64) -> u64 {
    let mut v12: u64 = 0xCBF2_9CE4_8422_2325;
    v12 = fnv1a64_update(v12, &ps_fnv.to_le_bytes());
    v12 = fnv1a64_update(v12, &ar_fnv.to_le_bytes());
    v12 = fnv1a64_update(v12, &cages_fnv.to_le_bytes());
    v12
}

// --- 3 A1-B-A2 Benchmark Kernels for Lab L6 (T500) ---
pub fn bench_r1_heap_bfs_dag_control(dags: &[SubstrateSpecDag16; 128]) -> usize {
    let mut lucid_cnt = 0usize;
    for d in dags.iter() {
        let n = d.node_count.min(16);
        let mut adj: Vec<Vec<usize>> = Vec::with_capacity(n);
        let mut layers: Vec<u8> = Vec::with_capacity(n);
        for i in 0..n {
            let mut row = Vec::new();
            for j in 0..n {
                if ((d.dep_mask_of[i] >> j) & 1) != 0 && ((d.active_mask >> j) & 1) != 0 {
                    row.push(j);
                }
            }
            adj.push(row);
            if ((d.active_mask >> i) & 1) != 0 && !layers.contains(&d.layer_of[i]) {
                layers.push(d.layer_of[i]);
            }
        }
        let mut ok = layers.len() >= 3;
        let mut resolved: Vec<bool> = alloc::vec![false; n];
        for _ in 0..n {
            for i in 0..n {
                if ((d.active_mask >> i) & 1) != 0 && !resolved[i] {
                    if adj[i].iter().all(|&j| resolved[j]) {
                        resolved[i] = true;
                    }
                }
            }
        }
        for i in 0..n {
            if ((d.active_mask >> i) & 1) != 0 {
                if !resolved[i] { ok = false; }
                if d.layer_of[i] > 0 && adj[i].is_empty() { ok = false; }
                for &j in adj[i].iter() {
                    if d.layer_of[j] >= d.layer_of[i] { ok = false; }
                }
                if d.layer_of[i] >= 2 && d.breakage_bound[i] == 0 { ok = false; }
            }
        }
        if d.l0_receipt_mask == 0 { ok = false; }
        if ok { lucid_cnt += 1; }
    }
    lucid_cnt
}

pub fn bench_r1_swar_bitboard_dag_fastpath(dags: &[SubstrateSpecDag16; 128]) -> usize {
    let mut lucid_cnt = 0usize;
    for d in dags.iter() {
        if matches!(d.audit_gates_0_to_4(), LucidDecision::LucidUse(_)) {
            lucid_cnt += 1;
        }
    }
    lucid_cnt
}

pub fn bench_r2_caltax_brute_period_scan_control() -> usize {
    let pairs: [(u64, u64, u64); 4] = [(12, 27, 108), (28, 91, 364), (63, 143, 9009), (16, 24, 48)];
    let mut hits = 0usize;
    for k in 0..16usize {
        let (p1, p2, claimed) = pairs[k & 3];
        let mut found = 0u64;
        let mut cand = 1u64;
        while cand <= claimed + 8 {
            if (cand % p1 == 0) && (cand % p2 == 0) {
                found = cand;
                break;
            }
            cand += 1;
        }
        if found == claimed { hits += 1; }
    }
    hits
}

pub fn bench_r2_caltax_euclid_lcm_fastpath() -> usize {
    let pairs: [(u64, u64, u64); 4] = [(12, 27, 108), (28, 91, 364), (63, 143, 9009), (16, 24, 48)];
    let mut hits = 0usize;
    for k in 0..16usize {
        let (p1, p2, claimed) = pairs[k & 3];
        let step = opaque_id((k as u64) * 37 + 11);
        if audit_caltax_001_vernier(p1, p2, claimed, step, step % p1, step % p2) {
            hits += 1;
        }
    }
    hits
}

pub fn build_fractal_claim_corpus() -> [(u64, u64, [u64; 3]); 256] {
    let mut out = [(1u64, 2u64, [2u64, 4, 8]); 256];
    let mut i = 0usize;
    while i < 256 {
        let mult = ((i % 7) as u64) + 2;
        if (i & 1) == 0 {
            out[i] = (mult - 1, mult * 2 - 1, [mult, mult * mult, mult * mult * mult]);
        } else {
            out[i] = (mult + 3, mult + 1, [mult, mult * mult + 1, mult * mult * mult]);
        }
        i += 1;
    }
    out
}

pub fn bench_r3_fractal_div_chain_control(claims: &[(u64, u64, [u64; 3]); 256]) -> usize {
    let mut ok = 0usize;
    for &(lnum, lden, oct) in claims.iter() {
        let g_lip = gcd_u64_exact(lnum, lden).max(1);
        let rn = lnum / g_lip;
        let rd = lden / g_lip;
        let lip_ppm = (rn * 1_000_000) / rd.max(1);
        let g12 = gcd_u64_exact(oct[1], oct[0]).max(1);
        let g23 = gcd_u64_exact(oct[2], oct[1]).max(1);
        let r1_n = oct[1] / g12;
        let r1_d = oct[0] / g12;
        let r2_n = oct[2] / g23;
        let r2_d = oct[1] / g23;
        if oct[0] >= 2 && oct[1] > oct[0] && lip_ppm < 1_000_000 && r1_n == r2_n && r1_d == r2_d {
            ok += 1;
        }
    }
    ok
}

pub fn bench_r3_fractal_mul_invariant_fastpath(claims: &[(u64, u64, [u64; 3]); 256]) -> usize {
    let mut ok = 0usize;
    for &(lnum, lden, oct) in claims.iter() {
        if audit_fractal_comp_001(lnum, lden, oct) {
            ok += 1;
        }
    }
    ok
}
