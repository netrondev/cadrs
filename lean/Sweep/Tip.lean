module

public import Mathlib.Basic.Real.Basic
public import Mathlib.Tactic.Linarith
public import Mathlib.Tactic.Positivity
public import Mathlib.Tactic.Ring

@[expose] public section

/-!
# Which side of a hole's tip a cut leaves by

A part of a contact with a hole is cut at the instant of the hole's lowest point. The contact at
that instant leaves the point two opposite ways, `-d` and `d` (here `d = (1, 0)`, in any inner
product of the contact's tangent plane), and both sides of the hole, `a` and `b`, go off to later
instants. Once the cut along `-d` joins the hole to the outline, the outline passes the point
twice: between `-d` and `a`, and between `b` and `-d` round below. The cut along `d` lies in the
second, and it is told by the nearer of the two sides: `b` makes the lesser angle with `d`.
-/

namespace Sweep.Tip

/-- Of two unit directions on one side of a line, the one the hole lies before (the turn from it
to the other is to the left) is nearer the line's way. -/
theorem nearer_side {a₁ a₂ b₁ b₂ : ℝ} (ha : a₁ ^ 2 + a₂ ^ 2 = 1) (hb : b₁ ^ 2 + b₂ ^ 2 = 1)
    (ha₂ : 0 ≤ a₂) (hb₂ : 0 ≤ b₂) (turn : 0 < b₁ * a₂ - b₂ * a₁) : a₁ < b₁ := by
  by_contra h
  have h : b₁ ≤ a₁ := not_lt.mp h
  rcases le_total 0 b₁ with hb₁ | hb₁
  · have hsq : b₁ ^ 2 ≤ a₁ ^ 2 := by nlinarith
    have : a₂ ≤ b₂ := by nlinarith
    nlinarith [mul_le_mul h this ha₂ (hb₁.trans h)]
  · rcases le_total 0 a₁ with ha₁ | ha₁
    · nlinarith [mul_nonneg hb₂ ha₁, mul_nonneg (neg_nonneg.mpr hb₁) ha₂]
    · have hsq : a₁ ^ 2 ≤ b₁ ^ 2 := by nlinarith
      have : b₂ ≤ a₂ := by nlinarith
      nlinarith [mul_le_mul (neg_le_neg h) this hb₂ (neg_nonneg.mpr hb₁)]

/-- **A hole is sewn in only where it runs against its outline.** How often a boundary turns
about a point adds up over its curves. A cut that joins a hole to its outline is run there and
back, so the one boundary that makes turns about a point of the hole as often as the outline
(`o`, once, either way) and the hole (`h`) together: not at all, as a point left out must be,
exactly where the hole runs the other way. Run the same way it is taken in twice over. -/
theorem sewn_leaves_out {o h cut : ℤ} : o + cut + h + -cut = 0 ↔ h = -o := by
  constructor <;> intro e <;> linarith

end Sweep.Tip
