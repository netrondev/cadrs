import Mathlib

/-! Revolution: the statements of `BRep/Revolve.lean`. -/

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

/-! The statements of `BRep/Revolve.lean`. -/


open Set Topology Filter

/-- A turn by the angle `θ` about the axis. -/
noncomputable def turn (θ : ℝ) (q : ℂ × ℝ) : ℂ × ℝ :=
  (Complex.exp ((θ : ℂ) * Complex.I) * q.1, q.2)

/-- The revolution of `B` about the axis through the angle `α`: the sweep of `B` by the
turn that grows from nothing to `α`. -/
noncomputable def revolve (B : Set (ℂ × ℝ)) (α : ℝ) : Set (ℂ × ℝ) :=
  sweep B fun t q => turn (-(t * α)) q

theorem continuous_revolve_motion (α : ℝ) :
    Continuous fun p : (ℂ × ℝ) × ℝ => turn (-(p.2 * α)) p.1 := by
  sorry

/-- A revolution is every turn of the solid by an angle up to `α`. -/
theorem mem_revolve_iff {B : Set (ℂ × ℝ)} {α : ℝ} (hα : 0 ≤ α) {q : ℂ × ℝ} :
    q ∈ revolve B α ↔ ∃ θ ∈ Icc (0 : ℝ) α, turn (-θ) q ∈ B := by
  sorry

/-- A revolution of a closed solid is closed. -/
theorem isClosed_revolve {B : Set (ℂ × ℝ)} (hB : IsClosed B) (α : ℝ) :
    IsClosed (revolve B α) := by
  sorry

/-- Every point of a revolution's boundary is a point of the boundary of a turn of the
solid. -/
theorem frontier_revolve_subset {B : Set (ℂ × ℝ)} (hB : IsClosed B) (α : ℝ) :
    frontier (revolve B α) ⊆ revolve (frontier B) α := by
  sorry

/-- A profile in the half plane of (distance from the axis, height), set in space on the
half plane through the axis where the first coordinate is real and not negative. -/
def meridian (D : Set (ℝ × ℝ)) : Set (ℂ × ℝ) :=
  {q | q.1.im = 0 ∧ 0 ≤ q.1.re ∧ (q.1.re, q.2) ∈ D}

/-- Turning a point back by its own angle, less any number of full turns, lays it on the
real half line at its distance from the axis. -/
theorem exp_neg_arg_mul (w : ℂ) (k : ℤ) :
    Complex.exp (((-(Complex.arg w + k * (2 * Real.pi)) : ℝ) : ℂ) * Complex.I) * w =
      (‖w‖ : ℂ) := by
  sorry

/-- **A solid of revolution.** A full turn of a flat profile is the points whose distance
from the axis and height lie in the profile. -/
theorem revolve_meridian_full (D : Set (ℝ × ℝ)) :
    revolve (meridian D) (2 * Real.pi) = {q | (‖q.1‖, q.2) ∈ D} := by
  sorry

theorem hasDerivAt_revolve_motion (x : ℂ × ℝ) (α t : ℝ) :
    HasDerivAt (fun s : ℝ => turn (-(s * α)) x)
      ((-α) • ((Complex.I * (turn (-(t * α)) x).1, (0 : ℝ)) : ℂ × ℝ)) t := by
  sorry

/-- **A revolution's walls.** Where a turn of the solid part way through touches the
revolution's boundary, the face's normal is square to the way the point goes round the
axis: the walls are drawn by the curve on the solid where that is so. -/
theorem revolve_side {φ : ℂ × ℝ → ℝ} (hφ : Continuous φ) {α : ℝ} (hα : α ≠ 0) {x : ℂ × ℝ}
    (hx : x ∈ frontier (revolve {y | φ y ≤ 0} α)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1)
    (h0 : φ (turn (-(t * α)) x) = 0) {φ' : ℂ × ℝ →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (turn (-(t * α)) x)) :
    φ' (Complex.I * (turn (-(t * α)) x).1, 0) = 0 := by
  sorry

/-- The half plane of (distance from the axis, height). -/
def halfPlane : Set (ℝ × ℝ) := {p | 0 ≤ p.1}

/-- A point's distance from the axis and its height. -/
noncomputable def polar (q : ℂ × ℝ) : ℝ × ℝ := (‖q.1‖, q.2)

theorem continuous_polar : Continuous polar := by
  sorry

/-- The closure of a solid of revolution is the revolution of its profile's closure. -/
theorem closure_preimage_polar {A : Set (ℝ × ℝ)} (hA : A ⊆ halfPlane) :
    closure (polar ⁻¹' A) = polar ⁻¹' closure A := by
  sorry

/-- **The boundary of a solid of revolution**, in terms of its profile: the points whose
distance from the axis and height lie on the profile's boundary within the half plane, that
is, in the closure of the profile and in the closure of the rest of the half plane. A stretch
of the axis that the profile covers is so no part of the boundary. -/
theorem frontier_preimage_polar {D : Set (ℝ × ℝ)} (hD : D ⊆ halfPlane) :
    frontier (polar ⁻¹' D) = polar ⁻¹' (closure D ∩ closure (halfPlane \ D)) := by
  sorry

/-- **The boundary of a full turn of a flat profile.** -/
theorem frontier_revolve_meridian_full {D : Set (ℝ × ℝ)} (hD : D ⊆ halfPlane) :
    frontier (revolve (meridian D) (2 * Real.pi)) =
      {q | (‖q.1‖, q.2) ∈ closure D ∩ closure (halfPlane \ D)} := by
  sorry

/-- A full turn of a closed profile is closed. -/
theorem isClosed_revolve_meridian_full {D : Set (ℝ × ℝ)} (hD : IsClosed D) :
    IsClosed (revolve (meridian D) (2 * Real.pi)) := by
  sorry

/-- The points of space whose angle about the axis is one of `[0, α]`, with the axis. -/
noncomputable def sector (α : ℝ) : Set (ℂ × ℝ) :=
  {q | ∃ θ ∈ Icc (0 : ℝ) α, q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}

/-- The half plane through the axis at the angle `θ`. -/
noncomputable def ray (θ : ℝ) : Set (ℂ × ℝ) :=
  {q | q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}

/-- A turn of a flat profile through `α` is the part of its full turn within the sector. -/
theorem revolve_meridian {D : Set (ℝ × ℝ)} {α : ℝ} (hα : 0 ≤ α) :
    revolve (meridian D) α = polar ⁻¹' D ∩ sector α := by
  sorry

/-- A point off the axis at an angle between `α` and a full turn is not in the sector. -/
theorem notMem_sector {α φ ρ z : ℝ} (hρ : 0 < ρ) (hφ : α < φ) (hφ2 : φ < 2 * Real.pi) :
    (((ρ : ℂ) * Complex.exp ((φ : ℂ) * Complex.I), z) : ℂ × ℝ) ∉ sector α := by
  sorry

/-- A point off the axis at an angle strictly within `(0, α)` is strictly inside the
sector. -/
theorem mem_interior_sector {α θ ρ z : ℝ} (hρ : 0 < ρ) (h0 : 0 < θ) (h1 : θ < α)
    (hα : α ≤ 2 * Real.pi) :
    (((ρ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I), z) : ℂ × ℝ) ∈ interior (sector α) := by
  sorry

/-- **The boundary of a partial turn.** Turn a closed flat profile through an angle `α`
between nothing and a full turn. The boundary is the points of the solid at the angle `0`
(the start cap), at the angle `α` (the end cap), or over the profile's own boundary within
the half plane (the walls). A stretch of the axis the profile covers is on both caps, and so
on the boundary, as it is not for a full turn. -/
theorem frontier_revolve_meridian {D : Set (ℝ × ℝ)} (hDc : IsClosed D)
    {α : ℝ} (hα : 0 < α) (hα2 : α < 2 * Real.pi) :
    frontier (revolve (meridian D) α) =
      (polar ⁻¹' D ∩ (ray 0 ∪ ray α)) ∪
        (polar ⁻¹' (D ∩ closure (halfPlane \ D)) ∩ sector α) := by
  sorry


end BRep
