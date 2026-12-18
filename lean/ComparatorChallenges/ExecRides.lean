import Mathlib

/-! Runs: a walk with less patience: the statements of `BRep/Exec/Rides.lean`. -/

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

/-! The definitions of `BRep/Exec/Spans.lean`. -/

section

namespace Exec

open Set

variable {K : Type*} [Field K] [LinearOrder K]

/-- The walk from the instant `t` to the motion's end `b`, `n` steps at most. `g t` is how
far the point is out of the body at `t`, `next t d` the instant to step to from `t` where
the point is `d` from the body's boundary. `inside` tells whether the body holds the point
as far as the walk has seen: it turns true at a sample below `-dip` and false at one above
`dip`. `count` is the spans begun so far, `riding` the steps `still` in a row. `none` where
the steps run out, or more than `rides` in a row are `still`. -/
def spansFrom (next : K → K → K) (still : K → Bool) (rides : ℕ) (dip : K) (g : K → K) (b : K) :
    ℕ → K → Bool → ℕ → ℕ → Option ℕ
  | 0, _, _, _, _ => none
  | n + 1, t, inside, count, riding =>
    if b ≤ t then some count
    else
      let d := |g t|
      let riding := if still d then riding + 1 else 0
      if rides < riding then none
      else
        let t' := min b (next t d)
        let g' := g t'
        if inside then
          if dip < g' then spansFrom next still rides dip g b n t' false count riding
          else spansFrom next still rides dip g b n t' true count riding
        else
          if g' < -dip then spansFrom next still rides dip g b n t' true (count + 1) riding
          else spansFrom next still rides dip g b n t' false count riding

/-- The number of separate spans of time, from `a` to `b`, through which the body holds the
point. -/
def spans (next : K → K → K) (still : K → Bool) (rides : ℕ) (dip : K) (g : K → K) (a b : K)
    (fuel : ℕ) : Option ℕ :=
  spansFrom next still rides dip g b fuel a (decide (g a < 0)) (if g a < 0 then 1 else 0) 0

variable {next : K → K → K} {still : K → Bool} {rides : ℕ} {dip : K} {g : K → K} {a b : K}

variable [IsStrictOrderedRing K]

variable {E : Type*}

end Exec

end

/-! The statements of `BRep/Exec/Rides.lean`. -/

namespace Exec

variable {K : Type*} [Field K] [LinearOrder K]
variable {next : K → K → K} {still : K → Bool} {rides rides' : ℕ} {dip : K} {g : K → K} {a b : K}

/-- A count a walk tells, a walk with more patience tells too, from any point on. -/
theorem spansFrom_patient (h : rides ≤ rides') :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ),
      spansFrom next still rides dip g b n t inside count riding = some c →
        spansFrom next still rides' dip g b n t inside count riding = some c := by
  sorry

/-- **Patience changes no count.** What a walk tells, every more patient walk tells. -/
theorem spans_patient (h : rides ≤ rides') {fuel c : ℕ}
    (hc : spans next still rides dip g a b fuel = some c) :
    spans next still rides' dip g a b fuel = some c := by
  sorry

/-- Two walks of one point that both tell a count tell the same, whatever the patience of
each. -/
theorem spans_agree {fuel c c' : ℕ} (hc : spans next still rides dip g a b fuel = some c)
    (hc' : spans next still rides' dip g a b fuel = some c') : c = c' := by
  sorry

end Exec

end BRep
