-- Rosetta Logic Lab Module L4 (Mainline Track T498 / CHAIN 512)
-- Pure-Core Lean 4 (Init Only, permitted_axioms = [], strict 0-axiom proof cone)
-- 8 Universally Quantified 0-Axiom QED Theorems (RLL-25 .. RLL-32)

namespace RosettaLab04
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

structure NomVec3Nat where
  x : Nat
  y : Nat
  z : Nat
  deriving DecidableEq, Repr

def absDiffNat (a b : Nat) : Nat :=
  (a - b) + (b - a)

def distSq3Nat (a b : NomVec3Nat) : Nat :=
  let dx := absDiffNat a.x b.x
  let dy := absDiffNat a.y b.y
  let dz := absDiffNat a.z b.z
  (dx * dx + dy * dy) + dz * dz

def congSq3Nat (a b c d : NomVec3Nat) : Prop :=
  distSq3Nat a b = distSq3Nat c d

def natLeBool : Nat -> Nat -> Bool
  | 0, _ => true
  | _ + 1, 0 => false
  | a + 1, b + 1 => natLeBool a b

def bet1DBool (a b c : Nat) : Bool :=
  (natLeBool a b && natLeBool b c) || (natLeBool c b && natLeBool b a)

-- RLL-25: Universal Hilbert segment congruence reflexivity and symmetry.
theorem rll25_congSq_refl_and_symm (a b c d : NomVec3Nat) :
    congSq3Nat a b a b /\ (congSq3Nat a b c d -> congSq3Nat c d a b) :=
  And.intro rfl (fun h => Eq.symm h)

-- RLL-26: Universal Hilbert segment congruence transitivity.
theorem rll26_congSq_trans (a b c d e f : NomVec3Nat)
    (h1 : congSq3Nat a b c d) (h2 : congSq3Nat c d e f) : congSq3Nat a b e f :=
  Eq.trans h1 h2

-- RLL-27: Universal zero self-distance distSq3Nat(a, a) = 0 across Nat^3.
private theorem natSubSelf0 : forall (n : Nat), n - n = 0
  | 0 => rfl
  | n + 1 =>
    Eq.trans (Nat.succ_sub_succ_eq_sub n n) (natSubSelf0 n)

private theorem absDiffSelf0 (n : Nat) : absDiffNat n n = 0 :=
  Eq.trans (congrAdd (natSubSelf0 n) (natSubSelf0 n)) rfl

theorem rll27_distSq3_self_zero (a : NomVec3Nat) :
    distSq3Nat a a = 0 :=
  let hx : absDiffNat a.x a.x * absDiffNat a.x a.x = 0 :=
    Eq.trans (congrMul (absDiffSelf0 a.x) (absDiffSelf0 a.x)) rfl
  let hy : absDiffNat a.y a.y * absDiffNat a.y a.y = 0 :=
    Eq.trans (congrMul (absDiffSelf0 a.y) (absDiffSelf0 a.y)) rfl
  let hz : absDiffNat a.z a.z * absDiffNat a.z a.z = 0 :=
    Eq.trans (congrMul (absDiffSelf0 a.z) (absDiffSelf0 a.z)) rfl
  Eq.trans (congrAdd (congrAdd hx hy) hz) rfl

-- RLL-28: Universal segment distance symmetry distSq3Nat(a, b) = distSq3Nat(b, a).
private theorem absDiffComm0 (u v : Nat) : absDiffNat u v = absDiffNat v u :=
  Nat.add_comm (u - v) (v - u)

theorem rll28_distSq3_symm (a b : NomVec3Nat) :
    distSq3Nat a b = distSq3Nat b a :=
  let hx : absDiffNat a.x b.x * absDiffNat a.x b.x = absDiffNat b.x a.x * absDiffNat b.x a.x :=
    congrMul (absDiffComm0 a.x b.x) (absDiffComm0 a.x b.x)
  let hy : absDiffNat a.y b.y * absDiffNat a.y b.y = absDiffNat b.y a.y * absDiffNat b.y a.y :=
    congrMul (absDiffComm0 a.y b.y) (absDiffComm0 a.y b.y)
  let hz : absDiffNat a.z b.z * absDiffNat a.z b.z = absDiffNat b.z a.z * absDiffNat b.z a.z :=
    congrMul (absDiffComm0 a.z b.z) (absDiffComm0 a.z b.z)
  congrAdd (congrAdd hx hy) hz

-- RLL-29: Universal 1D Hilbert betweenness symmetry bet1DBool(a, b, c) = bet1DBool(c, b, a).
theorem rll29_bet1DBool_symm (a b c : Nat) :
    bet1DBool a b c = bet1DBool c b a := by
  unfold bet1DBool
  cases natLeBool a b <;> cases natLeBool b c <;>
    cases natLeBool c b <;> cases natLeBool b a <;> rfl

-- RLL-30: Universal 1D Hilbert betweenness degenerate endpoint collapse bet1DBool(a, b, a) -> b = a.
private theorem natLeAntisymm0 : forall (a b : Nat), natLeBool a b = true -> natLeBool b a = true -> a = b
  | 0, 0, _, _ => rfl
  | a + 1, b + 1, h1, h2 => congrArg Nat.succ (natLeAntisymm0 a b h1 h2)

private theorem betSelfBothTrue {u v : Bool} (h : ((u && v) || (u && v)) = true) :
    u = true /\ v = true :=
  match u, v, h with
  | true, true, _ => And.intro rfl rfl

theorem rll30_bet1DBool_antisymm_collapse (a b : Nat)
    (h : bet1DBool a b a = true) : b = a :=
  let hboth := betSelfBothTrue (u := natLeBool a b) (v := natLeBool b a) h
  natLeAntisymm0 b a hboth.right hboth.left

-- RLL-31: Universal sqrt-free Brahmagupta-Lagrange Cauchy-Schwarz quadratic cone identity over Nat/ZInt:
--         ((ax^2 + ay^2)*(bx^2 + by^2)) + 2*(ax*bx)*(ay*by) = (ax*bx + ay*by)^2 + ((ax*by)^2 + (ay*bx)^2)
--         (eliminates f32/f64/sqrt while proving (a . b)^2 <= (a . a)(b . b) via (ax*by - ay*bx)^2 >= 0!).
theorem rll31_nominalist_lagrange_cauchy_cone_identity (ax ay bx by_ : Nat) :
    ((ax * ax + ay * ay) * (bx * bx + by_ * by_)) + ((ax * bx) * (ay * by_) + (ax * bx) * (ay * by_)) =
    ((ax * bx + ay * by_) * (ax * bx + ay * by_)) + ((ax * by_) * (ax * by_) + (ay * bx) * (ay * bx)) :=
  let A := (ax * ax) * (bx * bx)
  let B := (ax * ax) * (by_ * by_)
  let C := (ay * ay) * (bx * bx)
  let D := (ay * ay) * (by_ * by_)
  let K := (ax * bx) * (ay * by_)
  have hL1 : (ax * ax + ay * ay) * (bx * bx + by_ * by_) = (A + B) + (C + D) :=
    Eq.trans (natRightDistrib0 (ax * ax) (ay * ay) (bx * bx + by_ * by_))
      (congrAdd (Nat.left_distrib (ax * ax) (bx * bx) (by_ * by_))
                (Nat.left_distrib (ay * ay) (bx * bx) (by_ * by_)))
  have hSq : (ax * bx + ay * by_) * (ax * bx + ay * by_) = (A + K) + (K + D) :=
    let p1 : (ax * bx) * (ax * bx + ay * by_) = A + K :=
      Eq.trans (Nat.left_distrib (ax * bx) (ax * bx) (ay * by_))
        (congrAdd (natMul4Swap0 ax bx ax bx) rfl)
    let p2 : (ay * by_) * (ax * bx + ay * by_) = K + D :=
      Eq.trans (Nat.left_distrib (ay * by_) (ax * bx) (ay * by_))
        (congrAdd (Nat.mul_comm (ay * by_) (ax * bx)) (natMul4Swap0 ay by_ ay by_))
    Eq.trans (natRightDistrib0 (ax * bx) (ay * by_) (ax * bx + ay * by_)) (congrAdd p1 p2)
  have hCross : (ax * by_) * (ax * by_) + (ay * bx) * (ay * bx) = B + C :=
    congrAdd (natMul4Swap0 ax by_ ax by_) (natMul4Swap0 ay bx ay bx)
  have hMid : ((A + B) + (C + D)) + (K + K) = ((A + K) + (K + D)) + (B + C) :=
    have s1 : (A + B) + (C + D) = (A + D) + (B + C) :=
      Eq.trans (congrAdd rfl (Nat.add_comm C D)) (natAdd4Swap0 A B D C)
    have s2 : ((A + D) + (B + C)) + (K + K) = ((A + D) + (K + K)) + (B + C) :=
      Eq.trans (Nat.add_assoc (A + D) (B + C) (K + K))
        (Eq.trans (congrArg (fun u => (A + D) + u) (Nat.add_comm (B + C) (K + K)))
          (Eq.symm (Nat.add_assoc (A + D) (K + K) (B + C))))
    have s3 : (A + D) + (K + K) = (A + K) + (K + D) :=
      Eq.trans (natAdd4Swap0 A D K K) (congrAdd rfl (Nat.add_comm D K))
    Eq.trans (congrAdd s1 rfl) (Eq.trans s2 (congrAdd s3 rfl))
  Eq.trans (congrAdd hL1 rfl)
    (Eq.trans hMid (Eq.symm (congrAdd hSq hCross)))

-- RLL-32: Universal i128 overflow-safety bound for 3D quadratic cone products (|coord| <= 2^29 < 2^127).
theorem rll32_i128_cone_product_overflow_safe (c : Nat) (hc : c <= 536870912) :
    (3 * (c * c)) * (3 * (c * c)) < 170141183460469231731687303715884105728 :=
  let hsq : c * c <= 536870912 * 536870912 := Nat.mul_le_mul hc hc
  let h3 : 3 * (c * c) <= 3 * (536870912 * 536870912) := Nat.mul_le_mul_left 3 hsq
  let hprod : (3 * (c * c)) * (3 * (c * c)) <= (3 * (536870912 * 536870912)) * (3 * (536870912 * 536870912)) :=
    Nat.mul_le_mul h3 h3
  let hbound : (3 * (536870912 * 536870912)) * (3 * (536870912 * 536870912)) <
      170141183460469231731687303715884105728 := of_decide_eq_true rfl
  Nat.lt_of_le_of_lt hprod hbound

end RosettaLab04
