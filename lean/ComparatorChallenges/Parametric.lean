import Mathlib

/-! Faces and bodies swept as images: the statements of `BRep/Parametric.lean`. -/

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

/-! The definitions of `BRep/Extrude.lean`. -/

section


open Set Topology Filter MeasureTheory
open scoped Pointwise

section Extrude

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {B : Set E} {v : E}

/-- The extrusion of `B` along `v`: every translate of `B` by a part of `v`. -/
def extrude (B : Set E) (v : E) : Set E := sweep B fun t x => x - t • v

end Extrude

section Prism

variable {P : Type*} [NormedAddCommGroup P] [NormedSpace ℝ P] {D : Set P} {h : ℝ}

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

end Prism

section Volume

variable {P : Type*} [MeasureSpace P]

end Volume


end

/-! The statements of `BRep/Parametric.lean`. -/


open Set Topology Filter

variable {U E : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] [CompleteSpace U]
  [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- The points of `M` where the map has no invertible derivative. -/
def criticalSet (Φ : U → E) (M : Set U) : Set U :=
  {p | p ∈ M ∧ ¬ ∃ Φ' : U ≃L[ℝ] E, HasStrictFDerivAt Φ (Φ' : U →L[ℝ] E) p}

/-- **The boundary of an image.** A boundary point of the image of a compact set is the image
of a boundary point of the set, or of a point where the map's derivative is not
invertible. -/
theorem frontier_image_subset {Φ : U → E} {M : Set U} (hM : IsCompact M)
    (hΦ : ContinuousOn Φ M) :
    frontier (Φ '' M) ⊆ Φ '' frontier M ∪ Φ '' criticalSet Φ M := by
  sorry

/-- **The boundary of a swept face or body.** `Φ (u, t)` is where the point `u` of the body
is at the instant `t`. A boundary point of what the body sweeps over the instants `[0, 1]`
is a point of the body at the start, of the body at the end, of the sweep of the body's own
boundary, or of the envelope, where the map's derivative is not invertible. -/
theorem frontier_parametric_sweep {Φ : U × ℝ → E} {K : Set U} (hK : IsCompact K)
    (hΦ : ContinuousOn Φ (K ×ˢ Icc (0 : ℝ) 1)) :
    frontier (Φ '' (K ×ˢ Icc (0 : ℝ) 1)) ⊆
      Φ '' (K ×ˢ ({0} : Set ℝ)) ∪ Φ '' (K ×ˢ ({1} : Set ℝ)) ∪
        Φ '' (frontier K ×ˢ Icc (0 : ℝ) 1) ∪ Φ '' criticalSet Φ (K ×ˢ Icc (0 : ℝ) 1) := by
  sorry

/-- **The candidate sheets of a swept B-rep.** The solid's boundary is covered by faces
`σ i '' D i`; the motion carries the solid's point `y` to `M t y` at the instant `t`, and
`ψ t` is the way back. A boundary point of the sweep is, for some face: a point of the face
at the start, a point of the face at the end, a point swept by the face's own boundary (its
edges), or a point of the face's envelope, where the map `(u, t) ↦ M t (σ i u)` has no
invertible derivative. -/
theorem frontier_sweep_faces {ι : Type*} {B : Set E} {ψ M : ℝ → E → E} {σ : ι → U → E}
    {D : ι → Set U} (hB : IsClosed B) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1)
    (hMψ : ∀ t x, M t (ψ t x) = x) (hψM : ∀ t y, ψ t (M t y) = y)
    (hfaces : frontier B ⊆ ⋃ i, σ i '' D i) (hsub : ∀ i, σ i '' D i ⊆ B)
    (hD : ∀ i, IsCompact (D i))
    (hΦ : ∀ i, ContinuousOn (fun p : U × ℝ => M p.2 (σ i p.1)) (D i ×ˢ Icc (0 : ℝ) 1)) :
    frontier (sweep B ψ) ⊆ ⋃ i,
      ((fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ ({0} : Set ℝ)) ∪
        (fun p : U × ℝ => M p.2 (σ i p.1)) '' (D i ×ˢ ({1} : Set ℝ)) ∪
        (fun p : U × ℝ => M p.2 (σ i p.1)) '' (frontier (D i) ×ˢ Icc (0 : ℝ) 1) ∪
        (fun p : U × ℝ => M p.2 (σ i p.1)) ''
          criticalSet (fun p : U × ℝ => M p.2 (σ i p.1)) (D i ×ˢ Icc (0 : ℝ) 1)) := by
  sorry

/-- **A contact inside the motion is on an edge or on the envelope.** Let a point `x` of the
sweep's boundary be met, at an instant `t` strictly within the motion, by the point `u` of
the face `i`. Then `u` is on the face's border, or `(u, t)` is on the face's envelope. Where
every boundary point is met at such an instant, as for a motion that closes on itself, the
solid's places at the start and the end are no candidates. -/
theorem border_or_critical_of_mem_frontier {ι : Type*} {B : Set E} {ψ M : ℝ → E → E}
    {σ : ι → U → E} {D : ι → Set U} (hψM : ∀ t y, ψ t (M t y) = y)
    (hsub : ∀ i, σ i '' D i ⊆ B) {i : ι} {u : U} {t : ℝ} (hu : u ∈ D i)
    (ht : t ∈ Ioo (0 : ℝ) 1) (hx : M t (σ i u) ∈ frontier (sweep B ψ)) :
    u ∈ frontier (D i) ∨
      (u, t) ∈ criticalSet (fun p : U × ℝ => M p.2 (σ i p.1)) (D i ×ˢ Icc (0 : ℝ) 1) := by
  sorry

omit [CompleteSpace U] in
/-- A map with an injective derivative between spaces of one dimension is not critical. -/
theorem notMem_criticalSet_of_injective [FiniteDimensional ℝ U] [FiniteDimensional ℝ E]
    {Φ : U → E} {M : Set U} {p : U} {L : U →L[ℝ] E} (hL : HasStrictFDerivAt Φ L p)
    (hinj : Function.Injective L) (hdim : Module.finrank ℝ U = Module.finrank ℝ E) :
    p ∉ criticalSet Φ M := by
  sorry

omit [CompleteSpace U] in
/-- **Off the envelope.** At a point of a face and an instant, let `A` be the derivative of
the moved face in its own parameters and `v` the point's velocity. If the face is regular
there (`A` is injective) and the velocity does not lie along the face (`v` is not a value of
`A`), the point is not on the face's envelope. So the envelope is where the velocity lies
along the face: the lead is zero. -/
theorem notMem_criticalSet_of_transversal [FiniteDimensional ℝ U] [FiniteDimensional ℝ E]
    {Φ : U × ℝ → E} {M : Set (U × ℝ)} {p : U × ℝ} {A : U →L[ℝ] E} {v : E}
    (hΦ : HasStrictFDerivAt Φ (A.coprod (ContinuousLinearMap.toSpanSingleton ℝ v)) p)
    (hA : Function.Injective A) (hv : ∀ u, A u ≠ v)
    (hdim : Module.finrank ℝ U + 1 = Module.finrank ℝ E) : p ∉ criticalSet Φ M := by
  sorry


end BRep
