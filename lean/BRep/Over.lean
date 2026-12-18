/-
A surface put on fewer points over its face alone: how far the face can move.
-/
import BRep.Back

namespace BRep

open Finset

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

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

end BRep
