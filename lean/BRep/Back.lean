import Mathlib.Data.Set.Lattice.Image
import Mathlib.Analysis.Convex.Combination
import Mathlib.Analysis.Normed.Module.Convex

/-!
# The sweep run backwards, and a net's points moved

A body's sweep is the same set whichever way time runs: whatever differs between the two runs
is an error of one of them. And a surface or curve whose basis is nowhere negative and sums
to one moves no farther than its control points do: what rounding the points, or taking knots
out of every line of a net, may move the surface by.
-/

open Set

namespace BRep

/-- What a body passes through, time running through `σ` first, is what it passes through. -/
theorem swept_reparam {T E : Type*} (place : T → E → E) (B : Set E) {σ : T → T}
    (hσ : Function.Surjective σ) : (⋃ t, place (σ t) '' B) = ⋃ t, place t '' B :=
  hσ.iUnion_comp fun t => place t '' B

/-- **Backwards is the same sweep**, over a motion from 0 to 1. -/
theorem swept_backwards {E : Type*} (place : ℝ → E → E) (B : Set E) :
    (⋃ t ∈ Icc (0 : ℝ) 1, place (1 - t) '' B) = ⋃ t ∈ Icc (0 : ℝ) 1, place t '' B := by
  ext x
  simp only [mem_iUnion, exists_prop]
  constructor
  · rintro ⟨t, ht, h⟩
    exact ⟨1 - t, ⟨by linarith [ht.2], by linarith [ht.1]⟩, h⟩
  · rintro ⟨t, ht, h⟩
    exact ⟨1 - t, ⟨by linarith [ht.2], by linarith [ht.1]⟩, by rwa [sub_sub_cancel]⟩

/-- **A point of a net moves no farther than its control points.** -/
theorem net_move_le {ι V : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] (s : Finset ι)
    {b : ι → ℝ} {p q : ι → V} {r : ℝ} (hb : ∀ i ∈ s, 0 ≤ b i) (h1 : ∑ i ∈ s, b i = 1)
    (hpq : ∀ i ∈ s, ‖p i - q i‖ ≤ r) : ‖∑ i ∈ s, b i • p i - ∑ i ∈ s, b i • q i‖ ≤ r := by
  rw [← Finset.sum_sub_distrib]
  calc ‖∑ i ∈ s, (b i • p i - b i • q i)‖
      ≤ ∑ i ∈ s, b i * r := by
        refine (norm_sum_le _ _).trans (Finset.sum_le_sum fun i hi => ?_)
        rw [← smul_sub, norm_smul, Real.norm_of_nonneg (hb i hi)]
        exact mul_le_mul_of_nonneg_left (hpq i hi) (hb i hi)
    _ = r := by rw [← Finset.sum_mul, h1, one_mul]

end BRep
