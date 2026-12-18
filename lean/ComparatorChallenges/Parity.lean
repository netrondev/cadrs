import Mathlib

/-! The pieces about an edge: the statements of `BRep/Parity.lean`. -/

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

/-! The definitions of `BRep/Boolean.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}


end

/-! The definitions of `BRep/Trim.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} [TopologicalSpace X] [TopologicalSpace T] {F : X → T → ℝ}

/-- `x` is on a crease: no member holds it strictly inside, and a member other than `τ`
touches it. Two sheets of the union's boundary meet there. -/
def Crease (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  (∀ t, 0 ≤ F x t) ∧ ∃ t, t ≠ τ ∧ F x t = 0

/-- The contact at `x` with the member `τ` has not folded along `P`: at the points of `P`
near `x`, no member near `τ` holds the point strictly inside. -/
def Unfolded (F : X → T → ℝ) (P : Set X) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∀ᶠ y in 𝓝[P] x, ∀ t ∈ W, 0 ≤ F y t

/-- The lobe of `τ` does not fill a neighbourhood of `x`: points as near `x` as wished are
held strictly away by every member near `τ`. -/
def Outward (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∃ᶠ y in 𝓝 x, ∀ t ∈ W, 0 < F y t


end

/-! The definitions of `BRep/Count.lean`. -/

section


open Set

variable {E T : Type*}

open Classical in
/-- In how many of the spans of time `W i` the body holds the point. Where each span holds
one stretch at most of the instants that hold the point, and no stretch runs from one span
into the next, this is the number of those stretches. -/
noncomputable def count {ι : Type*} [Fintype ι] (g : E → T → ℝ) (W : ι → Set T) (x : E) : ℕ :=
  (Finset.univ.filter fun i => x ∈ sweptOn g (W i)).card


end

/-! The statements of `BRep/Parity.lean`. -/


open Finset

/-- Going along wedges whose counts change by one each time, the number of pieces with zero on
their low side is even exactly where the way begins and ends on the same side of the solid's
boundary. -/
theorem even_boundary_iff {w : ℕ → ℕ} {n : ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) :
    Even ((range n).filter fun i => min (w i) (w (i + 1)) = 0).card ↔ (w 0 = 0 ↔ w n = 0) := by
  sorry

/-- **The boundary pieces about an edge are even in number.** -/
theorem even_boundary {w : ℕ → ℕ} {n : ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0) :
    Even ((range n).filter fun i => min (w i) (w (i + 1)) = 0).card := by
  sorry

/-- The same over some of the pieces, where every piece left out is buried. -/
theorem even_boundary_of_buried {w : ℕ → ℕ} {n : ℕ} {P : Finset ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0)
    (hP : P ⊆ range n) (hout : ∀ i < n, i ∉ P → min (w i) (w (i + 1)) ≠ 0) :
    Even (P.filter fun i => min (w i) (w (i + 1)) = 0).card := by
  sorry

/-- **The last piece follows.** Where every piece left out is buried, a piece is boundary
exactly where an odd number of the others is. -/
theorem boundary_iff_odd_others {w : ℕ → ℕ} {n k : ℕ} {P : Finset ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0)
    (hP : P ⊆ range n) (hout : ∀ i < n, i ∉ P → min (w i) (w (i + 1)) ≠ 0) (hk : k ∈ P) :
    min (w k) (w (k + 1)) = 0 ↔
      Odd ((P.erase k).filter fun i => min (w i) (w (i + 1)) = 0).card := by
  sorry

/-- A piece alone about an edge, every other there being buried, is buried too. -/
theorem buried_of_alone {w : ℕ → ℕ} {n k : ℕ}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0)
    (hk : k < n) (hout : ∀ i < n, i ≠ k → min (w i) (w (i + 1)) ≠ 0) :
    min (w k) (w (k + 1)) ≠ 0 := by
  sorry

/-- **Even about an edge, in space.** Points `p 0`, `p 1`, and so on stand one in each wedge
round an edge, and the way from each to the next crosses the sheet of one span of time and
meets no other's. If the way round ends where it began, an even number of the sheets crossed
has the outside of the sweep on one side. -/
theorem even_boundary_count {E T ι : Type*} [Fintype ι] [TopologicalSpace E] [TopologicalSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) {W : ι → Set T}
    (hW : ∀ i, IsCompact (W i)) {n : ℕ} {p : ℕ → E} {j : ℕ → ι} {Q : ℕ → Set E}
    (hQ : ∀ i < n, IsPreconnected (Q i))
    (hclear : ∀ i < n, ∀ k, k ≠ j i → Disjoint (Q i) (shell fun x (t : W k) => g x t))
    (hp : ∀ i < n, p i ∈ Q i ∧ p (i + 1) ∈ Q i)
    (hcross : ∀ i < n, ¬ (p i ∈ sweptOn g (W (j i)) ↔ p (i + 1) ∈ sweptOn g (W (j i))))
    (hclose : p n = p 0) :
    Even ((range n).filter fun i =>
      min (count g W (p i)) (count g W (p (i + 1))) = 0).card := by
  sorry


end BRep
