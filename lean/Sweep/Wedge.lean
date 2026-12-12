module

public import Mathlib.Tactic.Linarith
public import Mathlib.Tactic.Positivity
public import Mathlib.Basic.Real.Basic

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

end Sweep
