import Mathlib

/-! The sweep of a solid by a motion: the statements of `BRep/Motion.lean`. -/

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

/-! The statements of `BRep/Motion.lean`. -/


open Set Topology Filter

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

/-- The sweep of the solid `B` by a motion over the instants `[0, 1]`. `ψ t` takes a point
of space to where it sits in the solid's own frame at the instant `t`: the solid is at
`ψ t ⁻¹' B` then. Any maps will do, turning and sliding or not. -/
def sweep (B : Set E) (ψ : ℝ → E → E) : Set E := {x | ∃ t ∈ Icc (0 : ℝ) 1, ψ t x ∈ B}

omit [TopologicalSpace E] in
theorem sweep_eq_iUnion (B : Set E) (ψ : ℝ → E → E) :
    sweep B ψ = ⋃ t ∈ Icc (0 : ℝ) 1, ψ t ⁻¹' B := by
  sorry

omit [TopologicalSpace E] in
/-- The sweep of a solid given by a function is the sweep of that function along the
motion. -/
theorem sweep_sublevel (φ : E → ℝ) (ψ : ℝ → E → E) :
    sweep {y | φ y ≤ 0} ψ = sweptI fun x t => φ (ψ t x) := by
  sorry

/-- The sweep of a closed solid by a continuous motion is closed. -/
theorem isClosed_sweep (hB : IsClosed B) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) :
    IsClosed (sweep B ψ) := by
  sorry

/-- **The sweep's boundary is swept by the solid's boundary.** Every point of it is a point
of the solid's boundary at some instant. -/
theorem frontier_sweep_subset (hB : IsClosed B) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) :
    frontier (sweep B ψ) ⊆ sweep (frontier B) ψ := by
  sorry

/-- **The sweep of a solid is a solid.** A closed set that is the closure of its interior,
swept by a motion of the whole space (each instant's map is open), is again the closure of
its interior: the sweep has no stray sheets or threads. -/
theorem closure_interior_sweep (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t)) :
    closure (interior (sweep B ψ)) = sweep B ψ := by
  sorry

end Sweep

section Lead

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {φ : E → ℝ} {ψ : ℝ → E → E}

/-- **The lead is zero.** The solid is `{y | φ y ≤ 0}`. Where it touches a point `x` of the
sweep's boundary at an instant within the motion, the slope of `φ` there (the face's normal)
is square to the velocity `v` of `x` through the solid's frame. -/
theorem lead_eq_zero (hφ : Continuous φ) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) {x : E}
    (hx : x ∈ frontier (sweep {y | φ y ≤ 0} ψ)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1)
    (h0 : φ (ψ t x) = 0) {φ' : E →L[ℝ] ℝ} (hd : HasFDerivAt φ φ' (ψ t x)) {v : E}
    (hv : HasDerivAt (fun s => ψ s x) v t) : φ' v = 0 := by
  sorry

/-- At the motion's start the point is not moving into the solid. -/
theorem lead_start (hφ : Continuous φ) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) {x : E}
    (hx : x ∈ frontier (sweep {y | φ y ≤ 0} ψ)) (h0 : φ (ψ 0 x) = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (ψ 0 x)) {v : E} (hv : HasDerivAt (fun s => ψ s x) v 0) :
    0 ≤ φ' v := by
  sorry

/-- At the motion's end the point is not moving out of the solid. -/
theorem lead_end (hφ : Continuous φ) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) {x : E}
    (hx : x ∈ frontier (sweep {y | φ y ≤ 0} ψ)) (h0 : φ (ψ 1 x) = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (ψ 1 x)) {v : E} (hv : HasDerivAt (fun s => ψ s x) v 1) :
    φ' v ≤ 0 := by
  sorry

end Lead


end BRep
