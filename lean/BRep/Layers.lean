/-
Where two layers of one sheet come together.

A sheet's crossing with itself is a curve of pairs of parameters with one image. Such a curve
ends inside the sheet only where the two parameters of the pair become one, and there the
sheet folds: its derivative is not one to one, so for a surface in space the product of its
two tangents is zero. The end of the crossing is therefore a solution of an equation on the
sheet, not a place to be guessed from the crossing's last points.
-/
import Mathlib.Analysis.Calculus.FDeriv.Basic
import Mathlib.Analysis.Normed.Module.FiniteDimension
import Mathlib.LinearAlgebra.CrossProduct

namespace BRep

open Filter Topology Matrix

/-- **A regular point is not a limit of meeting layers.** Near a point where the derivative is
one to one, two different parameters have different images. -/
theorem eventually_ne_of_regular {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V]
    [FiniteDimensional ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E]
    {S : V → E} {S' : V →L[ℝ] E} {x : V} (hS : HasStrictFDerivAt S S' x)
    (hinj : Function.Injective S') :
    ∀ᶠ p in 𝓝 (x, x), p.1 ≠ p.2 → S p.1 ≠ S p.2 := by
  obtain ⟨K, hK, hanti⟩ := (S' : V →ₗ[ℝ] E).exists_antilipschitzWith
    (LinearMap.ker_eq_bot.mpr hinj)
  have hKpos : (0 : ℝ) < K := by exact_mod_cast hK
  have hc : (0 : ℝ) < (2 * (K : ℝ))⁻¹ := by positivity
  filter_upwards [hS.isLittleO.def hc] with p hp hne heq
  have h1 : ‖p.1 - p.2‖ ≤ K * ‖S' (p.1 - p.2)‖ := by
    have := hanti.le_mul_dist (p.1 - p.2) 0
    simpa [dist_zero_right] using this
  have h2 : ‖S' (p.1 - p.2)‖ ≤ (2 * (K : ℝ))⁻¹ * ‖p.1 - p.2‖ := by
    have : ‖S p.1 - S p.2 - S' (p.1 - p.2)‖ ≤ (2 * (K : ℝ))⁻¹ * ‖p.1 - p.2‖ := hp
    rwa [heq, sub_self, zero_sub, norm_neg] at this
  have h3 : 0 < ‖p.1 - p.2‖ := norm_pos_iff.mpr (sub_ne_zero.mpr hne)
  have h4 : (K : ℝ) * ((2 * (K : ℝ))⁻¹ * ‖p.1 - p.2‖) = ‖p.1 - p.2‖ / 2 := by
    field_simp
  nlinarith [mul_le_mul_of_nonneg_left h2 hKpos.le]

/-- **Layers meet only in a fold.** If pairs of different parameters with one image come
together at `x`, the derivative at `x` is not one to one. -/
theorem not_injective_of_layers {V E ι : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V]
    [FiniteDimensional ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E]
    {S : V → E} {S' : V →L[ℝ] E} {x : V} (hS : HasStrictFDerivAt S S' x)
    {l : Filter ι} {p q : ι → V} (hp : Tendsto p l (𝓝 x)) (hq : Tendsto q l (𝓝 x))
    (hmeet : ∃ᶠ i in l, p i ≠ q i ∧ S (p i) = S (q i)) :
    ¬ Function.Injective S' := by
  intro hinj
  have h := (hp.prodMk_nhds hq).eventually (eventually_ne_of_regular hS hinj)
  obtain ⟨i, ⟨hne, heq⟩, hi⟩ := (hmeet.and_eventually h).exists
  exact hi hne heq

/-- **The tip of a surface's crossing with itself.** There the product of the surface's two
tangents is zero. -/
theorem cross_eq_zero_of_layers {ι : Type*} {S : ℝ × ℝ → Fin 3 → ℝ}
    {S' : ℝ × ℝ →L[ℝ] (Fin 3 → ℝ)} {x : ℝ × ℝ} (hS : HasStrictFDerivAt S S' x)
    {l : Filter ι} {p q : ι → ℝ × ℝ} (hp : Tendsto p l (𝓝 x)) (hq : Tendsto q l (𝓝 x))
    (hmeet : ∃ᶠ i in l, p i ≠ q i ∧ S (p i) = S (q i)) :
    S' (1, 0) ⨯₃ S' (0, 1) = 0 := by
  by_contra h
  refine not_injective_of_layers hS hp hq hmeet ?_
  have hli := crossProduct_ne_zero_iff_linearIndependent.mp h
  rw [LinearIndependent.pair_iff] at hli
  refine (injective_iff_map_eq_zero S').mpr fun v hv => ?_
  have hsplit : v = v.1 • ((1, 0) : ℝ × ℝ) + v.2 • ((0, 1) : ℝ × ℝ) := by
    ext <;> simp
  rw [hsplit, map_add, map_smul, map_smul] at hv
  obtain ⟨h1, h2⟩ := hli v.1 v.2 hv
  exact Prod.ext h1 h2

end BRep
