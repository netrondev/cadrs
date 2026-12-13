import Mathlib

/-! Runs: a point against an extrusion: the statements of `BRep/Exec/Slide.lean`. -/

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

/-! The definitions of `BRep/Walk.lean`. -/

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

/-! The statements of `BRep/Exec/Slide.lean`. -/

namespace Exec

open Set

/-- A vector of three rationals. -/
abbrev Vec := ℚ × ℚ × ℚ

/-- The scalar product. -/
def dot (a b : Vec) : ℚ := a.1 * b.1 + a.2.1 * b.2.1 + a.2.2 * b.2.2

/-- Whether the body with the faces `(n, c)` (it holds the points `y` with `dot n y ≤ c`),
slid by `t • v` for `t` from 0 to 1, holds `x` at some instant. -/
def inSlide (faces : List (Vec × ℚ)) (v x : Vec) : Bool :=
  let r := faces.foldl
    (fun (r : ℚ × ℚ × Bool) f =>
      let a := dot f.1 v
      let b := dot f.1 x - f.2
      if a = 0 then (r.1, r.2.1, r.2.2 && decide (b ≤ 0))
      else if 0 < a then (max r.1 (b / a), r.2.1, r.2.2)
      else (r.1, min r.2.1 (b / a), r.2.2))
    (0, 1, true)
  r.2.2 && decide (r.1 ≤ r.2.1)

section Field

variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- The faces narrow a span of instants to those at which every one of them holds the
point. -/
theorem foldl_slide (v x : Vec) (t : K) (faces : List (Vec × ℚ)) :
    ∀ r r' : ℚ × ℚ × Bool,
      faces.foldl
        (fun (r : ℚ × ℚ × Bool) f =>
          let a := dot f.1 v
          let b := dot f.1 x - f.2
          if a = 0 then (r.1, r.2.1, r.2.2 && decide (b ≤ 0))
          else if 0 < a then (max r.1 (b / a), r.2.1, r.2.2)
          else (r.1, min r.2.1 (b / a), r.2.2)) r = r' →
      ((r'.2.2 = true ∧ (r'.1 : K) ≤ t ∧ t ≤ (r'.2.1 : K)) ↔
        (r.2.2 = true ∧ (r.1 : K) ≤ t ∧ t ≤ (r.2.1 : K)) ∧
          ∀ f ∈ faces, ((dot f.1 x - f.2 : ℚ) : K) ≤ t * ((dot f.1 v : ℚ) : K)) := by
  sorry

/-- The test is true exactly where an instant of the slide, in any ordered field, has
every face hold the point. -/
theorem inSlide_iff_cast (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      ∃ t : K, 0 ≤ t ∧ t ≤ 1 ∧
        ∀ f ∈ faces, ((dot f.1 x - f.2 : ℚ) : K) ≤ t * ((dot f.1 v : ℚ) : K) := by
  sorry

end Field

/-- **The test is exact.** It is true exactly where an instant of the slide has every face
hold the point. -/
theorem inSlide_iff (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      ∃ t : ℚ, 0 ≤ t ∧ t ≤ 1 ∧ ∀ f ∈ faces, dot f.1 x - f.2 ≤ t * dot f.1 v := by
  sorry

/-- A real instant does as well as a rational one. -/
theorem inSlide_iff_real (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      ∃ t : ℝ, 0 ≤ t ∧ t ≤ 1 ∧
        ∀ f ∈ faces, ((dot f.1 x - f.2 : ℚ) : ℝ) ≤ t * ((dot f.1 v : ℚ) : ℝ) := by
  sorry

/-- A rational vector among the real ones. -/
noncomputable def toReal (a : Vec) : ℝ × ℝ × ℝ := (a.1, a.2.1, a.2.2)

/-- The scalar product of real vectors. -/
def dotR (a b : ℝ × ℝ × ℝ) : ℝ := a.1 * b.1 + a.2.1 * b.2.1 + a.2.2 * b.2.2

/-- The body with the faces `(n, c)`: the points `y` with `n ⬝ y ≤ c` for every face. -/
def body (faces : List (Vec × ℚ)) : Set (ℝ × ℝ × ℝ) :=
  {y | ∀ f ∈ faces, dotR (toReal f.1) y ≤ f.2}

/-- How far a point is out of the body: the greatest of `n ⬝ y - c` over the faces, and
`-1` where there are none. -/
noncomputable def outOf : List (Vec × ℚ) → ℝ × ℝ × ℝ → ℝ
  | [], _ => -1
  | [f], y => dotR (toReal f.1) y - f.2
  | f :: fs, y => max (dotR (toReal f.1) y - f.2) (outOf fs y)

/-- The body's place at the instant `t` of the slide by `v`: moved by `t • v`. -/
noncomputable def slide (v : ℝ × ℝ × ℝ) (t : ℝ) : (ℝ × ℝ × ℝ) ≃ᵢ (ℝ × ℝ × ℝ) :=
  IsometryEquiv.addRight (t • v)

/-- The body is where the point is not out of it. -/
theorem outOf_nonpos_iff (faces : List (Vec × ℚ)) (y : ℝ × ℝ × ℝ) :
    outOf faces y ≤ 0 ↔ y ∈ body faces := by
  sorry

theorem dotR_toReal (a b : Vec) : dotR (toReal a) (toReal b) = (dot a b : ℚ) := by
  sorry

/-- A face's reach at the point brought back into the body's frame. -/
theorem dotR_slide_symm (n v x : Vec) (t : ℝ) :
    dotR (toReal n) ((slide (toReal v) t).symm (toReal x)) =
      (dot n x : ℚ) - t * (dot n v : ℚ) := by
  sorry

/-- **The test tells the sweep.** A rational point is in the sweep of the body slid by
`t • v` for `t` from 0 to 1 exactly where the test says so. -/
theorem inSlide_iff_mem_swept (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      toReal x ∈ swept (during (outside (outOf faces) (slide (toReal v))) 0 1) := by
  sorry

/-- The same in the body's places: the point is in the body moved by `t • v` for some `t`
from 0 to 1. -/
theorem inSlide_iff_mem_places (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      toReal x ∈ ⋃ t : Icc (0 : ℝ) 1, slide (toReal v) t '' body faces := by
  sorry

/-- **The test tells the extrusion.** A rational point is in the solid pushed along `v`,
as this library's `extrude` has it, exactly where the test says so. So the one question the
trim asks of a pushed convex solid, whether it holds a probe, is answered exactly. -/
theorem inSlide_iff_mem_extrude (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔ toReal x ∈ extrude (body faces) (toReal v) := by
  sorry

end Exec

end BRep
