import Mathlib

/-! The contact conditions of a sweep: the statements of `BRep/Contact.lean`. -/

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

/-! The statements of `BRep/Contact.lean`. -/


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

/-- The sweep over the instants `[0, 1]` of the solids `{x | G x t ≤ 0}`. -/
def sweptI (G : X → ℝ → ℝ) : Set X := {x | ∃ t ∈ Icc (0 : ℝ) 1, G x t ≤ 0}

/-- The family of a sweep, over the compact interval of its instants. -/
def onInterval (G : X → ℝ → ℝ) : X → Icc (0 : ℝ) 1 → ℝ := fun x t => G x t

omit [TopologicalSpace X] in
theorem sweptI_eq_swept (G : X → ℝ → ℝ) : sweptI G = swept (onInterval G) := by
  sorry

theorem continuous_onInterval (hG : Continuous (Function.uncurry G)) :
    Continuous (Function.uncurry (onInterval G)) := by
  sorry

theorem isClosed_sweptI (hG : Continuous (Function.uncurry G)) : IsClosed (sweptI G) := by
  sorry

/-- At a point of the sweep's boundary the solid holds the point strictly inside at no
instant. -/
theorem frontier_sweptI_nonneg (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) : ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t := by
  sorry

/-- At a point of the sweep's boundary the solid touches the point at some instant. -/
theorem frontier_sweptI_exists_zero (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) : ∃ t ∈ Icc (0 : ℝ) 1, G x t = 0 := by
  sorry

/-- A function that is least at `a` among the points just after `a` does not fall there. -/
theorem deriv_nonneg_of_min_right {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (hmin : ∀ᶠ s in 𝓝[>] a, h a ≤ h s) : 0 ≤ h' := by
  sorry

/-- A function that is least at `a` among the points just before `a` does not rise there. -/
theorem deriv_nonpos_of_min_left {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (hmin : ∀ᶠ s in 𝓝[<] a, h a ≤ h s) : h' ≤ 0 := by
  sorry

/-- A function with a positive derivative at a zero is negative just before it. -/
theorem eventually_neg_left_of_deriv_pos {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hpos : 0 < h') : ∀ᶠ s in 𝓝[<] a, h s < 0 := by
  sorry

/-- A function with a negative derivative at a zero is negative just after it. -/
theorem eventually_neg_right_of_deriv_neg {h : ℝ → ℝ} {a h' : ℝ} (hd : HasDerivAt h h' a)
    (h0 : h a = 0) (hneg : h' < 0) : ∀ᶠ s in 𝓝[>] a, h s < 0 := by
  sorry

/-- A function nowhere negative on `[0, 1]` has derivative zero at a zero within. -/
theorem deriv_eq_zero_of_nonneg {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s) {t : ℝ}
    (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : g t = 0) {g' : ℝ} (hd : HasDerivAt g g' t) : g' = 0 := by
  sorry

/-- A function nowhere negative on `[0, 1]` does not fall at a zero at `0`. -/
theorem deriv_nonneg_of_nonneg_start {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s)
    (h0 : g 0 = 0) {g' : ℝ} (hd : HasDerivAt g g' 0) : 0 ≤ g' := by
  sorry

/-- A function nowhere negative on `[0, 1]` does not rise at a zero at `1`. -/
theorem deriv_nonpos_of_nonneg_end {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s)
    (h0 : g 1 = 0) {g' : ℝ} (hd : HasDerivAt g g' 1) : g' ≤ 0 := by
  sorry

/-- A function nowhere negative on `[0, 1]` has second derivative not negative at a zero
within. -/
theorem deriv2_nonneg_of_nonneg {g : ℝ → ℝ} (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ g s) {t : ℝ}
    (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : g t = 0) (hcont : ContinuousAt g t) :
    0 ≤ deriv (deriv g) t := by
  sorry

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

omit [TopologicalSpace X] in
/-- Where the solid holds a point strictly inside at no instant, every instant it touches
the point meets the contact condition. -/
theorem contactAt_of_nonneg (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {x : X}
    (hnn : ∀ s ∈ Icc (0 : ℝ) 1, 0 ≤ G x s) {t : ℝ} (h0 : G x t = 0) : ContactAt G x t := by
  sorry

omit [TopologicalSpace X] in
/-- Every point of the shell is on a candidate sheet. -/
theorem shell_subset_contactSet (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) :
    shell (onInterval G) ⊆ contactSet G := by
  sorry

omit [TopologicalSpace X] in
/-- **Every crease is a crossing of candidate sheets.** -/
theorem crease_subset_crossingSet (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {x : X}
    {τ : Icc (0 : ℝ) 1} (hτ : G x τ = 0) (h : Crease (onInterval G) τ x) :
    x ∈ crossingSet G := by
  sorry

/-- **The contact condition.** Where the solid touches a point of the sweep's boundary at an
instant within the motion, the solid's distance from the point is not changing. -/
theorem contact_interior (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : G x t = 0)
    {g' : ℝ} (hd : HasDerivAt (G x) g' t) : g' = 0 := by
  sorry

/-- At the motion's start the solid is not coming toward a point of the sweep's boundary
that it touches. -/
theorem contact_start (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) (h0 : G x 0 = 0) {g' : ℝ} (hd : HasDerivAt (G x) g' 0) :
    0 ≤ g' := by
  sorry

/-- At the motion's end the solid is not going away from a point of the sweep's boundary
that it touches. -/
theorem contact_end (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) (h0 : G x 1 = 0) {g' : ℝ} (hd : HasDerivAt (G x) g' 1) :
    g' ≤ 0 := by
  sorry

/-- **The candidates are complete.** Every point of the sweep's boundary is on a candidate
sheet. -/
theorem frontier_sweptI_subset_contactSet (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) : frontier (sweptI G) ⊆ contactSet G := by
  sorry

/-- **A contact on the boundary has not folded.** Where the solid touches a point of the
sweep's boundary at an instant within the motion, the second derivative in time of its
distance from the point is not negative. -/
theorem exposure_nonneg (hG : Continuous (Function.uncurry G)) {x : X}
    (hx : x ∈ frontier (sweptI G)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1) (h0 : G x t = 0) :
    0 ≤ deriv (deriv (G x)) t := by
  sorry

omit [TopologicalSpace X] in
/-- A point is outside the sweep exactly when the solid is strictly away from it at every
instant. -/
theorem notMem_sweptI_iff {x : X} : x ∉ sweptI G ↔ ∀ t ∈ Icc (0 : ℝ) 1, 0 < G x t := by
  sorry

/-- **A convex edge.** Where the solid is, near the point, the common part of two smooth
solids, and it touches a point of a sweep's boundary on their common edge, the two faces'
distances from the point are not both rising and not both falling. -/
theorem contact_convex_edge {h₁ h₂ : ℝ → ℝ} {t a b : ℝ} (h1 : HasDerivAt h₁ a t)
    (h2 : HasDerivAt h₂ b t) (z1 : h₁ t = 0) (z2 : h₂ t = 0)
    (hmin : ∀ᶠ s in 𝓝 t, 0 ≤ max (h₁ s) (h₂ s)) : min a b ≤ 0 ∧ 0 ≤ max a b := by
  sorry

/-- **A concave edge.** Where the solid is, near the point, the union of two smooth solids,
and it touches a point of a sweep's boundary on their common edge, both faces meet the
contact condition there. -/
theorem contact_concave_edge {h₁ h₂ : ℝ → ℝ} {t a b : ℝ} (h1 : HasDerivAt h₁ a t)
    (h2 : HasDerivAt h₂ b t) (z1 : h₁ t = 0) (z2 : h₂ t = 0)
    (hmin : ∀ᶠ s in 𝓝 t, 0 ≤ min (h₁ s) (h₂ s)) : a = 0 ∧ b = 0 := by
  sorry


end BRep
