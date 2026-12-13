import Mathlib

/-! A worked sweep in space of a turning box: the statements of `BRep/Turn.lean`. -/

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

/-! The definitions of `BRep/General.lean`. -/

section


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

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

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

end Sweep

end General


end

/-! The statements of `BRep/Turn.lean`. -/

namespace Turn

open Set Topology Filter MeasureTheory

/-- Space. -/
abbrev P := ℝ × ℝ × ℝ

/-- A turn by the angle `θ` about the third axis. -/
noncomputable def rot (θ : ℝ) : P →L[ℝ] P :=
  ((Real.cos θ • ContinuousLinearMap.fst ℝ ℝ (ℝ × ℝ)) -
      Real.sin θ • (ContinuousLinearMap.fst ℝ ℝ ℝ).comp (ContinuousLinearMap.snd ℝ ℝ (ℝ × ℝ))).prod
    (((Real.sin θ • ContinuousLinearMap.fst ℝ ℝ (ℝ × ℝ)) +
      Real.cos θ • (ContinuousLinearMap.fst ℝ ℝ ℝ).comp
        (ContinuousLinearMap.snd ℝ ℝ (ℝ × ℝ))).prod
      ((ContinuousLinearMap.snd ℝ ℝ ℝ).comp (ContinuousLinearMap.snd ℝ ℝ (ℝ × ℝ))))

theorem rot_apply (θ : ℝ) (p : P) : rot θ p =
    (Real.cos θ * p.1 - Real.sin θ * p.2.1, Real.sin θ * p.1 + Real.cos θ * p.2.1, p.2.2) := by
  sorry

theorem rot_rot (a b : ℝ) (p : P) : rot a (rot b p) = rot (a + b) p := by
  sorry

theorem rot_zero (p : P) : rot 0 p = p := by
  sorry

/-- The square of the distance from the axis. -/
def far (p : P) : ℝ := p.1 ^ 2 + p.2.1 ^ 2

theorem far_rot (θ : ℝ) (p : P) : far (rot θ p) = far p := by
  sorry

theorem height_rot (θ : ℝ) (p : P) : (rot θ p).2.2 = p.2.2 := by
  sorry

/-- The box. -/
def B : Set P := Icc (1 : ℝ) 2 ×ˢ (Icc (-1 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1)

/-- Where a point of space is in the box's frame at the instant `t`. -/
noncomputable def back (t : ℝ) (p : P) : P := rot (-(2 * Real.pi * t)) p

/-- Where a point of the box is in space at the instant `t`. -/
noncomputable def forth (t : ℝ) (p : P) : P := rot (2 * Real.pi * t) p

/-- The sweep. -/
noncomputable def S : Set P := sweep B back

theorem forth_back (t : ℝ) (p : P) : forth t (back t p) = p := by
  sorry

theorem back_forth (t : ℝ) (p : P) : back t (forth t p) = p := by
  sorry

theorem continuous_back : Continuous fun p : P × ℝ => back p.2 p.1 := by
  sorry

theorem continuous_forth : Continuous fun p : P × ℝ => forth p.2 p.1 := by
  sorry

/-- Every point has an angle about the axis. -/
theorem exists_angle (p : P) : ∃ a, 0 ≤ a ∧ a < 2 * Real.pi ∧
    p.1 = √(far p) * Real.cos a ∧ p.2.1 = √(far p) * Real.sin a := by
  sorry

/-- Two points at one distance from the axis and one height are a turn apart. -/
theorem exists_turn {p q : P} (hf : far p = far q) (hz : p.2.2 = q.2.2) :
    ∃ t ∈ Icc (0 : ℝ) 1, back t p = q := by
  sorry

/-- **The membership test.** The box reaches a point at some instant exactly when the point's
height is the box's and its distance from the axis is that of some point of the box. -/
theorem mem_S_iff (p : P) : p ∈ S ↔ p.2.2 ∈ Icc (0 : ℝ) 1 ∧ far p ∈ Icc (1 : ℝ) 5 := by
  sorry

theorem isClosed_B : IsClosed B := by
  sorry

theorem regular_B : B ⊆ closure (interior B) := by
  sorry

theorem isOpenMap_back (t : ℝ) : IsOpenMap (back t) := by
  sorry

theorem isClosed_S : IsClosed S := by
  sorry

theorem regular_S : S ⊆ closure (interior S) := by
  sorry

/-- A turn of space carries the sweep's boundary to itself. -/
theorem rot_mem_frontier (θ : ℝ) {p : P} (hp : p ∈ frontier S) : rot θ p ∈ frontier S := by
  sorry

/-- The box's six faces: two square to the first axis, two to the second, two level. -/
inductive Side
  | near | back' | left | right | bottom | top

/-- The faces' surfaces. -/
def τ : Side → ℝ × ℝ → P
  | .near, u => (1, u.1, u.2)
  | .back', u => (2, u.1, u.2)
  | .left, u => (u.1, -1, u.2)
  | .right, u => (u.1, 1, u.2)
  | .bottom, u => (u.1, u.2, 0)
  | .top, u => (u.1, u.2, 1)

/-- The faces' regions. -/
def K : Side → Set (ℝ × ℝ)
  | .near | .back' => Icc (-1 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1
  | .left | .right => Icc (1 : ℝ) 2 ×ˢ Icc (0 : ℝ) 1
  | .bottom | .top => Icc (1 : ℝ) 2 ×ˢ Icc (-1 : ℝ) 1

theorem τ_subset (i : Side) : τ i '' K i ⊆ B := by
  sorry

theorem frontier_rect {a b c d : ℝ} {u : ℝ × ℝ}
    (hu : u ∈ frontier (Icc a b ×ˢ Icc c d)) (hab : a < b) (hcd : c < d) :
    u.1 = a ∨ u.1 = b ∨ u.2 = c ∨ u.2 = d := by
  sorry

theorem frontier_B : frontier B ⊆ ⋃ i, τ i '' K i := by
  sorry

/-- The velocity of a turning point, in the box's frame. -/
noncomputable def spin (p : P) : P := (2 * Real.pi) • ((-p.2.1, p.1, 0) : P)

/-- The derivative of a face carried by the turn. -/
theorem hasStrictFDerivAt_carried {f : ℝ × ℝ → P} {T : ℝ × ℝ →L[ℝ] P} {u : ℝ × ℝ}
    (hf : HasStrictFDerivAt f T u) (t : ℝ) :
    HasStrictFDerivAt (fun p : (ℝ × ℝ) × ℝ => forth p.2 (f p.1))
      (((rot (2 * Real.pi * t)).comp T).coprod
        (ContinuousLinearMap.toSpanSingleton ℝ (rot (2 * Real.pi * t) (spin (f u))))) (u, t) := by
  sorry

/-- Where the velocity does not lie along the face, the face leaves no envelope. -/
theorem notMem_critical {f : ℝ × ℝ → P} {T : ℝ × ℝ →L[ℝ] P} {u : ℝ × ℝ}
    (hf : HasStrictFDerivAt f T u) (hT : Function.Injective T) (t : ℝ)
    (hv : ∀ w, T w ≠ spin (f u)) (N : Set ((ℝ × ℝ) × ℝ)) :
    (u, t) ∉ criticalSet (fun p : (ℝ × ℝ) × ℝ => forth p.2 (f p.1)) N := by
  sorry

/-- The candidates, as the points at a given distance and height: the cylinders of square
radius 1, 2, 4 and 5, and the rings at the box's two heights. -/
def M : Set P :=
  {p | (p.2.2 ∈ Icc (0 : ℝ) 1 ∧ (far p = 1 ∨ far p = 2 ∨ far p = 4 ∨ far p = 5)) ∨
    ((p.2.2 = 0 ∨ p.2.2 = 1) ∧ far p ∈ Icc (1 : ℝ) 5)}

theorem two_pi_ne : (2 * Real.pi) ≠ 0 := by
  sorry

/-- An upright face square to the first axis meets the turn along its middle line. -/
theorem middle_of_critical {c t : ℝ} {u : ℝ × ℝ} {N : Set ((ℝ × ℝ) × ℝ)}
    (h : (u, t) ∈ criticalSet (fun p : (ℝ × ℝ) × ℝ => forth p.2 (c, p.1.1, p.1.2)) N) :
    u.1 = 0 := by
  sorry

/-- An upright face square to the second axis has no envelope off the plane of the axis. -/
theorem axis_of_critical {c t : ℝ} {u : ℝ × ℝ} {N : Set ((ℝ × ℝ) × ℝ)}
    (h : (u, t) ∈ criticalSet (fun p : (ℝ × ℝ) × ℝ => forth p.2 (p.1.1, c, p.1.2)) N) :
    u.1 = 0 := by
  sorry

/-- **The candidates.** The turn closes on itself, so every boundary point can be turned to
one that the box meets half way through. There it is on the track of an edge or on the
envelope of a face, and both are in `M`. -/
theorem frontier_subset_M : frontier S ⊆ M := by
  sorry

/-- The patches: four upright cylinders, and three rings at each of two heights. -/
abbrev Patch := Fin 4 ⊕ (Fin 3 × Fin 2)

/-- The squares of the four radii. -/
def sq : Fin 4 → ℝ := ![1, 2, 4, 5]

/-- The four radii: the near face's envelope, the near edges' track, the far face's envelope,
the far edges' track. -/
noncomputable def rad (i : Fin 4) : ℝ := √(sq i)

theorem sq_ge (i : Fin 4) : 1 ≤ sq i := by
  sorry

theorem sq_le (i : Fin 4) : sq i ≤ 5 := by
  sorry

theorem rad_sq (i : Fin 4) : rad i ^ 2 = sq i := by
  sorry

theorem rad_ge (i : Fin 4) : 1 ≤ rad i := by
  sorry

theorem rad_le (i : Fin 4) : rad i ≤ 9 / 4 := by
  sorry

theorem sq_step (j : Fin 3) : sq j.castSucc < sq j.succ := by
  sorry

theorem rad_step (j : Fin 3) : rad j.castSucc < rad j.succ := by
  sorry

/-- The heights of the rings. -/
def height : Fin 2 → ℝ := ![0, 1]

/-- A patch's distance from the axis at its second parameter `w` is `slope * w + base`. -/
def slope : Patch → ℝ
  | .inl _ => 0
  | .inr _ => 1

noncomputable def base : Patch → ℝ
  | .inl i => rad i
  | .inr _ => 0

/-- A patch's height at its second parameter `w` is `rise * w + foot`. -/
def rise : Patch → ℝ
  | .inl _ => 1
  | .inr _ => 0

def foot : Patch → ℝ
  | .inl _ => 0
  | .inr p => height p.2

noncomputable def lo : Patch → ℝ
  | .inl _ => 0
  | .inr p => rad p.1.castSucc

noncomputable def hi : Patch → ℝ
  | .inl _ => 1
  | .inr p => rad p.1.succ

theorem lo_lt_hi (i : Patch) : lo i < hi i := by
  sorry

/-- The patches' surfaces, by the angle and the second parameter. -/
noncomputable def σ (i : Patch) (u : ℝ × ℝ) : P :=
  ((slope i * u.2 + base i) * Real.cos u.1, (slope i * u.2 + base i) * Real.sin u.1,
    rise i * u.2 + foot i)

/-- The patches' regions. -/
noncomputable def D (i : Patch) : Set (ℝ × ℝ) := Icc 0 (2 * Real.pi) ×ˢ Icc (lo i) (hi i)

/-- The regions less their borders. -/
noncomputable def Q (i : Patch) (_ : Unit) : Set (ℝ × ℝ) :=
  Ioo 0 (2 * Real.pi) ×ˢ Ioo (lo i) (hi i)

/-- The cuts: the half plane where the angle starts, and the circles where the cylinders meet
the levels of the box's two heights. -/
def C : Set P :=
  {p | (p.2.1 = 0 ∧ 0 ≤ p.1) ∨
    ((p.2.2 = 0 ∨ p.2.2 = 1) ∧ (far p = 1 ∨ far p = 2 ∨ far p = 4 ∨ far p = 5))}

theorem far_σ (i : Patch) (u : ℝ × ℝ) : far (σ i u) = (slope i * u.2 + base i) ^ 2 := by
  sorry

theorem dist_pos (i : Patch) {w : ℝ} (hw : lo i ≤ w) : 0 < slope i * w + base i := by
  sorry

theorem sq_mem (i : Fin 4) : sq i = 1 ∨ sq i = 2 ∨ sq i = 4 ∨ sq i = 5 := by
  sorry

theorem height_mem (h : Fin 2) : height h = 0 ∨ height h = 1 := by
  sorry

/-- The distance from the axis at either end of a ring, and between. -/
theorem ring_far {j : Fin 3} {r : ℝ} (h : r ∈ Icc (rad j.castSucc) (rad j.succ)) :
    sq j.castSucc ≤ r ^ 2 ∧ r ^ 2 ≤ sq j.succ := by
  sorry

theorem ring_far_strict {j : Fin 3} {r : ℝ} (h : r ∈ Ioo (rad j.castSucc) (rad j.succ)) :
    sq j.castSucc < r ^ 2 ∧ r ^ 2 < sq j.succ := by
  sorry

theorem between {j : Fin 3} {x : ℝ} (h1 : sq j.castSucc < x) (h2 : x < sq j.succ) :
    ¬ (x = 1 ∨ x = 2 ∨ x = 4 ∨ x = 5) := by
  sorry

theorem mem_C_of_far {p : P} (hz : p.2.2 = 0 ∨ p.2.2 = 1) {i : Fin 4} (h : far p = sq i) :
    p ∈ C := by
  sorry

/-- A patch's parameters that go off the cuts are exactly those off its border. -/
theorem mem_Q_of_notMem_C {i : Patch} {u : ℝ × ℝ} (hu : u ∈ D i) (hC : σ i u ∉ C) :
    u ∈ Q i () := by
  sorry

theorem notMem_C_of_mem_Q {i : Patch} {u : ℝ × ℝ} (hu : u ∈ Q i ()) : σ i u ∉ C := by
  sorry

theorem interior_D (i : Patch) : interior (D i) = Q i () := by
  sorry

/-- The derivative of a patch. -/
noncomputable def A (i : Patch) (u : ℝ × ℝ) : ℝ × ℝ →L[ℝ] P :=
  ((slope i * Real.cos u.1) • ContinuousLinearMap.snd ℝ ℝ ℝ -
      ((slope i * u.2 + base i) * Real.sin u.1) • ContinuousLinearMap.fst ℝ ℝ ℝ).prod
    (((slope i * Real.sin u.1) • ContinuousLinearMap.snd ℝ ℝ ℝ +
      ((slope i * u.2 + base i) * Real.cos u.1) • ContinuousLinearMap.fst ℝ ℝ ℝ).prod
      (rise i • ContinuousLinearMap.snd ℝ ℝ ℝ))

theorem A_apply (i : Patch) (u w : ℝ × ℝ) : A i u w =
    (slope i * Real.cos u.1 * w.2 - (slope i * u.2 + base i) * Real.sin u.1 * w.1,
      slope i * Real.sin u.1 * w.2 + (slope i * u.2 + base i) * Real.cos u.1 * w.1,
      rise i * w.2) := by
  sorry

theorem hasStrictFDerivAt_σ (i : Patch) (u : ℝ × ℝ) : HasStrictFDerivAt (σ i) (A i u) u := by
  sorry

theorem A_injective {i : Patch} {u : ℝ × ℝ} (hu : lo i ≤ u.2) : Function.Injective (A i u) := by
  sorry

/-- **The candidates are an arrangement.** -/
theorem arrangement : Arrangement σ D A C := by
  sorry

theorem D_subset_M (i : Patch) : σ i '' D i ⊆ M := by
  sorry

theorem M_subset : M ⊆ ⋃ i, σ i '' D i := by
  sorry

/-- A point of each region: half way round and half way across. -/
noncomputable def mid (p : Patch × Unit) : ℝ × ℝ := (Real.pi, (lo p.1 + hi p.1) / 2)

/-- The probes' direction: away from the axis for a cylinder, up for a ring. -/
def probe : Patch × Unit → P
  | (.inl _, _) => (-1, 0, 0)
  | (.inr _, _) => (0, 0, 1)

theorem mid_mem (p : Patch × Unit) : mid p ∈ Q p.1 p.2 := by
  sorry

theorem probe_off (p : Patch × Unit) (w : ℝ × ℝ) : A p.1 (mid p) w ≠ probe p := by
  sorry

theorem cyl_probe (i : Fin 4) (s : ℝ) :
    σ (.inl i) (mid (.inl i, ())) + s • probe (.inl i, ()) = (-(rad i + s), 0, 1 / 2) := by
  sorry

theorem ring_probe (p : Fin 3 × Fin 2) (s : ℝ) :
    σ (.inr p) (mid (.inr p, ())) + s • probe (.inr p, ()) =
      (-((rad p.1.castSucc + rad p.1.succ) / 2), 0, height p.2 + s) := by
  sorry

theorem step_far (i : Fin 4) {s : ℝ} (h1 : |s| ≤ 1 / 10) :
    (0 < s → sq i < (rad i + s) ^ 2 ∧ (rad i + s) ^ 2 < sq i + 1 / 2) ∧
      (s < 0 → sq i - 1 / 2 < (rad i + s) ^ 2 ∧ (rad i + s) ^ 2 < sq i) := by
  sorry

theorem near_sq (i : Fin 4) {x : ℝ}
    (h : (sq i - 1 / 2 < x ∧ x < sq i) ∨ (sq i < x ∧ x < sq i + 1 / 2)) :
    ¬ (x = 1 ∨ x = 2 ∨ x = 4 ∨ x = 5) := by
  sorry

theorem cyl_clear (i : Fin 4) {s : ℝ} (h0 : s ≠ 0) (h1 : |s| ≤ 1 / 10) :
    ((-(rad i + s), 0, 1 / 2) : P) ∉ M := by
  sorry

theorem mid_far (j : Fin 3) : sq j.castSucc < ((rad j.castSucc + rad j.succ) / 2) ^ 2 ∧
    ((rad j.castSucc + rad j.succ) / 2) ^ 2 < sq j.succ := by
  sorry

theorem ring_clear (p : Fin 3 × Fin 2) {s : ℝ} (h0 : s ≠ 0) (h1 : |s| ≤ 1 / 10) :
    ((-((rad p.1.castSucc + rad p.1.succ) / 2), 0, height p.2 + s) : P) ∉ M := by
  sorry

theorem clear (p : Patch × Unit) {s : ℝ} (h0 : s ≠ 0) (h1 : |s| ≤ 1 / 10) :
    σ p.1 (mid p) + s • probe p ∉ M := by
  sorry

/-- The faces kept: all but the near edges' track and the far face's envelope. -/
def Kept (p : Patch × Unit) : Prop := p.1 ≠ .inl 1 ∧ p.1 ≠ .inl 2

theorem verdict (i : Fin 4) {x y : ℝ} (a : sq i < x) (b : x < sq i + 1 / 2)
    (c : sq i - 1 / 2 < y) (d : y < sq i) :
    (x ∈ Icc (1 : ℝ) 5 ↔ y ∉ Icc (1 : ℝ) 5) ↔ ¬ i = 1 ∧ ¬ i = 2 := by
  sorry

/-- **The probes' verdict.** The box reaches exactly one of a patch's two probes, a tenth of
a unit to either side, exactly when the patch is neither of the two cylinders inside. -/
theorem kept_iff (p : Patch × Unit) :
    (σ p.1 (mid p) + (1 / 10 : ℝ) • probe p ∈ S ↔
      σ p.1 (mid p) - (1 / 10 : ℝ) • probe p ∉ S) ↔ Kept p := by
  sorry

/-- **The turned box's boundary representation.** The sweep is bounded by exactly eight
faces: the near face's envelope (radius 1), the far edges' track (radius √5), and three rings
on each of the two levels, where the two cylinders inside the sweep cut them. The candidates
came from the box's faces and the motion, and each face was decided by whether the box
reaches two probes. -/
theorem isBRep : IsBRep (faceOf σ Q '' {p | Kept p}) C S := by
  sorry

/-- **The general trim gives the same solid with nothing chosen by hand.** The least cut set
of the ten patches, the connected components of what it leaves, and the keep test by probes,
as `solid_isBRep` defines them, are a boundary representation of the turned box: every
condition of that theorem holds here. -/
theorem isBRep_general : IsBRep (keptFaces σ D S) (cutsOf σ D) S := by
  sorry

end Turn

end BRep
