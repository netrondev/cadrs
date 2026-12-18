import Mathlib

/-! Runs: subdivision over the rationals: the statements of `BRep/Exec/Boxes.lean`. -/

namespace BRep

/-! The definitions of `BRep/Family.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} {F : X → T → ℝ}

/-- The union of the family: the points some member holds. -/
def swept (F : X → T → ℝ) : Set X := {x | ∃ t, F x t ≤ 0}

/-- The points some member holds strictly inside. -/
def buried (F : X → T → ℝ) : Set X := {x | ∃ t, F x t < 0}

/-- The points no member holds strictly inside and some member touches. -/
def shell (F : X → T → ℝ) : Set X := {x | (∀ t, 0 ≤ F x t) ∧ ∃ t, F x t = 0}

/-- The union of the members with parameters in `W` alone. -/
def sweptOn (F : X → T → ℝ) (W : Set T) : Set X := {x | ∃ t ∈ W, F x t ≤ 0}

variable [TopologicalSpace X] [TopologicalSpace T]


end

/-! The definitions of `BRep/Search.lean`. -/

section


open Set

variable {B X : Type*}

/-- A point is bare where no instant holds it within the solid. -/
def Bare {E T : Type*} (g : E → T → ℝ) (x : E) : Prop := ∀ t, 0 ≤ g x t

/-- The search by halving. A box the bound clears is dropped, a box small enough is kept,
and any other is split and its parts searched, `n` deep at most. -/
def search (clear small : B → Bool) (split : B → List B) : ℕ → B → List B
  | 0, b => [b]
  | n + 1, b =>
    if clear b then []
    else if small b then [b]
    else (split b).flatMap (search clear small split n)

/-- The pairs of parameters, the first in `A` and the second in `B`, that the sheet `σ`
takes to one point: where the sheet's patch over `A` crosses its patch over `B`. -/
def twice {F : Type*} (σ : F → X) (A B : Set F) : Set (F × F) :=
  {p | p.1 ∈ A ∧ p.2 ∈ B ∧ p.1 ≠ p.2 ∧ σ p.1 = σ p.2}


end

/-! The statements of `BRep/Exec/Boxes.lean`. -/

namespace Exec

/-- A box in the plane, by its low and high corners. -/
structure Box where
  lo : ℚ × ℚ
  hi : ℚ × ℚ

/-- Whether the box holds the point, its sides included. -/
def Box.holds (b : Box) (p : ℚ × ℚ) : Bool :=
  decide (b.lo.1 ≤ p.1) && decide (p.1 ≤ b.hi.1) && decide (b.lo.2 ≤ p.2) && decide (p.2 ≤ b.hi.2)

/-- Whether the box is no wider than `eps` either way. -/
def Box.small (eps : ℚ) (b : Box) : Bool :=
  decide (b.hi.1 - b.lo.1 ≤ eps) && decide (b.hi.2 - b.lo.2 ≤ eps)

/-- Across the longer side; across the first where they are equal. -/
def Box.halves (b : Box) : List Box :=
  if b.hi.2 - b.lo.2 ≤ b.hi.1 - b.lo.1 then
    let m := (b.lo.1 + b.hi.1) / 2
    [⟨b.lo, (m, b.hi.2)⟩, ⟨(m, b.lo.2), b.hi⟩]
  else
    let m := (b.lo.2 + b.hi.2) / 2
    [⟨b.lo, (b.hi.1, m)⟩, ⟨(b.lo.1, m), b.hi⟩]

/-- The boxes no wider than `eps`, or `fuel` halvings deep, that hold a point of `pts`. -/
def find (pts : List (ℚ × ℚ)) (eps : ℚ) (fuel : ℕ) (b : Box) : List Box :=
  search (fun b => !pts.any b.holds) (Box.small eps) Box.halves fuel b

theorem Box.holds_iff {b : Box} {p : ℚ × ℚ} :
    b.holds p = true ↔ b.lo.1 ≤ p.1 ∧ p.1 ≤ b.hi.1 ∧ b.lo.2 ≤ p.2 ∧ p.2 ≤ b.hi.2 := by
  sorry

/-- A box's halves hold all that the box does. -/
theorem Box.holds_halves {b : Box} {p : ℚ × ℚ} (h : b.holds p = true) :
    ∃ c ∈ b.halves, c.holds p = true := by
  sorry

/-- A box's halves hold only what the box does. -/
theorem Box.holds_of_halves {b c : Box} (hc : c ∈ b.halves) {p : ℚ × ℚ}
    (h : c.holds p = true) : b.holds p = true := by
  sorry

/-- **The search on boxes loses nothing.** Every point sought that the box holds is in a
box the search keeps. -/
theorem find_complete (pts : List (ℚ × ℚ)) (eps : ℚ) (fuel : ℕ) (b : Box) :
    ∀ p ∈ pts, b.holds p = true → ∃ c ∈ find pts eps fuel b, c.holds p = true := by
  sorry

/-- The boxes the search keeps lie within the box it was given. -/
theorem find_subset (pts : List (ℚ × ℚ)) (eps : ℚ) (fuel : ℕ) (b : Box) :
    ∀ c ∈ find pts eps fuel b, ∀ p, c.holds p = true → b.holds p = true := by
  sorry

end Exec

end BRep
