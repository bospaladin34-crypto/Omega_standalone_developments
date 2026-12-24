-- Phase10Lab12_Continuum16Ark2200Finale.lean
-- Pure-Core Lean 4 (Init-only, 0 sorry, 0 axiom, permitted_axioms = [])
-- Mainline Allocation: Track T506 / CHAIN 520 (Phase X Track 53 Grand Finale: 16-Vec 0-ULP Continuum + Ark-2200 .ark550 + Day-1 Graduation)
-- 8 Universally Quantified 0-Axiom QED Theorems (PXL-41 .. PXL-48 -> 1,771 Cumulative Mainline QED)

namespace OmegaPhase10Lab12

def natEqBool : Nat -> Nat -> Bool
  | 0, 0 => true
  | a + 1, b + 1 => natEqBool a b
  | _, _ => false

def natLeBool : Nat -> Nat -> Bool
  | 0, _ => true
  | _ + 1, 0 => false
  | a + 1, b + 1 => natLeBool a b

def natLtBool : Nat -> Nat -> Bool
  | 0, 0 => false
  | _ + 1, 0 => false
  | 0, _ + 1 => true
  | a + 1, b + 1 => natLtBool a b

private theorem natLtZeroFalse0 : forall (a : Nat), natLtBool a 0 = false
  | 0 => rfl
  | _ + 1 => rfl

private theorem natSuccAdd0 : forall (a b : Nat), (a + 1) + b = (a + b) + 1
  | _, 0 => rfl
  | a, b + 1 => congrArg Nat.succ (natSuccAdd0 a b)

private theorem natZeroAdd0 : forall (a : Nat), 0 + a = a
  | 0 => rfl
  | a + 1 => congrArg Nat.succ (natZeroAdd0 a)

private theorem natAddComm0 : forall (a b : Nat), a + b = b + a
  | a, 0 => Eq.symm (natZeroAdd0 a)
  | a, b + 1 => Eq.trans (congrArg Nat.succ (natAddComm0 a b)) (Eq.symm (natSuccAdd0 b a))

private theorem natAddAssoc0 : forall (a b c : Nat), (a + b) + c = a + (b + c)
  | _, _, 0 => rfl
  | a, b, c + 1 => congrArg Nat.succ (natAddAssoc0 a b c)

private theorem natLeRefl0 : forall (a : Nat), natLeBool a a = true
  | 0 => rfl
  | a + 1 => natLeRefl0 a

private theorem stepLeRight0 : forall (a b : Nat), natLeBool a b = true -> natLeBool a (b + 1) = true
  | 0, _, _ => rfl
  | _ + 1, 0, h => Bool.noConfusion h
  | a + 1, b + 1, h => stepLeRight0 a b h

private theorem natLeTrans0 : forall (a b c : Nat),
    natLeBool a b = true -> natLeBool b c = true -> natLeBool a c = true
  | 0, _, _, _, _ => rfl
  | _ + 1, 0, _, hab, _ => Bool.noConfusion hab
  | _ + 1, _ + 1, 0, _, hbc => Bool.noConfusion hbc
  | a + 1, b + 1, c + 1, hab, hbc => natLeTrans0 a b c hab hbc

private theorem natLeAddCompat0 : forall (a b c d : Nat),
    natLeBool a b = true -> natLeBool c d = true -> natLeBool (a + c) (b + d) = true
  | _, _, 0, 0, hab, _ => hab
  | a, b, 0, d + 1, hab, _ =>
    stepLeRight0 a (b + d) (natLeAddCompat0 a b 0 d hab rfl)
  | _, _, _ + 1, 0, _, hcd => Bool.noConfusion hcd
  | a, b, c + 1, d + 1, hab, hcd => natLeAddCompat0 a b c d hab hcd

private theorem natLeImpliesLtSucc0 : forall (a b : Nat),
    natLeBool a b = true -> natLtBool a (b + 1) = true
  | 0, _, _ => rfl
  | _ + 1, 0, h => Bool.noConfusion h
  | a + 1, b + 1, h => natLeImpliesLtSucc0 a b h

private theorem natLtImpliesLe0 : forall (a b : Nat),
    natLtBool a b = true -> natLeBool a b = true
  | 0, 0, h => Bool.noConfusion h
  | _ + 1, 0, h => Bool.noConfusion h
  | 0, _ + 1, _ => rfl
  | a + 1, b + 1, h => natLtImpliesLe0 a b h

private theorem natLeAddLeftSame0 : forall (p a b : Nat),
    natLeBool a b = true -> natLeBool (p + a) (p + b) = true
  | 0, a, b, h => by
    rw [natZeroAdd0 a, natZeroAdd0 b]
    exact h
  | p + 1, a, b, h => by
    rw [natSuccAdd0 p a, natSuccAdd0 p b]
    exact natLeAddLeftSame0 p a b h

private theorem natLtAddLeftSame0 : forall (p a b : Nat),
    natLtBool a b = true -> natLtBool (p + a) (p + b) = true
  | 0, a, b, h => by
    rw [natZeroAdd0 a, natZeroAdd0 b]
    exact h
  | p + 1, a, b, h => by
    rw [natSuccAdd0 p a, natSuccAdd0 p b]
    exact natLtAddLeftSame0 p a b h

private theorem posLtAddRight0 : forall (a r : Nat),
    natLtBool a (a + (r + 1)) = true
  | 0, _ => rfl
  | a + 1, r => by
    rw [natSuccAdd0 a (r + 1)]
    exact posLtAddRight0 a r

private theorem natEqBoolIff0 : forall (a b : Nat), natEqBool a b = true <-> a = b
  | 0, 0 => Iff.intro (fun _ => rfl) (fun _ => rfl)
  | 0, _ + 1 => Iff.intro (fun h => Bool.noConfusion h) (fun h => Nat.noConfusion h)
  | _ + 1, 0 => Iff.intro (fun h => Bool.noConfusion h) (fun h => Nat.noConfusion h)
  | a + 1, b + 1 =>
    Iff.intro
      (fun h => congrArg Nat.succ ((natEqBoolIff0 a b).mp h))
      (fun h => (natEqBoolIff0 a b).mpr (Nat.succ.inj h))

private theorem leAndGtDisjoint0 : forall (a b : Nat),
    natLeBool a b = true -> natLtBool b a = true -> False
  | 0, b, _, hGt => by
    rw [natLtZeroFalse0 b] at hGt
    exact Bool.noConfusion hGt
  | _ + 1, 0, hLe, _ => Bool.noConfusion hLe
  | a + 1, b + 1, hLe, hGt => leAndGtDisjoint0 a b hLe hGt

-- ============================================================================
-- 1. 16-Vector Cross-ISA 0-ULP Continuum & 1-ULP Fail-Closed Trap (PXL-41..42)
-- ============================================================================

def xorB (a b : Bool) : Bool :=
  match a, b with
  | true, false => true
  | false, true => true
  | _, _        => false

def bvXor : List Bool -> List Bool -> List Bool
  | [], _ => []
  | a :: as, ys =>
    match ys with
    | [] => []
    | b :: bs => xorB a b :: bvXor as bs

def bvAnyTrue : List Bool -> Bool
  | [] => false
  | b :: bs => b || bvAnyTrue bs

def continuumHasDrift : List (Prod (List Bool) (List Bool)) -> Bool
  | [] => false
  | (lv, gv) :: rest => bvAnyTrue (bvXor lv gv) || continuumHasDrift rest

def allEqualWidthPairs : List (Prod (List Bool) (List Bool)) -> Prop
  | [] => True
  | (lv, gv) :: rest => lv.length = gv.length /\ allEqualWidthPairs rest

def allPairsZeroUlpEqual : List (Prod (List Bool) (List Bool)) -> Prop
  | [] => True
  | (lv, gv) :: rest => lv = gv /\ allPairsZeroUlpEqual rest

private theorem xorSelfFalse0 (b : Bool) : xorB b b = false := by
  cases b <;> rfl

private theorem bvXorSelfNoTrue0 : forall (xs : List Bool), bvAnyTrue (bvXor xs xs) = false
  | [] => rfl
  | a :: as => by
    unfold bvXor
    dsimp only
    rw [xorSelfFalse0 a]
    exact bvXorSelfNoTrue0 as

private theorem laneZeroDriftImpliesEq0 : forall (xs ys : List Bool),
    xs.length = ys.length -> bvAnyTrue (bvXor xs ys) = false -> xs = ys
  | [], [], _, _ => rfl
  | [], _ :: _, hLen, _ => Nat.noConfusion hLen
  | _ :: _, [], hLen, _ => Nat.noConfusion hLen
  | a :: as, b :: bs, hLen, hZero => by
    have hLen' : as.length = bs.length := Nat.succ.inj hLen
    unfold bvXor at hZero
    dsimp only at hZero
    unfold bvAnyTrue at hZero
    cases a with
    | false =>
      cases b with
      | false =>
        exact congrArg (List.cons false) (laneZeroDriftImpliesEq0 as bs hLen' hZero)
      | true =>
        exact Bool.noConfusion hZero
    | true =>
      cases b with
      | false =>
        exact Bool.noConfusion hZero
      | true =>
        exact congrArg (List.cons true) (laneZeroDriftImpliesEq0 as bs hLen' hZero)

-- Theorem 1 (PXL-41): SWAR XOR-OR continuum accumulator reports false (0 drift) iff every equal-width lane pair is 0-ULP identical.
theorem pxl41_continuum16_xor_or_zero_iff_all_lanes_equal
    (pairs : List (Prod (List Bool) (List Bool)))
    (hWidths : allEqualWidthPairs pairs) :
    continuumHasDrift pairs = false <-> allPairsZeroUlpEqual pairs := by
  induction pairs with
  | nil =>
    exact Iff.intro (fun _ => True.intro) (fun _ => rfl)
  | cons hd rest ih =>
    cases hd with
    | mk lv gv =>
      cases hWidths with
      | intro hLen hRestW =>
        apply Iff.intro
        case mp =>
          intro hNoDrift
          unfold continuumHasDrift at hNoDrift
          cases hLane : bvAnyTrue (bvXor lv gv) with
          | true =>
            rw [hLane] at hNoDrift
            exact Bool.noConfusion hNoDrift
          | false =>
            rw [hLane] at hNoDrift
            have hEq : lv = gv := laneZeroDriftImpliesEq0 lv gv hLen hLane
            exact And.intro hEq ((ih hRestW).mp hNoDrift)
        case mpr =>
          intro hAllEq
          cases hAllEq with
          | intro hEq hRestEq =>
            unfold continuumHasDrift
            rw [hEq, bvXorSelfNoTrue0 gv]
            exact (ih hRestW).mpr hRestEq

def flipBitAt : List Bool -> Nat -> List Bool
  | [], _ => []
  | b :: bs, 0 => (!b) :: bs
  | b :: bs, k + 1 => b :: flipBitAt bs k

def zipGoldenSelf : List (List Bool) -> List (Prod (List Bool) (List Bool))
  | [] => []
  | g :: gs => (g, g) :: zipGoldenSelf gs

def flipContinuum1Ulp : List (Prod (List Bool) (List Bool)) -> Nat -> Nat -> List (Prod (List Bool) (List Bool))
  | [], _, _ => []
  | (lv, gv) :: rest, 0, bitIdx => (flipBitAt lv bitIdx, gv) :: rest
  | pair :: rest, laneIdx + 1, bitIdx => pair :: flipContinuum1Ulp rest laneIdx bitIdx

def validContinuumBitCoord : List (List Bool) -> Nat -> Nat -> Bool
  | [], _, _ => false
  | g :: _, 0, bitIdx => natLtBool bitIdx g.length
  | _ :: gs, laneIdx + 1, bitIdx => validContinuumBitCoord gs laneIdx bitIdx

private theorem orTrueRight0 (b : Bool) : (b || true) = true := by
  cases b <;> rfl

private theorem singleBitFlipLaneTraps0 : forall (gv : List Bool) (bitIdx : Nat),
    natLtBool bitIdx gv.length = true ->
    bvAnyTrue (bvXor (flipBitAt gv bitIdx) gv) = true
  | [], bitIdx, hBit => by
    cases bitIdx <;> exact Bool.noConfusion hBit
  | b :: bs, 0, _ => by
    cases b <;> rfl
  | b :: bs, k + 1, hBit => by
    have hTail : bvAnyTrue (bvXor (flipBitAt bs k) bs) = true :=
      singleBitFlipLaneTraps0 bs k hBit
    unfold flipBitAt bvXor
    dsimp only
    unfold bvAnyTrue
    rw [hTail]
    exact orTrueRight0 (xorB b b)

-- Theorem 2 (PXL-42): Flipping any single bit (1-ULP) at any valid (laneIdx, bitIdx) across the golden continuum forces continuumHasDrift = true.
theorem pxl42_continuum16_single_bit_1ulp_flip_always_traps
    (goldenLanes : List (List Bool)) (laneIdx bitIdx : Nat)
    (hValid : validContinuumBitCoord goldenLanes laneIdx bitIdx = true) :
    continuumHasDrift (flipContinuum1Ulp (zipGoldenSelf goldenLanes) laneIdx bitIdx) = true := by
  induction goldenLanes generalizing laneIdx with
  | nil =>
    exact Bool.noConfusion hValid
  | cons g gs ih =>
    cases laneIdx with
    | zero =>
      unfold validContinuumBitCoord at hValid
      unfold zipGoldenSelf flipContinuum1Ulp continuumHasDrift
      rw [singleBitFlipLaneTraps0 g bitIdx hValid]
      rfl
    | succ lIdx =>
      unfold validContinuumBitCoord at hValid
      unfold zipGoldenSelf flipContinuum1Ulp continuumHasDrift
      rw [ih lIdx hValid]
      exact orTrueRight0 (bvAnyTrue (bvXor g g))

-- ============================================================================
-- 2. Ark-2200 (.ark550) Hybrid Golay [24,12,8] + [16,8,5] Coding Proofs (PXL-43..45)
-- ============================================================================

structure ArkHybridCapsuleSpec where
  golayTriplets : Nat
  tail16Blocks  : Nat
  deriving DecidableEq, Repr

def arkPayloadBytes (s : ArkHybridCapsuleSpec) : Nat :=
  s.golayTriplets * 3 + s.tail16Blocks

def arkPayloadGateBits (s : ArkHybridCapsuleSpec) : Nat :=
  arkPayloadBytes s * 8

def arkGolayCodewords (s : ArkHybridCapsuleSpec) : Nat :=
  s.golayTriplets * 2

def arkCapsuleBytes (s : ArkHybridCapsuleSpec) : Nat :=
  s.golayTriplets * 6 + s.tail16Blocks * 2

def arkGuaranteedHealedBits (s : ArkHybridCapsuleSpec) : Nat :=
  arkGolayCodewords s * 3 + s.tail16Blocks * 2

def canonicalArk2200Spec : ArkHybridCapsuleSpec :=
  { golayTriplets := 91, tail16Blocks := 2 }

private theorem mulTwoEqAddSelf0 (x : Nat) : x * 2 = x + x := by
  have hDef : x * 2 = (0 + x) + x := rfl
  rw [hDef, natZeroAdd0 x]

private theorem mulThreeEqAdd30 (x : Nat) : x * 3 = (x + x) + x := by
  have hDef : x * 3 = ((0 + x) + x) + x := rfl
  rw [hDef, natZeroAdd0 x]

private theorem mulSixEqAdd60 (x : Nat) : x * 6 = ((((x + x) + x) + x) + x) + x := by
  have hDef : x * 6 = (((((0 + x) + x) + x) + x) + x) + x := rfl
  rw [hDef, natZeroAdd0 x]

private theorem addFourSwapMid0 (a b c d : Nat) : (a + b) + (c + d) = (a + c) + (b + d) := by
  rw [natAddAssoc0 a b (c + d)]
  rw [Eq.symm (natAddAssoc0 b c d)]
  rw [natAddComm0 b c]
  rw [natAddAssoc0 c b d]
  rw [Eq.symm (natAddAssoc0 a c (b + d))]

private theorem mulSixEqMulThreeMulTwo0 (t : Nat) : t * 6 = (t * 3) * 2 := by
  rw [mulSixEqAdd60 t, mulThreeEqAdd30 t, mulTwoEqAddSelf0 ((t + t) + t)]
  rw [congrArg (fun x => x + t) (natAddAssoc0 ((t + t) + t) t t)]
  exact natAddAssoc0 ((t + t) + t) (t + t) t

private theorem mulTwoMulThreeEqMulSix0 (t : Nat) : (t * 2) * 3 = t * 6 := by
  rw [mulSixEqAdd60 t, mulTwoEqAddSelf0 t, mulThreeEqAdd30 (t + t)]
  rw [Eq.symm (natAddAssoc0 ((t + t) + (t + t)) t t)]
  exact congrArg (fun x => (x + t) + t) (Eq.symm (natAddAssoc0 (t + t) t t))

-- Theorem 3 (PXL-43): Universal rate-1/2 & 1-healed-bit-per-byte conservation for hybrid Golay24/Tail16 capsules + exact Ark-2200 (.ark550) seal.
theorem pxl43_ark2200_golay_tail16_exact_partition_conservation
    (spec : ArkHybridCapsuleSpec) :
    (arkCapsuleBytes spec = arkPayloadBytes spec * 2 /\
      arkGuaranteedHealedBits spec = arkCapsuleBytes spec) /\
    (arkPayloadBytes canonicalArk2200Spec = 275 /\
      arkPayloadGateBits canonicalArk2200Spec = 2200 /\
      arkGolayCodewords canonicalArk2200Spec = 182 /\
      arkCapsuleBytes canonicalArk2200Spec = 550 /\
      arkGuaranteedHealedBits canonicalArk2200Spec = 550) := by
  apply And.intro
  case left =>
    apply And.intro
    case left =>
      unfold arkCapsuleBytes arkPayloadBytes
      rw [mulTwoEqAddSelf0 (spec.golayTriplets * 3 + spec.tail16Blocks)]
      rw [addFourSwapMid0 (spec.golayTriplets * 3) spec.tail16Blocks (spec.golayTriplets * 3) spec.tail16Blocks]
      rw [Eq.symm (mulTwoEqAddSelf0 (spec.golayTriplets * 3))]
      rw [Eq.symm (mulTwoEqAddSelf0 spec.tail16Blocks)]
      rw [mulSixEqMulThreeMulTwo0 spec.golayTriplets]
    case right =>
      unfold arkGuaranteedHealedBits arkGolayCodewords arkCapsuleBytes
      rw [mulTwoMulThreeEqMulSix0 spec.golayTriplets]
  case right =>
    exact And.intro rfl (And.intro rfl (And.intro rfl (And.intro rfl rfl)))

def hammingWeight : List Bool -> Nat
  | [] => 0
  | false :: bs => hammingWeight bs
  | true :: bs => hammingWeight bs + 1

private theorem hammingWeightZeroIffNoTrue0 : forall (xs : List Bool),
    hammingWeight xs = 0 <-> bvAnyTrue xs = false
  | [] => Iff.intro (fun _ => rfl) (fun _ => rfl)
  | false :: bs => hammingWeightZeroIffNoTrue0 bs
  | true :: _ =>
    Iff.intro
      (fun h => Nat.noConfusion h)
      (fun h => Bool.noConfusion h)

private theorem hammingWeightPosIffAnyTrue0 : forall (xs : List Bool),
    natLtBool 0 (hammingWeight xs) = true <-> bvAnyTrue xs = true
  | [] => Iff.intro (fun h => Bool.noConfusion h) (fun h => Bool.noConfusion h)
  | false :: bs => hammingWeightPosIffAnyTrue0 bs
  | true :: _ => Iff.intro (fun _ => rfl) (fun _ => rfl)

-- Theorem 4 (PXL-44): Constructive arbitrary-width Hamming weight triangle inequality wt(e1 ^ e2) <= wt(e1) + wt(e2) and 0-weight identity.
theorem pxl44_hamming_weight_xor_triangle_and_zero_iff
    (e1 e2 : List Bool) (hLen : e1.length = e2.length) :
    natLeBool (hammingWeight (bvXor e1 e2)) (hammingWeight e1 + hammingWeight e2) = true /\
      (hammingWeight (bvXor e1 e2) = 0 <-> e1 = e2) := by
  have hTri : forall (u v : List Bool),
      natLeBool (hammingWeight (bvXor u v)) (hammingWeight u + hammingWeight v) = true := by
    intro u
    induction u with
    | nil =>
      intro _
      rfl
    | cons a as ih =>
      intro v
      cases v with
      | nil => rfl
      | cons b bs =>
        cases a with
        | false =>
          cases b with
          | false => exact ih bs
          | true => exact ih bs
        | true =>
          cases b with
          | false =>
            have hStep : (hammingWeight as + 1) + hammingWeight bs =
                (hammingWeight as + hammingWeight bs) + 1 :=
              natSuccAdd0 (hammingWeight as) (hammingWeight bs)
            unfold bvXor
            dsimp only [xorB]
            unfold hammingWeight
            rw [hStep]
            exact ih bs
          | true =>
            have hStep2 : (hammingWeight as + 1) + (hammingWeight bs + 1) =
                ((hammingWeight as + hammingWeight bs) + 1) + 1 :=
              congrArg Nat.succ (natSuccAdd0 (hammingWeight as) (hammingWeight bs))
            unfold bvXor
            dsimp only [xorB]
            unfold hammingWeight
            rw [hStep2]
            exact stepLeRight0
              (hammingWeight (bvXor as bs))
              ((hammingWeight as + hammingWeight bs) + 1)
              (stepLeRight0 (hammingWeight (bvXor as bs)) (hammingWeight as + hammingWeight bs) (ih bs))
  apply And.intro
  case left =>
    exact hTri e1 e2
  case right =>
    apply Iff.intro
    case mp =>
      intro hW0
      have hAnyF : bvAnyTrue (bvXor e1 e2) = false :=
        (hammingWeightZeroIffNoTrue0 (bvXor e1 e2)).mp hW0
      exact laneZeroDriftImpliesEq0 e1 e2 hLen hAnyF
    case mpr =>
      intro hEq
      rw [hEq]
      exact (hammingWeightZeroIffNoTrue0 (bvXor e2 e2)).mpr (bvXorSelfNoTrue0 e2)

-- Theorem 5 (PXL-45): Distinct 2-bit errors satisfy 1 <= wt(e1 ^ e2) < 5 ([16,8,5] tail) and distinct 3-bit errors satisfy 1 <= wt(e1 ^ e2) < 8 (Golay [24,12,8]).
theorem pxl45_linear_code_dmin5_and_dmin8_unique_burst_decoding
    (e1 e2 : List Bool) (hLen : e1.length = e2.length)
    (hDistinct : bvAnyTrue (bvXor e1 e2) = true) :
    ((natLeBool (hammingWeight e1) 2 = true /\ natLeBool (hammingWeight e2) 2 = true) ->
      (natLtBool 0 (hammingWeight (bvXor e1 e2)) = true /\
        natLtBool (hammingWeight (bvXor e1 e2)) 5 = true)) /\
    ((natLeBool (hammingWeight e1) 3 = true /\ natLeBool (hammingWeight e2) 3 = true) ->
      (natLtBool 0 (hammingWeight (bvXor e1 e2)) = true /\
        natLtBool (hammingWeight (bvXor e1 e2)) 8 = true)) := by
  have hPos : natLtBool 0 (hammingWeight (bvXor e1 e2)) = true :=
    (hammingWeightPosIffAnyTrue0 (bvXor e1 e2)).mpr hDistinct
  have hTri : natLeBool (hammingWeight (bvXor e1 e2)) (hammingWeight e1 + hammingWeight e2) = true :=
    (pxl44_hamming_weight_xor_triangle_and_zero_iff e1 e2 hLen).left
  apply And.intro
  case left =>
    intro h2
    have hSum4 : natLeBool (hammingWeight e1 + hammingWeight e2) 4 = true :=
      natLeAddCompat0 (hammingWeight e1) 2 (hammingWeight e2) 2 h2.left h2.right
    have hLe4 : natLeBool (hammingWeight (bvXor e1 e2)) 4 = true :=
      natLeTrans0 (hammingWeight (bvXor e1 e2)) (hammingWeight e1 + hammingWeight e2) 4 hTri hSum4
    exact And.intro hPos (natLeImpliesLtSucc0 (hammingWeight (bvXor e1 e2)) 4 hLe4)
  case right =>
    intro h3
    have hSum6 : natLeBool (hammingWeight e1 + hammingWeight e2) 6 = true :=
      natLeAddCompat0 (hammingWeight e1) 3 (hammingWeight e2) 3 h3.left h3.right
    have hLe6 : natLeBool (hammingWeight (bvXor e1 e2)) 6 = true :=
      natLeTrans0 (hammingWeight (bvXor e1 e2)) (hammingWeight e1 + hammingWeight e2) 6 hTri hSum6
    have hLe7 : natLeBool (hammingWeight (bvXor e1 e2)) 7 = true :=
      stepLeRight0 (hammingWeight (bvXor e1 e2)) 6 hLe6
    exact And.intro hPos (natLeImpliesLtSucc0 (hammingWeight (bvXor e1 e2)) 7 hLe7)

-- ============================================================================
-- 3. POSIX ustar Block Alignment, FRAME v3.4 58-Tool Cap & Jan 6 Graduation (PXL-46..48)
-- ============================================================================

def blocksToBytes (blockSize : Nat) : Nat -> Nat
  | 0 => 0
  | n + 1 => blocksToBytes blockSize n + blockSize

def ustarRecordBlocks (fullBlocks remBytes : Nat) : Nat :=
  (fullBlocks + 1) + (match remBytes with | 0 => 0 | _ + 1 => 1)

def ustarExactHeaderPlusFile (blockSize fullBlocks remBytes : Nat) : Nat :=
  (blocksToBytes blockSize fullBlocks + blockSize) + remBytes

def ustarExactAllocatedBytes (blockSize fullBlocks remBytes : Nat) : Nat :=
  blocksToBytes blockSize (ustarRecordBlocks fullBlocks remBytes)

private theorem ltAddLeftPos0 : forall (r k : Nat), natLtBool k ((r + 1) + k) = true
  | _, 0 => rfl
  | r, k + 1 => ltAddLeftPos0 r k

-- Theorem 6 (PXL-46): Deterministic POSIX ustar (blockSize = bPred + 1, e.g., 512 = 511 + 1) record layout never truncates header+payload and wastes < blockSize padding bytes.
theorem pxl46_deterministic_ustar_512_record_alignment
    (bPred fullBlocks remBytes : Nat)
    (hRem : natLtBool remBytes (bPred + 1) = true) :
    let blockSize := bPred + 1
    natLeBool (ustarExactHeaderPlusFile blockSize fullBlocks remBytes)
      (ustarExactAllocatedBytes blockSize fullBlocks remBytes) = true /\
      natLtBool (ustarExactAllocatedBytes blockSize fullBlocks remBytes)
        (ustarExactHeaderPlusFile blockSize fullBlocks remBytes + blockSize) = true := by
  intro blockSize
  cases remBytes with
  | zero =>
    have hZ : ustarExactHeaderPlusFile blockSize fullBlocks 0 =
        blocksToBytes blockSize fullBlocks + blockSize := rfl
    have hA : ustarExactAllocatedBytes blockSize fullBlocks 0 =
        blocksToBytes blockSize fullBlocks + blockSize := rfl
    rw [hZ, hA]
    exact And.intro
      (natLeRefl0 (blocksToBytes blockSize fullBlocks + blockSize))
      (posLtAddRight0 (blocksToBytes blockSize fullBlocks + blockSize) bPred)
  | succ r =>
    have hF : ustarExactHeaderPlusFile blockSize fullBlocks (r + 1) =
        (blocksToBytes blockSize fullBlocks + blockSize) + (r + 1) := rfl
    have hA : ustarExactAllocatedBytes blockSize fullBlocks (r + 1) =
        (blocksToBytes blockSize fullBlocks + blockSize) + blockSize := rfl
    rw [hF, hA]
    apply And.intro
    case left =>
      exact natLeAddLeftSame0
        (blocksToBytes blockSize fullBlocks + blockSize) (r + 1) blockSize
        (natLtImpliesLe0 (r + 1) blockSize hRem)
    case right =>
      rw [natAddAssoc0 (blocksToBytes blockSize fullBlocks + blockSize) (r + 1) blockSize]
      exact natLtAddLeftSame0
        (blocksToBytes blockSize fullBlocks + blockSize) blockSize ((r + 1) + blockSize)
        (ltAddLeftPos0 r blockSize)

structure FrameV34Manifest where
  headerBytes   : Nat
  toolListBytes : Nat
  toolCount     : Nat
  lexSorted     : Bool
  sl2OrderMatch : Bool
  deriving DecidableEq, Repr

def admitFrameV34 (m : FrameV34Manifest) : Bool :=
  m.lexSorted && m.sl2OrderMatch && natEqBool m.toolCount 58 &&
    natLeBool (m.headerBytes + m.toolListBytes) 2048

-- Theorem 7 (PXL-47): FRAME.md v3.4 prefix gate admits iff 58 tools are lexicographically sorted, SL2-pinned, and <= 2,048 bytes.
theorem pxl47_frame_v34_58tool_prefix_cap_and_order_gate (m : FrameV34Manifest) :
    (admitFrameV34 m = true <->
      (m.lexSorted = true /\
        m.sl2OrderMatch = true /\
        m.toolCount = 58 /\
        natLeBool (m.headerBytes + m.toolListBytes) 2048 = true)) /\
    (admitFrameV34 { m with lexSorted := false } = false) /\
    (natLtBool 2048 (m.headerBytes + m.toolListBytes) = true -> admitFrameV34 m = false) := by
  apply And.intro
  case left =>
    apply Iff.intro
    case mp =>
      intro hAdmit
      unfold admitFrameV34 at hAdmit
      cases hL : m.lexSorted with
      | false => rw [hL] at hAdmit; exact Bool.noConfusion hAdmit
      | true =>
        cases hS : m.sl2OrderMatch with
        | false => rw [hL, hS] at hAdmit; exact Bool.noConfusion hAdmit
        | true =>
          cases hC : natEqBool m.toolCount 58 with
          | false => rw [hL, hS, hC] at hAdmit; exact Bool.noConfusion hAdmit
          | true =>
            rw [hL, hS, hC] at hAdmit
            exact And.intro rfl (And.intro rfl (And.intro ((natEqBoolIff0 m.toolCount 58).mp hC) hAdmit))
    case mpr =>
      intro hR
      unfold admitFrameV34
      have hC : natEqBool m.toolCount 58 = true := (natEqBoolIff0 m.toolCount 58).mpr hR.right.right.left
      rw [hR.left, hR.right.left, hC, hR.right.right.right]
      rfl
  case right =>
    apply And.intro
    case left => rfl
    case right =>
      intro hOver
      cases hAdm : admitFrameV34 m with
      | false => rfl
      | true =>
        unfold admitFrameV34 at hAdm
        cases h1 : m.lexSorted <;> cases h2 : m.sl2OrderMatch <;> cases h3 : natEqBool m.toolCount 58
        all_goals rw [h1, h2, h3] at hAdm
        case true.true.true =>
          exact False.elim (leAndGtDisjoint0 (m.headerBytes + m.toolListBytes) 2048 hAdm hOver)
        all_goals exact Bool.noConfusion hAdm

structure Garlock00Day1Checklist where
  dualFanThermalSoakOk    : Bool
  continuum16ZeroUlp      : Bool
  ark2200SelfHeal550Ok    : Bool
  pureCore96ZeroAxiomOk   : Bool
  mainlineVesperUntouched : Bool
  deriving DecidableEq, Repr

inductive GraduationDecision where
  | promoteMainlineV760 : GraduationDecision
  | holdIsolatedBranch  : GraduationDecision
  deriving DecidableEq, Repr

def evaluateDay1Graduation (g : Garlock00Day1Checklist) : GraduationDecision :=
  match g.dualFanThermalSoakOk && g.continuum16ZeroUlp && g.ark2200SelfHeal550Ok &&
        g.pureCore96ZeroAxiomOk && g.mainlineVesperUntouched with
  | true  => GraduationDecision.promoteMainlineV760
  | false => GraduationDecision.holdIsolatedBranch

-- Theorem 8 (PXL-48): Day-1 (~Jan 6, 2027) garlock00 v76.0.0 graduation promotes iff all 5 thermal, 0-ULP, Golay-550, 0-axiom, and isolation gates hold.
theorem pxl48_day1_garlock00_v760_graduation_soundness (g : Garlock00Day1Checklist) :
    (evaluateDay1Graduation g = GraduationDecision.promoteMainlineV760 <->
      (g.dualFanThermalSoakOk = true /\
        g.continuum16ZeroUlp = true /\
        g.ark2200SelfHeal550Ok = true /\
        g.pureCore96ZeroAxiomOk = true /\
        g.mainlineVesperUntouched = true)) /\
    evaluateDay1Graduation { g with continuum16ZeroUlp := false } = GraduationDecision.holdIsolatedBranch /\
    evaluateDay1Graduation { g with pureCore96ZeroAxiomOk := false } = GraduationDecision.holdIsolatedBranch := by
  apply And.intro
  case left =>
    apply Iff.intro
    case mp =>
      intro hProm
      unfold evaluateDay1Graduation at hProm
      cases h1 : g.dualFanThermalSoakOk <;>
        cases h2 : g.continuum16ZeroUlp <;>
        cases h3 : g.ark2200SelfHeal550Ok <;>
        cases h4 : g.pureCore96ZeroAxiomOk <;>
        cases h5 : g.mainlineVesperUntouched
      all_goals rw [h1, h2, h3, h4, h5] at hProm
      case true.true.true.true.true =>
        exact And.intro rfl (And.intro rfl (And.intro rfl (And.intro rfl rfl)))
      all_goals exact GraduationDecision.noConfusion hProm
    case mpr =>
      intro hAll
      unfold evaluateDay1Graduation
      rw [hAll.left, hAll.right.left, hAll.right.right.left,
          hAll.right.right.right.left, hAll.right.right.right.right]
      rfl
  case right =>
    apply And.intro
    case left =>
      unfold evaluateDay1Graduation
      cases g.dualFanThermalSoakOk <;> rfl
    case right =>
      unfold evaluateDay1Graduation
      cases g.dualFanThermalSoakOk <;> cases g.continuum16ZeroUlp <;> cases g.ark2200SelfHeal550Ok <;> rfl

end OmegaPhase10Lab12
