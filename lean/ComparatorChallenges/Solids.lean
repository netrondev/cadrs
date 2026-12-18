import Mathlib

/-! The boundary representations of a prism and a turn: the statements of `BRep/Solids.lean`. -/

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

/-! The definitions of `BRep/Arcs.lean`. -/

section


open Set Topology Filter MeasureTheory

section Edges

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] {faces : Set (Face V E)} {C S : Set E}

/-- The border of a face: its surface where the closed region goes beyond the open one. -/
def Face.border (f : Face V E) : Set E := f.surface '' (closure f.region \ f.region)

/-- The edges of a boundary representation: the borders of its faces. -/
def edgesOf (faces : Set (Face V E)) : Set E := ⋃ f ∈ faces, f.border

end Edges

section Arcs

variable {K V E : Type*} [NormedAddCommGroup K] [NormedSpace ℝ K] [FiniteDimensional ℝ K]
  [NormedAddCommGroup V] [NormedSpace ℝ V] [FiniteDimensional ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ E]

end Arcs


end

/-! The definitions of `BRep/Revolve.lean`. -/

section


open Set Topology Filter

/-- A turn by the angle `θ` about the axis. -/
noncomputable def turn (θ : ℝ) (q : ℂ × ℝ) : ℂ × ℝ :=
  (Complex.exp ((θ : ℂ) * Complex.I) * q.1, q.2)

/-- The revolution of `B` about the axis through the angle `α`: the sweep of `B` by the
turn that grows from nothing to `α`. -/
noncomputable def revolve (B : Set (ℂ × ℝ)) (α : ℝ) : Set (ℂ × ℝ) :=
  sweep B fun t q => turn (-(t * α)) q

/-- A profile in the half plane of (distance from the axis, height), set in space on the
half plane through the axis where the first coordinate is real and not negative. -/
def meridian (D : Set (ℝ × ℝ)) : Set (ℂ × ℝ) :=
  {q | q.1.im = 0 ∧ 0 ≤ q.1.re ∧ (q.1.re, q.2) ∈ D}

/-- The half plane of (distance from the axis, height). -/
def halfPlane : Set (ℝ × ℝ) := {p | 0 ≤ p.1}

/-- A point's distance from the axis and its height. -/
noncomputable def polar (q : ℂ × ℝ) : ℝ × ℝ := (‖q.1‖, q.2)

/-- The points of space whose angle about the axis is one of `[0, α]`, with the axis. -/
noncomputable def sector (α : ℝ) : Set (ℂ × ℝ) :=
  {q | ∃ θ ∈ Icc (0 : ℝ) α, q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}

/-- The half plane through the axis at the angle `θ`. -/
noncomputable def ray (θ : ℝ) : Set (ℂ × ℝ) :=
  {q | q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}


end

/-! The statements of `BRep/Solids.lean`. -/


open Set Topology Filter MeasureTheory

section Clean

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [MeasurableSpace V]
  [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure] {ι : Type*} [Finite ι] {σ : ι → V → E}
  {D : ι → Set V} {S : Set E}

/-- **Patches that meet only at their borders need no cutting.** Each patch is then one face or
none: a face where some point inside it is on the solid's boundary. -/
theorem isBRep_of_clean (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k)
    (hborder : ∀ j, μ (D j \ interior (D j)) = 0)
    (hconn : ∀ j, IsPreconnected (interior (D j)))
    (hinj : ∀ j, ∀ u ∈ interior (D j), Function.Injective (fderiv ℝ (σ j) u))
    (honly : ∀ j, ∀ u ∈ interior (D j), ∀ k, ∀ w ∈ D k, σ j u = σ k w → j = k ∧ u = w) :
    IsBRep ((fun j => (⟨σ j, interior (D j)⟩ : Face V E)) ''
        {j | ∃ u ∈ interior (D j), σ j u ∈ frontier S})
      (⋃ j, σ j '' (D j \ interior (D j))) S := by
  sorry

end Clean

/-- **A profile**: a compact region of the plane, the closure of its connected inside, whose
boundary is the arcs `c l` over `[0, 1]`. The arcs are smooth and regular, and a point
strictly inside one is on no other and is passed once. -/
structure IsProfile {ιL : Type*} (P : Set (ℝ × ℝ)) (c : ιL → ℝ → ℝ × ℝ) : Prop where
  compact : IsCompact P
  regular : P ⊆ closure (interior P)
  connected : IsConnected (interior P)
  smooth : ∀ l, ∀ s ∈ Icc (0 : ℝ) 1, ContDiffAt ℝ 1 (c l) s
  moves : ∀ l, ∀ s ∈ Ioo (0 : ℝ) 1, deriv (c l) s ≠ 0
  border : frontier P = ⋃ l, c l '' Icc (0 : ℝ) 1
  apart : ∀ l, ∀ s ∈ Ioo (0 : ℝ) 1, ∀ k, ∀ t ∈ Icc (0 : ℝ) 1, c l s = c k t → l = k ∧ s = t

section Profile

variable {ιL : Type*} [Finite ιL] {P : Set (ℝ × ℝ)} {c : ιL → ℝ → ℝ × ℝ}

/-- A profile's boundary has no area. -/
theorem IsProfile.volume_border (hP : IsProfile P c) : volume (P \ interior P) = 0 := by
  sorry

omit [Finite ιL] in
/-- A point inside a profile is on none of its arcs. -/
theorem IsProfile.notMem_arc (hP : IsProfile P c) {u : ℝ × ℝ} (hu : u ∈ interior P) {l : ιL}
    {s : ℝ} (hs : s ∈ Icc (0 : ℝ) 1) : u ≠ c l s := by
  sorry

theorem volume_rect_border (a b c d : ℝ) :
    volume ((Icc a b ×ˢ Icc c d) \ interior (Icc a b ×ˢ Icc c d)) = 0 := by
  sorry

theorem interior_rect (a b c d : ℝ) :
    interior (Icc a b ×ˢ Icc c d) = Ioo a b ×ˢ Ioo c d := by
  sorry

/-- The names of a prism's faces. -/
inductive PrismIndex (ιL : Type*)
  | bottom
  | top
  | wall (l : ιL)

instance : Finite (PrismIndex ιL) := by
  refine Finite.of_surjective (fun a : Option (Option ιL) => match a with
    | none => PrismIndex.bottom
    | some none => .top
    | some (some l) => .wall l) ?_
  rintro (_ | _ | l)
  · exact ⟨none, rfl⟩
  · exact ⟨some none, rfl⟩
  · exact ⟨some (some l), rfl⟩

/-- The surfaces of a prism: the caps by the plane's own coordinates, and a wall by the arc's
parameter and the height. -/
def prismPatch (c : ιL → ℝ → ℝ × ℝ) (h : ℝ) : PrismIndex ιL → ℝ × ℝ → (ℝ × ℝ) × ℝ
  | .bottom => fun u => (u, 0)
  | .top => fun u => (u, h)
  | .wall l => fun u => (c l u.1, u.2)

/-- Their regions. -/
def prismRegion (P : Set (ℝ × ℝ)) (h : ℝ) : PrismIndex ιL → Set (ℝ × ℝ)
  | .bottom => P
  | .top => P
  | .wall _ => Icc 0 1 ×ˢ Icc 0 h

/-- **The prism's boundary representation**: the two caps over the inside of the profile, and
one wall for each arc. -/
theorem prism_isBRep (hP : IsProfile P c) {h : ℝ} (hh : 0 < h) :
    IsBRep (range fun j => (⟨prismPatch c h j, interior (prismRegion P h j)⟩ :
        Face (ℝ × ℝ) ((ℝ × ℝ) × ℝ)))
      (⋃ j, prismPatch c h j '' (prismRegion P h j \ interior (prismRegion P h j)))
      (P ×ˢ Icc (0 : ℝ) h) := by
  sorry

end Profile


end BRep
