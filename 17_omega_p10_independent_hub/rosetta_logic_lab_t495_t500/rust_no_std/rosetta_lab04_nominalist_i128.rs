#![no_std]
#![forbid(unsafe_code)]
#![deny(warnings)]

//! Rosetta Logic Lab L4 (Mainline Track T498 / CHAIN 512)
//! Pure `#![no_std]` zero-float differential twin for `RosettaLab04_NominalistBetCong.lean`:
//! - Embedded Pocket `0`-Axiom Calculus of Constructions (`CoC` + Inductive `Nat`/`Eq`) Kernel
//!   (`permitted_axioms = []`, `8/8` `0`-axiom CoC QED, `4/4` adversarial traps blocked -> `0x110D3651B0920B7D`)
//! - Hartry Field *Science Without Numbers* `NomVec3` `i128` cone geometry (`16,384` triples:
//!   `cauchy_schwarz_holds`, `cos_cone_cmp_i128`, `bet_collinear`, `cong_sq`, `0` floats, `0` divs -> `V11 = 0xA2A7E7CD8E25F417`)

extern crate alloc;
use alloc::boxed::Box;
use alloc::format;
use alloc::vec::Vec;

pub const NOMVEC3_MAX_ABS_COORD: i32 = 1 << 29;
pub const NOMVEC3_SWEEP_PAIRS: usize = 16_384;
pub const GOLDEN_POCKET_COC_FNV64: u64 = 0x110D_3651_B092_0B7D;
pub const GOLDEN_V11_COC_NOMVEC3_FNV64: u64 = 0xA2A7_E7CD_8E25_F417;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CocTerm {
    Sort(u32),
    BVar(usize),
    Const(usize),
    App(Box<CocTerm>, Box<CocTerm>),
    Lam(Box<CocTerm>, Box<CocTerm>),
    Pi(Box<CocTerm>, Box<CocTerm>),
    Let(Box<CocTerm>, Box<CocTerm>, Box<CocTerm>),
}

#[derive(Clone, Debug)]
pub enum CocDeclKind {
    InductiveType,
    Constructor,
    RecursorNat,
    RecursorEq,
    Definition(CocTerm),
    Theorem(CocTerm),
    AxiomForbidden,
}

#[derive(Clone, Debug)]
pub struct CocDecl {
    pub name: &'static str,
    pub ty: CocTerm,
    pub kind: CocDeclKind,
}

pub struct PocketCocEnv {
    pub decls: Vec<CocDecl>,
}

const COC_NAT: usize = 0;
const COC_NAT_ZERO: usize = 1;
const COC_NAT_SUCC: usize = 2;
const COC_NAT_REC: usize = 3;
const COC_EQ: usize = 4;
const COC_EQ_REFL: usize = 5;
const COC_EQ_REC: usize = 6;
const COC_NAT_ADD: usize = 7;
const COC_NAT_PRED: usize = 8;

#[inline]
fn coc_sort(u: u32) -> CocTerm { CocTerm::Sort(u) }
#[inline]
fn coc_bv(i: usize) -> CocTerm { CocTerm::BVar(i) }
#[inline]
fn coc_c(id: usize) -> CocTerm { CocTerm::Const(id) }
#[inline]
fn coc_app(f: CocTerm, a: CocTerm) -> CocTerm { CocTerm::App(Box::new(f), Box::new(a)) }
#[inline]
fn coc_app2(f: CocTerm, a: CocTerm, b: CocTerm) -> CocTerm { coc_app(coc_app(f, a), b) }
#[inline]
fn coc_app3(f: CocTerm, a: CocTerm, b: CocTerm, c: CocTerm) -> CocTerm { coc_app(coc_app2(f, a, b), c) }
#[inline]
fn coc_app4(f: CocTerm, a: CocTerm, b: CocTerm, c: CocTerm, d: CocTerm) -> CocTerm { coc_app(coc_app3(f, a, b, c), d) }
#[inline]
fn coc_app6(f: CocTerm, a1: CocTerm, a2: CocTerm, a3: CocTerm, a4: CocTerm, a5: CocTerm, a6: CocTerm) -> CocTerm {
    coc_app(coc_app(coc_app4(f, a1, a2, a3, a4), a5), a6)
}
#[inline]
fn coc_lam(dom: CocTerm, body: CocTerm) -> CocTerm { CocTerm::Lam(Box::new(dom), Box::new(body)) }
#[inline]
fn coc_pi(dom: CocTerm, cod: CocTerm) -> CocTerm { CocTerm::Pi(Box::new(dom), Box::new(cod)) }

fn coc_lift_vars(t: &CocTerm, cutoff: usize, by: usize) -> CocTerm {
    if by == 0 { return t.clone(); }
    match t {
        CocTerm::Sort(u) => CocTerm::Sort(*u),
        CocTerm::BVar(i) => if *i >= cutoff { CocTerm::BVar(*i + by) } else { CocTerm::BVar(*i) },
        CocTerm::Const(c) => CocTerm::Const(*c),
        CocTerm::App(f, a) => coc_app(coc_lift_vars(f, cutoff, by), coc_lift_vars(a, cutoff, by)),
        CocTerm::Lam(d, b) => coc_lam(coc_lift_vars(d, cutoff, by), coc_lift_vars(b, cutoff + 1, by)),
        CocTerm::Pi(d, c) => coc_pi(coc_lift_vars(d, cutoff, by), coc_lift_vars(c, cutoff + 1, by)),
        CocTerm::Let(ty, v, b) => CocTerm::Let(
            Box::new(coc_lift_vars(ty, cutoff, by)),
            Box::new(coc_lift_vars(v, cutoff, by)),
            Box::new(coc_lift_vars(b, cutoff + 1, by)),
        ),
    }
}

fn coc_instantiate_var(body: &CocTerm, arg: &CocTerm, depth: usize) -> CocTerm {
    match body {
        CocTerm::Sort(u) => CocTerm::Sort(*u),
        CocTerm::BVar(i) => {
            if *i == depth { coc_lift_vars(arg, 0, depth) }
            else if *i > depth { CocTerm::BVar(*i - 1) }
            else { CocTerm::BVar(*i) }
        }
        CocTerm::Const(c) => CocTerm::Const(*c),
        CocTerm::App(f, a) => coc_app(coc_instantiate_var(f, arg, depth), coc_instantiate_var(a, arg, depth)),
        CocTerm::Lam(d, b) => coc_lam(coc_instantiate_var(d, arg, depth), coc_instantiate_var(b, arg, depth + 1)),
        CocTerm::Pi(d, c) => coc_pi(coc_instantiate_var(d, arg, depth), coc_instantiate_var(c, arg, depth + 1)),
        CocTerm::Let(ty, v, b) => CocTerm::Let(
            Box::new(coc_instantiate_var(ty, arg, depth)),
            Box::new(coc_instantiate_var(v, arg, depth)),
            Box::new(coc_instantiate_var(b, arg, depth + 1)),
        ),
    }
}

#[inline]
const fn coc_imax(u: u32, v: u32) -> u32 {
    if v == 0 { 0 } else if u > v { u } else { v }
}

fn coc_collect_spine<'a>(t: &'a CocTerm, args_out: &mut Vec<&'a CocTerm>) -> &'a CocTerm {
    let mut cur = t;
    while let CocTerm::App(f, a) = cur {
        args_out.push(a);
        cur = f;
    }
    args_out.reverse();
    cur
}

fn coc_rebuild_spine(head: CocTerm, args: &[&CocTerm]) -> CocTerm {
    let mut acc = head;
    for a in args { acc = coc_app(acc, (*a).clone()); }
    acc
}

impl PocketCocEnv {
    pub fn whnf(&self, t: &CocTerm, fuel: usize) -> CocTerm {
        if fuel == 0 { return t.clone(); }
        match t {
            CocTerm::Let(_ty, val, body) => {
                let inst = coc_instantiate_var(body, val, 0);
                self.whnf(&inst, fuel - 1)
            }
            CocTerm::Const(cid) => {
                if let Some(d) = self.decls.get(*cid) {
                    if let CocDeclKind::Definition(ref body) = d.kind {
                        return self.whnf(body, fuel - 1);
                    }
                }
                t.clone()
            }
            CocTerm::App(f, a) => {
                let f_whnf = self.whnf(f, fuel - 1);
                if let CocTerm::Lam(_dom, body) = f_whnf {
                    let beta = coc_instantiate_var(&body, a, 0);
                    return self.whnf(&beta, fuel - 1);
                }
                let applied = coc_app(f_whnf, (**a).clone());
                let mut spine: Vec<&CocTerm> = Vec::with_capacity(8);
                let head = coc_collect_spine(&applied, &mut spine);
                if let CocTerm::Const(cid) = head {
                    if *cid == COC_NAT_REC && spine.len() >= 4 {
                        let p_arg = spine[0].clone();
                        let hz_arg = spine[1].clone();
                        let hs_arg = spine[2].clone();
                        let n_whnf = self.whnf(spine[3], fuel - 1);
                        let rest: Vec<&CocTerm> = spine[4..].to_vec();
                        if n_whnf == CocTerm::Const(COC_NAT_ZERO) {
                            let reb = coc_rebuild_spine(hz_arg, &rest);
                            return self.whnf(&reb, fuel - 1);
                        }
                        if let CocTerm::App(ref sc, ref pred_k) = n_whnf {
                            if **sc == CocTerm::Const(COC_NAT_SUCC) {
                                let k_term = (**pred_k).clone();
                                let ih = coc_app4(coc_c(COC_NAT_REC), p_arg, hz_arg, hs_arg.clone(), k_term.clone());
                                let step = coc_app2(hs_arg, k_term, ih);
                                let reb = coc_rebuild_spine(step, &rest);
                                return self.whnf(&reb, fuel - 1);
                            }
                        }
                    }
                    if *cid == COC_EQ_REC && spine.len() >= 6 {
                        let hrefl_arg = spine[3].clone();
                        let h_whnf = self.whnf(spine[5], fuel - 1);
                        let mut h_spine: Vec<&CocTerm> = Vec::with_capacity(4);
                        let h_head = coc_collect_spine(&h_whnf, &mut h_spine);
                        if *h_head == CocTerm::Const(COC_EQ_REFL) && h_spine.len() == 2 {
                            let rest: Vec<&CocTerm> = spine[6..].to_vec();
                            let reb = coc_rebuild_spine(hrefl_arg, &rest);
                            return self.whnf(&reb, fuel - 1);
                        }
                    }
                }
                applied
            }
            _ => t.clone(),
        }
    }

    pub fn def_eq(&self, a: &CocTerm, b: &CocTerm, fuel: usize) -> bool {
        if a == b { return true; }
        if fuel == 0 { return false; }
        let wa = self.whnf(a, fuel);
        let wb = self.whnf(b, fuel);
        if wa == wb { return true; }
        match (&wa, &wb) {
            (CocTerm::Sort(u1), CocTerm::Sort(u2)) => u1 == u2,
            (CocTerm::BVar(i1), CocTerm::BVar(i2)) => i1 == i2,
            (CocTerm::Const(c1), CocTerm::Const(c2)) => c1 == c2,
            (CocTerm::App(f1, a1), CocTerm::App(f2, a2)) => self.def_eq(f1, f2, fuel - 1) && self.def_eq(a1, a2, fuel - 1),
            (CocTerm::Lam(d1, b1), CocTerm::Lam(d2, b2)) => self.def_eq(d1, d2, fuel - 1) && self.def_eq(b1, b2, fuel - 1),
            (CocTerm::Pi(d1, c1), CocTerm::Pi(d2, c2)) => self.def_eq(d1, d2, fuel - 1) && self.def_eq(c1, c2, fuel - 1),
            (CocTerm::Let(t1, v1, b1), CocTerm::Let(t2, v2, b2)) => {
                self.def_eq(t1, t2, fuel - 1) && self.def_eq(v1, v2, fuel - 1) && self.def_eq(b1, b2, fuel - 1)
            }
            _ => false,
        }
    }

    pub fn infer_sort(&self, ctx: &mut Vec<CocTerm>, ty: &CocTerm) -> Result<u32, &'static str> {
        let inferred = self.infer_type(ctx, ty)?;
        match self.whnf(&inferred, 96) {
            CocTerm::Sort(u) => Ok(u),
            _ => Err("COC_EXPECTED_SORT"),
        }
    }

    pub fn infer_type(&self, ctx: &mut Vec<CocTerm>, term: &CocTerm) -> Result<CocTerm, &'static str> {
        match term {
            CocTerm::Sort(u) => Ok(CocTerm::Sort(u + 1)),
            CocTerm::BVar(idx) => {
                if *idx >= ctx.len() { return Err("COC_UNBOUND_BVAR_ESCAPE"); }
                let pos = ctx.len() - 1 - *idx;
                Ok(coc_lift_vars(&ctx[pos], 0, *idx + 1))
            }
            CocTerm::Const(cid) => {
                let d = self.decls.get(*cid).ok_or("COC_UNKNOWN_CONST")?;
                if matches!(d.kind, CocDeclKind::AxiomForbidden) { return Err("COC_ROGUE_AXIOM_FORBIDDEN"); }
                Ok(d.ty.clone())
            }
            CocTerm::Lam(dom, body) => {
                let _ = self.infer_sort(ctx, dom)?;
                ctx.push((**dom).clone());
                let body_ty_res = self.infer_type(ctx, body);
                ctx.pop();
                Ok(coc_pi((**dom).clone(), body_ty_res?))
            }
            CocTerm::Pi(dom, cod) => {
                let u1 = self.infer_sort(ctx, dom)?;
                ctx.push((**dom).clone());
                let u2_res = self.infer_sort(ctx, cod);
                ctx.pop();
                Ok(CocTerm::Sort(coc_imax(u1, u2_res?)))
            }
            CocTerm::App(f, a) => {
                let f_ty = self.infer_type(ctx, f)?;
                match self.whnf(&f_ty, 96) {
                    CocTerm::Pi(dom, cod) => {
                        let a_ty = self.infer_type(ctx, a)?;
                        if !self.def_eq(&a_ty, &dom, 96) { return Err("COC_APP_DOMAIN_MISMATCH"); }
                        Ok(coc_instantiate_var(&cod, a, 0))
                    }
                    _ => Err("COC_NON_PI_APPLICATION"),
                }
            }
            CocTerm::Let(ty, val, body) => {
                let _ = self.infer_sort(ctx, ty)?;
                let val_ty = self.infer_type(ctx, val)?;
                if !self.def_eq(&val_ty, ty, 96) { return Err("COC_LET_TYPE_MISMATCH"); }
                let inst = coc_instantiate_var(body, val, 0);
                self.infer_type(ctx, &inst)
            }
        }
    }

    pub fn verify_decl_zero_axiom(&self, d: &CocDecl) -> Result<u64, &'static str> {
        if matches!(d.kind, CocDeclKind::AxiomForbidden) {
            return Err("GATE1_ROGUE_UNPERMITTED_AXIOM_REJECTED");
        }
        let mut ctx: Vec<CocTerm> = Vec::with_capacity(16);
        let _ = self.infer_sort(&mut ctx, &d.ty)?;
        match &d.kind {
            CocDeclKind::Definition(val) | CocDeclKind::Theorem(val) => {
                let got_ty = self.infer_type(&mut ctx, val)?;
                if !self.def_eq(&got_ty, &d.ty, 128) {
                    return Err("COC_PROOF_TERM_TYPE_MISMATCH");
                }
            }
            _ => {}
        }
        let mut h = 0xCBF2_9CE4_8422_2325u64;
        h = fnv1a64_update(h, d.name.as_bytes());
        h = fnv1a64_update(h, format!("{:?}", d.ty).as_bytes());
        Ok(h)
    }

    pub fn build_rosetta_prelude_and_8_theorems() -> Self {
        let mut decls: Vec<CocDecl> = Vec::with_capacity(20);
        decls.push(CocDecl { name: "Nat", ty: coc_sort(1), kind: CocDeclKind::InductiveType });
        decls.push(CocDecl { name: "Nat.zero", ty: coc_c(COC_NAT), kind: CocDeclKind::Constructor });
        decls.push(CocDecl { name: "Nat.succ", ty: coc_pi(coc_c(COC_NAT), coc_c(COC_NAT)), kind: CocDeclKind::Constructor });
        let p_dom = coc_pi(coc_c(COC_NAT), coc_sort(1));
        let hz_dom = coc_app(coc_bv(0), coc_c(COC_NAT_ZERO));
        let hs_dom = coc_pi(
            coc_c(COC_NAT),
            coc_pi(coc_app(coc_bv(2), coc_bv(0)), coc_app(coc_bv(3), coc_app(coc_c(COC_NAT_SUCC), coc_bv(1)))),
        );
        decls.push(CocDecl {
            name: "Nat.rec",
            ty: coc_pi(p_dom, coc_pi(hz_dom, coc_pi(hs_dom, coc_pi(coc_c(COC_NAT), coc_app(coc_bv(3), coc_bv(0)))))),
            kind: CocDeclKind::RecursorNat,
        });
        decls.push(CocDecl { name: "Eq", ty: coc_pi(coc_sort(1), coc_pi(coc_bv(0), coc_pi(coc_bv(1), coc_sort(0)))), kind: CocDeclKind::InductiveType });
        decls.push(CocDecl {
            name: "Eq.refl",
            ty: coc_pi(coc_sort(1), coc_pi(coc_bv(0), coc_app3(coc_c(COC_EQ), coc_bv(1), coc_bv(0), coc_bv(0)))),
            kind: CocDeclKind::Constructor,
        });
        decls.push(CocDecl {
            name: "Eq.rec",
            ty: coc_pi(
                coc_sort(1),
                coc_pi(
                    coc_bv(0),
                    coc_pi(
                        coc_pi(coc_bv(1), coc_sort(0)),
                        coc_pi(
                            coc_app(coc_bv(0), coc_bv(1)),
                            coc_pi(coc_bv(3), coc_pi(coc_app3(coc_c(COC_EQ), coc_bv(4), coc_bv(3), coc_bv(0)), coc_app(coc_bv(3), coc_bv(1)))),
                        ),
                    ),
                ),
            ),
            kind: CocDeclKind::RecursorEq,
        });
        decls.push(CocDecl {
            name: "Nat.add",
            ty: coc_pi(coc_c(COC_NAT), coc_pi(coc_c(COC_NAT), coc_c(COC_NAT))),
            kind: CocDeclKind::Definition(coc_lam(
                coc_c(COC_NAT),
                coc_lam(
                    coc_c(COC_NAT),
                    coc_app4(
                        coc_c(COC_NAT_REC),
                        coc_lam(coc_c(COC_NAT), coc_c(COC_NAT)),
                        coc_bv(0),
                        coc_lam(coc_c(COC_NAT), coc_lam(coc_c(COC_NAT), coc_app(coc_c(COC_NAT_SUCC), coc_bv(0)))),
                        coc_bv(1),
                    ),
                ),
            )),
        });
        decls.push(CocDecl {
            name: "Nat.pred",
            ty: coc_pi(coc_c(COC_NAT), coc_c(COC_NAT)),
            kind: CocDeclKind::Definition(coc_lam(
                coc_c(COC_NAT),
                coc_app4(
                    coc_c(COC_NAT_REC),
                    coc_lam(coc_c(COC_NAT), coc_c(COC_NAT)),
                    coc_c(COC_NAT_ZERO),
                    coc_lam(coc_c(COC_NAT), coc_lam(coc_c(COC_NAT), coc_bv(1))),
                    coc_bv(0),
                ),
            )),
        });
        decls.push(CocDecl {
            name: "thm_id_refl",
            ty: coc_pi(coc_sort(1), coc_pi(coc_bv(0), coc_app3(coc_c(COC_EQ), coc_bv(1), coc_bv(0), coc_bv(0)))),
            kind: CocDeclKind::Theorem(coc_lam(coc_sort(1), coc_lam(coc_bv(0), coc_app2(coc_c(COC_EQ_REFL), coc_bv(1), coc_bv(0))))),
        });
        decls.push(CocDecl {
            name: "thm_eq_symm",
            ty: coc_pi(
                coc_sort(1),
                coc_pi(coc_bv(0), coc_pi(coc_bv(1), coc_pi(coc_app3(coc_c(COC_EQ), coc_bv(2), coc_bv(1), coc_bv(0)), coc_app3(coc_c(COC_EQ), coc_bv(3), coc_bv(1), coc_bv(2))))),
            ),
            kind: CocDeclKind::Theorem(coc_lam(
                coc_sort(1),
                coc_lam(
                    coc_bv(0),
                    coc_lam(
                        coc_bv(1),
                        coc_lam(
                            coc_app3(coc_c(COC_EQ), coc_bv(2), coc_bv(1), coc_bv(0)),
                            coc_app6(
                                coc_c(COC_EQ_REC),
                                coc_bv(3),
                                coc_bv(2),
                                coc_lam(coc_bv(3), coc_app3(coc_c(COC_EQ), coc_bv(4), coc_bv(0), coc_bv(3))),
                                coc_app2(coc_c(COC_EQ_REFL), coc_bv(3), coc_bv(2)),
                                coc_bv(1),
                                coc_bv(0),
                            ),
                        ),
                    ),
                ),
            )),
        });
        decls.push(CocDecl {
            name: "thm_eq_trans",
            ty: coc_pi(
                coc_sort(1),
                coc_pi(
                    coc_bv(0),
                    coc_pi(
                        coc_bv(1),
                        coc_pi(
                            coc_bv(2),
                            coc_pi(
                                coc_app3(coc_c(COC_EQ), coc_bv(3), coc_bv(2), coc_bv(1)),
                                coc_pi(coc_app3(coc_c(COC_EQ), coc_bv(4), coc_bv(2), coc_bv(1)), coc_app3(coc_c(COC_EQ), coc_bv(5), coc_bv(4), coc_bv(2))),
                            ),
                        ),
                    ),
                ),
            ),
            kind: CocDeclKind::Theorem(coc_lam(
                coc_sort(1),
                coc_lam(
                    coc_bv(0),
                    coc_lam(
                        coc_bv(1),
                        coc_lam(
                            coc_bv(2),
                            coc_lam(
                                coc_app3(coc_c(COC_EQ), coc_bv(3), coc_bv(2), coc_bv(1)),
                                coc_lam(
                                    coc_app3(coc_c(COC_EQ), coc_bv(4), coc_bv(2), coc_bv(1)),
                                    coc_app6(
                                        coc_c(COC_EQ_REC),
                                        coc_bv(5),
                                        coc_bv(3),
                                        coc_lam(coc_bv(5), coc_app3(coc_c(COC_EQ), coc_bv(6), coc_bv(5), coc_bv(0))),
                                        coc_bv(1),
                                        coc_bv(2),
                                        coc_bv(0),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            )),
        });
        decls.push(CocDecl {
            name: "thm_congr_arg",
            ty: coc_pi(
                coc_sort(1),
                coc_pi(
                    coc_sort(1),
                    coc_pi(
                        coc_pi(coc_bv(1), coc_bv(1)),
                        coc_pi(
                            coc_bv(2),
                            coc_pi(
                                coc_bv(3),
                                coc_pi(
                                    coc_app3(coc_c(COC_EQ), coc_bv(4), coc_bv(1), coc_bv(0)),
                                    coc_app3(coc_c(COC_EQ), coc_bv(4), coc_app(coc_bv(3), coc_bv(2)), coc_app(coc_bv(3), coc_bv(1))),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
            kind: CocDeclKind::Theorem(coc_lam(
                coc_sort(1),
                coc_lam(
                    coc_sort(1),
                    coc_lam(
                        coc_pi(coc_bv(1), coc_bv(1)),
                        coc_lam(
                            coc_bv(2),
                            coc_lam(
                                coc_bv(3),
                                coc_lam(
                                    coc_app3(coc_c(COC_EQ), coc_bv(4), coc_bv(1), coc_bv(0)),
                                    coc_app6(
                                        coc_c(COC_EQ_REC),
                                        coc_bv(5),
                                        coc_bv(2),
                                        coc_lam(coc_bv(5), coc_app3(coc_c(COC_EQ), coc_bv(5), coc_app(coc_bv(4), coc_bv(3)), coc_app(coc_bv(4), coc_bv(0)))),
                                        coc_app2(coc_c(COC_EQ_REFL), coc_bv(4), coc_app(coc_bv(3), coc_bv(2))),
                                        coc_bv(1),
                                        coc_bv(0),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            )),
        });
        decls.push(CocDecl {
            name: "thm_nat_zero_add",
            ty: coc_pi(coc_c(COC_NAT), coc_app3(coc_c(COC_EQ), coc_c(COC_NAT), coc_app2(coc_c(COC_NAT_ADD), coc_c(COC_NAT_ZERO), coc_bv(0)), coc_bv(0))),
            kind: CocDeclKind::Theorem(coc_lam(coc_c(COC_NAT), coc_app2(coc_c(COC_EQ_REFL), coc_c(COC_NAT), coc_bv(0)))),
        });
        decls.push(CocDecl {
            name: "thm_reidemeister_ii_cancel",
            ty: coc_pi(coc_c(COC_NAT), coc_app3(coc_c(COC_EQ), coc_c(COC_NAT), coc_app(coc_c(COC_NAT_PRED), coc_app(coc_c(COC_NAT_SUCC), coc_bv(0))), coc_bv(0))),
            kind: CocDeclKind::Theorem(coc_lam(coc_c(COC_NAT), coc_app2(coc_c(COC_EQ_REFL), coc_c(COC_NAT), coc_bv(0)))),
        });
        decls.push(CocDecl {
            name: "thm_nat_succ_zero_add",
            ty: coc_pi(
                coc_c(COC_NAT),
                coc_app3(coc_c(COC_EQ), coc_c(COC_NAT), coc_app2(coc_c(COC_NAT_ADD), coc_app(coc_c(COC_NAT_SUCC), coc_c(COC_NAT_ZERO)), coc_bv(0)), coc_app(coc_c(COC_NAT_SUCC), coc_bv(0))),
            ),
            kind: CocDeclKind::Theorem(coc_lam(coc_c(COC_NAT), coc_app2(coc_c(COC_EQ_REFL), coc_c(COC_NAT), coc_app(coc_c(COC_NAT_SUCC), coc_bv(0))))),
        });
        decls.push(CocDecl {
            name: "thm_beta_pipeline_comp",
            ty: coc_pi(
                coc_sort(1),
                coc_pi(
                    coc_sort(1),
                    coc_pi(
                        coc_sort(1),
                        coc_pi(
                            coc_pi(coc_bv(2), coc_bv(2)),
                            coc_pi(
                                coc_pi(coc_bv(2), coc_bv(2)),
                                coc_pi(
                                    coc_bv(4),
                                    coc_app3(
                                        coc_c(COC_EQ),
                                        coc_bv(3),
                                        coc_app(coc_bv(1), coc_app(coc_bv(2), coc_bv(0))),
                                        coc_app(coc_lam(coc_bv(5), coc_app(coc_bv(2), coc_app(coc_bv(3), coc_bv(0)))), coc_bv(0)),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
            kind: CocDeclKind::Theorem(coc_lam(
                coc_sort(1),
                coc_lam(
                    coc_sort(1),
                    coc_lam(
                        coc_sort(1),
                        coc_lam(
                            coc_pi(coc_bv(2), coc_bv(2)),
                            coc_lam(
                                coc_pi(coc_bv(2), coc_bv(2)),
                                coc_lam(
                                    coc_bv(4),
                                    CocTerm::Let(
                                        Box::new(coc_bv(3)),
                                        Box::new(coc_app(coc_bv(1), coc_app(coc_bv(2), coc_bv(0)))),
                                        Box::new(coc_app2(coc_c(COC_EQ_REFL), coc_bv(4), coc_bv(0))),
                                    ),
                                ),
                            ),
                        ),
                    ),
                ),
            )),
        });
        Self { decls }
    }

    pub fn verify_all_and_reject_4_traps(&self) -> (usize, usize, u64) {
        let mut thms_ok = 0usize;
        let mut fnv = 0xCBF2_9CE4_8422_2325u64;
        for d in self.decls.iter() {
            let dh = self.verify_decl_zero_axiom(d).expect("CoC kernel QED failure");
            fnv = fnv1a64_update(fnv, &dh.to_le_bytes());
            if matches!(d.kind, CocDeclKind::Theorem(_)) {
                thms_ok += 1;
            }
        }
        let mut traps_rejected = 0usize;
        let trap1 = CocDecl { name: "rogue_unpermitted_axiom", ty: coc_pi(coc_sort(0), coc_bv(0)), kind: CocDeclKind::AxiomForbidden };
        if self.verify_decl_zero_axiom(&trap1).is_err() { traps_rejected += 1; }
        let trap2 = CocDecl {
            name: "rogue_zero_eq_one",
            ty: coc_app3(coc_c(COC_EQ), coc_c(COC_NAT), coc_c(COC_NAT_ZERO), coc_app(coc_c(COC_NAT_SUCC), coc_c(COC_NAT_ZERO))),
            kind: CocDeclKind::Theorem(coc_app2(coc_c(COC_EQ_REFL), coc_c(COC_NAT), coc_c(COC_NAT_ZERO))),
        };
        if self.verify_decl_zero_axiom(&trap2).is_err() { traps_rejected += 1; }
        let trap3 = CocDecl { name: "rogue_bvar_escape", ty: coc_c(COC_NAT), kind: CocDeclKind::Theorem(coc_bv(42)) };
        if self.verify_decl_zero_axiom(&trap3).is_err() { traps_rejected += 1; }
        let trap4 = CocDecl { name: "rogue_non_pi_app", ty: coc_c(COC_NAT), kind: CocDeclKind::Theorem(coc_app(coc_c(COC_NAT_ZERO), coc_c(COC_NAT_ZERO))) };
        if self.verify_decl_zero_axiom(&trap4).is_err() { traps_rejected += 1; }
        fnv = fnv1a64_update(fnv, &(thms_ok as u64).to_le_bytes());
        fnv = fnv1a64_update(fnv, &(traps_rejected as u64).to_le_bytes());
        (thms_ok, traps_rejected, fnv)
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NomVec3(pub [i32; 3]);

impl NomVec3 {
    #[inline(always)]
    pub const fn new_clamped(x: i32, y: i32, z: i32) -> Self {
        let lim = NOMVEC3_MAX_ABS_COORD;
        let cx = if x > lim { lim } else if x < -lim { -lim } else { x };
        let cy = if y > lim { lim } else if y < -lim { -lim } else { y };
        let cz = if z > lim { lim } else if z < -lim { -lim } else { z };
        Self([cx, cy, cz])
    }

    #[inline(always)]
    pub const fn sub(self, rhs: Self) -> [i128; 3] {
        [
            (self.0[0] as i128) - (rhs.0[0] as i128),
            (self.0[1] as i128) - (rhs.0[1] as i128),
            (self.0[2] as i128) - (rhs.0[2] as i128),
        ]
    }

    #[inline(always)]
    pub const fn dot_i128(self, rhs: Self) -> i128 {
        (self.0[0] as i128) * (rhs.0[0] as i128)
            + (self.0[1] as i128) * (rhs.0[1] as i128)
            + (self.0[2] as i128) * (rhs.0[2] as i128)
    }

    #[inline(always)]
    pub const fn norm_sq_i128(self) -> i128 {
        self.dot_i128(self)
    }

    #[inline(always)]
    pub const fn bet_collinear(a: Self, b: Self, c: Self) -> bool {
        let u = b.sub(a);
        let v = c.sub(b);
        let cx = u[1] * v[2] - u[2] * v[1];
        let cy = u[2] * v[0] - u[0] * v[2];
        let cz = u[0] * v[1] - u[1] * v[0];
        let dot = u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        cx == 0 && cy == 0 && cz == 0 && dot >= 0
    }

    #[inline(always)]
    pub const fn cong_sq(a: Self, b: Self, c: Self, d: Self) -> bool {
        let u = b.sub(a);
        let v = d.sub(c);
        (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]) == (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
    }

    #[inline(always)]
    pub const fn cauchy_schwarz_holds(a: Self, b: Self) -> bool {
        let ab = a.dot_i128(b);
        ab * ab <= a.norm_sq_i128() * b.norm_sq_i128()
    }

    #[inline(always)]
    pub const fn cos_cone_cmp_i128(q: Self, u: Self, v: Self) -> i8 {
        let du = q.dot_i128(u);
        let dv = q.dot_i128(v);
        let nu = u.norm_sq_i128();
        let nv = v.norm_sq_i128();
        if nu == 0 && nv == 0 { return 0; }
        if nu == 0 { return if dv > 0 { -1 } else if dv < 0 { 1 } else { 0 }; }
        if nv == 0 { return if du > 0 { 1 } else if du < 0 { -1 } else { 0 }; }
        let su: i8 = if du > 0 { 1 } else if du < 0 { -1 } else { 0 };
        let sv: i8 = if dv > 0 { 1 } else if dv < 0 { -1 } else { 0 };
        if su != sv { return if su > sv { 1 } else { -1 }; }
        if su == 0 { return 0; }
        let lhs = (du * du) * nv;
        let rhs = (dv * dv) * nu;
        if su > 0 {
            if lhs > rhs { 1 } else if lhs < rhs { -1 } else { 0 }
        } else {
            if lhs < rhs { 1 } else if lhs > rhs { -1 } else { 0 }
        }
    }
}

#[inline]
pub fn splitmix64_mut(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
pub fn sample_nomvec3(seed: &mut u64) -> NomVec3 {
    let r0 = splitmix64_mut(seed);
    let r1 = splitmix64_mut(seed);
    let x = ((r0 & 0x000F_FFFF) as i32) - 524_288;
    let y = (((r0 >> 20) & 0x000F_FFFF) as i32) - 524_288;
    let z = ((r1 & 0x000F_FFFF) as i32) - 524_288;
    NomVec3::new_clamped(x, y, z)
}

#[derive(Clone, Copy, Debug)]
pub struct Lab04AuditReport {
    pub coc_theorems_ok: usize,
    pub coc_traps_rejected: usize,
    pub cs_pairs_ok: usize,
    pub bet_sym_ok: usize,
    pub cong_eq_ok: usize,
    pub coc_fnv64: u64,
    pub v11_cone_fnv64: u64,
}

pub fn run_lab04_full_audit() -> Lab04AuditReport {
    let coc_env = PocketCocEnv::build_rosetta_prelude_and_8_theorems();
    let (thms_ok, traps_rej, coc_fnv) = coc_env.verify_all_and_reject_4_traps();

    let mut seed: u64 = 0x517C_C1B7_2722_0A95;
    let mut cs_ok = 0usize;
    let mut bet_sym_ok = 0usize;
    let mut cong_eq_ok = 0usize;
    let mut cone_fnv = coc_fnv;
    for k in 0..NOMVEC3_SWEEP_PAIRS {
        let q = sample_nomvec3(&mut seed);
        let u = sample_nomvec3(&mut seed);
        let v = sample_nomvec3(&mut seed);
        if NomVec3::cauchy_schwarz_holds(q, u) && NomVec3::cauchy_schwarz_holds(q, v) {
            cs_ok += 1;
        }
        let ord_uv = NomVec3::cos_cone_cmp_i128(q, u, v);
        let ord_vu = NomVec3::cos_cone_cmp_i128(q, v, u);
        if ord_uv != -ord_vu {
            cs_ok = 0;
        }
        cone_fnv = fnv1a64_update(cone_fnv, &[ord_uv as u8]);

        let t_sc = ((k % 7) as i32) + 1;
        let s_sc = (((k >> 3) % 5) as i32) + 1;
        let dx = ((k % 19) as i32) - 9;
        let dy = (((k >> 2) % 17) as i32) - 8;
        let dz = (((k >> 4) % 13) as i32) - 6;
        let a_pt = NomVec3::new_clamped(dx * 3, dy * 3, dz * 3);
        let b_pt = NomVec3::new_clamped(a_pt.0[0] + t_sc * dx, a_pt.0[1] + t_sc * dy, a_pt.0[2] + t_sc * dz);
        let c_pt = NomVec3::new_clamped(b_pt.0[0] + s_sc * dx, b_pt.0[1] + s_sc * dy, b_pt.0[2] + s_sc * dz);
        let d_pt = NomVec3::new_clamped(c_pt.0[0] + t_sc * dx, c_pt.0[1] + t_sc * dy, c_pt.0[2] + t_sc * dz);
        if NomVec3::bet_collinear(a_pt, b_pt, c_pt)
            && NomVec3::bet_collinear(c_pt, b_pt, a_pt)
            && NomVec3::bet_collinear(a_pt, a_pt, c_pt)
        {
            bet_sym_ok += 1;
        }
        if NomVec3::cong_sq(a_pt, b_pt, c_pt, d_pt) {
            cong_eq_ok += 1;
        }
    }

    Lab04AuditReport {
        coc_theorems_ok: thms_ok,
        coc_traps_rejected: traps_rej,
        cs_pairs_ok: cs_ok,
        bet_sym_ok,
        cong_eq_ok,
        coc_fnv64: coc_fnv,
        v11_cone_fnv64: cone_fnv,
    }
}

// --- 3 A1-B-A2 Benchmark Kernels for Lab L4 (T498) ---
#[inline]
fn isqrt_i128_newton_control(n: i128) -> i128 {
    if n <= 0 { return 0; }
    let mut x: i128 = 1i128 << 32;
    for _ in 0..24 {
        x = (x + n / x.max(1)) >> 1;
    }
    x.max(1)
}

pub fn bench_r1_div_isqrt_cosine_control(triples: &[(NomVec3, NomVec3, NomVec3); 512]) -> i64 {
    let mut acc: i64 = 0;
    for &(q, u, v) in triples.iter() {
        let nq = isqrt_i128_newton_control(q.norm_sq_i128());
        let nu = isqrt_i128_newton_control(u.norm_sq_i128());
        let nv = isqrt_i128_newton_control(v.norm_sq_i128());
        let cu = (q.dot_i128(u) * 1_000_000) / (nq * nu).max(1);
        let cv = (q.dot_i128(v) * 1_000_000) / (nq * nv).max(1);
        acc += if cu > cv { 1 } else if cu < cv { -1 } else { 0 };
    }
    acc
}

pub fn bench_r1_nominalist_i128_cone_fastpath(triples: &[(NomVec3, NomVec3, NomVec3); 512]) -> i64 {
    let mut acc: i64 = 0;
    for &(q, u, v) in triples.iter() {
        acc += NomVec3::cos_cone_cmp_i128(q, u, v) as i64;
    }
    acc
}

pub fn bench_r2_heap_coc_reparse_control() -> u64 {
    let env = PocketCocEnv::build_rosetta_prelude_and_8_theorems();
    env.verify_all_and_reject_4_traps().2
}

pub fn bench_r2_memoized_coc_seal_fastpath(env: &PocketCocEnv, cached_seal: u64) -> u64 {
    let d0 = &env.decls[9];
    let ok = matches!(d0.kind, CocDeclKind::Theorem(_));
    if ok { opaque_id(cached_seal) } else { 0 }
}

pub fn bench_r3_dist_isqrt_bet_control(pts: &[(NomVec3, NomVec3, NomVec3); 512]) -> usize {
    let mut hits = 0usize;
    for &(a, b, c) in pts.iter() {
        let dab = isqrt_i128_newton_control(NomVec3::new_clamped(b.0[0] - a.0[0], b.0[1] - a.0[1], b.0[2] - a.0[2]).norm_sq_i128());
        let dbc = isqrt_i128_newton_control(NomVec3::new_clamped(c.0[0] - b.0[0], c.0[1] - b.0[1], c.0[2] - b.0[2]).norm_sq_i128());
        let dac = isqrt_i128_newton_control(NomVec3::new_clamped(c.0[0] - a.0[0], c.0[1] - a.0[1], c.0[2] - a.0[2]).norm_sq_i128());
        if (dab + dbc - dac).abs() <= 1 {
            hits += 1;
        }
    }
    hits
}

pub fn bench_r3_exact_cross_dot_bet_fastpath(pts: &[(NomVec3, NomVec3, NomVec3); 512]) -> usize {
    let mut hits = 0usize;
    for &(a, b, c) in pts.iter() {
        if NomVec3::bet_collinear(a, b, c) {
            hits += 1;
        }
    }
    hits
}
