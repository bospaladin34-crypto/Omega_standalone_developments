-- Rosetta Logic Lab Module L5 (Mainline Track T499 / CHAIN 513)
-- Pure-Core Lean 4 (Init Only, permitted_axioms = [], strict 0-axiom proof cone)
-- 8 Universally Quantified & Structural 0-Axiom QED Theorems (RLL-33 .. RLL-40)

namespace RosettaLab05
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

structure Cochain1Z where
  e01 : ZInt
  e12 : ZInt
  e02 : ZInt
  deriving DecidableEq, Repr

structure AxialHexZ where
  q : ZInt
  r : ZInt
  s : ZInt
  deriving DecidableEq, Repr

def d0TriangleZ (x0 x1 x2 : ZInt) : Cochain1Z :=
  { e01 := zSub x1 x0, e12 := zSub x2 x1, e02 := zSub x2 x0 }

def d1CurlZ (c : Cochain1Z) : ZInt :=
  zSub (zAdd c.e01 c.e12) c.e02

def cochainEqZ (a b : Cochain1Z) : Prop :=
  zEq a.e01 b.e01 /\ zEq a.e12 b.e12 /\ zEq a.e02 b.e02

def axialSumZ (p : AxialHexZ) : ZInt :=
  zAdd (zAdd p.q p.r) p.s

def axialAddZ (a b : AxialHexZ) : AxialHexZ :=
  { q := zAdd a.q b.q, r := zAdd a.r b.r, s := zAdd a.s b.s }

def axialSubZ (a b : AxialHexZ) : AxialHexZ :=
  { q := zSub a.q b.q, r := zSub a.r b.r, s := zSub a.s b.s }

def axialEqZ (a b : AxialHexZ) : Prop :=
  zEq a.q b.q /\ zEq a.r b.r /\ zEq a.s b.s

def encodeGeoLang576 (noun24 verb24 : Nat) : Nat :=
  noun24 * 24 + verb24

def decodeGeoLangNoun (code : Nat) : Nat := code / 24
def decodeGeoLangVerb (code : Nat) : Nat := code % 24

-- RLL-33: Universal cellular sheaf coboundary nilpotency d1(d0(x0, x1, x2)) == 0 over ALL signed ZInt potentials.
theorem rll33_sheaf_coboundary_nilpotent_d1_d0 (x0 x1 x2 : ZInt) :
    zEq (d1CurlZ (d0TriangleZ x0 x1 x2)) zZero :=
  -- LHS pos = ((x1.p + x0.n) + (x2.p + x1.n)) + (x2.n + x0.p)
  -- RHS 0 + LHS neg = 0 + (((x1.n + x0.p) + (x2.n + x1.p)) + (x2.p + x0.n))
  let L1 := x1.pos + x0.neg
  let L2 := x2.pos + x1.neg
  let L3 := x2.neg + x0.pos
  have h1 : (L1 + L2) + L3 = ((x1.pos + x2.pos) + (x0.neg + x1.neg)) + (x2.neg + x0.pos) :=
    congrAdd (natAdd4Swap0 x1.pos x0.neg x2.pos x1.neg) rfl
  have h2 : (((x1.neg + x0.pos) + (x2.neg + x1.pos)) + (x2.pos + x0.neg)) =
            ((x1.pos + x2.pos) + (x0.neg + x1.neg)) + (x2.neg + x0.pos) :=
    let t1 : (x1.neg + x0.pos) + (x2.neg + x1.pos) = (x1.neg + x1.pos) + (x0.pos + x2.neg) :=
      Eq.trans (congrAdd rfl (Nat.add_comm x2.neg x1.pos)) (natAdd4Swap0 x1.neg x0.pos x1.pos x2.neg)
    let t2 : ((x1.neg + x1.pos) + (x0.pos + x2.neg)) + (x2.pos + x0.neg) =
             ((x1.neg + x1.pos) + (x2.pos + x0.neg)) + (x0.pos + x2.neg) :=
      Eq.trans (Nat.add_assoc (x1.neg + x1.pos) (x0.pos + x2.neg) (x2.pos + x0.neg))
        (Eq.trans (congrArg (fun u => (x1.neg + x1.pos) + u) (Nat.add_comm (x0.pos + x2.neg) (x2.pos + x0.neg)))
          (Eq.symm (Nat.add_assoc (x1.neg + x1.pos) (x2.pos + x0.neg) (x0.pos + x2.neg))))
    let t3 : (x1.neg + x1.pos) + (x2.pos + x0.neg) = (x1.pos + x2.pos) + (x0.neg + x1.neg) :=
      Eq.trans (congrAdd (Nat.add_comm x1.neg x1.pos) rfl)
        (Eq.trans (natAdd4Swap0 x1.pos x1.neg x2.pos x0.neg)
          (congrAdd rfl (Nat.add_comm x1.neg x0.neg)))
    Eq.trans (congrAdd t1 rfl)
      (Eq.trans t2 (congrAdd t3 (Nat.add_comm x0.pos x2.neg)))
  Eq.trans h1 (Eq.symm (Eq.trans (natZeroAdd0 _) h2))

-- RLL-34: Universal H^1 = 0 global section realization: if d1CurlZ c == 0, vertex section (0, e01, e02) realizes c.
theorem rll34_h1_zero_global_section_exists (c : Cochain1Z) (hflat : zEq (d1CurlZ c) zZero) :
    cochainEqZ (d0TriangleZ zZero c.e01 c.e02) c :=
  have h01 : zEq (zSub c.e01 zZero) c.e01 := rfl
  have h02 : zEq (zSub c.e02 zZero) c.e02 := rfl
  have h12 : zEq (zSub c.e02 c.e01) c.e12 :=
    -- hflat : ((c.e01.p + c.e12.p) + c.e02.n) + 0 = 0 + ((c.e01.n + c.e12.n) + c.e02.p)
    -- target: (c.e02.p + c.e01.n) + c.e12.n = c.e12.p + (c.e02.n + c.e01.p)
    let flat_clean : (c.e01.pos + c.e12.pos) + c.e02.neg = (c.e01.neg + c.e12.neg) + c.e02.pos :=
      Eq.trans hflat (natZeroAdd0 ((c.e01.neg + c.e12.neg) + c.e02.pos))
    let l_rearr : (c.e02.pos + c.e01.neg) + c.e12.neg = (c.e01.neg + c.e12.neg) + c.e02.pos :=
      Eq.trans (Nat.add_comm (c.e02.pos + c.e01.neg) c.e12.neg)
        (Eq.trans (congrArg (fun u => c.e12.neg + u) (Nat.add_comm c.e02.pos c.e01.neg))
          (Eq.trans (Eq.symm (Nat.add_assoc c.e12.neg c.e01.neg c.e02.pos))
            (congrAdd (Nat.add_comm c.e12.neg c.e01.neg) rfl)))
    let r_rearr : (c.e01.pos + c.e12.pos) + c.e02.neg = c.e12.pos + (c.e02.neg + c.e01.pos) :=
      Eq.trans (congrAdd (Nat.add_comm c.e01.pos c.e12.pos) rfl)
        (Eq.trans (Nat.add_assoc c.e12.pos c.e01.pos c.e02.neg)
          (congrArg (fun u => c.e12.pos + u) (Nat.add_comm c.e01.pos c.e02.neg)))
    Eq.trans l_rearr (Eq.trans (Eq.symm flat_clean) r_rearr)
  And.intro h01 (And.intro h12 h02)

-- RLL-35: Universal split-brain curl veto soundness: nonzero curl rejects every candidate vertex potential.
private theorem zAddEqCompat {a1 a2 b1 b2 : ZInt} (h1 : zEq a1 a2) (h2 : zEq b1 b2) :
    zEq (zAdd a1 b1) (zAdd a2 b2) :=
  Eq.trans (natAdd4Swap0 a1.pos b1.pos a2.neg b2.neg)
    (Eq.trans (congrAdd h1 h2)
      (natAdd4Swap0 a2.pos a1.neg b2.pos b1.neg))

private theorem zNegEqCompat {b1 b2 : ZInt} (h2 : zEq b1 b2) :
    zEq (zNeg b1) (zNeg b2) :=
  Eq.trans (Nat.add_comm b1.neg b2.pos)
    (Eq.trans (Eq.symm h2) (Nat.add_comm b1.pos b2.neg))

private theorem zSubEqCompat {a1 a2 b1 b2 : ZInt} (h1 : zEq a1 a2) (h2 : zEq b1 b2) :
    zEq (zSub a1 b1) (zSub a2 b2) :=
  zAddEqCompat h1 (zNegEqCompat h2)

theorem rll35_split_brain_nonzero_curl_veto (c : Cochain1Z) (x0 x1 x2 : ZInt)
    (hcurl : zEq (d1CurlZ c) zZero -> False) :
    cochainEqZ (d0TriangleZ x0 x1 x2) c -> False :=
  fun hco =>
    let hc1 : zEq (d1CurlZ (d0TriangleZ x0 x1 x2)) (d1CurlZ c) :=
      zSubEqCompat (zAddEqCompat hco.left hco.right.left) hco.right.right
    let hzero : zEq (d1CurlZ c) zZero :=
      zEqTrans (zEqSymm hc1) (rll33_sheaf_coboundary_nilpotent_d1_d0 x0 x1 x2)
    hcurl hzero

-- RLL-36: Certified Pythagorean Givens rotors (3,4,5), (5,12,13), (-33,56,65) & universal norm identity.
theorem rll36_pythagorean_givens_rotors_and_norm (c s r x y : Nat) (hrot : c * c + s * s = r * r) :
    (3 * 3 + 4 * 4 = 5 * 5) /\
    (5 * 5 + 12 * 12 = 13 * 13) /\
    (33 * 33 + 56 * 56 = 65 * 65) /\
    (((c * x + s * y) * (c * x + s * y)) + ((c * y) * (c * y) + (s * x) * (s * x)) =
     ((r * r) * (x * x + y * y)) + ((c * x) * (s * y) + (c * x) * (s * y))) :=
  have h1 : 3 * 3 + 4 * 4 = 5 * 5 := of_decide_eq_true rfl
  have h2 : 5 * 5 + 12 * 12 = 13 * 13 := of_decide_eq_true rfl
  have h3 : 33 * 33 + 56 * 56 = 65 * 65 := of_decide_eq_true rfl
  let A := (c * c) * (x * x)
  let B := (c * c) * (y * y)
  let C := (s * s) * (x * x)
  let D := (s * s) * (y * y)
  let K := (c * x) * (s * y)
  have hSq : (c * x + s * y) * (c * x + s * y) = (A + K) + (K + D) :=
    let p1 : (c * x) * (c * x + s * y) = A + K :=
      Eq.trans (Nat.left_distrib (c * x) (c * x) (s * y))
        (congrAdd (natMul4Swap0 c x c x) rfl)
    let p2 : (s * y) * (c * x + s * y) = K + D :=
      Eq.trans (Nat.left_distrib (s * y) (c * x) (s * y))
        (congrAdd (Nat.mul_comm (s * y) (c * x)) (natMul4Swap0 s y s y))
    Eq.trans (natRightDistrib0 (c * x) (s * y) (c * x + s * y)) (congrAdd p1 p2)
  have hRem : (c * y) * (c * y) + (s * x) * (s * x) = B + C :=
    congrAdd (natMul4Swap0 c y c y) (natMul4Swap0 s x s x)
  have hRhs : (r * r) * (x * x + y * y) = (A + B) + (C + D) :=
    Eq.trans (congrArg (fun u => u * (x * x + y * y)) (Eq.symm hrot))
      (Eq.trans (natRightDistrib0 (c * c) (s * s) (x * x + y * y))
        (congrAdd (Nat.left_distrib (c * c) (x * x) (y * y))
                  (Nat.left_distrib (s * s) (x * x) (y * y))))
  have hMid : ((A + K) + (K + D)) + (B + C) = ((A + B) + (C + D)) + (K + K) :=
    have s1 : (A + B) + (C + D) = (A + D) + (B + C) :=
      Eq.trans (congrAdd rfl (Nat.add_comm C D)) (natAdd4Swap0 A B D C)
    have s2 : ((A + D) + (B + C)) + (K + K) = ((A + D) + (K + K)) + (B + C) :=
      Eq.trans (Nat.add_assoc (A + D) (B + C) (K + K))
        (Eq.trans (congrArg (fun u => (A + D) + u) (Nat.add_comm (B + C) (K + K)))
          (Eq.symm (Nat.add_assoc (A + D) (K + K) (B + C))))
    have s3 : (A + D) + (K + K) = (A + K) + (K + D) :=
      Eq.trans (natAdd4Swap0 A D K K) (congrAdd rfl (Nat.add_comm D K))
    Eq.symm (Eq.trans (congrAdd s1 rfl) (Eq.trans s2 (congrAdd s3 rfl)))
  And.intro h1 (And.intro h2 (And.intro h3
    (Eq.trans (congrAdd hSq hRem)
      (Eq.trans hMid (Eq.symm (congrAdd hRhs rfl))))))

-- RLL-37: Universal GEO-LANG-001 axial hex hyperplane conservation (q + r + s == 0 preserved under addition).
theorem rll37_geolang_axial_hyperplane_conserved (p dp : AxialHexZ)
    (hp : zEq (axialSumZ p) zZero) (hdp : zEq (axialSumZ dp) zZero) :
    zEq (axialSumZ (axialAddZ p dp)) zZero :=
  let hsum : zEq (zAdd (axialSumZ p) (axialSumZ dp)) zZero :=
    zEqTrans (zAddEqCompat hp hdp) (zEqRefl zZero)
  let hrearr_pos : ((p.q.pos + dp.q.pos) + (p.r.pos + dp.r.pos)) + (p.s.pos + dp.s.pos) =
                   ((p.q.pos + p.r.pos) + p.s.pos) + ((dp.q.pos + dp.r.pos) + dp.s.pos) :=
    Eq.trans (congrAdd (natAdd4Swap0 p.q.pos dp.q.pos p.r.pos dp.r.pos) rfl)
      (natAdd4Swap0 (p.q.pos + p.r.pos) (dp.q.pos + dp.r.pos) p.s.pos dp.s.pos)
  let hrearr_neg : ((p.q.neg + dp.q.neg) + (p.r.neg + dp.r.neg)) + (p.s.neg + dp.s.neg) =
                   ((p.q.neg + p.r.neg) + p.s.neg) + ((dp.q.neg + dp.r.neg) + dp.s.neg) :=
    Eq.trans (congrAdd (natAdd4Swap0 p.q.neg dp.q.neg p.r.neg dp.r.neg) rfl)
      (natAdd4Swap0 (p.q.neg + p.r.neg) (dp.q.neg + dp.r.neg) p.s.neg dp.s.neg)
  Eq.trans (congrAdd hrearr_pos rfl)
    (Eq.trans hsum (congrArg (fun u => 0 + u) (Eq.symm hrearr_neg)))

-- RLL-38: Universal Reidemeister-II axial backtrack cancellation (axialSubZ (axialAddZ p dp) dp == p).
private theorem zAddSubCancel0 (a b : ZInt) : zEq (zSub (zAdd a b) b) a :=
  -- ((a.p + b.p) + b.n) + a.n = a.p + ((a.n + b.n) + b.p)
  let k := b.pos + b.neg
  have hL : ((a.pos + b.pos) + b.neg) + a.neg = (a.pos + a.neg) + k :=
    Eq.trans (congrAdd (Nat.add_assoc a.pos b.pos b.neg) rfl)
      (Eq.trans (Nat.add_assoc a.pos k a.neg)
        (Eq.trans (congrArg (fun u => a.pos + u) (Nat.add_comm k a.neg))
          (Eq.symm (Nat.add_assoc a.pos a.neg k))))
  have hR : a.pos + ((a.neg + b.neg) + b.pos) = (a.pos + a.neg) + k :=
    Eq.trans (congrArg (fun u => a.pos + u)
      (Eq.trans (Nat.add_assoc a.neg b.neg b.pos)
        (congrArg (fun w => a.neg + w) (Nat.add_comm b.neg b.pos))))
      (Eq.symm (Nat.add_assoc a.pos a.neg k))
  Eq.trans hL (Eq.symm hR)

theorem rll38_geolang_reidemeister2_backtrack_exact (p dp : AxialHexZ) :
    axialEqZ (axialSubZ (axialAddZ p dp) dp) p :=
  And.intro (zAddSubCancel0 p.q dp.q)
    (And.intro (zAddSubCancel0 p.r dp.r) (zAddSubCancel0 p.s dp.s))

-- RLL-39: Exhaustive 24 x 24 = 576 GEO-LANG-001 noun-verb canonical serialization bijection.
def geoLang24x24BijectionOk : Bool :=
  (List.range 24).all (fun n =>
    (List.range 24).all (fun v =>
      let code := encodeGeoLang576 n v
      (code < 576) && (decodeGeoLangNoun code == n) && (decodeGeoLangVerb code == v)))

theorem rll39_geolang_576_canonical_bijection :
    geoLang24x24BijectionOk = true := by
  decide

-- RLL-40: Z_65521 modular prime sheaf coboundary nilpotency across boundary landmarks.
def d0Mod65521 (x0 x1 x2 : Nat) : Prod Nat (Prod Nat Nat) :=
  (((x1 % 65521) + 65521 - (x0 % 65521)) % 65521,
   ((x2 % 65521) + 65521 - (x1 % 65521)) % 65521,
   ((x2 % 65521) + 65521 - (x0 % 65521)) % 65521)

def d1CurlMod65521 (e : Prod Nat (Prod Nat Nat)) : Nat :=
  ((e.1 + e.2.1) + 65521 - (e.2.2 % 65521)) % 65521

theorem rll40_z65521_modular_sheaf_coboundary_zero :
    d1CurlMod65521 (d0Mod65521 4913 65519 1741) = 0 /\
    d1CurlMod65521 (d0Mod65521 65520 0 32768) = 0 := by
  decide

end RosettaLab05
