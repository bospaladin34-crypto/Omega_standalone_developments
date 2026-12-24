#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Differential `#![no_std]` Zero-Float Rust Twin for `Phase10Lab10_EasyProverSuperAnalysis.lean`
//! Mainline Allocation: Track T504 / CHAIN 518 (Phase X Track 52: EasyProver-Pocket + Super-Analysis Guard Synthesis)

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ProofNodeTag {
    VerifiedLeafTrue,
    VerifiedLeafFalse,
    UnprovedHole,
    ConjAnd { left: u8, right: u8 },
}

#[derive(Clone, Copy)]
pub struct StaticProofDag16 {
    pub nodes: [ProofNodeTag; 16],
    pub count: usize,
    pub root: usize,
}

impl StaticProofDag16 {
    #[inline]
    pub const fn eval_node(&self, idx: usize, depth_fuel: usize) -> bool {
        if idx >= self.count || depth_fuel == 0 {
            return false;
        }
        match self.nodes[idx] {
            ProofNodeTag::VerifiedLeafTrue => true,
            ProofNodeTag::VerifiedLeafFalse | ProofNodeTag::UnprovedHole => false,
            ProofNodeTag::ConjAnd { left, right } => {
                self.eval_node(left as usize, depth_fuel - 1)
                    && self.eval_node(right as usize, depth_fuel - 1)
            }
        }
    }

    #[inline]
    pub const fn has_unproved_hole(&self, idx: usize, depth_fuel: usize) -> bool {
        if idx >= self.count || depth_fuel == 0 {
            return true;
        }
        match self.nodes[idx] {
            ProofNodeTag::VerifiedLeafTrue | ProofNodeTag::VerifiedLeafFalse => false,
            ProofNodeTag::UnprovedHole => true,
            ProofNodeTag::ConjAnd { left, right } => {
                self.has_unproved_hole(left as usize, depth_fuel - 1)
                    || self.has_unproved_hole(right as usize, depth_fuel - 1)
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct CongruenceUnionFind16 {
    pub parent: [u8; 16],
}

impl CongruenceUnionFind16 {
    #[inline]
    pub const fn new() -> Self {
        Self {
            parent: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        }
    }

    #[inline]
    pub fn find(&self, mut x: u8) -> u8 {
        let mut steps = 0usize;
        while steps < 16 {
            let p = self.parent[(x & 15) as usize];
            if p == (x & 15) {
                return p;
            }
            x = p;
            steps += 1;
        }
        x & 15
    }

    #[inline]
    pub fn union_equiv(&mut self, a: u8, b: u8) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            if ra < rb {
                self.parent[rb as usize] = ra;
            } else {
                self.parent[ra as usize] = rb;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Poly3I64 {
    pub c0: i64,
    pub c1: i64,
    pub c2: i64,
}

#[inline]
pub const fn horner_eval3_i64(p: Poly3I64, x: i64) -> i64 {
    p.c0.wrapping_add(x.wrapping_mul(p.c1.wrapping_add(x.wrapping_mul(p.c2))))
}

#[inline]
pub const fn expanded_poly3_i64(p: Poly3I64, x: i64) -> i64 {
    let x2 = x.wrapping_mul(x);
    p.c0.wrapping_add(p.c1.wrapping_mul(x).wrapping_add(p.c2.wrapping_mul(x2)))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GuardCandidateSpec {
    pub inductive_ok: bool,
    pub rank_decreases: bool,
    pub bounds_safe: bool,
    pub no_overflow: bool,
    pub base_offset: u64,
    pub elem_bytes: u64,
    pub trip_count: u64,
    pub arena_cap: u64,
}

#[inline]
pub const fn synthesize_verified_loop_guard(spec: GuardCandidateSpec) -> Option<u64> {
    if !spec.inductive_ok || !spec.rank_decreases || !spec.bounds_safe || !spec.no_overflow {
        return None;
    }
    if let Some(span) = spec.elem_bytes.checked_mul(spec.trip_count) {
        if let Some(end_off) = spec.base_offset.checked_add(span) {
            if end_off <= spec.arena_cap {
                return Some(end_off);
            }
        }
    }
    None
}

pub fn self_verify_phase10_lab10_twin() -> u64 {
    let mut fnv: u64 = 0xCBF2_9CE4_8422_2325;

    // PXL-25..PXL-26: Sub-goal AND-tree soundness & unproved hole fail-closed quarantine
    let mut ok_nodes = [ProofNodeTag::VerifiedLeafTrue; 16];
    ok_nodes[4] = ProofNodeTag::ConjAnd { left: 0, right: 1 };
    ok_nodes[5] = ProofNodeTag::ConjAnd { left: 2, right: 3 };
    ok_nodes[6] = ProofNodeTag::ConjAnd { left: 4, right: 5 };
    let dag_ok = StaticProofDag16 {
        nodes: ok_nodes,
        count: 7,
        root: 6,
    };
    assert!(dag_ok.eval_node(6, 8));
    assert!(!dag_ok.has_unproved_hole(6, 8));

    let mut hole_nodes = ok_nodes;
    hole_nodes[2] = ProofNodeTag::UnprovedHole;
    let dag_hole = StaticProofDag16 {
        nodes: hole_nodes,
        count: 7,
        root: 6,
    };
    assert!(dag_hole.has_unproved_hole(6, 8));
    assert!(!dag_hole.eval_node(6, 8));

    // PXL-27: Congruence Union-Find Transitivity & Context Substitution
    let mut uf = CongruenceUnionFind16::new();
    uf.union_equiv(2, 5);
    uf.union_equiv(5, 11);
    uf.union_equiv(11, 14);
    assert!(uf.find(2) == uf.find(14));
    assert!(uf.find(1) != uf.find(14));
    fnv = (fnv ^ (uf.find(14) as u64)).wrapping_mul(0x1000_0000_01B3);

    // PXL-28: Horner Ring Normalizer 0-ULP Identity
    let mut k: i64 = -64;
    while k <= 64 {
        let poly = Poly3I64 {
            c0: k * 17 - 91,
            c1: -k * 23 + 45,
            c2: k * 7 + 13,
        };
        let h = horner_eval3_i64(poly, k * 3 - 5);
        let e = expanded_poly3_i64(poly, k * 3 - 5);
        assert!(h == e);
        fnv = (fnv ^ (h as u64)).wrapping_mul(0x1000_0000_01B3);
        k += 1;
    }

    // PXL-29..PXL-32: Super-Analysis Inductive Guard, Ranking Fuel & Fail-Closed Traps
    let mut trip = 1u64;
    while trip <= 128 {
        let ok_spec = GuardCandidateSpec {
            inductive_ok: true,
            rank_decreases: true,
            bounds_safe: true,
            no_overflow: true,
            base_offset: 64,
            elem_bytes: 16,
            trip_count: trip,
            arena_cap: 4096,
        };
        let end_b = synthesize_verified_loop_guard(ok_spec);
        assert!(end_b == Some(64 + 16 * trip));
        let rogue_rank = GuardCandidateSpec {
            rank_decreases: false,
            ..ok_spec
        };
        assert!(synthesize_verified_loop_guard(rogue_rank).is_none());
        let rogue_oob = GuardCandidateSpec {
            arena_cap: 64 + 16 * trip - 1,
            ..ok_spec
        };
        assert!(synthesize_verified_loop_guard(rogue_oob).is_none());
        fnv = (fnv ^ (64 + 16 * trip)).wrapping_mul(0x1000_0000_01B3);
        trip += 1;
    }

    fnv ^ 0x5210_0504_2160_1755
}
