import Mathlib

/-! A sheet that could not be made: the statements of `BRep/Clear.lean`. -/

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

/-! The definitions of `BRep/Parity.lean`. -/

section


open Finset


end

/-! The statements of `BRep/Clear.lean`. -/


open Finset Metric

section Passing

variable {E T : Type*} [PseudoMetricSpace E]

/-- Everything a face passes over the times of `W`. -/
def passed (place : T → E → E) (F : Set E) (W : Set T) : Set E :=
  {x | ∃ t ∈ W, ∃ f ∈ F, place t f = x}

/-- **A face that stays away leaves no contact there.** -/
theorem disjoint_passed {place : T → E → E} {F : Set E} {W : Set T} {x : E} {r : ℝ}
    (h : ∀ t ∈ W, ∀ f ∈ F, r ≤ dist x (place t f)) :
    Disjoint (ball x r) (passed place F W) := by
  sorry

/-- **Told at finitely many times.** If every time of the span has a told time near it, in the
sense that the face moves no more than `δ` between the two, then being `r + δ` away at the
told times is being `r` away throughout. -/
theorem away_of_told {κ : Type*} {place : T → E → E} {F : Set E} {W : Set T} {x : E} {r : ℝ}
    {s : κ → T} {δ : κ → ℝ}
    (hcover : ∀ t ∈ W, ∃ k, ∀ f ∈ F, dist (place t f) (place (s k) f) ≤ δ k)
    (htold : ∀ k, ∀ f ∈ F, r + δ k ≤ dist x (place (s k) f)) :
    ∀ t ∈ W, ∀ f ∈ F, r ≤ dist x (place t f) := by
  sorry

end Passing

/-- **Alone about an edge, with sheets missing elsewhere.** Round the point `x`, the step `i`
runs within `r` of `x` and crosses the sheet `C i`. Of the pieces other than `k`, each is
either known to be buried or belongs to a sheet that was not made; and no sheet that was not
made comes within `r` of `x`. Then `k` is buried. Nothing is asked of the missing sheets
anywhere else. -/
theorem buried_of_alone_of_clear {E : Type*} [PseudoMetricSpace E] {w : ℕ → ℕ} {n k : ℕ}
    {x : E} {r : ℝ} {Q C : ℕ → Set E} {missing : ℕ → Prop}
    (hw : ∀ i < n, w (i + 1) = w i + 1 ∨ w i = w (i + 1) + 1) (hclose : w n = w 0)
    (hk : k < n) (hQ : ∀ i < n, Q i ⊆ ball x r) (hcross : ∀ i < n, (Q i ∩ C i).Nonempty)
    (hclear : ∀ i < n, missing i → Disjoint (ball x r) (C i))
    (hout : ∀ i < n, i ≠ k → missing i ∨ min (w i) (w (i + 1)) ≠ 0) :
    min (w k) (w (k + 1)) ≠ 0 := by
  sorry


end BRep
