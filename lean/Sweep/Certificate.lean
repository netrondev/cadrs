/-
Bounds for halving: a ball the sweep's boundary cannot pass through.

A body's distance function changes no faster than the point moves, and a rigid motion keeps
distances, so the distance out of the body at any one instant is as steady in the point.
One point then decides a whole ball round it: farther out than the ball is wide at every
instant, no point of the ball is in the sweep; deeper in than that at one instant, all of
it is buried.
-/
module

public import Sweep.Boundary

@[expose] public section

namespace Sweep

open Set

variable {E T : Type*} [PseudoMetricSpace E]

/-- A rigid motion keeps the body's distance function as steady as it was. -/
theorem outside_lipschitz {K : NNReal} {f : E → ℝ} (hf : LipschitzWith K f)
    (place : T → E ≃ᵢ E) (t : T) : LipschitzWith K fun x => outside f place x t := by
  have h := hf.comp (place t).symm.isometry.lipschitzWith
  simpa [outside, Function.comp_def] using h

/-- A ball whose centre is farther out of the body, at every instant, than the ball is
wide holds no point of the sweep. -/
theorem closedBall_disjoint_swept {g : E → T → ℝ} {K : NNReal}
    (hg : ∀ t, LipschitzWith K fun x => g x t) {c : E} {r : ℝ} (h : ∀ t, K * r < g c t) :
    Disjoint (Metric.closedBall c r) (swept g) := by
  rw [Set.disjoint_left]
  rintro x hx ⟨t, ht⟩
  have h1 := (hg t).dist_le_mul x c
  rw [Real.dist_eq] at h1
  have h2 : (K : ℝ) * dist x c ≤ K * r :=
    mul_le_mul_of_nonneg_left (Metric.mem_closedBall.mp hx) K.coe_nonneg
  have h3 := (abs_le.mp h1).1
  have h4 := h t
  linarith

/-- A ball whose centre one instant holds deeper within the body than the ball is wide is
buried whole. -/
theorem closedBall_subset_buried {g : E → T → ℝ} {K : NNReal}
    (hg : ∀ t, LipschitzWith K fun x => g x t) {c : E} {r : ℝ} {t : T}
    (h : g c t < -(K * r)) : Metric.closedBall c r ⊆ buried g := by
  intro x hx
  have h1 := (hg t).dist_le_mul x c
  rw [Real.dist_eq] at h1
  have h2 : (K : ℝ) * dist x c ≤ K * r :=
    mul_le_mul_of_nonneg_left (Metric.mem_closedBall.mp hx) K.coe_nonneg
  have h3 := (abs_le.mp h1).2
  exact ⟨t, by linarith⟩

/-- The sweep's boundary passes through no ball decided either way. -/
theorem ball_disjoint_frontier {g : E → T → ℝ} {K : NNReal}
    (hg : ∀ t, LipschitzWith K fun x => g x t) {c : E} {r : ℝ}
    (h : (∀ t, K * r < g c t) ∨ ∃ t, g c t < -(K * r)) :
    Disjoint (Metric.ball c r) (frontier (swept g)) := by
  rw [Set.disjoint_left]
  intro x hx hfr
  rcases h with h | ⟨t, h⟩
  · have hsub : Metric.ball c r ⊆ (swept g)ᶜ := fun y hy hs =>
      Set.disjoint_left.mp (closedBall_disjoint_swept hg h) (Metric.ball_subset_closedBall hy) hs
    have hint : x ∈ interior (swept g)ᶜ := interior_maximal hsub Metric.isOpen_ball hx
    rw [interior_compl] at hint
    exact hint hfr.1
  · have hb : x ∈ buried g := closedBall_subset_buried hg h (Metric.ball_subset_closedBall hx)
    exact hfr.2 (buried_subset_interior (fun t => (hg t).continuous) hb)

end Sweep
