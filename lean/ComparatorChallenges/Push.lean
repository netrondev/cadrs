import Mathlib

/-! A worked sweep of a solid with corners: the statements of `BRep/Push.lean`. -/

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

/-! The statements of `BRep/Push.lean`. -/

namespace Push

open Set Topology Filter

/-- The unit square. -/
def B : Set (ℝ × ℝ) := Icc (0 : ℝ) 1 ×ˢ Icc (0 : ℝ) 1

/-- The push: half the square's width along the first axis. -/
noncomputable def v : ℝ × ℝ := (1 / 2, 0)

/-- Where a point of space sits in the square's own frame at the instant `t`. -/
noncomputable def back (t : ℝ) (x : ℝ × ℝ) : ℝ × ℝ := x - t • v

/-- Where a point of the square is at the instant `t`. -/
noncomputable def forth (t : ℝ) (y : ℝ × ℝ) : ℝ × ℝ := y + t • v

/-- What the square sweeps. -/
noncomputable def S : Set (ℝ × ℝ) := sweep B back

theorem back_fst (t : ℝ) (x : ℝ × ℝ) : (back t x).1 = x.1 - t / 2 := by
  sorry

theorem back_snd (t : ℝ) (x : ℝ × ℝ) : (back t x).2 = x.2 := by
  sorry

theorem forth_fst (t : ℝ) (y : ℝ × ℝ) : (forth t y).1 = y.1 + t / 2 := by
  sorry

theorem forth_snd (t : ℝ) (y : ℝ × ℝ) : (forth t y).2 = y.2 := by
  sorry

theorem S_eq : S = Icc (0 : ℝ) (3 / 2) ×ˢ Icc (0 : ℝ) 1 := by
  sorry

/-- The boundary of the sweep, found directly: the outline of a rectangle. -/
theorem frontier_S :
    frontier S =
      Icc (0 : ℝ) (3 / 2) ×ˢ ({0, 1} : Set ℝ) ∪ ({0, 3 / 2} : Set ℝ) ×ˢ Icc (0 : ℝ) 1 := by
  sorry

/-- The square's four edges. -/
inductive Edge
  | left
  | right
  | bottom
  | top

/-- Each edge as a path over `[0, 1]`. -/
noncomputable def σ : Edge → ℝ → ℝ × ℝ
  | .left, u => (0, u)
  | .right, u => (1, u)
  | .bottom, u => (u, 0)
  | .top, u => (u, 1)

/-- The candidates: the uprights where an upright edge starts or ends, and the two level
lines that the corners and the level edges draw. -/
def M : Set (ℝ × ℝ) :=
  {p | (p.1 = 0 ∨ p.1 = 1 / 2 ∨ p.1 = 1 ∨ p.1 = 3 / 2) ∧ p.2 ∈ Icc (0 : ℝ) 1} ∪
    {p | (p.2 = 0 ∨ p.2 = 1) ∧ p.1 ∈ Icc (0 : ℝ) (3 / 2)}

/-- A level edge stays on its level line, wherever it is and whenever. -/
theorem level_any {c : ℝ} (hc : c = 0 ∨ c = 1) {u t : ℝ} (hu : u ∈ Icc (0 : ℝ) 1)
    (ht : t ∈ Icc (0 : ℝ) 1) : forth t ((u, c) : ℝ × ℝ) ∈ M := by
  sorry

/-- An upright edge at the start. -/
theorem upright_start {c : ℝ} (hc : c = 0 ∨ c = 1) {u : ℝ} (hu : u ∈ Icc (0 : ℝ) 1) :
    forth 0 ((c, u) : ℝ × ℝ) ∈ M := by
  sorry

/-- An upright edge at the end. -/
theorem upright_end {c : ℝ} (hc : c = 0 ∨ c = 1) {u : ℝ} (hu : u ∈ Icc (0 : ℝ) 1) :
    forth 1 ((c, u) : ℝ × ℝ) ∈ M := by
  sorry

/-- The track of an upright edge's end point (a corner of the square). -/
theorem upright_track {c : ℝ} (hc : c = 0 ∨ c = 1) {u t : ℝ}
    (hu : u ∈ frontier (Icc (0 : ℝ) 1)) (ht : t ∈ Icc (0 : ℝ) 1) :
    forth t ((c, u) : ℝ × ℝ) ∈ M := by
  sorry

/-- The linear part of an upright edge's place: `(u, t) ↦ (t / 2, u)`. -/
noncomputable def L : (ℝ × ℝ) ≃L[ℝ] (ℝ × ℝ) :=
  LinearEquiv.toContinuousLinearEquiv
    { toFun := fun p => (p.2 / 2, p.1)
      invFun := fun q => (q.2, 2 * q.1)
      map_add' := fun p q =>
        Prod.ext (by show (p.2 + q.2) / 2 = p.2 / 2 + q.2 / 2; ring) rfl
      map_smul' := fun c p =>
        Prod.ext (by show c * p.2 / 2 = c * (p.2 / 2); ring) rfl
      left_inv := fun p => Prod.ext rfl (by show 2 * (p.2 / 2) = p.2; ring)
      right_inv := fun q => Prod.ext (by show 2 * q.1 / 2 = q.1; ring) rfl }

/-- An upright edge's place has an invertible derivative everywhere: it has no envelope. -/
theorem hasStrictFDerivAt_upright (c : ℝ) (p : ℝ × ℝ) :
    HasStrictFDerivAt (fun q : ℝ × ℝ => forth q.2 ((c, q.1) : ℝ × ℝ))
      (L : ℝ × ℝ →L[ℝ] ℝ × ℝ) p := by
  sorry

theorem criticalSet_upright (c : ℝ) (K : Set (ℝ × ℝ)) :
    criticalSet (fun q : ℝ × ℝ => forth q.2 ((c, q.1) : ℝ × ℝ)) K = ∅ := by
  sorry

theorem continuous_back : Continuous fun p : (ℝ × ℝ) × ℝ => back p.2 p.1 := by
  sorry

theorem isOpenMap_back (t : ℝ) : IsOpenMap (back t) := by
  sorry

theorem isClosed_B : IsClosed B := by
  sorry

theorem regular_B : B ⊆ closure (interior B) := by
  sorry

/-- **The candidates.** Every boundary point of the sweep is on one of the six lines, by
the theorem on swept faces applied to the square's four edges: an upright edge gives its
place at the start and at the end and the tracks of its two end points, and has no
envelope; a level edge slides along itself and is its own envelope. -/
theorem candidates : frontier S ⊆ M := by
  sorry

/-- The cuts: the eight points where an upright meets a level line. -/
def C : Set (ℝ × ℝ) :=
  {p | (p.1 = 0 ∨ p.1 = 1 / 2 ∨ p.1 = 1 ∨ p.1 = 3 / 2) ∧ (p.2 = 0 ∨ p.2 = 1)}

/-- An upright open segment at the abscissa `c`. -/
def upright (c : ℝ) : Set (ℝ × ℝ) := {p | p.1 = c ∧ p.2 ∈ Ioo (0 : ℝ) 1}

/-- A level open segment at the height `c`, between the abscissas `a` and `b`. -/
def level (c a b : ℝ) : Set (ℝ × ℝ) := {p | p.2 = c ∧ p.1 ∈ Ioo a b}

/-- The ten pieces: four uprights, three thirds of the bottom, three thirds of the top. -/
inductive Piece
  | u0 | u1 | u2 | u3 | b0 | b1 | b2 | t0 | t1 | t2
  deriving DecidableEq

/-- The pieces as sets. -/
noncomputable def P : Piece → Set (ℝ × ℝ)
  | .u0 => upright 0
  | .u1 => upright (1 / 2)
  | .u2 => upright 1
  | .u3 => upright (3 / 2)
  | .b0 => level 0 0 (1 / 2)
  | .b1 => level 0 (1 / 2) 1
  | .b2 => level 0 1 (3 / 2)
  | .t0 => level 1 0 (1 / 2)
  | .t1 => level 1 (1 / 2) 1
  | .t2 => level 1 1 (3 / 2)

theorem isPreconnected_upright (c : ℝ) : IsPreconnected (upright c) := by
  sorry

theorem isPreconnected_level (c a b : ℝ) : IsPreconnected (level c a b) := by
  sorry

/-- The gaps between neighbouring uprights hold no upright. -/
theorem gap {a b : ℝ}
    (h : (a = 0 ∧ b = 1 / 2) ∨ (a = 1 / 2 ∧ b = 1) ∨ (a = 1 ∧ b = 3 / 2)) :
    Ioo a b ⊆ Icc (0 : ℝ) (3 / 2) ∧
      ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2 := by
  sorry

theorem upright_subset {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2) :
    upright c ⊆ M \ C := by
  sorry

theorem level_subset {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2) :
    level c a b ⊆ M \ C := by
  sorry

theorem isPreconnected_P (i : Piece) : IsPreconnected (P i) := by
  sorry

theorem P_subset (i : Piece) : P i ⊆ M \ C := by
  sorry

/-- Cut at the eight points, the candidates are the ten pieces. -/
theorem cover : M \ C = ⋃ i, P i := by
  sorry

/-- The chart for an upright: along it, and across it. -/
noncomputable def chartU (c : ℝ) (q : ℝ × ℝ) : ℝ × ℝ := (c + q.2, q.1)

/-- The chart for a level line: along it, and across it. -/
noncomputable def chartL (c : ℝ) (q : ℝ × ℝ) : ℝ × ℝ := (q.1, c + q.2)

theorem chartU_mid (c b : ℝ) : chartU c (b, 0) = (c, b) := by
  sorry

theorem chartL_mid (c x : ℝ) : chartL c (x, 0) = (x, c) := by
  sorry

/-- The window on an upright: a strip of half-width `r` about it, and the strip's two
halves. -/
theorem twoSided_upright {c r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo (c - r) (c + r) ×ˢ Ioo (0 : ℝ) 1, p ∈ M ↔ p.1 = c) :
    TwoSided M (chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) r))
      (chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (0 : ℝ) r))
      (chartU c '' (Ioo (0 : ℝ) 1 ×ˢ Ioo (-r) (0 : ℝ))) := by
  sorry

theorem isSheetAt_upright {c r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo (c - r) (c + r) ×ˢ Ioo (0 : ℝ) 1, p ∈ M ↔ p.1 = c) :
    ∀ p ∈ upright c, IsSheetAt M p := by
  sorry

/-- The window on a level piece: a band of half-height `r` about it, and the band's two
halves. -/
theorem twoSided_level {c a b r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo a b ×ˢ Ioo (c - r) (c + r), p ∈ M ↔ p.2 = c) :
    TwoSided M (chartL c '' (Ioo a b ×ˢ Ioo (-r) r)) (chartL c '' (Ioo a b ×ˢ Ioo (0 : ℝ) r))
      (chartL c '' (Ioo a b ×ˢ Ioo (-r) (0 : ℝ))) := by
  sorry

theorem isSheetAt_level {c a b r : ℝ} (hr : 0 < r)
    (hM : ∀ p ∈ Ioo a b ×ˢ Ioo (c - r) (c + r), p ∈ M ↔ p.2 = c) :
    ∀ p ∈ level c a b, IsSheetAt M p := by
  sorry

/-- Within half a step of an upright, between the level lines, the candidates are that
upright alone. -/
theorem window_upright {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2) :
    ∀ p ∈ Ioo (c - 1 / 2) (c + 1 / 2) ×ˢ Ioo (0 : ℝ) 1, p ∈ M ↔ p.1 = c := by
  sorry

/-- Within a step of a level line, over a gap between uprights, the candidates are that
level line alone. -/
theorem window_level {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2) :
    ∀ p ∈ Ioo a b ×ˢ Ioo (c - 1) (c + 1), p ∈ M ↔ p.2 = c := by
  sorry

theorem isSheetAt_P (i : Piece) : ∀ p ∈ P i, IsSheetAt M p := by
  sorry

theorem isClosed_S : IsClosed S := by
  sorry

theorem regular_S : S ⊆ closure (interior S) := by
  sorry

/-- Whether a point is in the sweep. This is the one test the trim asks of the solid. -/
theorem mem_S_iff (x y : ℝ) :
    ((x, y) : ℝ × ℝ) ∈ S ↔ (0 ≤ x ∧ x ≤ 3 / 2) ∧ (0 ≤ y ∧ y ≤ 1) := by
  sorry

theorem upright_nonempty (c : ℝ) : ((c, 1 / 2) : ℝ × ℝ) ∈ upright c := by
  sorry

theorem level_nonempty (c : ℝ) {a b : ℝ} (hab : a < b) :
    (((a + b) / 2, c) : ℝ × ℝ) ∈ level c a b := by
  sorry

/-- An upright is settled by two probes, a quarter step to either side of its middle. -/
theorem upright_decided {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2) :
    (upright c ⊆ frontier S ∧
        (((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S)) ∨
      (Disjoint (upright c) (frontier S) ∧
        ¬ (((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S)) := by
  sorry

/-- A level piece is settled by two probes, half a step above and below its middle. -/
theorem level_decided {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hab : a < b)
    (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2) :
    (level c a b ⊆ frontier S ∧
        ((((a + b) / 2, c + 1 / 2) : ℝ × ℝ) ∈ S ↔ (((a + b) / 2, c - 1 / 2) : ℝ × ℝ) ∉ S)) ∨
      (Disjoint (level c a b) (frontier S) ∧
        ¬ ((((a + b) / 2, c + 1 / 2) : ℝ × ℝ) ∈ S ↔
          (((a + b) / 2, c - 1 / 2) : ℝ × ℝ) ∉ S)) := by
  sorry

/-- A kept upright: the sweep holds one probe and not the other. -/
theorem upright_kept {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2)
    (hpar : ((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S) :
    ∃ x ∈ upright c, x ∈ frontier S := by
  sorry

/-- A dropped upright: the sweep holds both probes. -/
theorem upright_dropped {c : ℝ} (hc : c = 0 ∨ c = 1 / 2 ∨ c = 1 ∨ c = 3 / 2)
    (hpar : ¬ (((c + 1 / 4, 1 / 2) : ℝ × ℝ) ∈ S ↔ ((c - 1 / 4, 1 / 2) : ℝ × ℝ) ∉ S)) :
    ¬ ∃ x ∈ upright c, x ∈ frontier S := by
  sorry

/-- A kept level piece. -/
theorem level_kept {c a b : ℝ} (hc : c = 0 ∨ c = 1) (hab : a < b)
    (hin : Ioo a b ⊆ Icc (0 : ℝ) (3 / 2))
    (hgap : ∀ x ∈ Ioo a b, x ≠ 0 ∧ x ≠ 1 / 2 ∧ x ≠ 1 ∧ x ≠ 3 / 2)
    (hpar : (((a + b) / 2, c + 1 / 2) : ℝ × ℝ) ∈ S ↔ (((a + b) / 2, c - 1 / 2) : ℝ × ℝ) ∉ S) :
    ∃ x ∈ level c a b, x ∈ frontier S := by
  sorry

/-- A piece has a point on the boundary unless it is one of the two inner uprights. Each
case is settled by whether the sweep holds the piece's two probes. -/
theorem kept_iff (i : Piece) : (∃ x ∈ P i, x ∈ frontier S) ↔ (i ≠ .u1 ∧ i ≠ .u2) := by
  sorry

/-- **The trim by sheets, applied to a pushed square.** Off the eight cut points, the
boundary of what the square sweeps is every piece of the candidates except the two inner
uprights: the square's right edge where it started and its left edge where it stopped. The
candidates come from the square's edges, each piece is settled by whether the sweep holds
two probe points, and the sweep's boundary is nowhere assumed. -/
theorem frontier_by_sheets :
    frontier S \ C = ⋃ i ∈ {i : Piece | i ≠ .u1 ∧ i ≠ .u2}, P i := by
  sorry

/-- **The same answer, found directly.** The pieces the trim keeps are the outline of the
rectangle with its eight cut points taken out. -/
theorem frontier_by_sheets_eq_direct :
    (⋃ i ∈ {i : Piece | i ≠ .u1 ∧ i ≠ .u2}, P i) =
      (Icc (0 : ℝ) (3 / 2) ×ˢ ({0, 1} : Set ℝ) ∪ ({0, 3 / 2} : Set ℝ) ×ˢ Icc (0 : ℝ) 1) \ C := by
  sorry

end Push

end BRep
