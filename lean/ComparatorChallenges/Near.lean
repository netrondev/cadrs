import Mathlib

/-! Two faces' contacts along an almost smooth edge: the statements of `BRep/Near.lean`. -/

namespace BRep

/-! The statements of `BRep/Near.lean`. -/


open scoped RealInnerProductSpace

variable {E : Type*} [NormedAddCommGroup E] [InnerProductSpace ℝ E]

/-- The leads of two faces at one point differ by at most the speed times the difference of
their normals. -/
theorem lead_sub_le (n m v : E) : |⟪n, v⟫ - ⟪m, v⟫| ≤ ‖n - m‖ * ‖v‖ := by
  sorry

/-- A function whose slope is at least `c` on an interval moves by at least `c` times the
way gone. -/
theorem slope_mul_le {f f' : ℝ → ℝ} {a b c : ℝ} (hab : a ≤ b)
    (hf : ∀ x ∈ Set.Icc a b, HasDerivAt f (f' x) x) (hc : ∀ x ∈ Set.Icc a b, c ≤ f' x) :
    c * (b - a) ≤ f b - f a := by
  sorry

/-- Two contacts on one line: where one face's lead has a slope of at least `c`, and the
other's differs from it by at most `d` where that one is zero, the zeros are within `d / c`. -/
theorem zeros_near {f g f' : ℝ → ℝ} {a b c d : ℝ} (hc : 0 < c)
    (hf : ∀ x ∈ Set.uIcc a b, HasDerivAt f (f' x) x) (hs : ∀ x ∈ Set.uIcc a b, c ≤ f' x)
    (ha : f a = 0) (hb : g b = 0) (hd : |f b - g b| ≤ d) : |b - a| ≤ d / c := by
  sorry

/-- Along an almost smooth edge the two faces' contacts on a line are no farther apart than
the speed times the normals' difference, over the least slope of the one's lead. -/
theorem contacts_near {n m v : ℝ → E} {f' : ℝ → ℝ} {a b c : ℝ} (hc : 0 < c)
    (hf : ∀ x ∈ Set.uIcc a b, HasDerivAt (fun x => ⟪n x, v x⟫) (f' x) x)
    (hs : ∀ x ∈ Set.uIcc a b, c ≤ f' x)
    (ha : ⟪n a, v a⟫ = 0) (hb : ⟪m b, v b⟫ = 0) :
    |b - a| ≤ ‖n b - m b‖ * ‖v b‖ / c := by
  sorry


end BRep
