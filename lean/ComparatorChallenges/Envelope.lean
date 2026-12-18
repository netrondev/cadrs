import Mathlib

/-! The envelope as patches: the statements of `BRep/Envelope.lean`. -/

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

/-! The statements of `BRep/Envelope.lean`. -/


open Set Topology Filter

section Patch

variable {V W E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [FiniteDimensional ℝ V]
  [NormedAddCommGroup W] [NormedSpace ℝ W] [FiniteDimensional ℝ W]
  [NormedAddCommGroup E] [NormedSpace ℝ E] [FiniteDimensional ℝ E]

omit [FiniteDimensional ℝ E] in
/-- A regular map stays regular near a point: one to one derivatives are an open condition. -/
theorem eventually_regular {f : V → E} {u : V} (hf : ContDiffAt ℝ 1 f u)
    (hinj : Function.Injective (fderiv ℝ f u)) :
    ∀ᶠ w in 𝓝 u, HasStrictFDerivAt f (fderiv ℝ f w) w ∧ Function.Injective (fderiv ℝ f w) := by
  sorry

/-- **The zero set of regular equations is a patch.** Let `g`, with values in a space `Y`, be
smooth near `p`, zero at `p`, with a derivative there that is onto. Then there is a map `γ`
of as many parameters fewer as `Y` has dimensions, smooth at `0` with `γ 0 = p`, that runs
through zeros of `g` and near `p` through all of them; its derivative at `0` is one to one,
with values where the derivative of `g` vanishes. -/
theorem exists_patch_of_zeros {Y : Type*} [NormedAddCommGroup Y] [NormedSpace ℝ Y]
    [FiniteDimensional ℝ Y] {g : W → Y} {p : W} (hg : ContDiffAt ℝ 1 g p) (hgp : g p = 0)
    (hg' : Function.Surjective (fderiv ℝ g p))
    (hdim : Module.finrank ℝ V + Module.finrank ℝ Y = Module.finrank ℝ W) :
    ∃ γ : V → W, γ 0 = p ∧ ContDiffAt ℝ 1 γ 0 ∧ Function.Injective (fderiv ℝ γ 0) ∧
      (∀ v, fderiv ℝ g p (fderiv ℝ γ 0 v) = 0) ∧ (∀ᶠ v in 𝓝 0, g (γ v) = 0) ∧
      ∀ N ∈ 𝓝 (0 : V), ∀ᶠ w in 𝓝 p, g w = 0 → w ∈ γ '' N := by
  sorry

/-- **The zero set of a regular equation is a patch**: one equation, with a gradient that is
not zero. -/
theorem exists_patch_of_zero {g : W → ℝ} {p : W} (hg : ContDiffAt ℝ 1 g p) (hgp : g p = 0)
    (hg' : fderiv ℝ g p ≠ 0) (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ W) :
    ∃ γ : V → W, γ 0 = p ∧ ContDiffAt ℝ 1 γ 0 ∧ Function.Injective (fderiv ℝ γ 0) ∧
      (∀ v, fderiv ℝ g p (fderiv ℝ γ 0 v) = 0) ∧ (∀ᶠ v in 𝓝 0, g (γ v) = 0) ∧
      ∀ N ∈ 𝓝 (0 : V), ∀ᶠ w in 𝓝 p, g w = 0 → w ∈ γ '' N := by
  sorry

/-- **Finitely many patches hold the zeros of regular equations.** On a compact set of zeros at
each of which the derivative of `g` is onto, finitely many smooth regular patches over closed
balls, all of them zeros of `g`, hold the whole set. -/
theorem exists_finite_patches_of_zeros {Y : Type*} [NormedAddCommGroup Y] [NormedSpace ℝ Y]
    [FiniteDimensional ℝ Y] {g : W → Y} {Z : Set W} (hZ : IsCompact Z)
    (hg : ∀ p ∈ Z, ContDiffAt ℝ 1 g p) (hg0 : ∀ p ∈ Z, g p = 0)
    (hg' : ∀ p ∈ Z, Function.Surjective (fderiv ℝ g p))
    (hdim : Module.finrank ℝ V + Module.finrank ℝ Y = Module.finrank ℝ W) {O : W → Prop}
    (hO : ∀ p ∈ Z, ∀ᶠ w in 𝓝 p, O w) :
    ∃ (n : ℕ) (γ : Fin n → V → W) (r : Fin n → ℝ), (∀ i, 0 < r i) ∧
      Z ⊆ ⋃ i, γ i '' Metric.closedBall (0 : V) (r i) ∧
      ∀ i, ∀ v ∈ Metric.closedBall (0 : V) (r i), (∀ᶠ w in 𝓝 v, g (γ i w) = 0) ∧ O (γ i v) ∧
        ContDiffAt ℝ 1 (γ i) v ∧ Function.Injective (fderiv ℝ (γ i) v) := by
  sorry

/-- The contact does not fold at `w`: no direction but zero lies both along the contact
`g = 0` and in the kernel of the derivative of `Φ`. -/
def Unbent (Φ : W → E) (g : W → ℝ) (w : W) : Prop :=
  ∀ k, fderiv ℝ Φ w k = 0 → fderiv ℝ g w k = 0 → k = 0

omit [FiniteDimensional ℝ E] in
/-- **A patch of the envelope.** `Φ` carries (a face's parameters, an instant) to space, and
`g` is zero on the contact. Near a contact `p` where `g` has a gradient that is not zero, the
contacts are a patch `γ` of one parameter fewer than space, over a closed ball; so the
envelope there is the patch `Φ ∘ γ`. It is smooth over the ball, it holds the image of every
contact near `p`, and it is regular at every point where the contact does not fold. -/
theorem exists_envelope_patch {Φ : W → E} {g : W → ℝ} {p : W} (hΦ : ContDiffAt ℝ 1 Φ p)
    (hg : ContDiffAt ℝ 1 g p) (hgp : g p = 0) (hg' : fderiv ℝ g p ≠ 0)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ W) :
    ∃ (γ : V → W) (r : ℝ), 0 < r ∧ γ 0 = p ∧
      (∀ u ∈ Metric.closedBall (0 : V) r, g (γ u) = 0 ∧ ContDiffAt ℝ 1 (Φ ∘ γ) u) ∧
      (∀ᶠ w in 𝓝 p, g w = 0 → w ∈ γ '' Metric.closedBall (0 : V) r) ∧
      ∀ u ∈ Metric.closedBall (0 : V) r, Unbent Φ g (γ u) →
        HasStrictFDerivAt (Φ ∘ γ) (fderiv ℝ (Φ ∘ γ) u) u ∧
          Function.Injective (fderiv ℝ (Φ ∘ γ) u) := by
  sorry

omit [FiniteDimensional ℝ E] in
/-- **Finitely many patches hold an envelope.** Let `Z` be a compact set of contacts, zeros of
a smooth `g` whose gradient is nowhere zero on them. Then finitely many patches, each over a
closed ball of one parameter fewer than space and smooth there, hold the image of all of `Z`,
and each is regular at every point where the contact does not fold. -/
theorem exists_finite_envelope_patches {Φ : W → E} {g : W → ℝ} {Z : Set W} (hZ : IsCompact Z)
    (hΦ : ∀ p ∈ Z, ContDiffAt ℝ 1 Φ p) (hg : ∀ p ∈ Z, ContDiffAt ℝ 1 g p)
    (hg0 : ∀ p ∈ Z, g p = 0) (hg' : ∀ p ∈ Z, fderiv ℝ g p ≠ 0)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ W) :
    ∃ (n : ℕ) (γ : Fin n → V → W) (r : Fin n → ℝ), (∀ i, 0 < r i) ∧
      Φ '' Z ⊆ ⋃ i, (Φ ∘ γ i) '' Metric.closedBall (0 : V) (r i) ∧
      ∀ i, ∀ u ∈ Metric.closedBall (0 : V) (r i),
        g (γ i u) = 0 ∧ ContDiffAt ℝ 1 (Φ ∘ γ i) u ∧ (Unbent Φ g (γ i u) →
          HasStrictFDerivAt (Φ ∘ γ i) (fderiv ℝ (Φ ∘ γ i) u) u ∧
            Function.Injective (fderiv ℝ (Φ ∘ γ i) u)) := by
  sorry

omit [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] in
/-- **The envelope's equation.** In any coordinates `e` that carry space back to the
parameters, the points where a smooth map has no invertible derivative are zeros of the
determinant of its derivative: a `g` for the last three theorems, smooth if `Φ` is. -/
theorem criticalSet_subset_det {Φ : W → E} {M : Set W} (hΦ : ∀ p ∈ M, ContDiffAt ℝ 1 Φ p)
    (e : E ≃L[ℝ] W) :
    criticalSet Φ M ⊆ {p | p ∈ M ∧ ((e : E →L[ℝ] W).comp (fderiv ℝ Φ p)).det = 0} := by
  sorry

end Patch


end BRep
