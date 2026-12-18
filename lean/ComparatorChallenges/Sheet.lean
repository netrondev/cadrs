import Mathlib

/-! The trim by sheets: the statements of `BRep/Sheet.lean`. -/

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

/-! The statements of `BRep/Sheet.lean`. -/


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

theorem TwoSided.symm (h : TwoSided M U Up Um) : TwoSided M U Um Up := by
  sorry

theorem TwoSided.pos_subset (h : TwoSided M U Up Um) : Up ⊆ U \ M := by
  sorry

/-- Each side of a sheet is wholly inside the solid or wholly outside it. -/
theorem TwoSided.side_inside_or_outside (h : TwoSided M U Up Um) (hM : frontier S ⊆ M) :
    Up ⊆ interior S ∨ Disjoint Up (closure S) := by
  sorry

/-- Both sides inside: the whole window is in the solid. -/
theorem TwoSided.subset_of_inside (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hp : Up ⊆ interior S) (hm : Um ⊆ interior S) : U ⊆ S := by
  sorry

/-- Both sides outside: a solid that is the closure of its interior has no point in the
window. -/
theorem TwoSided.disjoint_of_outside (h : TwoSided M U Up Um)
    (hreg : S ⊆ closure (interior S)) (hp : Disjoint Up (closure S))
    (hm : Disjoint Um (closure S)) : Disjoint U S := by
  sorry

/-- One side inside and one outside: the sheet in the window is the solid's boundary. -/
theorem TwoSided.subset_frontier_of_mixed (h : TwoSided M U Up Um) (hp : Up ⊆ interior S)
    (hm : Disjoint Um (closure S)) : M ∩ U ⊆ frontier S := by
  sorry

/-- **The parity rule.** A point of a sheet is on the solid's boundary exactly when, of two
probes, one on each side of the sheet, one is in the solid and the other is not. -/
theorem TwoSided.mem_frontier_iff (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {x yp ym : X} (hx : x ∈ M ∩ U)
    (hyp : yp ∈ Up) (hym : ym ∈ Um) : x ∈ frontier S ↔ (yp ∈ S ↔ ym ∉ S) := by
  sorry

/-- Where the solid's boundary reaches a sheet, it takes the whole sheet in the window. -/
theorem TwoSided.subset_frontier (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {x : X} (hx : x ∈ frontier S)
    (hxU : x ∈ U) : M ∩ U ⊆ frontier S := by
  sorry

/-- **Which side is outside.** At a boundary point on a sheet, one side of the window lies
in the solid's interior and the other holds no point of the solid. This gives a kept face
its outward side. -/
theorem TwoSided.sides_of_mem_frontier (h : TwoSided M U Up Um) (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {x : X} (hx : x ∈ frontier S)
    (hxU : x ∈ U) :
    (Up ⊆ interior S ∧ Disjoint Um S) ∨ (Um ⊆ interior S ∧ Disjoint Up S) := by
  sorry

/-- **One decision per piece, cut only where it shows.** A connected piece of the candidates
that is a single sheet at each of its points that is on the solid's boundary is wholly on the
boundary or wholly off it. Where the piece runs inside the solid it may cross other
candidates, or itself, with no cut. -/
theorem piece_subset_frontier_or_disjoint_of_shown (hS : IsClosed S)
    (hreg : S ⊆ closure (interior S)) (hM : frontier S ⊆ M) {P : Set X}
    (hP : IsPreconnected P) (hPM : P ⊆ M)
    (hsheet : ∀ x ∈ P, x ∈ frontier S → IsSheetAt M x) :
    P ⊆ frontier S ∨ Disjoint P (frontier S) := by
  sorry

/-- **One decision per piece.** A connected piece of the candidates that is a single sheet at
each of its points is wholly on the solid's boundary or wholly off it. -/
theorem piece_subset_frontier_or_disjoint (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {P : Set X} (hP : IsPreconnected P) (hPM : P ⊆ M)
    (hsheet : ∀ x ∈ P, IsSheetAt M x) : P ⊆ frontier S ∨ Disjoint P (frontier S) := by
  sorry

/-- **The trim by sheets, cut only where the cuts show.** The cut set need hold only those
points where the candidates are no single sheet that are on the solid's boundary. A crossing
inside the solid may be left uncut, so a search for crossings may throw away every pair of
patches it can prove to be buried there. Each piece is still decided whole, by two probes at
one of its points where the candidates are a sheet. -/
theorem trim_sheets_shown (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P U Up Um : ι → Set X)
    (hcover : frontier S \ C ⊆ ⋃ i, P i) (hPM : ∀ i, P i ⊆ M)
    (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ i, ∀ x ∈ P i, x ∈ frontier S → IsSheetAt M x) (x₀ yp ym : ι → X)
    (hx₀ : ∀ i, x₀ i ∈ P i) (hwin : ∀ i, TwoSided M (U i) (Up i) (Um i))
    (hx₀U : ∀ i, x₀ i ∈ U i) (hyp : ∀ i, yp i ∈ Up i) (hym : ∀ i, ym i ∈ Um i) :
    frontier S \ C = (⋃ i ∈ {i | yp i ∈ S ↔ ym i ∉ S}, P i) \ C := by
  sorry

/-- **The trim by sheets.** Let the boundary of a solid, closed and the closure of its
interior, lie on the candidate set `M`. Cut `M` along a set `C` off which it is everywhere a
single two-sided sheet, into connected pieces. Then off `C` the boundary is exactly the
pieces that have one point on it. -/
theorem trim_sheets (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) :
    frontier S \ C = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier S}, P i := by
  sorry

/-- **The whole boundary.** If the cut set is thin in the boundary (the boundary is the
closure of its part off the cuts), the boundary is the closure of the kept pieces. -/
theorem frontier_eq_closure_kept (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) (hthin : frontier S ⊆ closure (frontier S \ C)) :
    frontier S = closure (⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier S}, P i) := by
  sorry

/-- **Two probes settle a piece.** At any one point of a piece take a window and a probe on
each side. The piece is on the boundary when exactly one probe is in the solid, and off the
boundary otherwise. -/
theorem piece_trim_two_probes (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {P : Set X} (hP : IsPreconnected P) (hPM : P ⊆ M)
    (hsheet : ∀ x ∈ P, IsSheetAt M x) {x₀ : X} (hx₀ : x₀ ∈ P) (h : TwoSided M U Up Um)
    (hx₀U : x₀ ∈ U) {yp ym : X} (hyp : yp ∈ Up) (hym : ym ∈ Um) :
    (P ⊆ frontier S ∧ (yp ∈ S ↔ ym ∉ S)) ∨
      (Disjoint P (frontier S) ∧ ¬ (yp ∈ S ↔ ym ∉ S)) := by
  sorry

/-- **A chart gives a window.** Let a map, continuous on a box `W × (-r, r)` with `W`
connected, carry the box onto an open set, and carry exactly the box's middle slice into the
candidates. Then the image of the box is a window on the candidates, and its two sides are
the images of the box's two halves. -/
theorem twoSided_of_chart {Y : Type*} [TopologicalSpace Y] (φ : Y × ℝ → X) {W : Set Y}
    {r : ℝ} (hr : 0 < r) (hW : IsPreconnected W)
    (hφ : ContinuousOn φ (W ×ˢ Ioo (-r) r)) (hopen : IsOpen (φ '' (W ×ˢ Ioo (-r) r)))
    (hM : ∀ p ∈ W ×ˢ Ioo (-r) r, φ p ∈ M ↔ p.2 = 0) :
    TwoSided M (φ '' (W ×ˢ Ioo (-r) r)) (φ '' (W ×ˢ Ioo (0 : ℝ) r))
      (φ '' (W ×ˢ Ioo (-r) (0 : ℝ))) := by
  sorry

/-- **A chart makes a sheet.** Under the same hypotheses the candidates are a single
two-sided sheet at every point of the middle slice. -/
theorem isSheetAt_of_chart {Y : Type*} [TopologicalSpace Y] (φ : Y × ℝ → X) {W : Set Y}
    {r : ℝ} (hr : 0 < r) (hW : IsPreconnected W)
    (hφ : ContinuousOn φ (W ×ˢ Ioo (-r) r)) (hopen : IsOpen (φ '' (W ×ˢ Ioo (-r) r)))
    (hM : ∀ p ∈ W ×ˢ Ioo (-r) r, φ p ∈ M ↔ p.2 = 0) {q : Y} (hq : q ∈ W) :
    IsSheetAt M (φ (q, 0)) := by
  sorry

/-- **The trim by sheets, decided by probes.** With the hypotheses of the trim by sheets,
give each piece one of its points, a window at that point, and a probe on each side. Then
off the cuts the boundary is exactly the pieces whose two probes are one in the solid and
one out. The test of a piece is membership of two points in the solid and nothing else. -/
theorem trim_sheets_probes (hS : IsClosed S) (hreg : S ⊆ closure (interior S))
    (hM : frontier S ⊆ M) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) (x : ι → X) (W Wp Wm : ι → Set X) (yp ym : ι → X)
    (hx : ∀ i, x i ∈ P i) (hxW : ∀ i, x i ∈ W i) (hW : ∀ i, TwoSided M (W i) (Wp i) (Wm i))
    (hyp : ∀ i, yp i ∈ Wp i) (hym : ∀ i, ym i ∈ Wm i) :
    frontier S \ C = ⋃ i ∈ {i | yp i ∈ S ↔ ym i ∉ S}, P i := by
  sorry

/-- **A sheet stays a sheet under a change of coordinates.** -/
theorem IsSheetAt.image {X' : Type*} [TopologicalSpace X'] (e : X ≃ₜ X') {x : X}
    (h : IsSheetAt M x) : IsSheetAt (e '' M) (e x) := by
  sorry

/-- **A graph is a sheet.** Where the candidates are, within a band, the graph of a
continuous function over a connected open set, they are a single two-sided sheet. The
function need not be smooth. -/
theorem isSheetAt_of_graph {Y : Type*} [TopologicalSpace Y] {M : Set (Y × ℝ)} {f : Y → ℝ}
    {W : Set Y} {r : ℝ} (hr : 0 < r) (hW : IsPreconnected W) (hWo : IsOpen W)
    (hf : ContinuousOn f W)
    (hM : ∀ p : Y × ℝ, p.1 ∈ W → |p.2 - f p.1| < r → (p ∈ M ↔ p.2 = f p.1)) {q : Y}
    (hq : q ∈ W) : IsSheetAt M (q, f q) := by
  sorry

/-- **A sheet may bend.** The graph of the absolute value, two half-lines meeting at a right
angle, is a single two-sided sheet at its corner. -/
theorem isSheetAt_abs_graph :
    IsSheetAt {p : ℝ × ℝ | p.2 = |p.1|} ((0 : ℝ), (0 : ℝ)) := by
  sorry

end Sheet

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

/-- **The trim of a swept solid by sheets.** Let a solid, closed and the closure of its
interior, be swept by a continuous motion of the whole space, and let the sweep's boundary
lie on the candidate set `M`. Cut `M` along a set `C` off which it is everywhere a single
two-sided sheet, into connected pieces. Then off `C` the sweep's boundary is exactly the
pieces that have one point on it. The solid may have edges and corners. -/
theorem trim_sweep_sheets (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t)) {M : Set E}
    (hM : frontier (sweep B ψ) ⊆ M) {ι : Type*} (C : Set E) (P : ι → Set E)
    (hcover : M \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ M \ C, IsSheetAt M x) :
    frontier (sweep B ψ) \ C = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (sweep B ψ)}, P i := by
  sorry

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

/-- **A Boolean union, trimmed by sheets.** The candidates are the two solids' boundaries
together. Where a face of one lies on a face of the other the two are one sheet, and the
parity rule keeps it exactly when the solids lie on the same side of it: coincident faces
need no rule of their own. -/
theorem union_trim_sheets (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) (hrB : B ⊆ closure (interior B)) {ι : Type*}
    (C : Set X) (P : ι → Set X) (hcover : (frontier A ∪ frontier B) \ C = ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ (frontier A ∪ frontier B) \ C, IsSheetAt (frontier A ∪ frontier B) x) :
    frontier (A ∪ B) \ C = ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (A ∪ B)}, P i := by
  sorry

/-- **A Boolean difference, trimmed by sheets.** -/
theorem diff_trim_sheets (hA : IsClosed A) (hB : IsClosed B)
    (hrA : A ⊆ closure (interior A)) {ι : Type*} (C : Set X) (P : ι → Set X)
    (hcover : (frontier A ∪ frontier B) \ C = ⋃ i, P i) (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ (frontier A ∪ frontier B) \ C, IsSheetAt (frontier A ∪ frontier B) x) :
    frontier (closure (A \ B)) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (closure (A \ B))}, P i := by
  sorry

/-- The boundary of the regularized intersection lies on the two boundaries. -/
theorem frontier_regularized_inter_subset (hA : IsClosed A) (hB : IsClosed B) :
    frontier (closure (interior A ∩ interior B)) ⊆ frontier A ∪ frontier B := by
  sorry

/-- **A Boolean intersection, trimmed by sheets.** The regularized intersection, which has no
stray sheet where the two solids only touch. -/
theorem inter_trim_sheets (hA : IsClosed A) (hB : IsClosed B) {ι : Type*} (C : Set X)
    (P : ι → Set X) (hcover : (frontier A ∪ frontier B) \ C = ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i))
    (hsheet : ∀ x ∈ (frontier A ∪ frontier B) \ C, IsSheetAt (frontier A ∪ frontier B) x) :
    frontier (closure (interior A ∩ interior B)) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, x ∈ frontier (closure (interior A ∩ interior B))}, P i := by
  sorry

end Boolean

section Regular

variable {V E : Type*} [NormedAddCommGroup V] [NormedSpace ℝ V] [CompleteSpace V]
  [NormedAddCommGroup E] [NormedSpace ℝ E] {M : Set E}

/-- **A regular patch with nothing else near it has a window.** Let `Ψ` thicken a patch of
the candidates: `Ψ (u, 0)` runs over the patch and the last variable leads off it, with a
strict derivative at `(u₀, 0)` that is invertible (the patch is regular there, and the
direction is off its tangent plane). If near that point the candidates are the patch and
nothing else, the image of a small box about `(u₀, 0)` is a window, and its two sides are
the images of the box's two halves. -/
theorem exists_twoSided_of_regular_patch {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E} {u₀ : V}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hon : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) ∈ M)
    (honly : ∀ W ∈ 𝓝 u₀, ∃ N ∈ 𝓝 (Ψ (u₀, 0)), ∀ y ∈ M ∩ N, ∃ u ∈ W, Ψ (u, 0) = y) :
    ∃ ρ r : ℝ, 0 < ρ ∧ 0 < r ∧
      TwoSided M (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (0 : ℝ) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) (0 : ℝ))) := by
  sorry

/-- **A regular patch with nothing else near it is a sheet.** -/
theorem isSheetAt_of_regular_patch {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E} {u₀ : V}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hon : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) ∈ M)
    (honly : ∀ W ∈ 𝓝 u₀, ∃ N ∈ 𝓝 (Ψ (u₀, 0)), ∀ y ∈ M ∩ N, ∃ u ∈ W, Ψ (u, 0) = y) :
    IsSheetAt M (Ψ (u₀, 0)) := by
  sorry

/-- **The candidates as patches.** Let the candidates be finitely many patches
`σ j '' D j`, each compact. Take a point of one patch that is inside that patch's domain, on
no other patch, and passed by its own patch once only, where the patch is regular (it
thickens to a map `Ψ` with an invertible derivative). There the candidates have a window:
the image under `Ψ` of a small box, with the images of the box's halves for its sides. So
the cuts need only hold the patches' own borders, the points that lie on two patches, the
points a patch passes twice, and the points where a patch is not regular. -/
theorem exists_twoSided_of_patches {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V}
    (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ContinuousOn (σ j) (D j)) {i : ι} {u₀ : V}
    (hinj : ∀ w ∈ D i, σ i w = σ i u₀ → w = u₀) (hu₀ : u₀ ∈ interior (D i))
    (hsep : ∀ j, j ≠ i → σ i u₀ ∉ σ j '' D j) {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hΨσ : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) = σ i u) :
    ∃ ρ r : ℝ, 0 < ρ ∧ 0 < r ∧
      TwoSided (⋃ j, σ j '' D j) (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (0 : ℝ) r))
        (Ψ '' (Metric.ball u₀ ρ ×ˢ Ioo (-r) (0 : ℝ))) := by
  sorry

/-- **The candidates as patches: a sheet.** Under the same hypotheses the candidates are a
single two-sided sheet at the point. -/
theorem isSheetAt_of_patches {ι : Type*} [Finite ι] {σ : ι → V → E} {D : ι → Set V}
    (hD : ∀ j, IsCompact (D j)) (hσ : ∀ j, ContinuousOn (σ j) (D j)) {i : ι} {u₀ : V}
    (hinj : ∀ w ∈ D i, σ i w = σ i u₀ → w = u₀) (hu₀ : u₀ ∈ interior (D i))
    (hsep : ∀ j, j ≠ i → σ i u₀ ∉ σ j '' D j) {Ψ : V × ℝ → E} {Ψ' : (V × ℝ) ≃L[ℝ] E}
    (hΨ : HasStrictFDerivAt Ψ (Ψ' : V × ℝ →L[ℝ] E) (u₀, 0))
    (hΨσ : ∀ᶠ u in 𝓝 u₀, Ψ (u, 0) = σ i u) :
    IsSheetAt (⋃ j, σ j '' D j) (σ i u₀) := by
  sorry

end Regular


end BRep
