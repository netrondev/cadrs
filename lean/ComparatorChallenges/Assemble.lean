import Mathlib

/-! The boundary representation: the statements of `BRep/Assemble.lean`. -/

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

/-! The statements of `BRep/Assemble.lean`. -/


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

omit [NormedSpace ℝ E] [NormedSpace ℝ V] [NormedAddCommGroup E] in
theorem Face.inner_subset_points (f : Face V E) : f.inner ⊆ f.points := by
  sorry

/-- The points of a face are its inside and points of the edges. -/
theorem IsBRep.points_subset (h : IsBRep faces C S) {f : Face V E} (hf : f ∈ faces) :
    f.points ⊆ f.inner ∪ C := by
  sorry

/-- The inside of a face meets no other face at all, not even at its border. -/
theorem IsBRep.disjoint_inner_points (h : IsBRep faces C S) {f g : Face V E} (hf : f ∈ faces)
    (hg : g ∈ faces) (hne : f ≠ g) : Disjoint f.inner g.points := by
  sorry

/-- **Off the edges a boundary point is inside exactly one face.** -/
theorem IsBRep.existsUnique_face (h : IsBRep faces C S) {x : E} (hx : x ∈ frontier S)
    (hxC : x ∉ C) : ∃! f, f ∈ faces ∧ x ∈ f.inner := by
  sorry

end Meaning

/-- **Cuts of no area hide no boundary.** The candidates are countably many patches with one
parameter fewer than the space has dimensions. If in each patch the parameters that go into
the cut set have measure zero, and the patch is differentiable on them, every boundary point
of the solid is a limit of boundary points off the cuts. Between a point inside the solid
and one outside, near a boundary point, a whole open set of parallel lines crosses the
boundary; if all the crossings were cuts, the cuts' shadow along the lines would have
measure, and the shadow of a null set has none. -/
theorem frontier_subset_closure_sdiff_of_null {V E : Type*} [NormedAddCommGroup V]
    [NormedSpace ℝ V] [FiniteDimensional ℝ V] [MeasurableSpace V] [BorelSpace V]
    [NormedAddCommGroup E] [NormedSpace ℝ E] [FiniteDimensional ℝ E]
    (μ : Measure V) [μ.IsAddHaarMeasure]
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    {S C : Set E} (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    {ι : Type*} [Countable ι] (σ : ι → V → E) (D : ι → Set V)
    (hcand : frontier S ⊆ ⋃ j, σ j '' D j)
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) :
    frontier S ⊆ closure (frontier S \ C) := by
  sorry

section Step

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {S M : Set E}

/-- **A step is small enough when its path is clear.** If a probe's path from a point, out
to the step `r`, meets no candidate after its start, every shorter step gives the same
answer as `r`. -/
theorem mem_iff_of_clear (hM : frontier S ⊆ M) (x ν : E) {r : ℝ}
    (hclear : ∀ s ∈ Ioc (0 : ℝ) r, x + s • ν ∉ M) {s : ℝ} (hs : s ∈ Ioc (0 : ℝ) r) :
    x + s • ν ∈ S ↔ x + r • ν ∈ S := by
  sorry

/-- **Two clear probes settle a piece.** With both paths clear out to the step `r`, the pair
of probes at `r` gives the answer that all small enough pairs give. -/
theorem frequently_probes_iff_of_clear (hM : frontier S ⊆ M) (x ν : E) {r : ℝ} (hr : 0 < r)
    (hp : ∀ s ∈ Ioc (0 : ℝ) r, x + s • ν ∉ M) (hm : ∀ s ∈ Ioc (0 : ℝ) r, x - s • ν ∉ M) :
    (∃ᶠ s in 𝓝[>] (0 : ℝ), (x + s • ν ∈ S ↔ x - s • ν ∉ S)) ↔
      (x + r • ν ∈ S ↔ x - r • ν ∉ S) := by
  sorry

end Step

section Assemble

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]
  {ι κ : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C S : Set E}

/-- **Every direction off a kept face's tangent plane has an outward end.** -/
theorem Arrangement.pointsOut (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι} {u : V}
    (hu : u ∈ D j) (huC : σ j u ∉ C) (hf : σ j u ∈ frontier S) {ν : E}
    (hν : ∀ w, A j u w ≠ ν) : PointsOut S (σ j u) ν ∨ PointsOut S (σ j u) (-ν) := by
  sorry

omit [FiniteDimensional ℝ V] [FiniteDimensional ℝ E] [Finite ι] in
/-- **The parameters off the cuts are open.** With a closed cut set, what it leaves of a
patch's parameters is an open set, so its connected components are open: they are the
regions the trim decides. -/
theorem Arrangement.isOpen_uncut (hA : Arrangement σ D A C) (hC : IsClosed C) (j : ι) :
    IsOpen (D j \ σ j ⁻¹' C) := by
  sorry

/-- The faces the trim has to decide: each patch over each of its regions. -/
def faceOf (σ : ι → V → E) (Q : ι → κ → Set V) (p : ι × κ) : Face V E := ⟨σ p.1, Q p.1 p.2⟩

/-- **The trim gives a boundary representation.** Let the candidates of a solid be finitely
many patches with a cut set, cut off it into finitely many open connected regions, no two of
one patch overlapping. If the cuts hide no boundary, the faces that have a point on the
boundary are a boundary representation of the solid. -/
theorem Arrangement.isBRep (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) [Finite κ]
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hthin : frontier S ⊆ closure (frontier S \ C)) :
    IsBRep (faceOf σ Q '' {p : ι × κ | ∃ u ∈ Q p.1 p.2, σ p.1 u ∈ frontier S}) C S := by
  sorry

/-- A face has a point on the boundary exactly when two probes say so. -/
theorem Arrangement.kept_iff_probes (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) {j : ι}
    {R : Set V} (hR : IsPreconnected R) (hRsub : R ⊆ D j \ σ j ⁻¹' C) {u : V} {ν : E}
    (hu : u ∈ R) (hν : ∀ w, A j u w ≠ ν) :
    (∃ w ∈ R, σ j w ∈ frontier S) ↔
      ∃ᶠ s in 𝓝[>] (0 : ℝ), (σ j u + s • ν ∈ S ↔ σ j u - s • ν ∉ S) := by
  sorry

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

/-- **The boundary representation, decided by probes.** As `Arrangement.isBRep`, with the
two conditions a program can meet: the cuts take no area from any patch, and a face is kept
when, of two probes a small step from one of its points, the solid holds exactly one. -/
theorem Arrangement.isBRep_probes (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) [Finite κ]
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) :
    IsBRep (faceOf σ Q '' {p : ι × κ | ∃ᶠ s in 𝓝[>] (0 : ℝ),
      (σ p.1 (u p) + s • ν p ∈ S ↔ σ p.1 (u p) - s • ν p ∉ S)}) C S := by
  sorry

/-- **The boundary representation, decided by two membership tests per face.** Each face's
probes step out by a stated length, and their paths meet no candidate on the way. -/
theorem Arrangement.isBRep_steps (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hcand : frontier S ⊆ ⋃ k, σ k '' D k) [Finite κ]
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) (r : ι × κ → ℝ)
    (hr : ∀ p, 0 < r p)
    (hp : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) + s • ν p ∉ ⋃ k, σ k '' D k)
    (hm : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) - s • ν p ∉ ⋃ k, σ k '' D k) :
    IsBRep (faceOf σ Q '' {p : ι × κ |
      (σ p.1 (u p) + r p • ν p ∈ S ↔ σ p.1 (u p) - r p • ν p ∉ S)}) C S := by
  sorry

omit [MeasurableSpace V] [BorelSpace V] in
/-- **A clear step always exists.** At a point of a patch off the cuts, any direction off the
tangent plane has a length within which neither probe's path meets a candidate. -/
theorem Arrangement.exists_clear_step (hA : Arrangement σ D A C)
    (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E) {j : ι} {u : V} (hu : u ∈ D j)
    (huC : σ j u ∉ C) {ν : E} (hν : ∀ w, A j u w ≠ ν) :
    ∃ r > 0, ∀ s ∈ Ioc (0 : ℝ) r,
      σ j u + s • ν ∉ ⋃ k, σ k '' D k ∧ σ j u - s • ν ∉ ⋃ k, σ k '' D k := by
  sorry

/-- The candidate sheets of a sweep. A face `τ` over `K` is carried by the motion `M`: the
face at the start, the face at the end, the tracks of its border, and its envelope. -/
noncomputable def sweepSheets {U : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] (M : ℝ → E → E)
    (τ : U → E) (K : Set U) : Set E :=
  (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({0} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (K ×ˢ ({1} : Set ℝ)) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) '' (frontier K ×ˢ Icc (0 : ℝ) 1) ∪
    (fun p : U × ℝ => M p.2 (τ p.1)) ''
      criticalSet (fun p : U × ℝ => M p.2 (τ p.1)) (K ×ˢ Icc (0 : ℝ) 1)

/-- **The swept solid's boundary representation.** A solid `B`, closed and the closure of its
interior, is bounded by finitely many faces `τ i` over compact regions `K i`; a continuous
motion `M`, with way back `ψ`, carries it through the instants `[0, 1]`. Let patches `σ` with
a cut set `C` be an arrangement that holds the sheets of every face: its places at the two
ends, its border's tracks, its envelope. Let the cuts take no area from any patch and leave
finitely many regions. Keep a patch over a region when, of two probes a clear step to either
side of one of its points, the body reaches exactly one at some instant. The kept faces are
a boundary representation of the sweep. -/
theorem sweep_isBRep [Finite κ] {U ιB : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U]
    [CompleteSpace U] {B : Set E} {ψ M : ℝ → E → E} {τ : ιB → U → E} {K : ιB → Set U}
    (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t))
    (hMψ : ∀ t x, M t (ψ t x) = x) (hψM : ∀ t y, ψ t (M t y) = y)
    (hfaces : frontier B ⊆ ⋃ i, τ i '' K i) (hsub : ∀ i, τ i '' K i ⊆ B)
    (hK : ∀ i, IsCompact (K i))
    (hΦ : ∀ i, ContinuousOn (fun p : U × ℝ => M p.2 (τ i p.1)) (K i ×ˢ Icc (0 : ℝ) 1))
    (hA : Arrangement σ D A C) (hdim : Module.finrank ℝ V + 1 = Module.finrank ℝ E)
    (hsheets : ∀ i, sweepSheets M (τ i) (K i) ⊆ ⋃ k, σ k '' D k)
    (Q : ι → κ → Set V) (hQ : ∀ j, D j \ σ j ⁻¹' C = ⋃ a, Q j a)
    (hQc : ∀ j a, IsPreconnected (Q j a)) (hQo : ∀ j a, IsOpen (Q j a))
    (hQd : ∀ j a b, a ≠ b → Disjoint (Q j a) (Q j b))
    (hd : ∀ j, DifferentiableOn ℝ (σ j) (D j ∩ σ j ⁻¹' C))
    (h0 : ∀ j, μ (D j ∩ σ j ⁻¹' C) = 0) (u : ι × κ → V) (ν : ι × κ → E)
    (hu : ∀ p, u p ∈ Q p.1 p.2) (hν : ∀ p w, A p.1 (u p) w ≠ ν p) (r : ι × κ → ℝ)
    (hr : ∀ p, 0 < r p)
    (hp : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) + s • ν p ∉ ⋃ k, σ k '' D k)
    (hm : ∀ p, ∀ s ∈ Ioc (0 : ℝ) (r p), σ p.1 (u p) - s • ν p ∉ ⋃ k, σ k '' D k) :
    IsBRep (faceOf σ Q '' {p : ι × κ |
      ((∃ t ∈ Icc (0 : ℝ) 1, ψ t (σ p.1 (u p) + r p • ν p) ∈ B) ↔
        ¬ ∃ t ∈ Icc (0 : ℝ) 1, ψ t (σ p.1 (u p) - r p • ν p) ∈ B)}) C (sweep B ψ) := by
  sorry

end Assemble


end BRep
