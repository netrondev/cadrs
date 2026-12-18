/-
A surface put on fewer knots one way and then the other: how far it can move.
-/
import BRep.Back

namespace BRep

open Finset

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- **Refitted one way, then the other.** A surface is first the blend by `N` of its rows'
curves `C`, then, its rows moved to `C'`, the blend by `M` of its columns' curves `D`. Each
row's curve moved by no more than `a` and each column's by no more than `b`, the surface has
moved by no more than `a + b`. -/
theorem refit_le {ι κ : Type*} (s : Finset ι) (r : Finset κ) (N : ι → ℝ) (M : κ → ℝ)
    (C C' : ι → E) (D D' : κ → E) (a b : ℝ)
    (hN : ∀ i ∈ s, 0 ≤ N i) (N1 : ∑ i ∈ s, N i = 1)
    (hM : ∀ k ∈ r, 0 ≤ M k) (M1 : ∑ k ∈ r, M k = 1)
    (ha : ∀ i ∈ s, ‖C i - C' i‖ ≤ a) (hb : ∀ k ∈ r, ‖D k - D' k‖ ≤ b)
    (same : ∑ i ∈ s, N i • C' i = ∑ k ∈ r, M k • D k) :
    ‖∑ i ∈ s, N i • C i - ∑ k ∈ r, M k • D' k‖ ≤ a + b := by
  have h1 := net_move_le s hN N1 ha
  have h2 := net_move_le r hM M1 hb
  calc ‖∑ i ∈ s, N i • C i - ∑ k ∈ r, M k • D' k‖
      = ‖(∑ i ∈ s, N i • C i - ∑ i ∈ s, N i • C' i)
          + (∑ k ∈ r, M k • D k - ∑ k ∈ r, M k • D' k)‖ := by rw [same]; abel_nf
    _ ≤ a + b := (norm_add_le _ _).trans (add_le_add h1 h2)

end BRep
