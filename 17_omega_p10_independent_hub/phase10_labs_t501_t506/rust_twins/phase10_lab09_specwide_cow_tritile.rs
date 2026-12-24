#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase10Lab09_SpecWideCowTriTile.lean`
//! Mainline Allocation: Track T503 / CHAIN 517 (Phase X Track 51: Speculate-Wide CoW + Tri-Tile Co-Op + 0xfc Mask)

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolSideEffectClass {
    PureIdempotentRead,
    StatefulWriteDeferred,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SpecWideDecision {
    LaunchCowBranch(u8),
    BlockStatefulWrite,
}

#[inline]
pub const fn admit_specwide_candidate(cls: ToolSideEffectClass, branch_slot: u8) -> SpecWideDecision {
    match cls {
        ToolSideEffectClass::PureIdempotentRead => SpecWideDecision::LaunchCowBranch(branch_slot & 3),
        ToolSideEffectClass::StatefulWriteDeferred => SpecWideDecision::BlockStatefulWrite,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CowArena4 {
    pub committed_base: [u64; 8],
    pub scratch: [[u64; 8]; 4],
    pub dirty_mask: u8,
}

impl CowArena4 {
    #[inline]
    pub const fn new(seed_base: [u64; 8]) -> Self {
        Self {
            committed_base: seed_base,
            scratch: [[0u64; 8]; 4],
            dirty_mask: 0,
        }
    }

    #[inline]
    pub const fn read_branch(&self, branch: usize, word: usize) -> u64 {
        let b = branch & 3;
        let w = word & 7;
        if (self.dirty_mask & (1u8 << b)) != 0 {
            self.scratch[b][w]
        } else {
            self.committed_base[w]
        }
    }

    #[inline]
    pub fn write_branch(&mut self, branch: usize, vals: [u64; 8]) {
        let b = branch & 3;
        self.scratch[b] = vals;
        self.dirty_mask |= 1u8 << b;
    }

    #[inline]
    pub fn commit_winner_o1(&mut self, winner: usize) {
        let b = winner & 3;
        if (self.dirty_mask & (1u8 << b)) != 0 {
            self.committed_base = self.scratch[b];
        }
        self.kalachakra_lifo_wipe();
    }

    #[inline]
    pub fn kalachakra_lifo_wipe(&mut self) {
        // LIFO zero-remanence wipe: b3 -> b2 -> b1 -> b0
        let mut idx = 4usize;
        while idx > 0 {
            idx -= 1;
            let mut w = 0usize;
            while w < 8 {
                self.scratch[idx][w] = 0;
                w += 1;
            }
            self.dirty_mask &= !(1u8 << idx);
        }
    }

    #[inline]
    pub const fn remanence_or(&self) -> u64 {
        let mut acc = self.dirty_mask as u64;
        let mut b = 0usize;
        while b < 4 {
            let mut w = 0usize;
            while w < 8 {
                acc |= self.scratch[b][w];
                w += 1;
            }
            b += 1;
        }
        acc
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SiliconTileTarget {
    CpuSmmlaOoo,
    Tpu19788Int8,
    Pvr19789PassiveCoupled,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TriTileSplit {
    pub cpu_smmla_tiles: u32,
    pub tpu_19788_tiles: u32,
    pub pvr_19789_tiles: u32,
}

#[inline]
pub const fn route_tile_target(tile_idx: u32, tpu_ok: bool, pvr_coupled_ready: bool) -> SiliconTileTarget {
    if pvr_coupled_ready && (tile_idx % 8 == 7) {
        SiliconTileTarget::Pvr19789PassiveCoupled
    } else if tpu_ok && (tile_idx % 4 == 3) {
        SiliconTileTarget::Tpu19788Int8
    } else {
        SiliconTileTarget::CpuSmmlaOoo
    }
}

#[inline]
pub const fn schedule_tri_tiles(total_tiles: u32, tpu_ok: bool, pvr_ok: bool, vk_plugin_off: bool) -> TriTileSplit {
    let mut cpu = 0u32;
    let mut tpu = 0u32;
    let mut pvr = 0u32;
    let pvr_ready = pvr_ok && vk_plugin_off;
    let mut i = 0u32;
    while i < total_tiles {
        match route_tile_target(i, tpu_ok, pvr_ready) {
            SiliconTileTarget::CpuSmmlaOoo => cpu += 1,
            SiliconTileTarget::Tpu19788Int8 => tpu += 1,
            SiliconTileTarget::Pvr19789PassiveCoupled => pvr += 1,
        }
        i += 1;
    }
    TriTileSplit {
        cpu_smmla_tiles: cpu,
        tpu_19788_tiles: tpu,
        pvr_19789_tiles: pvr,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TileAcc2 {
    pub acc0: i64,
    pub acc1: i64,
}

#[inline]
pub const fn merge_tile_acc2(x: TileAcc2, y: TileAcc2) -> TileAcc2 {
    TileAcc2 {
        acc0: x.acc0.wrapping_add(y.acc0),
        acc1: x.acc1.wrapping_add(y.acc1),
    }
}

#[inline]
pub const fn select_coresident_mask(mask_ooo_pool: u32, mask_3c_safe: u32) -> u32 {
    if mask_ooo_pool.count_ones() >= 5 {
        mask_ooo_pool
    } else {
        mask_3c_safe
    }
}

pub fn self_verify_phase10_lab09_twin() -> u64 {
    let mut fnv: u64 = 0xCBF2_9CE4_8422_2325;

    // PXL-17..PXL-20: SpecWide CoW Isolation, Stateful Block, O(1) Commit & Kalachakra 0-Remanence
    let mut slot = 0u8;
    while slot < 16 {
        assert!(admit_specwide_candidate(ToolSideEffectClass::StatefulWriteDeferred, slot) == SpecWideDecision::BlockStatefulWrite);
        assert!(admit_specwide_candidate(ToolSideEffectClass::PureIdempotentRead, slot) == SpecWideDecision::LaunchCowBranch(slot & 3));
        slot += 1;
    }

    let base = [11u64, 22, 33, 44, 55, 66, 77, 88];
    let mut arena = CowArena4::new(base);
    arena.write_branch(1, [101, 102, 103, 104, 105, 106, 107, 108]);
    arena.write_branch(3, [301, 302, 303, 304, 305, 306, 307, 308]);
    assert!(arena.committed_base == base);
    assert!(arena.read_branch(0, 0) == 11);
    assert!(arena.read_branch(2, 7) == 88);
    assert!(arena.read_branch(1, 0) == 101);
    assert!(arena.read_branch(3, 7) == 308);
    arena.commit_winner_o1(3);
    assert!(arena.committed_base[0] == 301 && arena.committed_base[7] == 308);
    assert!(arena.remanence_or() == 0);

    // PXL-21..PXL-23: Tri-Tile Partition Conservation, :19789 Offline Zero-Offload & 0-ULP Associative Merge
    let mut n = 0u32;
    while n <= 128 {
        let s_all = schedule_tri_tiles(n, true, true, true);
        assert!(s_all.cpu_smmla_tiles + s_all.tpu_19788_tiles + s_all.pvr_19789_tiles == n);
        let s_no_pvr = schedule_tri_tiles(n, true, false, true);
        assert!(s_no_pvr.pvr_19789_tiles == 0);
        assert!(s_no_pvr.cpu_smmla_tiles + s_no_pvr.tpu_19788_tiles == n);
        let s_vk_on = schedule_tri_tiles(n, true, true, false);
        assert!(s_vk_on.pvr_19789_tiles == 0);
        fnv = (fnv ^ ((s_all.cpu_smmla_tiles as u64) << 16) ^ ((s_all.tpu_19788_tiles as u64) << 8) ^ (s_all.pvr_19789_tiles as u64))
            .wrapping_mul(0x1000_0000_01B3);
        n += 1;
    }

    let mut seq = TileAcc2 { acc0: 0, acc1: 0 };
    let mut cpu_acc = TileAcc2 { acc0: 0, acc1: 0 };
    let mut tpu_acc = TileAcc2 { acc0: 0, acc1: 0 };
    let mut pvr_acc = TileAcc2 { acc0: 0, acc1: 0 };
    let mut t = 0u32;
    while t < 128 {
        let item = TileAcc2 {
            acc0: ((t as i64) * 37 + 19) ^ 0x5A5,
            acc1: ((t as i64) * 53 - 41) ^ 0x3C3,
        };
        seq = merge_tile_acc2(seq, item);
        match route_tile_target(t, true, true) {
            SiliconTileTarget::CpuSmmlaOoo => cpu_acc = merge_tile_acc2(cpu_acc, item),
            SiliconTileTarget::Tpu19788Int8 => tpu_acc = merge_tile_acc2(tpu_acc, item),
            SiliconTileTarget::Pvr19789PassiveCoupled => pvr_acc = merge_tile_acc2(pvr_acc, item),
        }
        t += 1;
    }
    let tri_merged = merge_tile_acc2(merge_tile_acc2(cpu_acc, tpu_acc), pvr_acc);
    assert!(tri_merged == seq);
    fnv = (fnv ^ (tri_merged.acc0 as u64)).wrapping_mul(0x1000_0000_01B3);
    fnv = (fnv ^ (tri_merged.acc1 as u64)).wrapping_mul(0x1000_0000_01B3);

    // PXL-24: AgentXPU 0xfc OoO Pool Co-Resident Mask Alignment
    assert!(select_coresident_mask(0xFC, 0xE0) == 0xFC);
    assert!(select_coresident_mask(0x78, 0x70) == 0x70);
    fnv ^ 0xFC00_5109_2120_1747
}
