-- Rosetta Logic Lab Module L2 (Mainline Track T496 / CHAIN 510)
-- Pure-Core Lean 4 (Init Only, permitted_axioms = [], strict 0-axiom proof cone)
-- 8 Universally Quantified & Structural 0-Axiom QED Theorems (RLL-09 .. RLL-16)

namespace RosettaLab02
private theorem congrAdd {a1 a2 b1 b2 : Nat} (h1 : a1 = a2) (h2 : b1 = b2) : a1 + b1 = a2 + b2 :=
  Eq.trans (congrArg (fun x => x + b1) h1) (congrArg (fun y => a2 + y) h2)

private theorem congrMul {a1 a2 b1 b2 : Nat} (h1 : a1 = a2) (h2 : b1 = b2) : a1 * b1 = a2 * b2 :=
  Eq.trans (congrArg (fun x => x * b1) h1) (congrArg (fun y => a2 * y) h2)

private theorem natZeroAdd0 (a : Nat) : 0 + a = a :=
  Eq.trans (Nat.add_comm 0 a) rfl

private theorem natZeroMul0 : forall (a : Nat), 0 * a = 0
  | 0 => rfl
  | a + 1 => natZeroMul0 a

private theorem natMulOne0 (a : Nat) : a * 1 = a :=
  natZeroAdd0 a

private theorem natOneMul0 (a : Nat) : 1 * a = a :=
  Eq.trans (Nat.mul_comm 1 a) (natMulOne0 a)

private theorem natRightDistrib0 (a b c : Nat) : (a + b) * c = a * c + b * c :=
  Eq.trans (Nat.mul_comm (a + b) c)
    (Eq.trans (Nat.left_distrib c a b)
      (congrAdd (Nat.mul_comm c a) (Nat.mul_comm c b)))

private theorem natMulAssoc0 : forall (a b c : Nat), (a * b) * c = a * (b * c)
  | _, _, 0 => rfl
  | a, b, c + 1 =>
    Eq.trans (Nat.left_distrib (a * b) c 1)
      (Eq.trans (congrAdd (natMulAssoc0 a b c) (natMulOne0 (a * b)))
        (Eq.symm (Eq.trans (congrArg (fun x => a * x) (Nat.left_distrib b c 1))
          (Eq.trans (Nat.left_distrib a (b * c) (b * 1))
            (congrAdd rfl (congrArg (fun x => a * x) (natMulOne0 b)))))))

-- Swap middle summands: (a + b) + (c + d) = (a + c) + (b + d) with 0 axioms!
private theorem natAdd4Swap0 (a b c d : Nat) : (a + b) + (c + d) = (a + c) + (b + d) :=
  Eq.trans (Nat.add_assoc a b (c + d))
    (Eq.trans (congrArg (fun x => a + x)
      (Eq.trans (Eq.symm (Nat.add_assoc b c d))
        (Eq.trans (congrArg (fun y => y + d) (Nat.add_comm b c))
          (Nat.add_assoc c b d))))
      (Eq.symm (Nat.add_assoc a c (b + d))))

-- Swap middle factors: (a * b) * (c * d) = (a * c) * (b * d) with 0 axioms!
private theorem natMul4Swap0 (a b c d : Nat) : (a * b) * (c * d) = (a * c) * (b * d) :=
  Eq.trans (natMulAssoc0 a b (c * d))
    (Eq.trans (congrArg (fun x => a * x)
      (Eq.trans (Eq.symm (natMulAssoc0 b c d))
        (Eq.trans (congrArg (fun y => y * d) (Nat.mul_comm b c))
          (natMulAssoc0 c b d))))
      (Eq.symm (natMulAssoc0 a c (b * d))))

structure ZInt where
  pos : Nat
  neg : Nat
  deriving DecidableEq, Repr

def zOfNat (n : Nat) : ZInt := { pos := n, neg := 0 }
def zZero : ZInt := { pos := 0, neg := 0 }
def zOne  : ZInt := { pos := 1, neg := 0 }

def zNeg (x : ZInt) : ZInt := { pos := x.neg, neg := x.pos }
def zAdd (x y : ZInt) : ZInt := { pos := x.pos + y.pos, neg := x.neg + y.neg }
def zSub (x y : ZInt) : ZInt := { pos := x.pos + y.neg, neg := x.neg + y.pos }
def zMul (x y : ZInt) : ZInt :=
  { pos := x.pos * y.pos + x.neg * y.neg,
    neg := x.pos * y.neg + x.neg * y.pos }

-- Exact signed equality relation (x.pos - x.neg == y.pos - y.neg) <-> x.pos + y.neg = y.pos + x.neg:
def zEq (x y : ZInt) : Prop := x.pos + y.neg = y.pos + x.neg

private theorem zEqRefl (x : ZInt) : zEq x x := rfl

private theorem zEqSymm {x y : ZInt} (h : zEq x y) : zEq y x := Eq.symm h

private theorem natAddCancelRight0 : forall {a b k : Nat}, a + k = b + k -> a = b
  | _, _, 0, h => h
  | _, _, _ + 1, h => natAddCancelRight0 (Nat.succ.inj h)

private theorem zEqTrans {x y z : ZInt} (h1 : zEq x y) (h2 : zEq y z) : zEq x z :=
  let lhs : (x.pos + y.neg) + (y.pos + z.neg) = (y.pos + x.neg) + (z.pos + y.neg) :=
    congrAdd h1 h2
  let lswap : (x.pos + z.neg) + (y.pos + y.neg) = (x.pos + y.neg) + (y.pos + z.neg) :=
    Eq.trans (congrArg (fun t => (x.pos + z.neg) + t) (Nat.add_comm y.pos y.neg))
      (Eq.trans (natAdd4Swap0 x.pos z.neg y.neg y.pos)
        (congrAdd rfl (Nat.add_comm z.neg y.pos)))
  let rswap2 : (y.pos + x.neg) + (z.pos + y.neg) = (z.pos + x.neg) + (y.pos + y.neg) :=
    Eq.trans (congrAdd (Nat.add_comm y.pos x.neg) rfl)
      (Eq.trans (natAdd4Swap0 x.neg y.pos z.pos y.neg)
        (congrAdd (Nat.add_comm x.neg z.pos) rfl))
  natAddCancelRight0 (Eq.trans lswap (Eq.trans lhs rswap2))

structure Mat2Nat where
  a : Nat
  b : Nat
  c : Nat
  d : Nat
  deriving DecidableEq, Repr

def matIdNat : Mat2Nat := { a := 1, b := 0, c := 0, d := 1 }

def matMulNat (x y : Mat2Nat) : Mat2Nat :=
  { a := x.a * y.a + x.b * y.c,
    b := x.a * y.b + x.b * y.d,
    c := x.c * y.a + x.d * y.c,
    d := x.c * y.b + x.d * y.d }

def seqScan4Nat (m0 m1 m2 m3 : Mat2Nat) : Mat2Nat :=
  matMulNat (matMulNat (matMulNat m0 m1) m2) m3

def treeScan4Nat (m0 m1 m2 m3 : Mat2Nat) : Mat2Nat :=
  matMulNat (matMulNat m0 m1) (matMulNat m2 m3)

-- Signed Mat2Z over Grothendieck integers ZInt for unimodular SL_2(Z) & division-free inverses!
structure Mat2Z where
  a : ZInt
  b : ZInt
  c : ZInt
  d : ZInt
  deriving DecidableEq, Repr

def matIdZ : Mat2Z := { a := zOne, b := zZero, c := zZero, d := zOne }

def matEqZ (x y : Mat2Z) : Prop :=
  zEq x.a y.a /\ zEq x.b y.b /\ zEq x.c y.c /\ zEq x.d y.d

def matMulZ (x y : Mat2Z) : Mat2Z :=
  { a := zAdd (zMul x.a y.a) (zMul x.b y.c),
    b := zAdd (zMul x.a y.b) (zMul x.b y.d),
    c := zAdd (zMul x.c y.a) (zMul x.d y.c),
    d := zAdd (zMul x.c y.b) (zMul x.d y.d) }

def matDetZ (x : Mat2Z) : ZInt :=
  zSub (zMul x.a x.d) (zMul x.b x.c)

def sl2SymNat (v : Nat) : Mat2Z :=
  { a := zOne, b := zOfNat v, c := zOne, d := zOfNat (1 + v) }

def sl2InvSymNat (v : Nat) : Mat2Z :=
  { a := zOfNat (1 + v), b := zNeg (zOfNat v), c := zNeg zOne, d := zOne }

private theorem natDot2Assoc0 (x0 x1 y00 y01 y10 y11 z0 z1 : Nat) :
    (x0 * y00 + x1 * y10) * z0 + (x0 * y01 + x1 * y11) * z1 =
    x0 * (y00 * z0 + y01 * z1) + x1 * (y10 * z0 + y11 * z1) :=
  let hL : (x0 * y00 + x1 * y10) * z0 + (x0 * y01 + x1 * y11) * z1 =
      (x0 * (y00 * z0) + x1 * (y10 * z0)) + (x0 * (y01 * z1) + x1 * (y11 * z1)) :=
    congrAdd
      (Eq.trans (natRightDistrib0 (x0 * y00) (x1 * y10) z0)
        (congrAdd (natMulAssoc0 x0 y00 z0) (natMulAssoc0 x1 y10 z0)))
      (Eq.trans (natRightDistrib0 (x0 * y01) (x1 * y11) z1)
        (congrAdd (natMulAssoc0 x0 y01 z1) (natMulAssoc0 x1 y11 z1)))
  let hSwap : (x0 * (y00 * z0) + x1 * (y10 * z0)) + (x0 * (y01 * z1) + x1 * (y11 * z1)) =
      (x0 * (y00 * z0) + x0 * (y01 * z1)) + (x1 * (y10 * z0) + x1 * (y11 * z1)) :=
    natAdd4Swap0 (x0 * (y00 * z0)) (x1 * (y10 * z0)) (x0 * (y01 * z1)) (x1 * (y11 * z1))
  let hR : (x0 * (y00 * z0) + x0 * (y01 * z1)) + (x1 * (y10 * z0) + x1 * (y11 * z1)) =
      x0 * (y00 * z0 + y01 * z1) + x1 * (y10 * z0 + y11 * z1) :=
    congrAdd
      (Eq.symm (Nat.left_distrib x0 (y00 * z0) (y01 * z1)))
      (Eq.symm (Nat.left_distrib x1 (y10 * z0) (y11 * z1)))
  Eq.trans hL (Eq.trans hSwap hR)

private theorem mkMat2NatEq {a1 a2 b1 b2 c1 c2 d1 d2 : Nat}
    (ha : a1 = a2) (hb : b1 = b2) (hc : c1 = c2) (hd : d1 = d2) :
    Mat2Nat.mk a1 b1 c1 d1 = Mat2Nat.mk a2 b2 c2 d2 :=
  Eq.trans (congrArg (fun u => Mat2Nat.mk u b1 c1 d1) ha)
    (Eq.trans (congrArg (fun u => Mat2Nat.mk a2 u c1 d1) hb)
      (Eq.trans (congrArg (fun u => Mat2Nat.mk a2 b2 u d1) hc)
                (congrArg (fun u => Mat2Nat.mk a2 b2 c2 u) hd)))

-- RLL-09: Universal left and right identity of 2x2 matrix multiplication.
theorem rll09_matMul_id_left_right (m : Mat2Nat) :
    matMulNat matIdNat m = m /\ matMulNat m matIdNat = m :=
  match m with
  | Mat2Nat.mk a b c d =>
    And.intro
      (mkMat2NatEq
        (Eq.trans (congrAdd (natOneMul0 a) (natZeroMul0 c)) rfl)
        (Eq.trans (congrAdd (natOneMul0 b) (natZeroMul0 d)) rfl)
        (Eq.trans (congrAdd (natZeroMul0 a) (natOneMul0 c)) (natZeroAdd0 c))
        (Eq.trans (congrAdd (natZeroMul0 b) (natOneMul0 d)) (natZeroAdd0 d)))
      (mkMat2NatEq
        (congrAdd (natMulOne0 a) rfl)
        (Eq.trans (congrAdd rfl (natMulOne0 b)) (natZeroAdd0 b))
        (congrAdd (natMulOne0 c) rfl)
        (Eq.trans (congrAdd rfl (natMulOne0 d)) (natZeroAdd0 d)))

-- RLL-10: Universal associativity of 2x2 matrix multiplication (forall X Y Z, (X*Y)*Z = X*(Y*Z)).
theorem rll10_matMul_assoc (x y z : Mat2Nat) :
    matMulNat (matMulNat x y) z = matMulNat x (matMulNat y z) :=
  mkMat2NatEq
    (natDot2Assoc0 x.a x.b y.a y.b y.c y.d z.a z.c)
    (natDot2Assoc0 x.a x.b y.a y.b y.c y.d z.b z.d)
    (natDot2Assoc0 x.c x.d y.a y.b y.c y.d z.a z.c)
    (natDot2Assoc0 x.c x.d y.a y.b y.c y.d z.b z.d)

-- RLL-11: Universal equivalence of O(log N) 4-way parallel prefix tree-scan and sequential fold.
theorem rll11_treeScan4_eq_seqScan4 (m0 m1 m2 m3 : Mat2Nat) :
    treeScan4Nat m0 m1 m2 m3 = seqScan4Nat m0 m1 m2 m3 :=
  Eq.symm (rll10_matMul_assoc (matMulNat m0 m1) m2 m3)

-- RLL-12: Universal 8-way 2-level O(log N) parallel tree-scan equivalence to sequential left-fold.
def treeScan8Nat (m0 m1 m2 m3 m4 m5 m6 m7 : Mat2Nat) : Mat2Nat :=
  matMulNat (treeScan4Nat m0 m1 m2 m3) (treeScan4Nat m4 m5 m6 m7)

def seqScan8Nat (m0 m1 m2 m3 m4 m5 m6 m7 : Mat2Nat) : Mat2Nat :=
  matMulNat (matMulNat (matMulNat (matMulNat (seqScan4Nat m0 m1 m2 m3) m4) m5) m6) m7

theorem rll12_treeScan8_eq_seqScan8 (m0 m1 m2 m3 m4 m5 m6 m7 : Mat2Nat) :
    treeScan8Nat m0 m1 m2 m3 m4 m5 m6 m7 = seqScan8Nat m0 m1 m2 m3 m4 m5 m6 m7 :=
  let L := seqScan4Nat m0 m1 m2 m3
  let hL : treeScan4Nat m0 m1 m2 m3 = L := rll11_treeScan4_eq_seqScan4 m0 m1 m2 m3
  let hR : treeScan4Nat m4 m5 m6 m7 = seqScan4Nat m4 m5 m6 m7 := rll11_treeScan4_eq_seqScan4 m4 m5 m6 m7
  let step1 : matMulNat (treeScan4Nat m0 m1 m2 m3) (treeScan4Nat m4 m5 m6 m7) =
              matMulNat L (matMulNat (matMulNat (matMulNat m4 m5) m6) m7) :=
    Eq.trans (congrArg (fun u => matMulNat u (treeScan4Nat m4 m5 m6 m7)) hL)
             (congrArg (fun v => matMulNat L v) hR)
  let step2 : matMulNat L (matMulNat (matMulNat (matMulNat m4 m5) m6) m7) =
              matMulNat (matMulNat L (matMulNat (matMulNat m4 m5) m6)) m7 :=
    Eq.symm (rll10_matMul_assoc L (matMulNat (matMulNat m4 m5) m6) m7)
  let step3 : matMulNat L (matMulNat (matMulNat m4 m5) m6) =
              matMulNat (matMulNat L (matMulNat m4 m5)) m6 :=
    Eq.symm (rll10_matMul_assoc L (matMulNat m4 m5) m6)
  let step4 : matMulNat L (matMulNat m4 m5) = matMulNat (matMulNat L m4) m5 :=
    Eq.symm (rll10_matMul_assoc L m4 m5)
  Eq.trans step1
    (Eq.trans step2
      (congrArg (fun u => matMulNat u m7)
        (Eq.trans step3 (congrArg (fun w => matMulNat w m6) step4))))

-- Helper reductions on ZInt products (100% 0-axiom!):
private theorem mkZIntEq {p1 p2 n1 n2 : Nat} (hp : p1 = p2) (hn : n1 = n2) :
    ZInt.mk p1 n1 = ZInt.mk p2 n2 :=
  Eq.trans (congrArg (fun u => ZInt.mk u n1) hp) (congrArg (fun w => ZInt.mk p2 w) hn)

private theorem zEqRewriteLeft {a b c : ZInt} (hab : a = b) (hbc : zEq b c) : zEq a c :=
  Eq.ndrec (motive := fun t => zEq t c) hbc (Eq.symm hab)

private theorem zZeroPlusZeroMul (u : Nat) : 0 + 0 * u = 0 :=
  Eq.trans (natZeroAdd0 (0 * u)) (natZeroMul0 u)

private theorem zMulOnePos (u : Nat) : zMul zOne (zOfNat u) = zOfNat u :=
  mkZIntEq (natOneMul0 u) (zZeroPlusZeroMul u)

private theorem zMulPosOne (u : Nat) : zMul (zOfNat u) zOne = zOfNat u :=
  mkZIntEq (natMulOne0 u) (natZeroMul0 1)

private theorem zMulOneNegPos (u : Nat) : zMul zOne (zNeg (zOfNat u)) = zNeg (zOfNat u) :=
  mkZIntEq (zZeroPlusZeroMul u) (natOneMul0 u)

private theorem zMulPosNegOne (u : Nat) : zMul (zOfNat u) (zNeg zOne) = zNeg (zOfNat u) :=
  mkZIntEq (natZeroMul0 1) (natMulOne0 u)

private theorem zMulNegPosOne (u : Nat) : zMul (zNeg (zOfNat u)) zOne = zNeg (zOfNat u) :=
  mkZIntEq (natZeroMul0 1) (Eq.trans (natZeroAdd0 (u * 1)) (natMulOne0 u))

private theorem zMulNegPosPos (u w : Nat) : zMul (zNeg (zOfNat u)) (zOfNat w) = zNeg (zOfNat (u * w)) :=
  mkZIntEq (natZeroMul0 w) (natZeroAdd0 (u * w))

private theorem zMulPosPos (u w : Nat) : zMul (zOfNat u) (zOfNat w) = zOfNat (u * w) :=
  mkZIntEq rfl (zZeroPlusZeroMul w)

private theorem zAddPosNegPos (u w : Nat) : zAdd (zOfNat u) (zNeg (zOfNat w)) = ZInt.mk u w :=
  mkZIntEq rfl (natZeroAdd0 w)

private theorem zSubPosPos (u w : Nat) : zSub (zOfNat u) (zOfNat w) = ZInt.mk u w :=
  mkZIntEq rfl (natZeroAdd0 w)

private theorem zValSubSuccSelf (v : Nat) : zEq (ZInt.mk (1 + v) v) zOne := rfl

private theorem zValSelfZero (u : Nat) : zEq (ZInt.mk u u) zZero :=
  Eq.symm (natZeroAdd0 u)

-- RLL-13: Universal unimodular determinant det(sl2SymNat v) == 1 for ALL v : Nat.
theorem rll13_sl2Sym_unimodular_det_one (v : Nat) :
    zEq (matDetZ (sl2SymNat v)) zOne :=
  have hdet : matDetZ (sl2SymNat v) = ZInt.mk (1 + v) v :=
    Eq.trans (congrArg (fun a => zSub a (zMul (zOfNat v) zOne)) (zMulOnePos (1 + v)))
      (Eq.trans (congrArg (fun b => zSub (zOfNat (1 + v)) b) (zMulPosOne v))
        (zSubPosPos (1 + v) v))
  zEqRewriteLeft hdet (zValSubSuccSelf v)

-- RLL-14: Universal division-free Reidemeister-II right inverse sl2Sym(v) * sl2InvSym(v) == I_2.
theorem rll14_sl2Sym_reidemeister2_right_inv (v : Nat) :
    matEqZ (matMulZ (sl2SymNat v) (sl2InvSymNat v)) matIdZ :=
  let M := matMulZ (sl2SymNat v) (sl2InvSymNat v)
  have ha_eq : M.a = ZInt.mk (1 + v) v :=
    Eq.trans (congrArg (fun x => zAdd x (zMul (zOfNat v) (zNeg zOne))) (zMulOnePos (1 + v)))
      (Eq.trans (congrArg (fun y => zAdd (zOfNat (1 + v)) y) (zMulPosNegOne v))
        (zAddPosNegPos (1 + v) v))
  have hb_eq : M.b = ZInt.mk v v :=
    Eq.trans (congrArg (fun x => zAdd x (zMul (zOfNat v) zOne)) (zMulOneNegPos v))
      (Eq.trans (congrArg (fun y => zAdd (zNeg (zOfNat v)) y) (zMulPosOne v))
        (mkZIntEq (natZeroAdd0 v) rfl))
  have hc_eq : M.c = ZInt.mk (1 + v) (1 + v) :=
    Eq.trans (congrArg (fun x => zAdd x (zMul (zOfNat (1 + v)) (zNeg zOne))) (zMulOnePos (1 + v)))
      (Eq.trans (congrArg (fun y => zAdd (zOfNat (1 + v)) y) (zMulPosNegOne (1 + v)))
        (zAddPosNegPos (1 + v) (1 + v)))
  have hd_eq : M.d = ZInt.mk (1 + v) v :=
    Eq.trans (congrArg (fun x => zAdd x (zMul (zOfNat (1 + v)) zOne)) (zMulOneNegPos v))
      (Eq.trans (congrArg (fun y => zAdd (zNeg (zOfNat v)) y) (zMulPosOne (1 + v)))
        (mkZIntEq (natZeroAdd0 (1 + v)) rfl))
  And.intro (zEqRewriteLeft ha_eq (zValSubSuccSelf v))
    (And.intro (zEqRewriteLeft hb_eq (zValSelfZero v))
      (And.intro (zEqRewriteLeft hc_eq (zValSelfZero (1 + v)))
                 (zEqRewriteLeft hd_eq (zValSubSuccSelf v))))

-- RLL-15: Universal division-free Reidemeister-II left inverse sl2InvSym(v) * sl2Sym(v) == I_2.
theorem rll15_sl2Sym_reidemeister2_left_inv (v : Nat) :
    matEqZ (matMulZ (sl2InvSymNat v) (sl2SymNat v)) matIdZ :=
  let M := matMulZ (sl2InvSymNat v) (sl2SymNat v)
  have ha_eq : M.a = ZInt.mk (1 + v) v :=
    Eq.trans (congrArg (fun x => zAdd x (zMul (zNeg (zOfNat v)) zOne)) (zMulPosOne (1 + v)))
      (Eq.trans (congrArg (fun y => zAdd (zOfNat (1 + v)) y) (zMulNegPosOne v))
        (zAddPosNegPos (1 + v) v))
  have hb_eq : M.b = ZInt.mk (v * (1 + v)) (v * (1 + v)) :=
    Eq.trans (congrArg (fun x => zAdd x (zMul (zNeg (zOfNat v)) (zOfNat (1 + v)))) (zMulPosPos (1 + v) v))
      (Eq.trans (congrArg (fun y => zAdd (zOfNat ((1 + v) * v)) y) (zMulNegPosPos v (1 + v)))
        (Eq.trans (zAddPosNegPos ((1 + v) * v) (v * (1 + v)))
          (mkZIntEq (Nat.mul_comm (1 + v) v) rfl)))
  have hc : zEq M.c zZero := rfl
  have hd_eq : M.d = ZInt.mk (1 + v) v :=
    Eq.trans (congrArg (fun x => zAdd x (zMul zOne (zOfNat (1 + v)))) (zMulNegPosPos 1 v))
      (Eq.trans (congrArg (fun y => zAdd (zNeg (zOfNat (1 * v))) y) (zMulOnePos (1 + v)))
        (mkZIntEq (natZeroAdd0 (1 + v)) (natOneMul0 v)))
  And.intro (zEqRewriteLeft ha_eq (zValSubSuccSelf v))
    (And.intro (zEqRewriteLeft hb_eq (zValSelfZero (v * (1 + v))))
      (And.intro hc (zEqRewriteLeft hd_eq (zValSubSuccSelf v))))

-- RLL-16: Modular SL_2(Z_251) non-commutativity & anagram separation (LISTEN != SILENT).
def mulMod251 (x y : Mat2Nat) : Mat2Nat :=
  { a := (x.a * y.a + x.b * y.c) % 251,
    b := (x.a * y.b + x.b * y.d) % 251,
    c := (x.c * y.a + x.d * y.c) % 251,
    d := (x.c * y.b + x.d * y.d) % 251 }

def symMod251 (v : Nat) : Mat2Nat :=
  { a := 1, b := v % 251, c := 1, d := (1 + v) % 251 }

def hashWord251 (xs : List Nat) : Mat2Nat :=
  xs.foldl (fun acc c => mulMod251 acc (symMod251 c)) matIdNat

theorem rll16_sl2_mod251_noncommutative_anagram_listen_ne_silent :
    (mulMod251 (symMod251 1) (symMod251 2) == mulMod251 (symMod251 2) (symMod251 1)) = false /\
    (hashWord251 [76, 73, 83, 84, 69, 78] == hashWord251 [83, 73, 76, 69, 78, 84]) = false := by
  decide

end RosettaLab02
