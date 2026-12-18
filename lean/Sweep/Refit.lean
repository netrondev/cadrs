module

public import Mathlib.Data.Set.Lattice.Image
public import Mathlib.Analysis.Convex.Combination
public import Mathlib.Analysis.Normed.Module.Convex

/-!
# A surface put on fewer points

A surface or curve whose basis is nowhere negative and sums to one moves no farther than its
control points do: what rounding the points, or putting them on fewer knots, may move it by.
Over one face alone only the patches the face meets count.
-/

@[expose] public section

namespace Sweep

open Finset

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

/-- **A patch is no larger than its net.** Products of two bases nowhere negative that each
sum to one, as the Bernstein bases of a patch's two directions: where no control point of the
patch is longer than `r`, no point of it is. -/
theorem patch_norm_le {ι κ : Type*} (s : Finset ι) (r : Finset κ) (N : ι → ℝ) (M : κ → ℝ)
    (c : ι → κ → E) (e : ℝ)
    (hN : ∀ i ∈ s, 0 ≤ N i) (N1 : ∑ i ∈ s, N i = 1)
    (hM : ∀ k ∈ r, 0 ≤ M k) (M1 : ∑ k ∈ r, M k = 1)
    (hc : ∀ i ∈ s, ∀ k ∈ r, ‖c i k‖ ≤ e) :
    ‖∑ i ∈ s, N i • ∑ k ∈ r, M k • c i k‖ ≤ e := by
  have row : ∀ i ∈ s, ‖(∑ k ∈ r, M k • c i k) - 0‖ ≤ e := fun i hi => by
    simpa using net_move_le r (q := fun _ => (0 : E)) hM M1 (fun k hk => by simpa using hc i hi k hk)
  simpa using net_move_le s (q := fun _ => (0 : E)) hN N1 row

omit [NormedSpace ℝ E] in
/-- **Only the patches the face meets count.** The face `F` is covered by boxes `B j`, `j ∈ J`;
on each the old surface `S` less the new `T` is bounded by `e`. Then no point of the face has
moved by more than `e`, whatever the two do elsewhere. -/
theorem face_move_le {P J : Type*} (F : Set P) (B : J → Set P) (S T : P → E) (e : ℝ)
    (cover : F ⊆ ⋃ j, B j) (near : ∀ j, (B j ∩ F).Nonempty → ∀ x ∈ B j, ‖S x - T x‖ ≤ e) :
    ∀ x ∈ F, ‖S x - T x‖ ≤ e := by
  intro x hx
  obtain ⟨j, hj⟩ := Set.mem_iUnion.mp (cover hx)
  exact near j ⟨x, hj, hx⟩ x hj

end Sweep
