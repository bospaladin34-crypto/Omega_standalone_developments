// =============================================================================
// subpixel.rs - ISO/TR 11548-1 2x4 Dual-TrueColor Braille, Globally-Optimal MSE
// 2x2 16-Glyph Quadrant Mosaic, 1x2 Half-Block, and Bayer 4x4 Dither Kernels
// =============================================================================

// Exact 16-entry Unicode Quadrant Mosaic table for 4-bit mask (bit0=TL, bit1=TR, bit2=BL, bit3=BR)
pub static QUADRANT_CHARS: [char; 16] = [
    ' ',        // 0b0000
    '\u{2598}', // 0b0001 UL
    '\u{259D}', // 0b0010 UR
    '\u{2580}', // 0b0011 Upper half
    '\u{2596}', // 0b0100 LL
    '\u{258C}', // 0b0101 Left half
    '\u{259E}', // 0b0110 UL + LR
    '\u{259B}', // 0b0111 UL + UR + LL
    '\u{2597}', // 0b1000 LR
    '\u{259A}', // 0b1001 UL + LR diagonal
    '\u{2590}', // 0b1010 Right half
    '\u{259C}', // 0b1011 UL + UR + LR
    '\u{2584}', // 0b1100 Lower half
    '\u{2599}', // 0b1101 UL + LL + LR
    '\u{259F}', // 0b1110 UR + LL + LR
    '\u{2588}', // 0b1111 Full block
];

// ISO/TR 11548-1 2x4 Braille dot bitmasks indexed by [dy * 2 + dx] for dy in 0..4, dx in 0..2:
//   (0,0)->0x01  (1,0)->0x08
//   (0,1)->0x02  (1,1)->0x10
//   (0,2)->0x04  (1,2)->0x20
//   (0,3)->0x40  (1,3)->0x80
pub static BRAILLE_DOT_BITS: [u8; 8] = [
    0x01, 0x08,
    0x02, 0x10,
    0x04, 0x20,
    0x40, 0x80,
];

pub static BAYER_4X4: [[i16; 4]; 4] = [
    [-15,   1, -11,   5],
    [  9,  -7,  13,  -3],
    [-13,   3, -15,   1],
    [ 11,  -5,   7,  -9],
];

#[inline]
pub fn rgb_to_luma_u8(r: u8, g: u8, b: u8) -> u8 {
    ((54u32 * (r as u32) + 183u32 * (g as u32) + 19u32 * (b as u32) + 128u32) >> 8) as u8
}

#[inline]
pub fn braille_char_from_mask(mask: u8) -> char {
    // U+2800..=U+28FF is strictly valid Unicode scalar space
    let cp = 0x2800u32 + (mask as u32);
    assert!(cp >= 0x2800 && cp <= 0x28FF);
    char::from_u32(cp).unwrap_or(' ')
}

/// Quantizes a 2x4 RGB patch (8 pixels) into an ISO Braille character + optimal
/// 2-means Foreground & Background 24-bit TrueColor pair.
#[inline]
pub fn quantize_braille_2x4(
    rgb8: &[[u8; 3]; 8],
    grad8: &[u8; 8],
    dither_enable: bool,
    cell_x: usize,
    cell_y: usize,
    bg_dim_scale_q8: u16,
) -> (char, [u8; 3], [u8; 3], u8) {
    quantize_braille_2x4_temporal(
        rgb8,
        grad8,
        dither_enable,
        cell_x,
        cell_y,
        bg_dim_scale_q8,
        None,
    )
}

#[inline]
pub fn quantize_braille_2x4_temporal(
    rgb8: &[[u8; 3]; 8],
    grad8: &[u8; 8],
    dither_enable: bool,
    cell_x: usize,
    cell_y: usize,
    bg_dim_scale_q8: u16,
    prev_ch: Option<char>,
) -> (char, [u8; 3], [u8; 3], u8) {
    assert!(bg_dim_scale_q8 <= 256);

    let mut lum = [0i32; 8];
    let mut l_min = 255i32;
    let mut l_max = 0i32;
    let mut l_sum = 0i32;
    let mut max_grad = 0u8;

    let mut i = 0usize;
    while i < 8 {
        let base_l = rgb_to_luma_u8(rgb8[i][0], rgb8[i][1], rgb8[i][2]) as i32;
        let g = grad8[i];
        if g > max_grad {
            max_grad = g;
        }
        let dither = if dither_enable {
            let dx = (cell_x * 2 + (i & 1)) & 3;
            let dy = (cell_y * 4 + (i >> 1)) & 3;
            BAYER_4X4[dy][dx] as i32
        } else {
            0
        };
        let lv = (base_l + dither).clamp(0, 255);
        lum[i] = lv;
        if lv < l_min {
            l_min = lv;
        }
        if lv > l_max {
            l_max = lv;
        }
        l_sum += lv;
        i += 1;
    }

    let span = l_max - l_min;
    // Flat region: avoid speckled dot noise when all 8 subpixels match closely
    if span <= 8 && max_grad <= 16 {
        let mut sr = 0u32;
        let mut sg = 0u32;
        let mut sb = 0u32;
        let mut k = 0usize;
        while k < 8 {
            sr += rgb8[k][0] as u32;
            sg += rgb8[k][1] as u32;
            sb += rgb8[k][2] as u32;
            k += 1;
        }
        let avg = [((sr + 4) >> 3) as u8, ((sg + 4) >> 3) as u8, ((sb + 4) >> 3) as u8];
        if l_sum >= 8 * 28 {
            // Use solid Braille 0xFF when pure foreground stipple is desired, or space with exact bg
            if bg_dim_scale_q8 >= 240 {
                return (' ', avg, avg, max_grad);
            } else {
                let bg = [
                    (((avg[0] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
                    (((avg[1] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
                    (((avg[2] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
                ];
                return (braille_char_from_mask(0xFF), avg, bg, max_grad);
            }
        } else {
            let bg = [
                (((avg[0] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
                (((avg[1] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
                (((avg[2] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
            ];
            return (' ', avg, bg, max_grad);
        }
    }

    // Hybrid mid-range + mean threshold keeps thin bright lines & crisp dark crevices intact
    let mean = l_sum >> 3;
    let mid = (l_min + l_max) >> 1;
    let thresh = (mean + mid) >> 1;

    let mut mask = 0u8;
    let mut fg_r = 0u32;
    let mut fg_g = 0u32;
    let mut fg_b = 0u32;
    let mut fg_n = 0u32;
    let mut bg_r = 0u32;
    let mut bg_g = 0u32;
    let mut bg_b = 0u32;
    let mut bg_n = 0u32;

    let mut j = 0usize;
    while j < 8 {
        if lum[j] >= thresh {
            mask |= BRAILLE_DOT_BITS[j];
            fg_r += rgb8[j][0] as u32;
            fg_g += rgb8[j][1] as u32;
            fg_b += rgb8[j][2] as u32;
            fg_n += 1;
        } else {
            bg_r += rgb8[j][0] as u32;
            bg_g += rgb8[j][1] as u32;
            bg_b += rgb8[j][2] as u32;
            bg_n += 1;
        }
        j += 1;
    }

    let fg = if fg_n > 0 {
        [
            ((fg_r + (fg_n >> 1)) / fg_n) as u8,
            ((fg_g + (fg_n >> 1)) / fg_n) as u8,
            ((fg_b + (fg_n >> 1)) / fg_n) as u8,
        ]
    } else {
        rgb8[0]
    };

    let raw_bg = if bg_n > 0 {
        [
            ((bg_r + (bg_n >> 1)) / bg_n) as u8,
            ((bg_g + (bg_n >> 1)) / bg_n) as u8,
            ((bg_b + (bg_n >> 1)) / bg_n) as u8,
        ]
    } else {
        fg
    };

    let bg = [
        (((raw_bg[0] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
        (((raw_bg[1] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
        (((raw_bg[2] as u32) * (bg_dim_scale_q8 as u32)) >> 8) as u8,
    ];

    if let Some(pch) = prev_ch {
        let pu = pch as u32;
        let p_mask_opt = if pch == ' ' {
            Some(0u8)
        } else if pu >= 0x2800 && pu <= 0x28FF {
            Some((pu - 0x2800) as u8)
        } else {
            None
        };
        if let Some(pm) = p_mask_opt {
            if max_grad <= 32 && (mask ^ pm).count_ones() <= 1 {
                mask = pm;
            }
        }
    }

    let ch = if mask == 0 { ' ' } else { braille_char_from_mask(mask) };
    (ch, fg, bg, max_grad)
}

/// Globally optimal 2-cluster RGB MSE solver over all 8 non-redundant partitions
/// of a 2x2 pixel block -> exact 16-glyph Unicode Quadrant Mosaic character.
#[inline]
pub fn quantize_quadrant_2x2_optimal(rgb4: &[[u8; 3]; 4]) -> (char, [u8; 3], [u8; 3]) {
    quantize_quadrant_2x2_temporal(rgb4, None)
}

#[inline]
pub fn quantize_quadrant_2x2_temporal(
    rgb4: &[[u8; 3]; 4],
    prev_ch: Option<char>,
) -> (char, [u8; 3], [u8; 3]) {
    // Partition 0 (all bg) first
    let sum_r = (rgb4[0][0] as u32) + (rgb4[1][0] as u32) + (rgb4[2][0] as u32) + (rgb4[3][0] as u32);
    let sum_g = (rgb4[0][1] as u32) + (rgb4[1][1] as u32) + (rgb4[2][1] as u32) + (rgb4[3][1] as u32);
    let sum_b = (rgb4[0][2] as u32) + (rgb4[1][2] as u32) + (rgb4[2][2] as u32) + (rgb4[3][2] as u32);
    let mean_all = [((sum_r + 2) >> 2) as u8, ((sum_g + 2) >> 2) as u8, ((sum_b + 2) >> 2) as u8];

    let mut best_err = 0u32;
    let mut p = 0usize;
    while p < 4 {
        let dr = (rgb4[p][0] as i32) - (mean_all[0] as i32);
        let dg = (rgb4[p][1] as i32) - (mean_all[1] as i32);
        let db = (rgb4[p][2] as i32) - (mean_all[2] as i32);
        best_err += (dr * dr * 2 + dg * dg * 4 + db * db) as u32;
        p += 1;
    }
    if best_err == 0 {
        return (' ', mean_all, mean_all);
    }
    if prev_ch == Some(' ') || prev_ch == Some('\u{2588}') {
        best_err = (best_err * 218) >> 8;
    }

    let mut best_mask = 0usize;
    let mut best_fg = mean_all;
    let mut best_bg = mean_all;

    // Evaluate masks 1..=7 (masks 8..=14 are exact complements of 7..=1)
    let mut m = 1usize;
    while m < 8 {
        let mut fr = 0u32;
        let mut fg = 0u32;
        let mut fb = 0u32;
        let mut fn_c = 0u32;
        let mut k = 0usize;
        while k < 4 {
            if ((m >> k) & 1) != 0 {
                fr += rgb4[k][0] as u32;
                fg += rgb4[k][1] as u32;
                fb += rgb4[k][2] as u32;
                fn_c += 1;
            }
            k += 1;
        }
        let bn_c = 4 - fn_c;
        assert!(fn_c >= 1 && bn_c >= 1);
        let br = sum_r - fr;
        let bg = sum_g - fg;
        let bb = sum_b - fb;

        let c_fg = [
            ((fr + (fn_c >> 1)) / fn_c) as u8,
            ((fg + (fn_c >> 1)) / fn_c) as u8,
            ((fb + (fn_c >> 1)) / fn_c) as u8,
        ];
        let c_bg = [
            ((br + (bn_c >> 1)) / bn_c) as u8,
            ((bg + (bn_c >> 1)) / bn_c) as u8,
            ((bb + (bn_c >> 1)) / bn_c) as u8,
        ];

        let mut err = 0u32;
        let mut q = 0usize;
        while q < 4 {
            let ref_c = if ((m >> q) & 1) != 0 { c_fg } else { c_bg };
            let dr = (rgb4[q][0] as i32) - (ref_c[0] as i32);
            let dg = (rgb4[q][1] as i32) - (ref_c[1] as i32);
            let db = (rgb4[q][2] as i32) - (ref_c[2] as i32);
            err += (dr * dr * 2 + dg * dg * 4 + db * db) as u32;
            q += 1;
        }

        let cand_pos = QUADRANT_CHARS[m];
        let cand_neg = QUADRANT_CHARS[(!m) & 0x0F];
        if let Some(pch) = prev_ch {
            if pch == cand_pos || pch == cand_neg {
                err = (err * 218) >> 8;
            }
        }
        if err < best_err {
            best_err = err;
            // Canonicalize so foreground is always the brighter cluster (crisper terminal glyph rendering)
            let l_fg = rgb_to_luma_u8(c_fg[0], c_fg[1], c_fg[2]);
            let l_bg = rgb_to_luma_u8(c_bg[0], c_bg[1], c_bg[2]);
            if l_fg >= l_bg {
                best_mask = m;
                best_fg = c_fg;
                best_bg = c_bg;
            } else {
                best_mask = (!m) & 0x0F;
                best_fg = c_bg;
                best_bg = c_fg;
            }
        }
        m += 1;
    }

    assert!(best_mask < 16);
    (QUADRANT_CHARS[best_mask], best_fg, best_bg)
}
