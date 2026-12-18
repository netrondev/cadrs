import Mathlib

/-! Extrusion: the statements of `BRep/Extrude.lean`. -/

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

/-! The definitions of `BRep/Motion.lean`. -/

section


open Set Topology Filter

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

/-- The sweep of the solid `B` by a motion over the instants `[0, 1]`. `ψ t` takes a point
of space to where it sits in the solid's own frame at the instant `t`: the solid is at
`ψ t ⁻¹' B` then. Any maps will do, turning and sliding or not. -/
def sweep (B : Set E) (ψ : ℝ → E → E) : Set E := {x | ∃ t ∈ Icc (0 : ℝ) 1, ψ t x ∈ B}

end Sweep

section Lead

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {φ : E → ℝ} {ψ : ℝ → E → E}

end Lead


end

/-! The statements of `BRep/Extrude.lean`. -/


open Set Topology Filter MeasureTheory
open scoped Pointwise

section Extrude

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {B : Set E} {v : E}

/-- The extrusion of `B` along `v`: every translate of `B` by a part of `v`. -/
def extrude (B : Set E) (v : E) : Set E := sweep B fun t x => x - t • v

theorem mem_extrude {x : E} : x ∈ extrude B v ↔ ∃ t ∈ Icc (0 : ℝ) 1, x - t • v ∈ B := by
  sorry

/-- An extrusion is the solid's Minkowski sum with the segment it is drawn along. -/
theorem extrude_eq_add_segment (B : Set E) (v : E) : extrude B v = B + segment ℝ 0 v := by
  sorry

theorem continuous_extrude_motion (v : E) : Continuous fun p : E × ℝ => p.1 - p.2 • v := by
  sorry

/-- An extrusion of a closed solid is closed. -/
theorem isClosed_extrude (hB : IsClosed B) : IsClosed (extrude B v) := by
  sorry

/-- Every point of an extrusion's boundary is a point of the boundary of a translate of the
solid. -/
theorem frontier_extrude_subset (hB : IsClosed B) :
    frontier (extrude B v) ⊆ extrude (frontier B) v := by
  sorry

theorem hasDerivAt_extrude_motion (x v : E) (t : ℝ) :
    HasDerivAt (fun s : ℝ => x - s • v) (-v) t := by
  sorry

/-- **An extrusion's side walls.** Where a translate of the solid part way along touches the
extrusion's boundary, the face's normal is square to the direction: the side walls are
drawn by the solid's silhouette seen along the direction. -/
theorem extrude_side {φ : E → ℝ} (hφ : Continuous φ) {x : E}
    (hx : x ∈ frontier (extrude {y | φ y ≤ 0} v)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1)
    (h0 : φ (x - t • v) = 0) {φ' : E →L[ℝ] ℝ} (hd : HasFDerivAt φ φ' (x - t • v)) :
    φ' v = 0 := by
  sorry

/-- **An extrusion's start cap.** Where the solid at the start touches the extrusion's
boundary, its face does not look along the direction. -/
theorem extrude_start {φ : E → ℝ} (hφ : Continuous φ) {x : E}
    (hx : x ∈ frontier (extrude {y | φ y ≤ 0} v)) (h0 : φ x = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' x) : φ' v ≤ 0 := by
  sorry

/-- **An extrusion's end cap.** Where the solid at the end touches the extrusion's boundary,
its face does not look against the direction. -/
theorem extrude_end {φ : E → ℝ} (hφ : Continuous φ) {x : E}
    (hx : x ∈ frontier (extrude {y | φ y ≤ 0} v)) (h0 : φ (x - v) = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (x - v)) : 0 ≤ φ' v := by
  sorry

end Extrude

section Prism

variable {P : Type*} [NormedAddCommGroup P] [NormedSpace ℝ P] {D : Set P} {h : ℝ}

/-- The prism of height `h` over a region `D` is the extrusion of the region, laid flat, by
`h` along the height. -/
theorem prism_eq_extrude (D : Set P) {h : ℝ} (hh : 0 ≤ h) :
    D ×ˢ Icc (0 : ℝ) h = extrude (D ×ˢ ({0} : Set ℝ)) ((0 : P), h) := by
  sorry

omit [NormedSpace ℝ P] in
/-- **A prism's faces.** The boundary of the prism over a closed region is its two caps and
the wall over the region's boundary. -/
theorem frontier_prism (hD : IsClosed D) (hh : 0 < h) :
    frontier (D ×ˢ Icc (0 : ℝ) h) = D ×ˢ ({0, h} : Set ℝ) ∪ frontier D ×ˢ Icc (0 : ℝ) h := by
  sorry

omit [NormedSpace ℝ P] in
/-- **A prism between two heights.** The same for the region drawn from the height `a` to
the height `b`: an extrusion to both sides of its sketch plane. -/
theorem frontier_slab (hD : IsClosed D) {a b : ℝ} (hab : a ≤ b) :
    frontier (D ×ˢ Icc a b) = D ×ˢ ({a, b} : Set ℝ) ∪ frontier D ×ˢ Icc a b := by
  sorry

/-- The shear that carries the right prism of height one to the prism along `(a, h)`, a
direction off the base plane (`h ≠ 0`). -/
noncomputable def shear (a : P) (h : ℝ) (hh : h ≠ 0) : P × ℝ ≃ₜ P × ℝ where
  toFun q := (q.1 + q.2 • a, q.2 * h)
  invFun q := (q.1 - (q.2 / h) • a, q.2 / h)
  left_inv q := by
    refine Prod.ext ?_ ?_
    · simp [mul_div_cancel_right₀ _ hh]
    · simp [mul_div_cancel_right₀ _ hh]
  right_inv q := by
    refine Prod.ext ?_ ?_
    · simp
    · simp [div_mul_cancel₀ _ hh]
  continuous_toFun := by fun_prop
  continuous_invFun := by fun_prop

/-- The prism along a direction off the base plane is the extrusion of the base. -/
theorem shear_image_eq_extrude (D : Set P) (a : P) {h : ℝ} (hh : h ≠ 0) :
    shear a h hh '' (D ×ˢ Icc (0 : ℝ) 1) = extrude (D ×ˢ ({0} : Set ℝ)) (a, h) := by
  sorry

/-- **The boundary of a prism along any direction off the base plane** is its two caps and
its sides, each the image of the right prism's. -/
theorem frontier_oblique_prism (hD : IsClosed D) (a : P) {h : ℝ} (hh : h ≠ 0) :
    frontier (shear a h hh '' (D ×ˢ Icc (0 : ℝ) 1)) =
      shear a h hh '' (D ×ˢ ({0, 1} : Set ℝ)) ∪
        shear a h hh '' (frontier D ×ˢ Icc (0 : ℝ) 1) := by
  sorry

end Prism

section Volume

variable {P : Type*} [MeasureSpace P]

/-- **A prism's volume** is its base's area times its height. -/
theorem volume_prism (D : Set P) (h : ℝ) :
    volume (D ×ˢ Icc (0 : ℝ) h) = volume D * ENNReal.ofReal h := by
  sorry

end Volume


end BRep
