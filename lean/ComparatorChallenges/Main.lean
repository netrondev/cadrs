import Mathlib

/-! The main results, from every file of the library. -/

namespace BRep

/-! From `BRep/Family.lean`. -/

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

/-- **The boundary lies on the shell.** At a point of the union's boundary no member holds
the point strictly inside, and some member touches it. -/
theorem frontier_swept_subset_shell [CompactSpace T] (hF : Continuous (Function.uncurry F)) :
    frontier (swept F) ⊆ shell F := by
  sorry


end

/-! From `BRep/Boolean.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}

/-- Off the two solids' common boundary the union's boundary is exactly: the part of each
boundary outside the other solid. -/
theorem frontier_union_diff_common (hA : IsClosed A) (hB : IsClosed B) :
    frontier (A ∪ B) \ (frontier A ∩ frontier B) = (frontier A \ B) ∪ (frontier B \ A) := by
  sorry

/-- **Union, by pieces.** Cut `A`'s boundary along `B`'s into connected pieces. The pieces on
the union's boundary are those with a point outside `B`: one point of a piece tells for all
of it. -/
theorem union_kept_pieces {ι : Type*} (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (A ∪ B) ∩ (frontier A \ frontier B) = ⋃ i ∈ {i | ∃ x ∈ P i, x ∉ B}, P i := by
  sorry

/-- **Intersection, by pieces.** Cut `A`'s boundary along `B`'s into connected pieces. The
pieces on the intersection's boundary are those with a point in `B`. -/
theorem inter_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (A ∩ B) ∩ (frontier A \ frontier B) = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ B}, P i := by
  sorry

/-- **Difference, by pieces, the first solid's faces.** Cut `A`'s boundary along `B`'s into
connected pieces. The pieces on the difference's boundary are those with a point outside
`B`. -/
theorem diff_kept_pieces {ι : Type*} (hA : IsClosed A) (hB : IsClosed B) (P : ι → Set X)
    (hP : ∀ i, IsPreconnected (P i)) (hcover : frontier A \ frontier B = ⋃ i, P i) :
    frontier (closure (A \ B)) ∩ (frontier A \ frontier B) =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∉ B}, P i := by
  sorry

/-- The union of two solids, each the closure of its interior, is the closure of its
interior. -/
theorem closure_interior_union (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) :
    closure (interior (A ∪ B)) = A ∪ B := by
  sorry


end

/-! From `BRep/Trim.lean`. -/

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

/-- **The trim.** Cut the sheets along a set `C` that holds every crease, into pieces `P i`,
each with a connected collar `Q i` beside it that meets no point of the shell and lies out
of the piece's own members, and a witness `w i` in the collar. Off `C`, the union's boundary
is exactly the pieces whose witness is outside the union. -/
theorem trim_correct [CompactSpace T] (hF : Continuous (Function.uncurry F)) {ι : Type*}
    (C : Set X) (P Q : ι → Set X) (τ : ι → X → T) (w : ι → X)
    (hcover : frontier (swept F) \ C ⊆ ⋃ i, P i)
    (htouch : ∀ i, P i ⊆ swept F)
    (hcrease : ∀ i, ∀ x ∈ P i, x ∉ C → ¬ Crease F (τ i x) x)
    (hQ : ∀ i, IsPreconnected (Q i))
    (hclear : ∀ i, Disjoint (Q i) (shell F))
    (hadj : ∀ i, P i ⊆ closure (Q i))
    (hout : ∀ i, ∀ x ∈ P i, x ∉ C → Unfolded F (Q i) (τ i x) x)
    (hw : ∀ i, w i ∈ Q i) :
    frontier (swept F) \ C = (⋃ i ∈ {i | w i ∉ swept F}, P i) \ C := by
  sorry

/-- **The trim of regular pieces.** Cut the sheets along a set `C` into connected pieces
`P i` that meet no crease and no fold and whose lobes fill no neighbourhood of their points.
Off `C`, the union's boundary is exactly the pieces with one point that no member holds
strictly inside. -/
theorem trim_regular [CompactSpace T] (hF : Continuous (Function.uncurry F)) {ι : Type*}
    (C : Set X) (P : ι → Set X) (τ : ι → X → T)
    (hcover : frontier (swept F) \ C ⊆ ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i)) (hPC : ∀ i, Disjoint (P i) C)
    (htouch : ∀ i, ∀ x ∈ P i, F x (τ i x) = 0)
    (hcrease : ∀ i, ∀ x ∈ P i, ¬ Crease F (τ i x) x)
    (hfold : ∀ i, ∀ x ∈ P i, (∀ t, 0 ≤ F x t) → Unfolded F (P i) (τ i x) x)
    (hout : ∀ i, ∀ x ∈ P i, (∀ t, 0 ≤ F x t) → Outward F (τ i x) x) :
    frontier (swept F) \ C = ⋃ i ∈ {i | ∃ x ∈ P i, ∀ t, 0 ≤ F x t}, P i := by
  sorry


end

/-! From `BRep/Contact.lean`. -/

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

/-- **The candidates are complete.** Every point of the sweep's boundary is on a candidate
sheet. -/
theorem frontier_sweptI_subset_contactSet (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) : frontier (sweptI G) ⊆ contactSet G := by
  sorry


end

/-! From `BRep/SweepTrim.lean`. -/

section


open Set Topology Filter

section General

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

end General

section Outward

variable {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [TopologicalSpace T]
  {F : E → T → ℝ}

end Outward

section Smooth

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {G : E → ℝ → ℝ}

/-- Where a candidate sheet has no normal: the contacts at which the solid's distance has no
slope in space. -/
def flatSet (G : E → ℝ → ℝ) : Set E :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t ∧ fderiv ℝ (fun y => G y t) x = 0}

/-- **The trim of a smooth sweep.** Every hypothesis is a condition on the function and its
derivatives. Cut the candidate sheets along a set `C` that holds their crossings, their
folds, the rims of the caps and the points where a sheet has no normal, into connected
pieces `P i` clear of `C`, each with its instants of contact `τ i` varying continuously.
Off `C`, the sweep's boundary is exactly the pieces with one point that the solid holds
strictly inside at no instant. -/
theorem trim_sweptI_smooth (hG : Continuous (Function.uncurry G))
    (hd1 : ∀ x t, DifferentiableAt ℝ (G x) t)
    (hd2 : ∀ x t, DifferentiableAt ℝ (deriv (G x)) t)
    (hc1 : Continuous fun p : E × ℝ => deriv (G p.1) p.2)
    (hc2 : Continuous fun p : E × ℝ => deriv (deriv (G p.1)) p.2)
    (hdx : ∀ x t, DifferentiableAt ℝ (fun y => G y t) x)
    (hcx : Continuous fun p : E × ℝ => fderiv ℝ (fun y => G y p.2) p.1)
    {ι : Type*} (C : Set E) (P : ι → Set E) (τ : ι → E → Icc (0 : ℝ) 1)
    (hC : crossingSet G ∪ foldSet G ∪ rimSet G ∪ flatSet G ⊆ C)
    (hcover : contactSet G \ C ⊆ ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i)) (hPC : ∀ i, Disjoint (P i) C)
    (hτ : ∀ i, ContinuousOn (τ i) (P i))
    (hcontact : ∀ i, ∀ x ∈ P i, ContactAt G x (τ i x)) :
    frontier (sweptI G) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t}, P i := by
  sorry

end Smooth


end

/-! From `BRep/Motion.lean`. -/

section


open Set Topology Filter

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

/-- The sweep of the solid `B` by a motion over the instants `[0, 1]`. `ψ t` takes a point
of space to where it sits in the solid's own frame at the instant `t`: the solid is at
`ψ t ⁻¹' B` then. Any maps will do, turning and sliding or not. -/
def sweep (B : Set E) (ψ : ℝ → E → E) : Set E := {x | ∃ t ∈ Icc (0 : ℝ) 1, ψ t x ∈ B}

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

end Lead


end

/-! From `BRep/Extrude.lean`. -/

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

omit [NormedSpace ℝ P] in
/-- **A prism's faces.** The boundary of the prism over a closed region is its two caps and
the wall over the region's boundary. -/
theorem frontier_prism (hD : IsClosed D) (hh : 0 < h) :
    frontier (D ×ˢ Icc (0 : ℝ) h) = D ×ˢ ({0, h} : Set ℝ) ∪ frontier D ×ˢ Icc (0 : ℝ) h := by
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


end

/-! From `BRep/Revolve.lean`. -/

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

/-- **The boundary of a full turn of a flat profile.** -/
theorem frontier_revolve_meridian_full {D : Set (ℝ × ℝ)} (hD : D ⊆ halfPlane) :
    frontier (revolve (meridian D) (2 * Real.pi)) =
      {q | (‖q.1‖, q.2) ∈ closure D ∩ closure (halfPlane \ D)} := by
  sorry

/-- The points of space whose angle about the axis is one of `[0, α]`, with the axis. -/
noncomputable def sector (α : ℝ) : Set (ℂ × ℝ) :=
  {q | ∃ θ ∈ Icc (0 : ℝ) α, q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}

/-- The half plane through the axis at the angle `θ`. -/
noncomputable def ray (θ : ℝ) : Set (ℂ × ℝ) :=
  {q | q.1 = (‖q.1‖ : ℂ) * Complex.exp ((θ : ℂ) * Complex.I)}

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


end

/-! From `BRep/Parametric.lean`. -/

section


open Set Topology Filter

variable {U E : Type*} [NormedAddCommGroup U] [NormedSpace ℝ U] [CompleteSpace U]
  [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- The points of `M` where the map has no invertible derivative. -/
def criticalSet (Φ : U → E) (M : Set U) : Set U :=
  {p | p ∈ M ∧ ¬ ∃ Φ' : U ≃L[ℝ] E, HasStrictFDerivAt Φ (Φ' : U →L[ℝ] E) p}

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


end

/-! From `BRep/Sheet.lean`. -/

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

/-- **The trim of a swept solid, decided by probes.** The same, with the keep test stated
on the motion: a probe is in the sweep when the solid holds it at some instant. A piece is
kept exactly when the solid reaches one of its two probes and never the other. -/
theorem trim_sweep_sheets_probes (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t)) {M : Set E}
    (hM : frontier (sweep B ψ) ⊆ M) {ι : Type*} (C : Set E) (P : ι → Set E)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) (x : ι → E) (W Wp Wm : ι → Set E) (yp ym : ι → E)
    (hx : ∀ i, x i ∈ P i) (hxW : ∀ i, x i ∈ W i) (hW : ∀ i, TwoSided M (W i) (Wp i) (Wm i))
    (hyp : ∀ i, yp i ∈ Wp i) (hym : ∀ i, ym i ∈ Wm i) :
    frontier (sweep B ψ) \ C =
      ⋃ i ∈ {i | (∃ t ∈ Icc (0 : ℝ) 1, ψ t (yp i) ∈ B) ↔
        ¬ ∃ t ∈ Icc (0 : ℝ) 1, ψ t (ym i) ∈ B}, P i := by
  sorry

end Sweep

section Boolean

variable {X : Type*} [TopologicalSpace X] {A B : Set X}

end Boolean

section Regular

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [CompleteSpace V]
  [NormedAddCommGroup E] [NormedSpace ℝ E] {M : Set E}

end Regular


end

/-! From `BRep/Count.lean`. -/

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

/-! From `BRep/Regular.lean`. -/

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

/-! From `BRep/Assemble.lean`. -/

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

end Step

section Assemble

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [NormedAddCommGroup E]
  [NormedSpace ℝ E] [FiniteDimensional ℝ V] [FiniteDimensional ℝ E]
  {ι κ : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V} {A : ι → V → V →L[ℝ] E}
  {C S : Set E}

/-- The faces the trim has to decide: each patch over each of its regions. -/
def faceOf (σ : ι → V → E) (Q : ι → κ → Set V) (p : ι × κ) : Face V E := ⟨σ p.1, Q p.1 p.2⟩

variable [MeasurableSpace V] [BorelSpace V] (μ : Measure V) [μ.IsAddHaarMeasure]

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


end

/-! From `BRep/Envelope.lean`. -/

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

end Patch


end

/-! From `BRep/Cuts.lean`. -/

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

/-- **A crossing at an angle takes no area.** Of the parameters of one compact patch, those at
which it crosses a second at an angle have measure zero. With the two patches the same it says
this of the points a patch passes twice. -/
theorem measure_crossing_eq_zero {σ₁ σ₂ : V → E} {D₁ D₂ : Set V} (h₁ : IsCompact D₁)
    (h₂ : IsCompact D₂) (hσ₁ : ContinuousOn σ₁ D₁) (hσ₂ : ContinuousOn σ₂ D₂) :
    μ {u | u ∈ D₁ ∧ ∃ w ∈ D₂, σ₁ u = σ₂ w ∧ AtAngle σ₁ σ₂ u w} = 0 := by
  sorry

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

/-! From `BRep/Merge.lean`. -/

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

/-- **Merged patches do not lie on one another.** If singular points take no area, no patch
lies on itself over an area, and the overlaps have null borders, then the places where two
merged patches touch without crossing at an angle take no area. -/
theorem measure_tangentialOf_merged [LinearOrder ι] (hD : ∀ j, IsCompact (D j))
    (hσ : ∀ j, ∀ u ∈ D j, ContDiffAt ℝ 1 (σ j) u)
    (hsing : ∀ j, μ {u | u ∈ D j ∧ ¬ Function.Injective (fderiv ℝ (σ j) u)} = 0)
    (hself : ∀ j, μ (tangentialOf σ D j j) = 0)
    (hover : ∀ j k, k < j → μ (frontier (overlap σ D j k)) = 0) (j k : ι) :
    μ (tangentialOf σ (merged σ D) j k) = 0 := by
  sorry

end Merge


end

/-! From `BRep/General.lean`. -/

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


end

/-! From `BRep/Walk.lean`. -/

section


open Set

section Rigid

variable {E T : Type*} [PseudoMetricSpace E]

/-- A solid, told by how far out of it each point is, carried by a rigid motion: the point's
distance out of the solid at an instant is that of the point brought back into the solid's
frame. -/
def outside (f : E → ℝ) (place : T → E ≃ᵢ E) (x : E) (t : T) : ℝ :=
  f ((place t).symm x)

end Rigid

/-- The motion cut down to its span of time. -/
abbrev during {E : Type*} (g : E → ℝ → ℝ) (a b : ℝ) : E → Icc a b → ℝ := fun x t => g x t

/-- The walk from the instant `t` to the motion's end `b`: `some true` where the point is
out of the body all the way, `some false` where an instant holds it, `none` where `n` steps
do not reach the end. A step is the share `ρ` of how far the point is out of the body, over
the rate `L` at which that changes, and no shorter than `σ`. -/
noncomputable def walk (L σ ρ : ℝ) (g : ℝ → ℝ) (b : ℝ) : ℕ → ℝ → Option Bool
  | 0, _ => none
  | n + 1, t =>
    if g t ≤ 0 then some false
    else if b ≤ t then some true
    else walk L σ ρ g b n (min b (t + max σ (ρ * g t / L)))

variable {E : Type*}

/-- **Every probe off the sheets is decided.** Let the point be on no sheet (not on the
shell), and let its distance from the solid change no faster than `L`. If the sweep does not
hold it, the walk with no least step ends, and says so. If the sweep holds it, the walk with
some least step ends, and says so. Both answers are right whenever they are given
(`notMem_sweptI_of_walk`, `mem_sweptI_of_walk`), so the two walks run in turn, the second
with ever shorter least steps, always end with the right answer. -/
theorem probe_decided {X : Type*} {G : X → ℝ → ℝ} {x : X} {L : NNReal} (hL : 0 < L) {ρ : ℝ}
    (hρ : 0 < ρ) (hg : LipschitzWith L (G x)) (hx : x ∉ shell (onInterval G)) :
    (x ∉ sweptI G → ∃ n, walk L 0 ρ (G x) 1 n 0 = some true) ∧
      (x ∈ sweptI G → ∃ σ₀ > 0, ∀ σ, 0 < σ → σ ≤ σ₀ →
        ρ < 1 → ∃ n, walk L σ ρ (G x) 1 n 0 = some false) := by
  sorry


end

end BRep
