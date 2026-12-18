import Mathlib

/-! A face shown to be boundary from finitely many points: the statements of `BRep/Cover.lean`. -/

namespace BRep

/-! The definitions of `BRep/Back.lean`. -/

section

open Set



end

/-! The statements of `BRep/Cover.lean`. -/


variable {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- The points the body holds at some instant. -/
def sweptBy (g : T → E → ℝ) : Set E := {x | ∃ t, g t x ≤ 0}

omit [NormedSpace ℝ E] in
/-- **Out by `c` at every instant**, so is all nearer than `c`. -/
theorem bare_about {g : T → E → ℝ} (hg : ∀ t x y, |g t x - g t y| ≤ ‖x - y‖) {b x : E} {c : ℝ}
    (hb : ∀ t, c ≤ g t b) (hx : ‖x - b‖ < c) : x ∉ sweptBy g := by
  sorry

omit [NormedSpace ℝ E] in
/-- **In by `d` at one instant**, so is all no farther than `d`. -/
theorem held_about {g : T → E → ℝ} (hg : ∀ t x y, |g t x - g t y| ≤ ‖x - y‖) {a x : E} {d : ℝ}
    {t : T} (ha : g t a ≤ -d) (hx : ‖x - a‖ ≤ d) : x ∈ sweptBy g := by
  sorry

/-- Between a point of a set and one out of it the set's boundary passes. -/
theorem frontier_between {S : Set E} {a b p : E} {r : ℝ} (ha : a ∈ S) (hb : b ∉ S)
    (hpa : dist a p ≤ r) (hpb : dist b p ≤ r) : ∃ x ∈ frontier S, dist x p ≤ r := by
  sorry

/-- **A flat face, all over.** Its points `P`, its way out `n` of length `r`. Each point of it is
within some `s q` of a point `q` looked at, where `q + n` is out of the body by more than `s q` at
every instant and `q - n` is in it by `s q` at one. Then the sweep's boundary is within `r` of
every point of the face. -/
theorem flat_face_near {g : T → E → ℝ} (hg : ∀ t x y, |g t x - g t y| ≤ ‖x - y‖) {P Q : Set E}
    {n : E} {r : ℝ} (hn : ‖n‖ = r) (s : E → ℝ)
    (hcover : ∀ p ∈ P, ∃ q ∈ Q, ‖p - q‖ ≤ s q)
    (hout : ∀ q ∈ Q, ∃ c, s q < c ∧ ∀ t, c ≤ g t (q + n))
    (hin : ∀ q ∈ Q, ∃ t, g t (q - n) ≤ -s q) :
    ∀ p ∈ P, ∃ x ∈ frontier (sweptBy g), dist x p ≤ r := by
  sorry


end BRep
