#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Rosetta Logic Lab L3 (Mainline Track T497 / CHAIN 511)
//! Pure `#![no_std]` zero-float differential twin for `RosettaLab03_DualRailQ6Orbits.lean`:
//! - `DualRailQ6` (`T F_2^6 = F_2^6 x F_2^6`, `4,096` XOR transitions, `M=4` rollbacks) (`rll17..rll19`)
//! - `Q_6` hypercube geodesic betweenness (`262,144` triples = `6^6 = 46,656` geodesics) (`rll20`)
//! - `PRO-KV` Pre-RoPE structural key-offset centering + `FWHT-64` (`10.73x` error cut, `@1477`)
//! - `KingWenOrbit32` (`32` closed orbits = `28` `REV_6` + `4` palindromic `NOT`) + `YarrowBackoff16` (`[1,5,7,3]/16`, `3:1`) (`rll21..rll24`)

extern crate alloc;
use alloc::boxed::Box;

pub const PROKV_SEQ_TOKENS: usize = 1_536;
pub const PROKV_HEAD_DIM: usize = 64;
pub const PROKV_GROUP_G: usize = 32;
pub const PROKV_RESIDUAL_R: usize = 128;
pub const PROKV_PREFILL_MEAN_CHUNK: usize = 256;
pub const PROKV_NEEDLE_IDX: usize = 1_477;
pub const R19_SWIZZLE_BATCH: usize = 4_096;

pub const GOLDEN_DUALRAIL_PROKV_FNV64: u64 = 0xB6FB_9DDB_9921_2E9B;
pub const GOLDEN_KINGWEN_YARROW_FNV64: u64 = 0xD2D6_B946_E603_8C95;
pub const GOLDEN_V10_L2_L3_FNV64: u64 = 0xCEE4_AEC2_57BC_07D4;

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

#[repr(transparent)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct DualRailQ6(pub u16);

impl DualRailQ6 {
    #[inline(always)]
    pub const fn new(s6: u8, d6: u8) -> Self {
        Self(((s6 as u16) & 0x3F) | (((d6 as u16) & 0x3F) << 6))
    }

    #[inline(always)]
    pub const fn state(self) -> u8 {
        (self.0 & 0x3F) as u8
    }

    #[inline(always)]
    pub const fn delta(self) -> u8 {
        ((self.0 >> 6) & 0x3F) as u8
    }

    #[inline(always)]
    pub const fn advance(self) -> Self {
        Self::new(self.state() ^ self.delta(), self.delta())
    }

    #[inline(always)]
    pub const fn rollback(self) -> u8 {
        self.state() ^ self.delta()
    }

    #[inline(always)]
    pub const fn bet_q6(a: u8, b: u8, c: u8) -> bool {
        ((a ^ b) & (b ^ c)) == 0
    }
}

pub const KING_WEN_PAIRS_32: [(u8, u8); 32] = [
    (0b111111, 0b000000),
    (0b010001, 0b100010),
    (0b010111, 0b111010),
    (0b000010, 0b010000),
    (0b110111, 0b111011),
    (0b000111, 0b111000),
    (0b111101, 0b101111),
    (0b000100, 0b001000),
    (0b011001, 0b100110),
    (0b000011, 0b110000),
    (0b101001, 0b100101),
    (0b100000, 0b000001),
    (0b111001, 0b100111),
    (0b100001, 0b011110),
    (0b010010, 0b101101),
    (0b011100, 0b001110),
    (0b111100, 0b001111),
    (0b101000, 0b000101),
    (0b110101, 0b101011),
    (0b010100, 0b001010),
    (0b100011, 0b110001),
    (0b011111, 0b111110),
    (0b011000, 0b000110),
    (0b011010, 0b010110),
    (0b011101, 0b101110),
    (0b001001, 0b100100),
    (0b110100, 0b001011),
    (0b001101, 0b101100),
    (0b110110, 0b011011),
    (0b110010, 0b010011),
    (0b110011, 0b001100),
    (0b010101, 0b101010),
];

pub const PYTHAG_ROPE_Q10: [(i32, i32); 8] = [
    (1024, 0),
    (985, 280),
    (819, 614),
    (482, 904),
    (0, 1024),
    (-614, 819),
    (-945, 394),
    (-1024, 0),
];

#[inline(always)]
pub const fn rev6_bits(x: u8) -> u8 {
    let b0 = (x & 1) << 5;
    let b1 = ((x >> 1) & 1) << 4;
    let b2 = ((x >> 2) & 1) << 3;
    let b3 = ((x >> 3) & 1) << 2;
    let b4 = ((x >> 4) & 1) << 1;
    let b5 = (x >> 5) & 1;
    b0 | b1 | b2 | b3 | b4 | b5
}

#[inline(always)]
pub const fn king_wen_partner(x: u8) -> u8 {
    let x6 = x & 0x3F;
    let r = rev6_bits(x6);
    if r != x6 {
        r
    } else {
        (!x6) & 0x3F
    }
}

#[inline(always)]
pub const fn yarrow_49stalk_3div(u4: u8) -> u8 {
    let u = (u4 & 0x0F) as u32;
    let splits = [
        (u & 3) + 1,
        (((u >> 2) & 1) * 2) + 1,
        (((u >> 3) & 1) * 2) + 1,
    ];
    let mut stalks = 49u32;
    let mut step = 0usize;
    while step < 3 {
        let left = splits[step];
        let right = stalks - 1 - left;
        let rem_l = ((left - 1) % 4) + 1;
        let rem_r = ((right - 1) % 4) + 1;
        stalks -= 1 + rem_l + rem_r;
        step += 1;
    }
    (stalks / 4) as u8
}

#[inline]
pub fn eval_kingwen_yarrow_scalar_scan(hex6: u8, u4: u8) -> u8 {
    let x = hex6 & 0x3F;
    let p = king_wen_partner(x);
    let mut orbit_id = 0u8;
    for idx in 0..32usize {
        let (a, b) = KING_WEN_PAIRS_32[idx];
        if a == x || a == p || b == x {
            orbit_id = (idx + 1) as u8;
            break;
        }
    }
    orbit_id.wrapping_add(yarrow_49stalk_3div(u4))
}

#[inline]
pub fn portable_tbl64_kingwen_yarrow_16(
    kw_lut64: &[u8; 64],
    yr_lut16: &[u8; 16],
    hex_idx16: &[u8; 16],
    yr_idx16: &[u8; 16],
    out16: &mut [u8; 16],
) {
    for lane in 0..16usize {
        let o = kw_lut64[(hex_idx16[lane] & 0x3F) as usize];
        let y = yr_lut16[(yr_idx16[lane] & 0x0F) as usize];
        out16[lane] = o.wrapping_add(y);
    }
}

#[inline]
pub fn fwht64_butterfly_inplace(v: &mut [i32; PROKV_HEAD_DIM]) {
    let mut h = 1usize;
    while h < PROKV_HEAD_DIM {
        let step = h << 1;
        let mut base = 0usize;
        while base < PROKV_HEAD_DIM {
            for j in 0..h {
                let x = v[base + j];
                let y = v[base + j + h];
                v[base + j] = x + y;
                v[base + j + h] = x - y;
            }
            base += step;
        }
        h = step;
    }
}

#[inline]
pub fn wht64_naive_matrix_control(src: &[i32; PROKV_HEAD_DIM], dst: &mut [i32; PROKV_HEAD_DIM]) {
    for r in 0..PROKV_HEAD_DIM {
        let mut acc: i32 = 0;
        for c in 0..PROKV_HEAD_DIM {
            if ((r & c).count_ones() & 1) == 0 {
                acc += src[c];
            } else {
                acc -= src[c];
            }
        }
        dst[r] = acc;
    }
}

#[inline]
pub fn apply_discrete_rope_64(vec_in: &[i32; PROKV_HEAD_DIM], pos: usize, vec_out: &mut [i32; PROKV_HEAD_DIM]) {
    for pair in 0..(PROKV_HEAD_DIM / 2) {
        let ang_idx = (pos.wrapping_mul(pair + 1)) & 7;
        let (cs, sn) = PYTHAG_ROPE_Q10[ang_idx];
        let x0 = vec_in[2 * pair];
        let x1 = vec_in[2 * pair + 1];
        vec_out[2 * pair] = (x0 * cs - x1 * sn) >> 10;
        vec_out[2 * pair + 1] = (x0 * sn + x1 * cs) >> 10;
    }
}

#[inline]
pub fn quant_dequant_int4_64(src: &[i32; PROKV_HEAD_DIM], deq_out: &mut [i32; PROKV_HEAD_DIM]) -> u64 {
    let mut max_abs: i32 = 1;
    for c in 0..PROKV_HEAD_DIM {
        let a = src[c].abs();
        if a > max_abs {
            max_abs = a;
        }
    }
    let step = ((max_abs + 6) / 7).max(1);
    let mut err_l1: u64 = 0;
    for c in 0..PROKV_HEAD_DIM {
        let q = ((src[c] + if src[c] >= 0 { step / 2 } else { -(step / 2) }) / step).clamp(-7, 7);
        let recon = q * step;
        deq_out[c] = recon;
        err_l1 += (src[c] - recon).unsigned_abs() as u64;
    }
    err_l1
}

pub struct Lab03Arena {
    pub kw_orbit_lut64: [u8; 64],
    pub kw_partner_lut64: [u8; 64],
    pub yarrow_lut16: [u8; 16],
    pub structural_offset_c: [i32; PROKV_HEAD_DIM],
    pub prerope_keys: Box<[[i16; PROKV_HEAD_DIM]; PROKV_SEQ_TOKENS]>,
    pub r19_hex_stream: [u8; R19_SWIZZLE_BATCH],
    pub r19_yr_stream: [u8; R19_SWIZZLE_BATCH],
}

impl Lab03Arena {
    pub fn new() -> Self {
        let mut kw_lut = [0u8; 64];
        let mut partner_lut = [0u8; 64];
        for (idx, &(a, b)) in KING_WEN_PAIRS_32.iter().enumerate() {
            let oid = (idx + 1) as u8;
            kw_lut[(a & 0x3F) as usize] = oid;
            kw_lut[(b & 0x3F) as usize] = oid;
            partner_lut[(a & 0x3F) as usize] = b & 0x3F;
            partner_lut[(b & 0x3F) as usize] = a & 0x3F;
        }
        let mut yr_lut = [0u8; 16];
        for u in 0u8..16 {
            yr_lut[u as usize] = yarrow_49stalk_3div(u);
        }
        let mut offset_c = [0i32; PROKV_HEAD_DIM];
        for c in 0..PROKV_HEAD_DIM {
            let sign = if (c * 7 + 3) % 3 == 0 { -1 } else { 1 };
            offset_c[c] = sign * (220 + ((c as i32 * 29) % 210));
        }
        let mut keys = Box::new([[0i16; PROKV_HEAD_DIM]; PROKV_SEQ_TOKENS]);
        let mut seed: u64 = 0x5110_0497_2612_1970;
        for t in 0..PROKV_SEQ_TOKENS {
            for c in 0..PROKV_HEAD_DIM {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let residual = (((seed & 0x3F) as i32) - 32) * 2;
                let needle_boost = if t == PROKV_NEEDLE_IDX {
                    if (c & 1) == 0 { 112 } else { -108 }
                } else {
                    0
                };
                keys[t][c] = (offset_c[c] + residual + needle_boost) as i16;
            }
        }
        let mut hex_s = [0u8; R19_SWIZZLE_BATCH];
        let mut yr_s = [0u8; R19_SWIZZLE_BATCH];
        for i in 0..R19_SWIZZLE_BATCH {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            hex_s[i] = (seed & 0x3F) as u8;
            yr_s[i] = ((seed >> 8) & 0x0F) as u8;
        }
        Self {
            kw_orbit_lut64: kw_lut,
            kw_partner_lut64: partner_lut,
            yarrow_lut16: yr_lut,
            structural_offset_c: offset_c,
            prerope_keys: keys,
            r19_hex_stream: hex_s,
            r19_yr_stream: yr_s,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Lab03AuditReport {
    pub dualrail_transitions_ok: usize,
    pub bet_q6_triples_ok: usize,
    pub geodesic_triples_6p6: usize,
    pub spec_rollbacks_exact: usize,
    pub prokv_err_cut_x100: u64,
    pub prokv_top1_idx: usize,
    pub closed_orbits: usize,
    pub rev6_orbits: usize,
    pub pal_not_orbits: usize,
    pub tbl_matches: usize,
    pub fwht_involution_ok: usize,
    pub yarrow_measure: [u32; 4],
    pub dualrail_fnv64: u64,
    pub kingwen_fnv64: u64,
}

pub fn run_lab03_full_audit(arena: &Lab03Arena) -> Lab03AuditReport {
    let mut rev_ok = 0usize;
    let mut dr_fnv: u64 = 0xCBF2_9CE4_8422_2325;
    for s6 in 0u8..64 {
        for d6 in 0u8..64 {
            let edge = DualRailQ6::new(s6, d6);
            let next = edge.advance();
            let unwound = next.rollback();
            if next.state() == (s6 ^ d6) && unwound == s6 {
                rev_ok += 1;
            }
            dr_fnv = (dr_fnv ^ (next.0 as u64)).wrapping_mul(0x1000_0000_01B3);
        }
    }

    let mut bet_equiv_ok = 0usize;
    let mut geodesic_triples = 0usize;
    for a in 0u8..64 {
        for b in 0u8..64 {
            let dab = (a ^ b).count_ones();
            for c in 0u8..64 {
                let dbc = (b ^ c).count_ones();
                let dac = (a ^ c).count_ones();
                let bitwise_bet = DualRailQ6::bet_q6(a, b, c);
                let hamming_geo = (dab + dbc) == dac;
                if bitwise_bet == hamming_geo {
                    bet_equiv_ok += 1;
                }
                if bitwise_bet {
                    geodesic_triples += 1;
                }
            }
        }
    }
    dr_fnv = fnv1a64_update(dr_fnv, &(geodesic_triples as u64).to_le_bytes());

    let committed_p = PROKV_GROUP_G * ((PROKV_SEQ_TOKENS - PROKV_RESIDUAL_R) / PROKV_GROUP_G);
    let mut base_slots = [0u8; PROKV_HEAD_DIM];
    for c in 0..PROKV_HEAD_DIM {
        base_slots[c] = ((arena.prerope_keys[committed_p][c] as i32 + 1024) as u8) & 0x3F;
    }
    let snapshot = base_slots;
    let mut spec_rollbacks_exact = 0usize;
    for r in 0..64usize {
        let mut edges = [DualRailQ6(0); PROKV_HEAD_DIM];
        for c in 0..PROKV_HEAD_DIM {
            let d6 = (((r * 13 + c * 7 + 5) as u8) & 0x3F) ^ (arena.kw_orbit_lut64[c] & 0x3F);
            let adv = DualRailQ6::new(base_slots[c], d6).advance();
            base_slots[c] = adv.state();
            edges[c] = adv;
        }
        for c in 0..PROKV_HEAD_DIM {
            base_slots[c] = edges[c].rollback();
        }
        if base_slots == snapshot {
            spec_rollbacks_exact += 1;
        }
    }

    let mut c_hat = [0i32; PROKV_HEAD_DIM];
    for t in 0..PROKV_PREFILL_MEAN_CHUNK {
        for c in 0..PROKV_HEAD_DIM {
            c_hat[c] += arena.prerope_keys[t][c] as i32;
        }
    }
    for c in 0..PROKV_HEAD_DIM {
        c_hat[c] >>= 8;
    }

    let mut q_pre = [0i32; PROKV_HEAD_DIM];
    for c in 0..PROKV_HEAD_DIM {
        q_pre[c] = (arena.prerope_keys[PROKV_NEEDLE_IDX][c] as i32) - c_hat[c];
    }
    let mut q_rot = [0i32; PROKV_HEAD_DIM];
    apply_discrete_rope_64(&q_pre, PROKV_NEEDLE_IDX, &mut q_rot);

    let mut uncentered_err_total: u64 = 0;
    let mut prokv_err_total: u64 = 0;
    let mut best_score: i64 = i64::MIN;
    let mut best_idx: usize = 0;
    for t in (PROKV_SEQ_TOKENS - 256)..PROKV_SEQ_TOKENS {
        let mut k_raw = [0i32; PROKV_HEAD_DIM];
        for c in 0..PROKV_HEAD_DIM {
            k_raw[c] = arena.prerope_keys[t][c] as i32;
        }
        let mut k_rot = [0i32; PROKV_HEAD_DIM];
        apply_discrete_rope_64(&k_raw, t, &mut k_rot);
        let mut rot_c = [0i32; PROKV_HEAD_DIM];
        apply_discrete_rope_64(&c_hat, t, &mut rot_c);

        let mut u_wht = k_rot;
        fwht64_butterfly_inplace(&mut u_wht);
        let mut u_deq = [0i32; PROKV_HEAD_DIM];
        uncentered_err_total += quant_dequant_int4_64(&u_wht, &mut u_deq);

        let mut p_res = [0i32; PROKV_HEAD_DIM];
        for c in 0..PROKV_HEAD_DIM {
            p_res[c] = k_rot[c] - rot_c[c];
        }
        let mut p_wht = p_res;
        fwht64_butterfly_inplace(&mut p_wht);
        let mut p_deq = [0i32; PROKV_HEAD_DIM];
        prokv_err_total += quant_dequant_int4_64(&p_wht, &mut p_deq);
        fwht64_butterfly_inplace(&mut p_deq);
        let mut score: i64 = 0;
        for c in 0..PROKV_HEAD_DIM {
            score += ((p_deq[c] >> 6) as i64) * (q_rot[c] as i64);
        }
        if score > best_score {
            best_score = score;
            best_idx = t;
        }
    }
    let err_cut_x100 = (uncentered_err_total * 100) / prokv_err_total.max(1);
    dr_fnv = fnv1a64_update(dr_fnv, &uncentered_err_total.to_le_bytes());
    dr_fnv = fnv1a64_update(dr_fnv, &prokv_err_total.to_le_bytes());
    dr_fnv = fnv1a64_update(dr_fnv, &(best_idx as u64).to_le_bytes());

    let mut orbit_counts = [0u8; 33];
    let mut rev_pairs = 0usize;
    let mut pal_not_pairs = 0usize;
    for x in 0u8..64 {
        let oid = arena.kw_orbit_lut64[x as usize];
        if oid >= 1 && oid <= 32 {
            orbit_counts[oid as usize] += 1;
        }
        let p = king_wen_partner(x);
        if p == arena.kw_partner_lut64[x as usize] {
            if rev6_bits(x) != x {
                rev_pairs += 1;
            } else {
                pal_not_pairs += 1;
            }
        }
    }
    let mut closed_orbits = 0usize;
    for oid in 1..=32 {
        if orbit_counts[oid] == 2 {
            closed_orbits += 1;
        }
    }

    let mut tbl_matches = 0usize;
    let mut kw_fnv: u64 = 0xCBF2_9CE4_8422_2325;
    let mut blk_hex = [0u8; 16];
    let mut blk_yr = [0u8; 16];
    let mut blk_out = [0u8; 16];
    let mut base = 0usize;
    while base < R19_SWIZZLE_BATCH {
        blk_hex.copy_from_slice(&arena.r19_hex_stream[base..base + 16]);
        blk_yr.copy_from_slice(&arena.r19_yr_stream[base..base + 16]);
        portable_tbl64_kingwen_yarrow_16(
            &arena.kw_orbit_lut64,
            &arena.yarrow_lut16,
            &blk_hex,
            &blk_yr,
            &mut blk_out,
        );
        for lane in 0..16usize {
            if blk_out[lane] == eval_kingwen_yarrow_scalar_scan(blk_hex[lane], blk_yr[lane]) {
                tbl_matches += 1;
            }
        }
        kw_fnv = fnv1a64_update(kw_fnv, &blk_out);
        base += 16;
    }

    let mut chan_orig = [0i32; PROKV_HEAD_DIM];
    let mut chan_swiz = [0i32; PROKV_HEAD_DIM];
    for c in 0..PROKV_HEAD_DIM {
        chan_orig[c] = (arena.prerope_keys[PROKV_NEEDLE_IDX][c] as i32) - arena.structural_offset_c[c];
    }
    for c in 0..PROKV_HEAD_DIM {
        chan_swiz[c] = chan_orig[arena.kw_partner_lut64[c] as usize];
    }
    let mut chan_wht = chan_swiz;
    fwht64_butterfly_inplace(&mut chan_wht);
    let mut chan_inv = chan_wht;
    fwht64_butterfly_inplace(&mut chan_inv);
    let mut fwht_involution_ok = 0usize;
    for c in 0..PROKV_HEAD_DIM {
        if (chan_inv[arena.kw_partner_lut64[c] as usize] >> 6) == chan_orig[c] {
            fwht_involution_ok += 1;
        }
    }
    kw_fnv = fnv1a64_update(kw_fnv, &(fwht_involution_ok as u64).to_le_bytes());

    let mut hist = [0u32; 4];
    for u in 0u8..16 {
        let y = arena.yarrow_lut16[u as usize];
        if y >= 6 && y <= 9 {
            hist[(y - 6) as usize] += 1;
        }
    }
    let mut budget_level: i32 = 96;
    for step in 0..256usize {
        let y = arena.yarrow_lut16[step & 0x0F];
        if y == 9 {
            budget_level = (budget_level - 3).max(16);
        } else if y == 6 {
            budget_level = (budget_level + 1).min(128);
        }
    }
    kw_fnv = fnv1a64_update(kw_fnv, &(budget_level as i64 as u64).to_le_bytes());

    Lab03AuditReport {
        dualrail_transitions_ok: rev_ok,
        bet_q6_triples_ok: bet_equiv_ok,
        geodesic_triples_6p6: geodesic_triples,
        spec_rollbacks_exact,
        prokv_err_cut_x100: err_cut_x100,
        prokv_top1_idx: best_idx,
        closed_orbits,
        rev6_orbits: rev_pairs / 2,
        pal_not_orbits: pal_not_pairs / 2,
        tbl_matches,
        fwht_involution_ok,
        yarrow_measure: hist,
        dualrail_fnv64: dr_fnv,
        kingwen_fnv64: kw_fnv,
    }
}

pub fn compute_v10_continuum(
    sl2_tree_p32: u32,
    sl2_listen_p32: u32,
    sl2_silent_p32: u32,
    sl2_unw_p32: u32,
    dr_fnv: u64,
    kw_fnv: u64,
) -> u64 {
    let mut v10: u64 = 0xCBF2_9CE4_8422_2325;
    v10 = fnv1a64_update(v10, &sl2_tree_p32.to_le_bytes());
    v10 = fnv1a64_update(v10, &sl2_listen_p32.to_le_bytes());
    v10 = fnv1a64_update(v10, &sl2_silent_p32.to_le_bytes());
    v10 = fnv1a64_update(v10, &sl2_unw_p32.to_le_bytes());
    v10 = fnv1a64_update(v10, &dr_fnv.to_le_bytes());
    v10 = fnv1a64_update(v10, &kw_fnv.to_le_bytes());
    v10
}

// --- 3 A1-B-A2 Benchmark Kernels for Lab L3 (T497) ---
pub fn bench_r1_draft_kv_clone_control(arena: &Lab03Arena) -> u64 {
    let mut buf = [[0i16; PROKV_HEAD_DIM]; 256];
    buf.copy_from_slice(&arena.prerope_keys[0..256]);
    let mut acc: u64 = 0;
    for r in 0..32usize {
        let backup = opaque_id(buf);
        for m in 0..4usize {
            for c in 0..PROKV_HEAD_DIM {
                buf[252 + m][c] ^= ((r * 13 + c) as i16) & 0x3F;
            }
        }
        buf = opaque_id(backup);
        acc = acc.wrapping_add(buf[252][(r * 3) & 63] as u16 as u64);
    }
    acc
}

pub fn bench_r1_dualrail_xor_rollback_fastpath(arena: &Lab03Arena) -> u64 {
    let mut slots = [0u8; PROKV_HEAD_DIM];
    for c in 0..PROKV_HEAD_DIM {
        slots[c] = (arena.prerope_keys[252][c] as u8) & 0x3F;
    }
    let mut acc: u64 = 0;
    for r in 0..32usize {
        let mut edges = [DualRailQ6(0); PROKV_HEAD_DIM];
        for c in 0..PROKV_HEAD_DIM {
            let d = ((r * 13 + c) as u8) & 0x3F;
            let adv = DualRailQ6::new(slots[c], d).advance();
            slots[c] = adv.state();
            edges[c] = adv;
        }
        for c in 0..PROKV_HEAD_DIM {
            slots[c] = edges[c].rollback();
        }
        acc = acc.wrapping_add(slots[(r * 3) & 63] as u64);
    }
    acc
}

pub fn bench_r2_wht64_naive_matrix_control(arena: &Lab03Arena) -> i64 {
    let mut src = [0i32; PROKV_HEAD_DIM];
    let mut dst = [0i32; PROKV_HEAD_DIM];
    let mut acc: i64 = 0;
    for t in 0..16usize {
        for c in 0..PROKV_HEAD_DIM {
            src[c] = arena.prerope_keys[t][c] as i32;
        }
        wht64_naive_matrix_control(&src, &mut dst);
        acc += dst[t & 63] as i64;
    }
    acc
}

pub fn bench_r2_fwht64_butterfly_fastpath(arena: &Lab03Arena) -> i64 {
    let mut buf = [0i32; PROKV_HEAD_DIM];
    let mut acc: i64 = 0;
    for t in 0..16usize {
        for c in 0..PROKV_HEAD_DIM {
            buf[c] = arena.prerope_keys[t][c] as i32;
        }
        fwht64_butterfly_inplace(&mut buf);
        acc += buf[t & 63] as i64;
    }
    acc
}

pub fn bench_r3_kingwen_scalar_scan_control(arena: &Lab03Arena) -> u64 {
    let mut sum: u64 = 0;
    for i in 0..R19_SWIZZLE_BATCH {
        sum += eval_kingwen_yarrow_scalar_scan(arena.r19_hex_stream[i], arena.r19_yr_stream[i]) as u64;
    }
    sum
}

pub fn bench_r3_kingwen_tbl64_fastpath(arena: &Lab03Arena) -> u64 {
    let mut sum: u64 = 0;
    let mut bh = [0u8; 16];
    let mut by = [0u8; 16];
    let mut bo = [0u8; 16];
    let mut i = 0usize;
    while i < R19_SWIZZLE_BATCH {
        bh.copy_from_slice(&arena.r19_hex_stream[i..i + 16]);
        by.copy_from_slice(&arena.r19_yr_stream[i..i + 16]);
        portable_tbl64_kingwen_yarrow_16(&arena.kw_orbit_lut64, &arena.yarrow_lut16, &bh, &by, &mut bo);
        for lane in 0..16 {
            sum += bo[lane] as u64;
        }
        i += 16;
    }
    sum
}
