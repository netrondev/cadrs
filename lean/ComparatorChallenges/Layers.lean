import Mathlib

/-! Where two layers of one sheet come together: the statements of `BRep/Layers.lean`. -/

namespace BRep

/-! The statements of `BRep/Layers.lean`. -/


open Filter Topology Matrix

/-- **A regular point is not a limit of meeting layers.** Near a point where the derivative is
one to one, two different parameters have different images. -/
theorem eventually_ne_of_regular {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V]
    [FiniteDimensional ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E]
    {S : V → E} {S' : V →L[ℝ] E} {x : V} (hS : HasStrictFDerivAt S S' x)
    (hinj : Function.Injective S') :
    ∀ᶠ p in 𝓝 (x, x), p.1 ≠ p.2 → S p.1 ≠ S p.2 := by
  sorry

/-- **Layers meet only in a fold.** If pairs of different parameters with one image come
together at `x`, the derivative at `x` is not one to one. -/
theorem not_injective_of_layers {V E ι : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V]
    [FiniteDimensional ℝ V] [NormedAddCommGroup E] [NormedSpace ℝ E]
    {S : V → E} {S' : V →L[ℝ] E} {x : V} (hS : HasStrictFDerivAt S S' x)
    {l : Filter ι} {p q : ι → V} (hp : Tendsto p l (𝓝 x)) (hq : Tendsto q l (𝓝 x))
    (hmeet : ∃ᶠ i in l, p i ≠ q i ∧ S (p i) = S (q i)) :
    ¬ Function.Injective S' := by
  sorry

/-- **The tip of a surface's crossing with itself.** There the product of the surface's two
tangents is zero. -/
theorem cross_eq_zero_of_layers {ι : Type*} {S : ℝ × ℝ → Fin 3 → ℝ}
    {S' : ℝ × ℝ →L[ℝ] (Fin 3 → ℝ)} {x : ℝ × ℝ} (hS : HasStrictFDerivAt S S' x)
    {l : Filter ι} {p q : ι → ℝ × ℝ} (hp : Tendsto p l (𝓝 x)) (hq : Tendsto q l (𝓝 x))
    (hmeet : ∃ᶠ i in l, p i ≠ q i ∧ S (p i) = S (q i)) :
    S' (1, 0) ⨯₃ S' (0, 1) = 0 := by
  sorry


end BRep
