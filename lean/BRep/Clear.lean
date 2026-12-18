/-
A sheet that could not be made, and the edges it does not reach.

The parity of the boundary pieces about an edge is a statement about one point of the edge: go
round that point in a loop as small as you like. A sheet that is missing spoils it only where
it passes that point. Every point of a face's contact is a point of the moving face, so a point
that stays farther than `r` from the face through the contact's whole span has no point of the
contact within `r`, whatever the contact looks like and however badly it fits.
-/
import BRep.Parity

namespace BRep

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
  rw [Set.disjoint_left]
  rintro y hy ⟨t, ht, f, hf, rfl⟩
  exact absurd (h t ht f hf) (not_le.mpr (by rw [dist_comm]; exact mem_ball.mp hy))

/-- **Told at finitely many times.** If every time of the span has a told time near it, in the
sense that the face moves no more than `δ` between the two, then being `r + δ` away at the
told times is being `r` away throughout. -/
theorem away_of_told {κ : Type*} {place : T → E → E} {F : Set E} {W : Set T} {x : E} {r : ℝ}
    {s : κ → T} {δ : κ → ℝ}
    (hcover : ∀ t ∈ W, ∃ k, ∀ f ∈ F, dist (place t f) (place (s k) f) ≤ δ k)
    (htold : ∀ k, ∀ f ∈ F, r + δ k ≤ dist x (place (s k) f)) :
    ∀ t ∈ W, ∀ f ∈ F, r ≤ dist x (place t f) := by
  intro t ht f hf
  obtain ⟨k, hk⟩ := hcover t ht
  have h1 := htold k f hf
  have h2 := hk f hf
  have h3 := dist_triangle x (place t f) (place (s k) f)
  linarith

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
  refine buried_of_alone hw hclose hk fun i hi hik => ?_
  rcases hout i hi hik with hm | hb
  · obtain ⟨y, hyQ, hyC⟩ := hcross i hi
    exact absurd hyC (Set.disjoint_left.mp (hclear i hi hm) (hQ i hi hyQ))
  · exact hb

end BRep
