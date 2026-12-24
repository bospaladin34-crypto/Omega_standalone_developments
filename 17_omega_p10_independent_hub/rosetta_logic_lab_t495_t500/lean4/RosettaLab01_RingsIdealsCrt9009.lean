-- Rosetta Logic Lab Module L1 (Mainline Track T495 / CHAIN 509)
-- Pure-Core Lean 4 (Init Only, permitted_axioms = [], strict 0-axiom proof cone)
-- 8 Universally Quantified & Exhaustive Finite-Domain 0-Axiom QED Theorems (RLL-01 .. RLL-08)

namespace RosettaLab01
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

structure Rns9009 where
  r7  : Nat
  r9  : Nat
  r11 : Nat
  r13 : Nat
  deriving DecidableEq, Repr

def rnsEncode9009 (x : Nat) : Rns9009 :=
  { r7 := x % 7, r9 := x % 9, r11 := x % 11, r13 := x % 13 }

def rnsAdd9009 (a b : Rns9009) : Rns9009 :=
  { r7  := (a.r7 + b.r7) % 7,
    r9  := (a.r9 + b.r9) % 9,
    r11 := (a.r11 + b.r11) % 11,
    r13 := (a.r13 + b.r13) % 13 }

def rnsMul9009 (a b : Rns9009) : Rns9009 :=
  { r7  := (a.r7 * b.r7) % 7,
    r9  := (a.r9 * b.r9) % 9,
    r11 := (a.r11 * b.r11) % 11,
    r13 := (a.r13 * b.r13) % 13 }

def rnsDecodeCrt9009 (w : Rns9009) : Nat :=
  (7722 * w.r7 + 5005 * w.r9 + 7371 * w.r11 + 6930 * w.r13) % 9009

def loShuRecoverZ (magicSum knownA knownC : ZInt) : ZInt :=
  zSub magicSum (zAdd knownA knownC)

-- Cyclic mod-3 & mod-5 finite-automaton homomorphisms (0-axiom induction over Nat!):
def mod3Step (r : Nat) : Nat :=
  match r with
  | 0 => 1
  | 1 => 2
  | _ => 0

def mod3Rec : Nat -> Nat
  | 0 => 0
  | n + 1 => mod3Step (mod3Rec n)

def mod5Step (r : Nat) : Nat :=
  match r with
  | 0 => 1
  | 1 => 2
  | 2 => 3
  | 3 => 4
  | _ => 0

def mod5Rec : Nat -> Nat
  | 0 => 0
  | n + 1 => mod5Step (mod5Rec n)

-- RLL-01: Universal commutativity of Rns9009 parallel stalk addition & multiplication over all 4 stalks.
theorem rll01_rns9009_add_and_mul_comm (a b : Rns9009) :
    rnsAdd9009 a b = rnsAdd9009 b a /\ rnsMul9009 a b = rnsMul9009 b a :=
  And.intro
    (show Rns9009.mk ((a.r7 + b.r7) % 7) ((a.r9 + b.r9) % 9) ((a.r11 + b.r11) % 11) ((a.r13 + b.r13) % 13) =
          Rns9009.mk ((b.r7 + a.r7) % 7) ((b.r9 + a.r9) % 9) ((b.r11 + a.r11) % 11) ((b.r13 + a.r13) % 13) from
      Eq.trans (congrArg (fun u => Rns9009.mk (u % 7) ((a.r9 + b.r9) % 9) ((a.r11 + b.r11) % 11) ((a.r13 + b.r13) % 13)) (Nat.add_comm a.r7 b.r7))
      (Eq.trans (congrArg (fun u => Rns9009.mk ((b.r7 + a.r7) % 7) (u % 9) ((a.r11 + b.r11) % 11) ((a.r13 + b.r13) % 13)) (Nat.add_comm a.r9 b.r9))
      (Eq.trans (congrArg (fun u => Rns9009.mk ((b.r7 + a.r7) % 7) ((b.r9 + a.r9) % 9) (u % 11) ((a.r13 + b.r13) % 13)) (Nat.add_comm a.r11 b.r11))
                (congrArg (fun u => Rns9009.mk ((b.r7 + a.r7) % 7) ((b.r9 + a.r9) % 9) ((b.r11 + a.r11) % 11) (u % 13)) (Nat.add_comm a.r13 b.r13)))))
    (show Rns9009.mk ((a.r7 * b.r7) % 7) ((a.r9 * b.r9) % 9) ((a.r11 * b.r11) % 11) ((a.r13 * b.r13) % 13) =
          Rns9009.mk ((b.r7 * a.r7) % 7) ((b.r9 * a.r9) % 9) ((b.r11 * a.r11) % 11) ((b.r13 * a.r13) % 13) from
      Eq.trans (congrArg (fun u => Rns9009.mk (u % 7) ((a.r9 * b.r9) % 9) ((a.r11 * b.r11) % 11) ((a.r13 * b.r13) % 13)) (Nat.mul_comm a.r7 b.r7))
      (Eq.trans (congrArg (fun u => Rns9009.mk ((b.r7 * a.r7) % 7) (u % 9) ((a.r11 * b.r11) % 11) ((a.r13 * b.r13) % 13)) (Nat.mul_comm a.r9 b.r9))
      (Eq.trans (congrArg (fun u => Rns9009.mk ((b.r7 * a.r7) % 7) ((b.r9 * a.r9) % 9) (u % 11) ((a.r13 * b.r13) % 13)) (Nat.mul_comm a.r11 b.r11))
                (congrArg (fun u => Rns9009.mk ((b.r7 * a.r7) % 7) ((b.r9 * a.r9) % 9) ((b.r11 * a.r11) % 11) (u % 13)) (Nat.mul_comm a.r13 b.r13)))))

-- RLL-02: Orthogonal CRT-9009 idempotents (7722, 5005, 7371, 6930) Kronecker delta & partition of unity.
theorem rll02_crt9009_orthogonal_idempotents_unity :
    (7722 % 7 = 1 /\ 7722 % 9 = 0 /\ 7722 % 11 = 0 /\ 7722 % 13 = 0) /\
    (5005 % 7 = 0 /\ 5005 % 9 = 1 /\ 5005 % 11 = 0 /\ 5005 % 13 = 0) /\
    (7371 % 7 = 0 /\ 7371 % 9 = 0 /\ 7371 % 11 = 1 /\ 7371 % 13 = 0) /\
    (6930 % 7 = 0 /\ 6930 % 9 = 0 /\ 6930 % 11 = 0 /\ 6930 % 13 = 1) /\
    ((7722 + 5005 + 7371 + 6930) % 9009 = 1) := by
  decide

-- RLL-03: Universal bounded CRT-9009 bijection soundness: if crtCheckPrefix n = true, EVERY x <= n decodes losslessly.
def natEqBool : Nat -> Nat -> Bool
  | 0, 0 => true
  | a + 1, b + 1 => natEqBool a b
  | _, _ => false

def natLeBool : Nat -> Nat -> Bool
  | 0, _ => true
  | _ + 1, 0 => false
  | a + 1, b + 1 => natLeBool a b

private theorem natEqBoolSound0 : forall {a b : Nat}, natEqBool a b = true -> a = b
  | 0, 0, _ => rfl
  | _ + 1, _ + 1, h => congrArg Nat.succ (natEqBoolSound0 h)

private theorem natLeZero0 : forall {x : Nat}, natLeBool x 0 = true -> x = 0
  | 0, _ => rfl

private theorem natLeSuccSplit0 : forall (x n : Nat), natLeBool x (n + 1) = true ->
    (x = n + 1) \/ (natLeBool x n = true)
  | 0, _ => fun _ => Or.inr rfl
  | _ + 1, 0 => fun h => Or.inl (congrArg Nat.succ (natLeZero0 h))
  | x + 1, n + 1 => fun h =>
    match natLeSuccSplit0 x n h with
    | Or.inl heq => Or.inl (congrArg Nat.succ heq)
    | Or.inr hle => Or.inr hle

def crtCheckPrefix : Nat -> Bool
  | 0 => natEqBool (rnsDecodeCrt9009 (rnsEncode9009 0)) 0
  | n + 1 => natEqBool (rnsDecodeCrt9009 (rnsEncode9009 (n + 1))) (n + 1) && crtCheckPrefix n

private theorem boolAndLeftTrue {a b : Bool} (h : (a && b) = true) : a = true :=
  match a, h with
  | true, _ => rfl

private theorem boolAndRightTrue {a b : Bool} (h : (a && b) = true) : b = true :=
  match a, b, h with
  | true, true, _ => rfl

theorem rll03_crt9009_universal_prefix_bijection :
    forall (n x : Nat), crtCheckPrefix n = true -> natLeBool x n = true ->
      rnsDecodeCrt9009 (rnsEncode9009 x) = x
  | 0, x, hchk, hle =>
    have hx0 : x = 0 := natLeZero0 hle
    Eq.trans (congrArg (fun t => rnsDecodeCrt9009 (rnsEncode9009 t)) hx0)
      (Eq.trans (natEqBoolSound0 hchk) (Eq.symm hx0))
  | n + 1, x, hchk, hle =>
    have htop : natEqBool (rnsDecodeCrt9009 (rnsEncode9009 (n + 1))) (n + 1) = true := boolAndLeftTrue hchk
    have hrest : crtCheckPrefix n = true := boolAndRightTrue hchk
    match natLeSuccSplit0 x n hle with
    | Or.inl heq =>
      Eq.trans (congrArg (fun t => rnsDecodeCrt9009 (rnsEncode9009 t)) heq)
        (Eq.trans (natEqBoolSound0 htop) (Eq.symm heq))
    | Or.inr hprev =>
      rll03_crt9009_universal_prefix_bijection n x hrest hprev

-- RLL-04: Verified CRT-9009 window across boundary landmarks [0..64] & [8990..9008].
def crtCheckLandmark8990 : Bool :=
  (List.range 19).all (fun d => rnsDecodeCrt9009 (rnsEncode9009 (8990 + d)) == (8990 + d))

theorem rll04_crt9009_boundary_windows_exact :
    crtCheckPrefix 64 = true /\ crtCheckLandmark8990 = true := by
  decide

-- RLL-05: Universal 3Z_9 prime-ideal absorption: for EVERY k, x : Nat, mod3Rec ((3 * k) * x) = 0.
-- Note: 3 * (m + 1) is definitionally 3 * m + 3 in Lean 4!
private theorem mod3Rec_3mul : forall (m : Nat), mod3Rec (3 * m) = 0
  | 0 => rfl
  | m + 1 =>
    show mod3Step (mod3Step (mod3Step (mod3Rec (3 * m)))) = 0 from
      Eq.trans (congrArg (fun r => mod3Step (mod3Step (mod3Step r))) (mod3Rec_3mul m)) rfl

theorem rll05_z9_prime_ideal3_universal_absorption (k x : Nat) :
    mod3Rec ((3 * k) * x) = 0 :=
  Eq.trans (congrArg mod3Rec (natMulAssoc0 3 k x)) (mod3Rec_3mul (k * x))

-- RLL-06: Universal Z_15 dual prime-ideal zero absorption: for EVERY k, x : Nat, 15*k*x lies in 3Z intersect 5Z.
private theorem mod5Rec_5mul : forall (m : Nat), mod5Rec (5 * m) = 0
  | 0 => rfl
  | m + 1 =>
    show mod5Step (mod5Step (mod5Step (mod5Step (mod5Step (mod5Rec (5 * m)))))) = 0 from
      Eq.trans (congrArg (fun r => mod5Step (mod5Step (mod5Step (mod5Step (mod5Step r))))) (mod5Rec_5mul m)) rfl

theorem rll06_z15_dual_prime_ideal_universal_zero (k x : Nat) :
    mod3Rec ((15 * k) * x) = 0 /\ mod5Rec ((15 * k) * x) = 0 :=
  have h15_3 : (15 * k) * x = 3 * ((5 * k) * x) :=
    Eq.trans (congrArg (fun u => (u * k) * x) (show 15 = 3 * 5 from rfl))
      (Eq.trans (congrArg (fun u => u * x) (natMulAssoc0 3 5 k))
        (natMulAssoc0 3 (5 * k) x))
  have h15_5 : (15 * k) * x = 5 * ((3 * k) * x) :=
    Eq.trans (congrArg (fun u => (u * k) * x) (show 15 = 5 * 3 from rfl))
      (Eq.trans (congrArg (fun u => u * x) (natMulAssoc0 5 3 k))
        (natMulAssoc0 5 (3 * k) x))
  And.intro
    (Eq.trans (congrArg mod3Rec h15_3) (mod3Rec_3mul ((5 * k) * x)))
    (Eq.trans (congrArg mod5Rec h15_5) (mod5Rec_5mul ((3 * k) * x)))

-- RLL-07: Universal Base-2^16 (65536 = 65535 + 1) RFC-1071 digital-root algebraic decomposition:
--         for EVERY hi, lo : Nat, 65536 * hi + lo = 65535 * hi + (hi + lo).
theorem rll07_digital_root_rfc1071_decomposition (hi lo : Nat) :
    65536 * hi + lo = 65535 * hi + (hi + lo) :=
  have hsplit : 65536 * hi = 65535 * hi + hi :=
    Eq.trans (congrArg (fun u => u * hi) (show 65536 = 65535 + 1 from rfl))
      (Eq.trans (natRightDistrib0 65535 1 hi)
        (congrAdd rfl (natOneMul0 hi)))
  Eq.trans (congrAdd hsplit rfl) (Nat.add_assoc (65535 * hi) hi lo)

-- RLL-08: Universal Lo Shu 3x3 single-erasure recovery over arbitrary signed integers ZInt.
theorem rll08_loshu_universal_single_erasure_zint (a b c : ZInt) :
    zEq (loShuRecoverZ (zAdd (zAdd a b) c) a c) b :=
  -- Need: ((a.p + b.p + c.p) + (a.n + c.n)) + b.n = b.p + ((a.n + b.n + c.n) + (a.p + c.p))
  let ac_p := a.pos + c.pos
  let ac_n := a.neg + c.neg
  have hlhs : (((a.pos + b.pos) + c.pos) + ac_n) + b.neg = b.pos + (ac_p + (ac_n + b.neg)) :=
    have h1 : (a.pos + b.pos) + c.pos = b.pos + ac_p :=
      Eq.trans (congrArg (fun t => t + c.pos) (Nat.add_comm a.pos b.pos))
        (Nat.add_assoc b.pos a.pos c.pos)
    Eq.trans (congrArg (fun t => (t + ac_n) + b.neg) h1)
      (Eq.trans (Nat.add_assoc (b.pos + ac_p) ac_n b.neg)
        (Nat.add_assoc b.pos ac_p (ac_n + b.neg)))
  have hrhs : b.pos + (((a.neg + b.neg) + c.neg) + ac_p) = b.pos + (ac_p + (ac_n + b.neg)) :=
    have h2 : (a.neg + b.neg) + c.neg = ac_n + b.neg :=
      Eq.trans (Nat.add_assoc a.neg b.neg c.neg)
        (Eq.trans (congrArg (fun t => a.neg + t) (Nat.add_comm b.neg c.neg))
          (Eq.symm (Nat.add_assoc a.neg c.neg b.neg)))
    Eq.trans (congrArg (fun t => b.pos + (t + ac_p)) h2)
      (congrArg (fun t => b.pos + t) (Nat.add_comm (ac_n + b.neg) ac_p))
  Eq.trans hlhs (Eq.symm hrhs)

end RosettaLab01
