import Mathlib

/-! The sweep run backwards: the statements of `BRep/Back.lean`. -/

namespace BRep

/-! The statements of `BRep/Back.lean`. -/

open Set


/-- What a body passes through, time running through `σ` first, is what it passes through. -/
theorem swept_reparam {T E : Type*} (place : T → E → E) (B : Set E) {σ : T → T}
    (hσ : Function.Surjective σ) : (⋃ t, place (σ t) '' B) = ⋃ t, place t '' B := by
  sorry

/-- **Backwards is the same sweep**, over a motion from 0 to 1. -/
theorem swept_backwards {E : Type*} (place : ℝ → E → E) (B : Set E) :
    (⋃ t ∈ Icc (0 : ℝ) 1, place (1 - t) '' B) = ⋃ t ∈ Icc (0 : ℝ) 1, place t '' B := by
  sorry

/-- **A point of a net moves no farther than its control points.** -/
theorem net_move_le {ι V : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] (s : Finset ι)
    {b : ι → ℝ} {p q : ι → V} {r : ℝ} (hb : ∀ i ∈ s, 0 ≤ b i) (h1 : ∑ i ∈ s, b i = 1)
    (hpq : ∀ i ∈ s, ‖p i - q i‖ ≤ r) : ‖∑ i ∈ s, b i • p i - ∑ i ∈ s, b i • q i‖ ≤ r := by
  sorry


end BRep
