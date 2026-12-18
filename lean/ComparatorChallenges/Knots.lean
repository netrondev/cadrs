import Mathlib

/-! Rounded knots: the statements of `BRep/Knots.lean`. -/

namespace BRep

/-! The definitions of `BRep/Back.lean`. -/

section

open Set



end

/-! The statements of `BRep/Knots.lean`. -/


variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- **A blend's share.** Its two ends and its point each moved by no more than `e`, the share
`n / d` of a point within its span moves by no more than `4 e / d`. -/
theorem share_move_le {n d n' d' e : ℝ} (hd : 0 < d) (hd' : 0 < d') (h0 : 0 ≤ n') (h1 : n' ≤ d')
    (hn : |n - n'| ≤ 2 * e) (hdd : |d - d'| ≤ 2 * e) : |n / d - n' / d'| ≤ 4 * e / d := by
  sorry

/-- **One blend.** Its two points moved by no more than `r`, its share by no more than `s`,
and the two points no farther apart than `D`: the blend has moved by no more than `r + s D`. -/
theorem blend_move_le {x y x' y' : E} {a a' r s D : ℝ} (h0 : 0 ≤ a') (h1 : a' ≤ 1)
    (hx : ‖x - x'‖ ≤ r) (hy : ‖y - y'‖ ≤ r) (ha : |a - a'| ≤ s) (hD : ‖y - x‖ ≤ D) :
    ‖((1 - a) • x + a • y) - ((1 - a') • x' + a' • y')‖ ≤ r + s * D := by
  sorry

/-- De Boor's points: level 0 the control points, each level the blends of the one before. -/
def boor (c : ℕ → E) (a : ℕ → ℕ → ℝ) : ℕ → ℕ → E
  | 0, i => c i
  | k + 1, i => (1 - a k i) • boor c a k i + a k i • boor c a k (i + 1)

/-- No level's points are farther apart than the control points: they stay in any ball that
holds those. -/
theorem boor_within (c : ℕ → E) (a : ℕ → ℕ → ℝ) (h : ∀ k i, 0 ≤ a k i ∧ a k i ≤ 1) (m : E)
    (R : ℝ) (hc : ∀ i, ‖c i - m‖ ≤ R) : ∀ k i, ‖boor c a k i - m‖ ≤ R := by
  sorry

/-- **Rounded knots.** The same control points, in a ball of radius `R`, with every blend's
share moved by no more than `s`: after `k` levels no point has moved by more than `2 k s R`.
With `share_move_le`, `s = 4 e / d` for knots rounded by `e` and no blend's span under `d`. -/
theorem boor_move_le (c : ℕ → E) (a a' : ℕ → ℕ → ℝ) (h : ∀ k i, 0 ≤ a k i ∧ a k i ≤ 1)
    (h' : ∀ k i, 0 ≤ a' k i ∧ a' k i ≤ 1) (s : ℝ) (ha : ∀ k i, |a k i - a' k i| ≤ s) (m : E)
    (R : ℝ) (hc : ∀ i, ‖c i - m‖ ≤ R) :
    ∀ k i, ‖boor c a k i - boor c a' k i‖ ≤ k * (s * (2 * R)) := by
  sorry

/-- **A rational's point.** Its weighted point moved by no more than `a` and its weight by no
more than `b`, the weight at least `w` and the moved point within `R` of the origin: the point
itself moves by no more than `(a + R b) / w`. -/
theorem proj_move_le {P P' : E} {W W' a b w R : ℝ} (hw : 0 < w) (hW : w ≤ W) (hW' : 0 < W')
    (hP : ‖P - P'‖ ≤ a) (hb : |W - W'| ≤ b) (hR : ‖W'⁻¹ • P'‖ ≤ R) :
    ‖W⁻¹ • P - W'⁻¹ • P'‖ ≤ (a + R * b) / w := by
  sorry


end BRep
