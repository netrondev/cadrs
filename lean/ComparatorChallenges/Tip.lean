import Mathlib

/-! Which side of a hole's tip a cut leaves by: the statements of `BRep/Tip.lean`. -/

namespace BRep

/-! The statements of `BRep/Tip.lean`. -/

namespace Tip

/-- Of two unit directions on one side of a line, the one the hole lies before (the turn from it
to the other is to the left) is nearer the line's way. -/
theorem nearer_side {a₁ a₂ b₁ b₂ : ℝ} (ha : a₁ ^ 2 + a₂ ^ 2 = 1) (hb : b₁ ^ 2 + b₂ ^ 2 = 1)
    (ha₂ : 0 ≤ a₂) (hb₂ : 0 ≤ b₂) (turn : 0 < b₁ * a₂ - b₂ * a₁) : a₁ < b₁ := by
  sorry

end Tip

end BRep
