import Mathlib

/-! A worked trim on the line: the statements of `BRep/Example.lean`. -/

namespace BRep

/-! The definitions of `BRep/Family.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} {F : X → T → ℝ}

/-- The union of the family: the points some member holds. -/
def swept (F : X → T → ℝ) : Set X := {x | ∃ t, F x t ≤ 0}

/-- The points some member holds strictly inside. -/
def buried (F : X → T → ℝ) : Set X := {x | ∃ t, F x t < 0}

/-- The points no member holds strictly inside and some member touches. -/
def shell (F : X → T → ℝ) : Set X := {x | (∀ t, 0 ≤ F x t) ∧ ∃ t, F x t = 0}

/-- The union of the members with parameters in `W` alone. -/
def sweptOn (F : X → T → ℝ) (W : Set T) : Set X := {x | ∃ t ∈ W, F x t ≤ 0}

variable [TopologicalSpace X] [TopologicalSpace T]


end

/-! The definitions of `BRep/Boolean.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}


end

/-! The definitions of `BRep/Trim.lean`. -/

section


open Set Topology Filter

variable {X T : Type*} [TopologicalSpace X] [TopologicalSpace T] {F : X → T → ℝ}

/-- `x` is on a crease: no member holds it strictly inside, and a member other than `τ`
touches it. Two sheets of the union's boundary meet there. -/
def Crease (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  (∀ t, 0 ≤ F x t) ∧ ∃ t, t ≠ τ ∧ F x t = 0

/-- The contact at `x` with the member `τ` has not folded along `P`: at the points of `P`
near `x`, no member near `τ` holds the point strictly inside. -/
def Unfolded (F : X → T → ℝ) (P : Set X) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∀ᶠ y in 𝓝[P] x, ∀ t ∈ W, 0 ≤ F y t

/-- The lobe of `τ` does not fill a neighbourhood of `x`: points as near `x` as wished are
held strictly away by every member near `τ`. -/
def Outward (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∃ᶠ y in 𝓝 x, ∀ t ∈ W, 0 < F y t


end

/-! The definitions of `BRep/Contact.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

/-- The sweep over the instants `[0, 1]` of the solids `{x | G x t ≤ 0}`. -/
def sweptI (G : X → ℝ → ℝ) : Set X := {x | ∃ t ∈ Icc (0 : ℝ) 1, G x t ≤ 0}

/-- The family of a sweep, over the compact interval of its instants. -/
def onInterval (G : X → ℝ → ℝ) : X → Icc (0 : ℝ) 1 → ℝ := fun x t => G x t

/-- The contact condition at a point and an instant: the solid touches the point then.
Within the motion its distance from the point is level in time and the distance's second
derivative in time is not negative; at the start the distance is not falling; at the end it
is not rising. -/
def ContactAt (G : X → ℝ → ℝ) (x : X) (t : ℝ) : Prop :=
  G x t = 0 ∧ (t ∈ Ioo (0 : ℝ) 1 → deriv (G x) t = 0 ∧ 0 ≤ deriv (deriv (G x)) t) ∧
    (t = 0 → 0 ≤ deriv (G x) t) ∧ (t = 1 → deriv (G x) t ≤ 0)

/-- The candidate sheets of a sweep: the points that meet the contact condition at some
instant. -/
def contactSet (G : X → ℝ → ℝ) : Set X := {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t}

/-- The crossings of the candidate sheets: the points that meet the contact condition at two
instants. A sheet that crosses itself is counted. -/
def crossingSet (G : X → ℝ → ℝ) : Set X :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ∃ s ∈ Icc (0 : ℝ) 1, t ≠ s ∧ ContactAt G x t ∧ ContactAt G x s}

/-- The folds of the candidate sheets: the contacts within the motion at which the second
derivative in time of the solid's distance is zero. -/
def foldSet (G : X → ℝ → ℝ) : Set X :=
  {x | ∃ t ∈ Ioo (0 : ℝ) 1, ContactAt G x t ∧ deriv (deriv (G x)) t = 0}

/-- The rims of the caps: the contacts at the motion's start or end at which the solid's
distance is level in time, where a cap meets a sheet of the envelope. -/
def rimSet (G : X → ℝ → ℝ) : Set X :=
  {x | (ContactAt G x 0 ∧ deriv (G x) 0 = 0) ∨ (ContactAt G x 1 ∧ deriv (G x) 1 = 0)}


end

/-! The definitions of `BRep/SweepTrim.lean`. -/

section


open Set Topology Filter

section General

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

end General

section Outward

variable {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [TopologicalSpace T]
  {F : E → T → ℝ}

end Outward

section Smooth

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {G : E → ℝ → ℝ}

/-- Where a candidate sheet has no normal: the contacts at which the solid's distance has no
slope in space. -/
def flatSet (G : E → ℝ → ℝ) : Set E :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t ∧ fderiv ℝ (fun y => G y t) x = 0}

end Smooth


end

/-! The statements of `BRep/Example.lean`. -/

namespace Turnback

open Set Topology Filter

/-- Where the interval's middle is at the instant `t`: out to `9/8`, then back to `1`. -/
def c (t : ℝ) : ℝ := 3 * t - 2 * t ^ 2

/-- The interval of half-width `1` about `c t`: the function is not positive on it. -/
def G (x t : ℝ) : ℝ := (x - c t) ^ 2 - 1

theorem c_nonneg {t : ℝ} (ht : t ∈ Icc (0 : ℝ) 1) : 0 ≤ c t := by
  sorry

theorem c_le (t : ℝ) : c t ≤ 9 / 8 := by
  sorry

theorem one_le_c {t : ℝ} (h1 : 1 / 2 ≤ t) (h2 : t ≤ 1) : 1 ≤ c t := by
  sorry

theorem hasDerivAt_c (t : ℝ) : HasDerivAt c (3 - 4 * t) t := by
  sorry

theorem hasDerivAt_G (x t : ℝ) : HasDerivAt (G x) (-2 * (x - c t) * (3 - 4 * t)) t := by
  sorry

theorem deriv_G (x t : ℝ) : deriv (G x) t = -2 * (x - c t) * (3 - 4 * t) := by
  sorry

theorem hasDerivAt_deriv_G (x t : ℝ) :
    HasDerivAt (deriv (G x)) (2 * (3 - 4 * t) ^ 2 + 8 * (x - c t)) t := by
  sorry

theorem deriv2_G (x t : ℝ) : deriv (deriv (G x)) t = 2 * (3 - 4 * t) ^ 2 + 8 * (x - c t) := by
  sorry

theorem hasDerivAt_G_space (x t : ℝ) : HasDerivAt (fun y => G y t) (2 * (x - c t)) x := by
  sorry

theorem continuous_G : Continuous (Function.uncurry G) := by
  sorry

theorem differentiableAt_G (x t : ℝ) : DifferentiableAt ℝ (G x) t := by
  sorry

/-- Every contact is one of three: the interval's left end at the start, its left end at the
end, its right end at the turn. The right end at the start and at the end are not contacts
(the interval is coming toward the one and going away from the other), and at the left end at
the turn the second derivative in time is negative: the interval holds the point just before
and just after. -/
theorem contactAt_cases {x t : ℝ} (ht : t ∈ Icc (0 : ℝ) 1) (h : ContactAt G x t) :
    (t = 0 ∧ x = -1) ∨ (t = 1 ∧ x = 0) ∨ (t = 3 / 4 ∧ x = 17 / 8) := by
  sorry

theorem contactSet_subset : contactSet G ⊆ {-1, 0, 17 / 8} := by
  sorry

/-- No two candidate sheets cross. -/
theorem crossingSet_eq_empty : crossingSet G = ∅ := by
  sorry

/-- No candidate sheet has a fold. -/
theorem foldSet_eq_empty : foldSet G = ∅ := by
  sorry

/-- No cap meets a sheet of the envelope. -/
theorem rimSet_eq_empty : rimSet G = ∅ := by
  sorry

/-- Every candidate sheet has a normal. -/
theorem flatSet_eq_empty : flatSet G = ∅ := by
  sorry

theorem sweptI_eq : sweptI G = Icc (-1) (17 / 8) := by
  sorry

/-- The sweep's boundary, from the sweep itself. -/
theorem frontier_direct : frontier (sweptI G) = {-1, 17 / 8} := by
  sorry

/-- The three candidate sheets, each a point. -/
inductive Sheet
  | start
  | finish
  | front

/-- The sheets: the left end at the start, the left end at the end, the right end at the
turn. -/
noncomputable def P : Sheet → Set ℝ
  | .start => {-1}
  | .finish => {0}
  | .front => {17 / 8}

/-- Each sheet's instant of contact. -/
noncomputable def τ : Sheet → ℝ → Icc (0 : ℝ) 1
  | .start, _ => ⟨0, left_mem_Icc.2 zero_le_one⟩
  | .finish, _ => ⟨1, right_mem_Icc.2 zero_le_one⟩
  | .front, _ => ⟨3 / 4, ⟨by norm_num, by norm_num⟩⟩

/-- A collar beside each sheet, on the side out of the interval at the sheet's instant. -/
noncomputable def Q : Sheet → Set ℝ
  | .start => Iio (-1)
  | .finish => Ioo (-1) 0
  | .front => Ioi (17 / 8)

/-- A witness in each collar. -/
noncomputable def w : Sheet → ℝ
  | .start => -2
  | .finish => -1 / 2
  | .front => 3

theorem contactAt_P (i : Sheet) : ∀ x ∈ P i, ContactAt G x (τ i x) := by
  sorry

theorem cover : contactSet G \ ∅ ⊆ ⋃ i, P i := by
  sorry

/-- The solid is strictly away from the first and third witnesses at every instant. -/
theorem w_start_out : ∀ t ∈ Icc (0 : ℝ) 1, 0 < G (w .start) t := by
  sorry

theorem w_front_out : ∀ t ∈ Icc (0 : ℝ) 1, 0 < G (w .front) t := by
  sorry

/-- The solid holds the second witness at the start. -/
theorem w_finish_in : G (w .finish) 0 < 0 := by
  sorry

/-- **The trim by witnesses** gives the boundary the direct computation gives. -/
theorem frontier_by_witnesses : frontier (sweptI G) = {-1, 17 / 8} := by
  sorry

/-- **The trim of a smooth sweep** gives the same: every hypothesis is an equation that has
been checked above, and no sheet needs cutting. -/
theorem frontier_by_smooth_trim : frontier (sweptI G) = {-1, 17 / 8} := by
  sorry

end Turnback

end BRep
