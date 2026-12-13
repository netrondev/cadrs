import Mathlib.Analysis.InnerProductSpace.Basic
import Mathlib.Analysis.Calculus.Deriv.MeanValue

/-!
# How far apart two faces' contacts are along an almost smooth edge

Two faces that meet along an edge at a hair of an angle have each their own contact with
the sweep. The lead of a face is its normal's part of the velocity; a contact is where it is
zero. Here: the leads differ by no more than the speed times the normals' difference, and the
two zeros along a line lie no farther apart than that over the lead's least slope.

So one curve may stand for both contacts, at a distance known beforehand. Where the slope
has no lower bound (the sweep folds there) nothing is known, and the distance is to be
measured.
-/

namespace BRep

open scoped RealInnerProductSpace

variable {E : Type*} [NormedAddCommGroup E] [InnerProductSpace ℝ E]

/-- The leads of two faces at one point differ by at most the speed times the difference of
their normals. -/
theorem lead_sub_le (n m v : E) : |⟪n, v⟫ - ⟪m, v⟫| ≤ ‖n - m‖ * ‖v‖ := by
  rw [← inner_sub_left]
  exact abs_real_inner_le_norm _ _

/-- A function whose slope is at least `c` on an interval moves by at least `c` times the
way gone. -/
theorem slope_mul_le {f f' : ℝ → ℝ} {a b c : ℝ} (hab : a ≤ b)
    (hf : ∀ x ∈ Set.Icc a b, HasDerivAt f (f' x) x) (hc : ∀ x ∈ Set.Icc a b, c ≤ f' x) :
    c * (b - a) ≤ f b - f a := by
  rcases hab.eq_or_lt with rfl | h
  · simp
  obtain ⟨x, hx, e⟩ := exists_hasDerivAt_eq_slope f f' h
    (fun x hx => (hf x hx).continuousAt.continuousWithinAt)
    (fun x hx => hf x (Set.Ioo_subset_Icc_self hx))
  have := hc x (Set.Ioo_subset_Icc_self hx)
  rw [e, le_div_iff₀ (sub_pos.2 h)] at this
  exact this

/-- Two contacts on one line: where one face's lead has a slope of at least `c`, and the
other's differs from it by at most `d` where that one is zero, the zeros are within `d / c`. -/
theorem zeros_near {f g f' : ℝ → ℝ} {a b c d : ℝ} (hc : 0 < c)
    (hf : ∀ x ∈ Set.uIcc a b, HasDerivAt f (f' x) x) (hs : ∀ x ∈ Set.uIcc a b, c ≤ f' x)
    (ha : f a = 0) (hb : g b = 0) (hd : |f b - g b| ≤ d) : |b - a| ≤ d / c := by
  rw [le_div_iff₀ hc, mul_comm]
  rw [hb, sub_zero] at hd
  rcases le_total a b with h | h
  · rw [Set.uIcc_of_le h] at hf hs
    have := slope_mul_le h hf hs
    rw [abs_of_nonneg (sub_nonneg.2 h)]
    linarith [le_abs_self (f b)]
  · rw [Set.uIcc_of_ge h] at hf hs
    have := slope_mul_le h hf hs
    rw [abs_of_nonpos (sub_nonpos.2 h)]
    linarith [neg_abs_le (f b)]

/-- Along an almost smooth edge the two faces' contacts on a line are no farther apart than
the speed times the normals' difference, over the least slope of the one's lead. -/
theorem contacts_near {n m v : ℝ → E} {f' : ℝ → ℝ} {a b c : ℝ} (hc : 0 < c)
    (hf : ∀ x ∈ Set.uIcc a b, HasDerivAt (fun x => ⟪n x, v x⟫) (f' x) x)
    (hs : ∀ x ∈ Set.uIcc a b, c ≤ f' x)
    (ha : ⟪n a, v a⟫ = 0) (hb : ⟪m b, v b⟫ = 0) :
    |b - a| ≤ ‖n b - m b‖ * ‖v b‖ / c :=
  zeros_near (g := fun x => ⟪m x, v x⟫) hc hf hs ha hb (lead_sub_le _ _ _)

end BRep
