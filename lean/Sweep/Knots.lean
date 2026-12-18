module

public import Mathlib.Analysis.Normed.Module.Basic
public import Mathlib.Tactic.Module
public import Mathlib.Tactic.FieldSimp
public import Mathlib.Tactic.Linarith

/-!
# A B-spline written with rounded knots

De Boor's algorithm makes a point of a curve from its control points by blends
`(1 - a) x + a y`, one level for each degree, with `a = (t - k) / (k' - k)`. With the knots and
the parameter moved, the same control points are blended with slightly different `a`: how far
the point can move.
-/

@[expose] public section

namespace Sweep

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- **A blend's share.** Its two ends and its point each moved by no more than `e`, the share
`n / d` of a point within its span moves by no more than `4 e / d`. -/
theorem share_move_le {n d n' d' e : ℝ} (hd : 0 < d) (hd' : 0 < d') (h0 : 0 ≤ n') (h1 : n' ≤ d')
    (hn : |n - n'| ≤ 2 * e) (hdd : |d - d'| ≤ 2 * e) : |n / d - n' / d'| ≤ 4 * e / d := by
  have key : n / d - n' / d' = ((n - n') + n' / d' * (d' - d)) / d := by
    field_simp
    ring
  have hs : |n' / d'| ≤ 1 := by
    rw [abs_of_nonneg (div_nonneg h0 hd'.le)]
    exact (div_le_one hd').mpr h1
  have h2 : |n' / d' * (d' - d)| ≤ 2 * e := by
    rw [abs_mul, abs_sub_comm d' d]
    calc |n' / d'| * |d - d'| ≤ 1 * |d - d'| := mul_le_mul_of_nonneg_right hs (abs_nonneg _)
      _ ≤ 2 * e := by rw [one_mul]; exact hdd
  rw [key, abs_div, abs_of_pos hd]
  refine div_le_div_of_nonneg_right ?_ hd.le
  calc |(n - n') + n' / d' * (d' - d)| ≤ |n - n'| + |n' / d' * (d' - d)| := abs_add_le _ _
    _ ≤ 4 * e := by linarith

/-- **One blend.** Its two points moved by no more than `r`, its share by no more than `s`,
and the two points no farther apart than `D`: the blend has moved by no more than `r + s D`. -/
theorem blend_move_le {x y x' y' : E} {a a' r s D : ℝ} (h0 : 0 ≤ a') (h1 : a' ≤ 1)
    (hx : ‖x - x'‖ ≤ r) (hy : ‖y - y'‖ ≤ r) (ha : |a - a'| ≤ s) (hD : ‖y - x‖ ≤ D) :
    ‖((1 - a) • x + a • y) - ((1 - a') • x' + a' • y')‖ ≤ r + s * D := by
  have key : ((1 - a) • x + a • y) - ((1 - a') • x' + a' • y')
      = ((1 - a') • (x - x') + a' • (y - y')) + (a - a') • (y - x) := by
    module
  have hb : 0 ≤ 1 - a' := by linarith
  rw [key]
  calc ‖((1 - a') • (x - x') + a' • (y - y')) + (a - a') • (y - x)‖
      ≤ (‖(1 - a') • (x - x')‖ + ‖a' • (y - y')‖) + ‖(a - a') • (y - x)‖ :=
        (norm_add_le _ _).trans (add_le_add (norm_add_le _ _) le_rfl)
    _ = ((1 - a') * ‖x - x'‖ + a' * ‖y - y'‖) + |a - a'| * ‖y - x‖ := by
        rw [norm_smul, norm_smul, norm_smul, Real.norm_of_nonneg hb, Real.norm_of_nonneg h0,
          Real.norm_eq_abs]
    _ ≤ ((1 - a') * r + a' * r) + s * D :=
        add_le_add (add_le_add (mul_le_mul_of_nonneg_left hx hb)
          (mul_le_mul_of_nonneg_left hy h0))
          (mul_le_mul ha hD (norm_nonneg _) ((abs_nonneg _).trans ha))
    _ = r + s * D := by ring

/-- De Boor's points: level 0 the control points, each level the blends of the one before. -/
def boor (c : ℕ → E) (a : ℕ → ℕ → ℝ) : ℕ → ℕ → E
  | 0, i => c i
  | k + 1, i => (1 - a k i) • boor c a k i + a k i • boor c a k (i + 1)

/-- No level's points are farther apart than the control points: they stay in any ball that
holds those. -/
theorem boor_within (c : ℕ → E) (a : ℕ → ℕ → ℝ) (h : ∀ k i, 0 ≤ a k i ∧ a k i ≤ 1) (m : E)
    (R : ℝ) (hc : ∀ i, ‖c i - m‖ ≤ R) : ∀ k i, ‖boor c a k i - m‖ ≤ R
  | 0, i => hc i
  | k + 1, i => by
    have hx := boor_within c a h m R hc k i
    have hy := boor_within c a h m R hc k (i + 1)
    have hb : 0 ≤ 1 - a k i := by linarith [(h k i).2]
    have key : boor c a (k + 1) i - m
        = (1 - a k i) • (boor c a k i - m) + a k i • (boor c a k (i + 1) - m) := by
      simp only [boor]
      module
    rw [key]
    calc ‖(1 - a k i) • (boor c a k i - m) + a k i • (boor c a k (i + 1) - m)‖
        ≤ (1 - a k i) * ‖boor c a k i - m‖ + a k i * ‖boor c a k (i + 1) - m‖ := by
          refine (norm_add_le _ _).trans (le_of_eq ?_)
          rw [norm_smul, norm_smul, Real.norm_of_nonneg hb, Real.norm_of_nonneg (h k i).1]
      _ ≤ (1 - a k i) * R + a k i * R :=
          add_le_add (mul_le_mul_of_nonneg_left hx hb) (mul_le_mul_of_nonneg_left hy (h k i).1)
      _ = R := by ring

/-- **Rounded knots.** The same control points, in a ball of radius `R`, with every blend's
share moved by no more than `s`: after `k` levels no point has moved by more than `2 k s R`.
With `share_move_le`, `s = 4 e / d` for knots rounded by `e` and no blend's span under `d`. -/
theorem boor_move_le (c : ℕ → E) (a a' : ℕ → ℕ → ℝ) (h : ∀ k i, 0 ≤ a k i ∧ a k i ≤ 1)
    (h' : ∀ k i, 0 ≤ a' k i ∧ a' k i ≤ 1) (s : ℝ) (ha : ∀ k i, |a k i - a' k i| ≤ s) (m : E)
    (R : ℝ) (hc : ∀ i, ‖c i - m‖ ≤ R) :
    ∀ k i, ‖boor c a k i - boor c a' k i‖ ≤ k * (s * (2 * R))
  | 0, i => by simp [boor]
  | k + 1, i => by
    have hx := boor_move_le c a a' h h' s ha m R hc k i
    have hy := boor_move_le c a a' h h' s ha m R hc k (i + 1)
    have hD : ‖boor c a k (i + 1) - boor c a k i‖ ≤ 2 * R := by
      calc ‖boor c a k (i + 1) - boor c a k i‖
          = ‖(boor c a k (i + 1) - m) - (boor c a k i - m)‖ := by rw [sub_sub_sub_cancel_right]
        _ ≤ ‖boor c a k (i + 1) - m‖ + ‖boor c a k i - m‖ := norm_sub_le _ _
        _ ≤ 2 * R := by
            linarith [boor_within c a h m R hc k (i + 1), boor_within c a h m R hc k i]
    have := blend_move_le (h' k i).1 (h' k i).2 hx hy (ha k i) hD
    simp only [boor]
    refine this.trans (le_of_eq ?_)
    push_cast
    ring

/-- **A rational's point.** Its weighted point moved by no more than `a` and its weight by no
more than `b`, the weight at least `w` and the moved point within `R` of the origin: the point
itself moves by no more than `(a + R b) / w`. -/
theorem proj_move_le {P P' : E} {W W' a b w R : ℝ} (hw : 0 < w) (hW : w ≤ W) (hW' : 0 < W')
    (hP : ‖P - P'‖ ≤ a) (hb : |W - W'| ≤ b) (hR : ‖W'⁻¹ • P'‖ ≤ R) :
    ‖W⁻¹ • P - W'⁻¹ • P'‖ ≤ (a + R * b) / w := by
  have h0 : 0 < W := hw.trans_le hW
  have key : W⁻¹ • P - W'⁻¹ • P' = W⁻¹ • ((P - P') + (W' - W) • (W'⁻¹ • P')) := by
    have h1 : W'⁻¹ • P' = W⁻¹ • (W • (W'⁻¹ • P')) := by rw [inv_smul_smul₀ h0.ne']
    have h2 : W' • (W'⁻¹ • P') = P' := smul_inv_smul₀ hW'.ne' P'
    rw [sub_smul, h2]
    conv_lhs => rw [h1]
    module
  have h3 : ‖(P - P') + (W' - W) • (W'⁻¹ • P')‖ ≤ a + R * b := by
    refine (norm_add_le _ _).trans (add_le_add hP ?_)
    rw [norm_smul, Real.norm_eq_abs, abs_sub_comm, mul_comm]
    exact mul_le_mul hR hb (abs_nonneg _) ((norm_nonneg _).trans hR)
  have h4 : 0 ≤ a + R * b := (norm_nonneg _).trans h3
  rw [key, norm_smul, norm_inv, Real.norm_of_nonneg h0.le, inv_mul_eq_div]
  exact div_le_div₀ h4 h3 hw hW

end Sweep
