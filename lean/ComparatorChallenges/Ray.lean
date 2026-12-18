import Mathlib

/-! A line against a spline patch: the statements of `BRep/Ray.lean`. -/

namespace BRep

/-! The statements of `BRep/Ray.lean`. -/

namespace Ray

open Finset

/-- The turn from `a` to `b` in the plane. -/
def turn (a b : ℝ × ℝ) : ℝ := a.1 * b.2 - a.2 * b.1

/-- A mixture of poles strictly on one side of a line through 0 is not 0. -/
theorem no_zero_of_side {ι : Type*} (s : Finset ι) (w : ι → ℝ) (p : ι → ℝ × ℝ) (n : ℝ × ℝ)
    (hw : ∀ i ∈ s, 0 ≤ w i) (h1 : ∑ i ∈ s, w i = 1)
    (hp : ∀ i ∈ s, 0 < n.1 * (p i).1 + n.2 * (p i).2) :
    ∑ i ∈ s, w i • p i ≠ 0 := by
  sorry

/-- Mixtures of steps that all turn the same way turn that way too. -/
theorem turns_of_poles {ι κ : Type*} (s : Finset ι) (r : Finset κ) (w : ι → ℝ) (x : κ → ℝ)
    (a : ι → ℝ × ℝ) (b : κ → ℝ × ℝ) (hw : ∀ i ∈ s, 0 ≤ w i) (hx : ∀ j ∈ r, 0 ≤ x j)
    (w1 : ∑ i ∈ s, w i = 1) (x1 : ∑ j ∈ r, x j = 1)
    (h : ∀ i ∈ s, ∀ j ∈ r, 0 < turn (a i) (b j)) :
    0 < turn (∑ i ∈ s, w i • a i) (∑ j ∈ r, x j • b j) := by
  sorry

/-- Between two points of a rectangle the map changes by `du` times a mean step along `u` and
`dv` times a mean step along `v`. Where those two always turn the same way it takes no value
twice: at most one zero. -/
theorem zero_unique (F : ℝ × ℝ → ℝ × ℝ) (R : Set (ℝ × ℝ))
    (h : ∀ p ∈ R, ∀ q ∈ R, ∃ a b : ℝ × ℝ, 0 < turn a b ∧
      F q - F p = (q.1 - p.1) • a + (q.2 - p.2) • b)
    {p q : ℝ × ℝ} (hp : p ∈ R) (hq : q ∈ R) (zp : F p = 0) (zq : F q = 0) : p = q := by
  sorry

end Ray

end BRep
