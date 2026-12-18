import Mathlib

/-! The general trim: the statements of `BRep/General.lean`. -/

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

/-! The definitions of `BRep/Sheet.lean`. -/

section


open Set Topology Filter

section Sheet

variable {X : Type*} [TopologicalSpace X] {S M U Up Um : Set X}

/-- `U` is a window in which the candidate set `M` is a single two-sided sheet: what is left
of `U` off `M` is two connected sides, and every point of `M` in `U` is a limit of both. -/
structure TwoSided (M U Up Um : Set X) : Prop where
  isOpen : IsOpen U
  split : U \ M = Up ∪ Um
  pos : IsPreconnected Up
  neg : IsPreconnected Um
  closure_pos : M ∩ U ⊆ closure Up
  closure_neg : M ∩ U ⊆ closure Um

/-- The candidate set `M` is a single two-sided sheet at `x`. -/
def IsSheetAt (M : Set X) (x : X) : Prop :=
  ∃ U Up Um : Set X, x ∈ U ∧ TwoSided M U Up Um

end Sheet

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

end Sweep

section Boolean

variable {X : Type*} [TopologicalSpace X] {A B : Set X}

end Boolean

section Regular

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [CompleteSpace V]
  [NormedAddCommGroup E] [NormedSpace ℝ E] {M : Set E}

end Regular


end

/-! The definitions of `BRep/Count.lean`. -/

section


open Set

variable {E T : Type*}

open Classical in
/-- In how many of the spans of time `W i` the body holds the point. Where each span holds
one stretch at most of the instants that hold the point, and no stretch runs from one span
into the next, this is the number of those stretches. -/
noncomputable def count {ι : Type*} [Fintype ι] (g : E → T → ℝ) (W : ι → Set T) (x : E) : ℕ :=
  (Finset.univ.filter fun i => x ∈ sweptOn g (W i)).card


end

/-! The definitions of `BRep/Regular.lean`. -/

section


open Set Topology Filter

section Chart

variable {X : Type*} [TopologicalSpace X] {S M U Up Um : Set X}

end Chart

section Normed

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

end Normed

section Implicit

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [CompleteSpace E] {S M : Set E}

end Implicit

section Patch

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]

/-- **An arrangement of patches.** The candidates as a kernel has them: patches `σ j` over
compact sets of parameters `D j`, and a cut set `C` that holds each patch's border, every
point on two patches, every point one patch passes twice, and every point where a patch is
not regular (its derivative `A j u` is not one to one). -/
structure Arrangement {ι : Type*} (σ : ι → V → E) (D : ι → Set V) (A : ι → V → V →L[ℝ] E)
    (C : Set E) : Prop where
  compact : ∀ j, IsCompact (D j)
  continuousOn : ∀ j, ContinuousOn (σ j) (D j)
  border : ∀ j, σ j '' (D j \ interior (D j)) ⊆ C
  cross : ∀ j k, j ≠ k → σ j '' D j ∩ σ k '' D k ⊆ C
  twice : ∀ j, ∀ u ∈ D j, ∀ w ∈ D j, u ≠ w → σ j u = σ j w → σ j u ∈ C
  regular : ∀ j, ∀ u ∈ D j, σ j u ∉ C →
    HasStrictFDerivAt (σ j) (A j u) u ∧ Function.Injective (A j u)

variable {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C : Set E} {S : Set E}

end Patch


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

/-! The definitions of `BRep/Parametric.lean`. -/

section


open Set Topology Filter

variable {U E : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] [CompleteSpace U]
  [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- The points of `M` where the map has no invertible derivative. -/
def criticalSet (Φ : U → E) (M : Set U) : Set U :=
  {p | p ∈ M ∧ ¬ ∃ Φ' : U ≃L[ℝ] E, HasStrictFDerivAt Φ (Φ' : U →L[ℝ] E) p}


end

/-! The definitions of `BRep/Assemble.lean`. -/

section


open Set Topology Filter MeasureTheory

/-- A face: a surface and the open region of its parameters that the face covers. -/
structure Face (V E : Type*) where
  surface : V → E
  region : Set V

/-- The points of a face: its surface over the closed region. -/
def Face.points {V E : Type*} [TopologicalSpace V] (f : Face V E) : Set E :=
  f.surface '' closure f.region

/-- The points inside a face, off its border. -/
def Face.inner {V E : Type*} (f : Face V E) : Set E := f.surface '' f.region

/-- A direction points out of `S` at a point: a small step along it leaves `S`, and a small
step against it goes strictly inside. -/
def PointsOut {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] (S : Set E) (x ν : E) :
    Prop :=
  ∀ᶠ s in 𝓝[>] (0 : ℝ), x + s • ν ∉ S ∧ x - s • ν ∈ interior S

/-- **A boundary representation** of the solid `S`, with its edges in the set `C`. There are
finitely many faces, and their points make up the solid's boundary. Each face is a surface
over a connected open region with compact closure, continuous up to the border, one to one
and regular inside. Borders lie in `C` and the insides of faces off it; the insides of two
faces share no point. Through every point inside a face, every direction off the tangent
plane leads out of the solid one way and into it the other. -/
structure IsBRep {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
    [NormedSpace ℝ E] (faces : Set (Face V E)) (C S : Set E) : Prop where
  finite : faces.Finite
  frontier_eq : frontier S = ⋃ f ∈ faces, f.points
  isOpen : ∀ f ∈ faces, IsOpen f.region
  connected : ∀ f ∈ faces, IsConnected f.region
  compact : ∀ f ∈ faces, IsCompact (closure f.region)
  continuousOn : ∀ f ∈ faces, ContinuousOn f.surface (closure f.region)
  injOn : ∀ f ∈ faces, InjOn f.surface f.region
  regular : ∀ f ∈ faces, ∀ u ∈ f.region, ∃ A : V →L[ℝ] E,
    HasStrictFDerivAt f.surface A u ∧ Function.Injective A
  border : ∀ f ∈ faces, f.surface '' (closure f.region \ f.region) ⊆ C
  inner_off : ∀ f ∈ faces, Disjoint f.inner C
  apart : ∀ f ∈ faces, ∀ g ∈ faces, f ≠ g → Disjoint f.inner g.inner
  sided : ∀ f ∈ faces, ∀ u ∈ f.region, ∀ A : V →L[ℝ] E, HasStrictFDerivAt f.surface A u →
    ∀ ν : E, (∀ w, A w ≠ ν) → PointsOut S (f.surface u) ν ∨ PointsOut S (f.surface u) (-ν)

section Meaning

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {faces : Set (Face V E)} {C S : Set E}

end Meaning

section Step

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {S M : Set E}

end Step

section Assemble

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]
  {ι κ : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C S : Set E}

/-- The faces the trim has to decide: each patch over each of its regions. -/
def faceOf (σ : ι → V → E) (Q : ι → κ → Set V) (p : ι × κ) : Face V E := ⟨σ p.1, Q p.1 p.2⟩

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

/-- The candidate sheets of a sweep. A face `τ` over `K` is carried by the motion `M`: the
face at the start, the face at the end, the tracks of its border, and its envelope. -/
noncomputable def sweepSheets {U : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] (M : ℝ → E → E)
    (τ : U → E) (K : Set U) : Set E :=
  (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({0} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({1} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (frontier K ×ˢ Icc (0 : ℝ) 1) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) ''
      criticalSet (fun p : U × ℝ => M p.2 (τ p.1)) (K ×ˢ Icc (0 : ℝ) 1)

end Assemble


end

/-! The definitions of `BRep/Cuts.lean`. -/

section


open Set Topology Filter MeasureTheory

section Separate

variable {X Y : Type*} [NormedAddCommGroup X] [NormedSpace ℝ X] [NormedAddCommGroup Y]
  [NormedSpace ℝ Y]

end Separate

section Crossing

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E]

/-- Two patches cross at an angle where the first, at the parameter `u`, has a direction that
is not in the tangent plane of the second at the parameter `w`. -/
def AtAngle (σ₁ σ₂ : V → E) (u w : V) : Prop :=
  ∃ A₁ A₂ : V →L[ℝ] E, HasStrictFDerivAt σ₁ A₁ u ∧ HasStrictFDerivAt σ₂ A₂ w ∧
    Function.Injective A₂ ∧ ∃ n, ∀ d, A₂ d ≠ A₁ n

variable [FiniteDimensional ℝ V]

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

end Crossing

section Least

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {ι : Type*}

/-- **The cut set of a family of patches**: the borders, the points on two patches, the points
a patch passes twice, and the points where a patch's derivative is not one to one. -/
def cutsOf (σ : ι → V → E) (D : ι → Set V) : Set E :=
  {x | (∃ j, ∃ u ∈ D j, σ j u = x ∧
      (u ∉ interior (D j) ∨ ¬ Function.Injective (fderiv ℝ (σ j) u))) ∨
    ∃ j k, ∃ u ∈ D j, ∃ w ∈ D k, (j ≠ k ∨ u ≠ w) ∧ σ j u = x ∧ σ k w = x}

variable {σ : ι → V → E} {D : ι → Set V}

/-- The parameters at which patch `j` touches patch `k`, or itself at another parameter, and
does not cross it at an angle. -/
def tangentialOf (σ : ι → V → E) (D : ι → Set V) (j k : ι) : Set V :=
  {u | u ∈ D j ∧ ∃ w ∈ D k, (j ≠ k ∨ u ≠ w) ∧ σ j u = σ k w ∧ ¬ AtAngle (σ j) (σ k) u w}

variable [Countable ι] [FiniteDimensional ℝ V] [MeasurableSpace V] [BorelSpace V] (μ : Measure V)
  [μ.IsAddHaarMeasure]

end Least


end

/-! The definitions of `BRep/Merge.lean`. -/

section


open Set Topology Filter MeasureTheory

section Merge

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {ι : Type*}

/-- The parameters of patch `j` whose points are also on patch `k`. -/
def overlap (σ : ι → V → E) (D : ι → Set V) (j k : ι) : Set V := D j ∩ σ j ⁻¹' (σ k '' D k)

/-- **The merged regions**: of patch `j`, the closure of what no earlier patch covers. -/
def merged [LT ι] (σ : ι → V → E) (D : ι → Set V) (j : ι) : Set V :=
  closure (D j \ ⋃ k ∈ {k | k < j}, overlap σ D j k)

variable {σ : ι → V → E} {D : ι → Set V}

variable [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [MeasurableSpace V] [BorelSpace V] (μ : Measure V)
  [μ.IsAddHaarMeasure]

end Merge


end

/-! The definitions of `BRep/Envelope.lean`. -/

section


open Set Topology Filter

section Patch

variable {V W E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [FiniteDimensional ℝ V]
  [NormedAddCommGroup W] [NormedSpace ℝ W] [FiniteDimensional ℝ W]
  [NormedAddCommGroup E] [NormedSpace ℝ E] [FiniteDimensional ℝ E]

/-- The contact does not fold at `w`: no direction but zero lies both along the contact
`g = 0` and in the kernel of the derivative of `Φ`. -/
def Unbent (Φ : W → E) (g : W → ℝ) (w : W) : Prop :=
  ∀ k, fderiv ℝ Φ w k = 0 → fderiv ℝ g w k = 0 → k = 0

end Patch


end

/-! The statements of `BRep/General.lean`. -/


open Set Topology Filter MeasureTheory

section General

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {ι : Type*}

/-- What the cuts leave of patch `j`'s parameters. -/
def uncut (σ : ι → V → E) (D : ι → Set V) (j : ι) : Set V := D j \ σ j ⁻¹' cutsOf σ D

/-- The regions of patch `j`: the connected components of what the cuts leave. -/
noncomputable def regionsOf (σ : ι → V → E) (D : ι → Set V) (j : ι) : Set (Set V) :=
  (fun u => connectedComponentIn (uncut σ D j) u) '' uncut σ D j

/-- The face of patch `j` about the parameter `u`. -/
noncomputable def faceAt (σ : ι → V → E) (D : ι → Set V) (j : ι) (u : V) : Face V E :=
  ⟨σ j, connectedComponentIn (uncut σ D j) u⟩

/-- **The faces the trim keeps**: those with a point beside which, along some direction off
the tangent plane, exactly one of two probes is in the solid, however near the probes. -/
def keptFaces (σ : ι → V → E) (D : ι → Set V) (S : Set E) : Set (Face V E) :=
  {f | ∃ j, ∃ u ∈ uncut σ D j, f = faceAt σ D j u ∧ ∃ ν, (∀ w, fderiv ℝ (σ j) u w ≠ ν) ∧
    ∃ᶠ s in 𝓝[>] (0 : ℝ), (σ j u + s • ν ∈ S ↔ σ j u - s • ν ∉ S)}

variable [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [Finite ι] {σ : ι → V → E}
  {D : ι → Set V} {S : Set E}

/-- **A face is kept exactly when it reaches the boundary.** -/
theorem faceAt_mem_keptFaces_iff (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι} {u : V}
    (hu : u ∈ uncut σ D j) : faceAt σ D j u ∈ keptFaces σ D S ↔
      ∃ w ∈ connectedComponentIn (uncut σ D j) u, σ j w ∈ frontier S := by
  sorry

/-- **The keep test.** At any one parameter of the face, along any direction off the tangent
plane, with any step that meets no candidate on the way: the face is kept exactly when one of
the two probes is in the solid and the other is not. -/
theorem faceAt_mem_keptFaces_iff_step (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι} {u : V}
    (hu : u ∈ uncut σ D j) {ν : E} (hν : ∀ w, fderiv ℝ (σ j) u w ≠ ν) {r : ℝ} (hr : 0 < r)
    (hp : ∀ s ∈ Ioc (0 : ℝ) r, σ j u + s • ν ∉ ⋃ k, σ k '' D k)
    (hm : ∀ s ∈ Ioc (0 : ℝ) r, σ j u - s • ν ∉ ⋃ k, σ k '' D k) :
    faceAt σ D j u ∈ keptFaces σ D S ↔ (σ j u + r • ν ∈ S ↔ σ j u - r • ν ∉ S) := by
  sorry

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

/-- **The general trim.** Let the boundary of a solid lie on finitely many smooth patches over
compact regions, of whatever origin, crossing each other and themselves as they may. Cut them
along their least cut set, and keep each connected component by two probes. If the borders,
the singular points and the places where patches touch without crossing at an angle take no
area, and the components are finite in number, the kept faces are a boundary representation
of the solid. -/
theorem solid_isBRep (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (htan : ∀ j k, μ (tangentialOf σ D j k) = 0) (hfin : ∀ j, (regionsOf σ D j).Finite) :
    IsBRep (keptFaces σ D S) (cutsOf σ D) S := by
  sorry

/-- **The general trim, with patches that lie on one another.** As `solid_isBRep`, but the
patches may cover one another over areas, as the charts of one envelope or two coincident
faces do. Put them in order and merge them: the only conditions left are that the overlaps
have null borders, that no patch lies on itself over an area, and that borders and singular
points take no area. -/
theorem solid_isBRep_merged [LinearOrder ι] (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf σ D j j) = 0)
    (hover : ∀ j k, k < j → μ (frontier (overlap σ D j k)) = 0)
    (hfin : ∀ j, (regionsOf σ (merged σ D) j).Finite) :
    IsBRep (keptFaces σ (merged σ D) S) (cutsOf σ (merged σ D)) S := by
  sorry

/-- **The Booleans of two solids as boundary representations.** Let smooth patches hold the
boundaries of two solids, coincident faces included, and meet the conditions of
`solid_isBRep_merged`. Then for the union, the regularized difference and the regularized
intersection alike, the faces kept by two probes each are a boundary representation. The
patches, the cuts and the regions are the same for all three; only the probes' answers
differ. -/
theorem boolean_isBRep [LinearOrder ι] {A B : Set E} (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B))
    (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hcand : frontier A ∪ frontier B ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf σ D j j) = 0)
    (hover : ∀ j k, k < j → μ (frontier (overlap σ D j k)) = 0)
    (hfin : ∀ j, (regionsOf σ (merged σ D) j).Finite) :
    IsBRep (keptFaces σ (merged σ D) (A ∪ B)) (cutsOf σ (merged σ D)) (A ∪ B) ∧
      IsBRep (keptFaces σ (merged σ D) (closure (A \ B))) (cutsOf σ (merged σ D))
        (closure (A \ B)) ∧
      IsBRep (keptFaces σ (merged σ D) (closure (interior A ∩ interior B)))
        (cutsOf σ (merged σ D)) (closure (interior A ∩ interior B)) := by
  sorry

/-- The names of a sweep's patches: each face at the start and at the end, each edge's track,
and the patches of the envelope. -/
inductive SweepIndex (ιB ιL ιE : Type*)
  | start (i : ιB)
  | finish (i : ιB)
  | track (l : ιL)
  | envelope (e : ιE)

instance {ιB ιL ιE : Type*} [Finite ιB] [Finite ιL] [Finite ιE] :
    Finite (SweepIndex ιB ιL ιE) := by
  let f : ιB ⊕ ιB ⊕ ιL ⊕ ιE → SweepIndex ιB ιL ιE := fun a => match a with
    | .inl i => .start i
    | .inr (.inl i) => .finish i
    | .inr (.inr (.inl l)) => .track l
    | .inr (.inr (.inr e)) => .envelope e
  refine Finite.of_surjective f ?_
  rintro (i | i | l | e)
  · exact ⟨.inl i, rfl⟩
  · exact ⟨.inr (.inl i), rfl⟩
  · exact ⟨.inr (.inr (.inl l)), rfl⟩
  · exact ⟨.inr (.inr (.inr e)), rfl⟩

section Sweep

variable {ιB ιL ιE : Type*}

/-- **The patches of a sweep.** The motion `M` carries the faces `τ i`. Edge `l`, on the face
`fc l`, is given by `β l`, which gives a point of the face's border and an instant. The
patches `ε e` hold the envelope. -/
def sweepPatch (M : ℝ → E → E) (τ : ιB → V → E) (fc : ιL → ιB) (β : ιL → V → V × ℝ)
    (ε : ιE → V → E) : SweepIndex ιB ιL ιE → V → E
  | .start i => fun u => M 0 (τ i u)
  | .finish i => fun u => M 1 (τ i u)
  | .track l => fun v => M (β l v).2 (τ (fc l) (β l v).1)
  | .envelope e => ε e

/-- The patches' regions: the face's own, twice; the edge's parameters and instants; and the
region of each patch of the envelope. -/
def sweepRegion (K : ιB → Set V) (L : ιL → Set V) (G : ιE → Set V) :
    SweepIndex ιB ιL ιE → Set V
  | .start i => K i
  | .finish i => K i
  | .track l => L l
  | .envelope e => G e

omit [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [MeasurableSpace V] [BorelSpace V] in
/-- **These patches hold every candidate sheet**, when the edges hold each face's border and
the envelope's patches hold the places where a face's points move along the face. -/
theorem sweepSheets_subset {M : ℝ → E → E} {τ : ιB → V → E} {K : ιB → Set V} {fc : ιL → ιB}
    {β : ιL → V → V × ℝ} {L : ιL → Set V} {ε : ιE → V → E} {G : ιE → Set V}
    (hedges : ∀ i, frontier (K i) ×ˢ Icc (0 : ℝ) 1 ⊆ ⋃ l ∈ {l | fc l = i}, β l '' L l)
    (henv : ∀ i, (fun p : V × ℝ => M p.2 (τ i p.1)) ''
      criticalSet (fun p : V × ℝ => M p.2 (τ i p.1)) (K i ×ˢ Icc (0 : ℝ) 1) ⊆ ⋃ e, ε e '' G e)
    (i : ιB) : sweepSheets M (τ i) (K i) ⊆
      ⋃ j, sweepPatch M τ fc β ε j '' sweepRegion K L G j := by
  sorry

omit [FiniteDimensional ℝ E] [MeasurableSpace V] [BorelSpace V] in
/-- **The patches of a regular envelope.** Let `Φ` carry a face's points over the compact region
`K`, and let `g` vanish where `Φ` has no invertible derivative, with a gradient that is not
zero where `g` vanishes. Then finitely many smooth patches `Φ ∘ γ k` over closed balls hold the
face's envelope; they run through zeros of `g`, and are regular where the contact does not
fold. They serve as the patches `ε` of `sweepPatch`. -/
theorem exists_envelope_charts {Φ : V × ℝ → E} {K : Set V} (hK : IsCompact K)
    (hΦ : ∀ p ∈ K ×ˢ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 Φ p) {g : V × ℝ → ℝ}
    (hg : ∀ p ∈ K ×ˢ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 g p)
    (hgc : criticalSet Φ (K ×ˢ Icc (0 : ℝ) 1) ⊆ {p | g p = 0})
    (hg' : ∀ p ∈ K ×ˢ Icc (0 : ℝ) 1, g p = 0 → fderiv ℝ g p ≠ 0) :
    ∃ (n : ℕ) (γ : Fin n → V → V × ℝ) (r : Fin n → ℝ), (∀ k, 0 < r k) ∧
      Φ '' criticalSet Φ (K ×ˢ Icc (0 : ℝ) 1) ⊆
        ⋃ k, (Φ ∘ γ k) '' Metric.closedBall (0 : V) (r k) ∧
      ∀ k, ∀ u ∈ Metric.closedBall (0 : V) (r k),
        g (γ k u) = 0 ∧ ContDiffAt ℝ 1 (Φ ∘ γ k) u ∧ (Unbent Φ g (γ k u) →
          HasStrictFDerivAt (Φ ∘ γ k) (fderiv ℝ (Φ ∘ γ k) u) u ∧
            Function.Injective (fderiv ℝ (Φ ∘ γ k) u)) := by
  sorry

/-- **The trim of a general sweep.** A solid `B`, closed and the closure of its interior, is
bounded by finitely many smooth faces `τ i` over compact regions `K i`, whose borders the edges
`β l` hold; a smooth motion `M`, with way back `ψ`, carries it through the instants `[0, 1]`.
The patches `ε e` hold the envelope: for a face with a regular envelope they are those of
`exists_envelope_charts`, and for a face that slides along itself they are the surface it
slides in. The patches of the sweep are then `sweepPatch`, over the regions `sweepRegion`.
Merge them where they lie on one another, cut them along their least cut set, and keep each
region by two probes. Where borders and singular points take no area, no patch lies on itself
over an area, the overlaps have null borders and the regions are finite in number, the kept
faces are a boundary representation of the sweep. A probe is in the sweep when the solid holds
it at some instant. -/
theorem sweep_isBRep_general [Finite ιB] [Finite ιL] [Finite ιE]
    [LinearOrder (SweepIndex ιB ιL ιE)] {B : Set E} {ψ M : ℝ → E → E} {τ : ιB → V → E}
    {K : ιB → Set V} {fc : ιL → ιB} {β : ιL → V → V × ℝ} {L : ιL → Set V} {ε : ιE → V → E}
    {G : ιE → Set V} (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t))
    (hMψ : ∀ t x, M t (ψ t x) = x) (hψM : ∀ t y, ψ t (M t y) = y)
    (hfaces : frontier B ⊆ ⋃ i, τ i '' K i) (hsub : ∀ i, τ i '' K i ⊆ B)
    (hK : ∀ i, IsCompact (K i))
    (hΦ : ∀ i, ∀ p ∈ K i ×ˢ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 (fun p : V × ℝ => M p.2 (τ i p.1)) p)
    (hL : ∀ l, IsCompact (L l))
    (hβ : ∀ l, ∀ v ∈ L l, ContDiffAt ℝ 1 (β l) v ∧ β l v ∈ K (fc l) ×ˢ Icc (0 : ℝ) 1)
    (hedges : ∀ i, frontier (K i) ×ˢ Icc (0 : ℝ) 1 ⊆ ⋃ l ∈ {l | fc l = i}, β l '' L l)
    (hG : ∀ e, IsCompact (G e)) (hε : ∀ e, ∀ v ∈ G e, ContDiffAt ℝ 1 (ε e) v)
    (henv : ∀ i, (fun p : V × ℝ => M p.2 (τ i p.1)) ''
      criticalSet (fun p : V × ℝ => M p.2 (τ i p.1)) (K i ×ˢ Icc (0 : ℝ) 1) ⊆ ⋃ e, ε e '' G e)
    (hborder : ∀ j, μ (sweepRegion K L G j \ interior (sweepRegion K L G j)) = 0)
    (hsing : ∀ j, μ {u | u ∈ sweepRegion K L G j ∧
      ¬ Function.Injective (fderiv ℝ (sweepPatch M τ fc β ε j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf (sweepPatch M τ fc β ε) (sweepRegion K L G) j j) = 0)
    (hover : ∀ j k, k < j →
      μ (frontier (overlap (sweepPatch M τ fc β ε) (sweepRegion K L G) j k)) = 0)
    (hfin : ∀ j, (regionsOf (sweepPatch M τ fc β ε)
      (merged (sweepPatch M τ fc β ε) (sweepRegion K L G)) j).Finite) :
    IsBRep (keptFaces (sweepPatch M τ fc β ε)
        (merged (sweepPatch M τ fc β ε) (sweepRegion K L G)) (sweep B ψ))
      (cutsOf (sweepPatch M τ fc β ε) (merged (sweepPatch M τ fc β ε) (sweepRegion K L G)))
      (sweep B ψ) := by
  sorry

end Sweep

end General


end BRep
