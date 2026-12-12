module

public import Mathlib.Tactic.Linarith
public import Mathlib.Tactic.Positivity
public import Mathlib.Basic.Real.Basic
public import Mathlib.Analysis.InnerProductSpace.Basic

/-!
# How far a point is from a wedge's faces

Across an edge, in the plane square to it: the edge is the origin, the one face goes from it
along `(1, 0)` with its way out `(0, 1)`, and the other along `(p, q)`, a unit vector, with its
way out `(q, -p)`. The body is hollow at the edge where the second face rises out of the first
(`q > 0`), and convex where it falls into it (`q < 0`). A point `(x, y)` is over the first face
where `0 ≤ x`, and over the second where `0 ≤ x * p + y * q`; its heights over the two planes
are `y` and `x * q - y * p`.

Over one face only, that face alone says whether the point is in the body: the plane of the
other adds nothing. So the kernel goes by that face's own surface there, and not by how the
other's goes on past the edge (which is no plane, and of two faces that barely turn may lie on
either side of the first).
-/

@[expose] public section

namespace Sweep

variable {p q x y : ℝ}

/-- Hollow: a point over the first face only, out of it, is out of the second's plane too: it
is out of the body (within neither half-space) just where it is out of that face. -/
theorem hollow_over_one (hq : 0 < q) (hx : 0 ≤ x) (hn : x * p + y * q < 0) :
    (0 < y ∧ 0 < x * q - y * p) ↔ 0 < y := by
  refine ⟨fun h => h.1, fun hy => ⟨hy, ?_⟩⟩
  have hp : p < 0 := by
    by_contra h
    push Not at h
    have := mul_nonneg hx h
    have := mul_pos hy hq
    linarith
  have := mul_nonneg hx hq.le
  have := mul_pos hy (neg_pos.2 hp)
  linarith

/-- Convex: a point over the first face only, in under it, is in under the second's plane too:
it is in the body (within both half-spaces) just where it is in under that face. -/
theorem convex_over_one (hq : q < 0) (hx : 0 ≤ x) (hn : x * p + y * q < 0) :
    (y ≤ 0 ∧ x * q - y * p ≤ 0) ↔ y ≤ 0 := by
  refine ⟨fun h => h.1, fun hy => ⟨hy, ?_⟩⟩
  have hp : p ≤ 0 := by
    by_contra h
    push Not at h
    have := mul_nonneg hx h.le
    have := mul_nonneg (neg_nonneg.2 hy) (neg_nonneg.2 hq.le)
    linarith
  have := mul_nonneg hx (neg_nonneg.2 hq.le)
  have := mul_nonneg (neg_nonneg.2 hy) (neg_nonneg.2 hp)
  linarith

/-- A point `a + h` over a face's plane with its foot at `a`, and a point `f` of the plane. Any
point strictly between the two is nearer the point than `f` is: so where `f` is the nearest
point of all the edges, none runs between it and the foot, and the foot is in the face that
`f`'s edge has on that side. -/
theorem nearer_across {E : Type*} [NormedAddCommGroup E] [InnerProductSpace ℝ E] {a f h : E}
    {r : ℝ} (hf : inner ℝ h (f - a) = 0) (hne : f ≠ a) (h0 : 0 ≤ r) (h1 : r < 1) :
    ‖(a + h) - (a + r • (f - a))‖ < ‖(a + h) - f‖ := by
  have hd : 0 < ‖f - a‖ := norm_pos_iff.2 (sub_ne_zero.2 hne)
  have key : ∀ c : ℝ, ‖h - c • (f - a)‖ ^ 2 = ‖h‖ ^ 2 + c ^ 2 * ‖f - a‖ ^ 2 := by
    intro c
    rw [norm_sub_sq_real, inner_smul_right, hf, norm_smul, mul_pow, Real.norm_eq_abs, sq_abs]
    ring
  have e1 : (a + h) - (a + r • (f - a)) = h - r • (f - a) := by abel
  have e2 : (a + h) - f = h - (1 : ℝ) • (f - a) := by rw [one_smul]; abel
  rw [e1, e2]
  refine lt_of_pow_lt_pow_left₀ 2 (norm_nonneg _) ?_
  rw [key, key]
  have hr : r ^ 2 < 1 ^ 2 := pow_lt_pow_left₀ h1 h0 two_ne_zero
  have := mul_lt_mul_of_pos_right hr (pow_pos hd 2)
  linarith

end Sweep
