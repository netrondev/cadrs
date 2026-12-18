import Mathlib

/-! Runs: the spans of time that hold a point: the statements of `BRep/Exec/Spans.lean`. -/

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

/-! The statements of `BRep/Exec/Spans.lean`. -/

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

/-- One step of the walk, written out. -/
theorem spansFrom_succ (n : ℕ) (t : K) (inside : Bool) (count riding : ℕ) :
    spansFrom next still rides dip g b (n + 1) t inside count riding =
      if b ≤ t then some count
      else if rides < (if still |g t| then riding + 1 else 0) then none
      else if inside then
        if dip < g (min b (next t |g t|)) then
          spansFrom next still rides dip g b n (min b (next t |g t|)) false count
            (if still |g t| then riding + 1 else 0)
        else
          spansFrom next still rides dip g b n (min b (next t |g t|)) true count
            (if still |g t| then riding + 1 else 0)
      else
        if g (min b (next t |g t|)) < -dip then
          spansFrom next still rides dip g b n (min b (next t |g t|)) true (count + 1)
            (if still |g t| then riding + 1 else 0)
        else
          spansFrom next still rides dip g b n (min b (next t |g t|)) false count
            (if still |g t| then riding + 1 else 0) := by
  sorry

/-- The count does not fall. -/
theorem le_of_spansFrom :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ),
      spansFrom next still rides dip g b n t inside count riding = some c → count ≤ c := by
  sorry

variable [IsStrictOrderedRing K]

/-- While the walk counts no span, no instant it passes over holds the point deeper than
twice `dip` and what a step can lose. -/
theorem spansFrom_zero {ρ ε : K} (hρ : ρ ≤ 1) (hε : 0 ≤ ε) (hdip : 0 ≤ dip)
    (hstep : ∀ t s, t ≤ s → s ≤ next t |g t| → |g s - g t| ≤ max (ρ * |g t|) ε) :
    ∀ (n : ℕ) (t : K) (riding : ℕ), -dip ≤ g t →
      spansFrom next still rides dip g b n t false 0 riding = some 0 →
      ∀ s ∈ Icc t b, -(2 * dip + ε) ≤ g s := by
  sorry

/-- **A count of zero.** Where a step loses no more of the point's distance than the share
`ρ` of it, or `ε`, a walk that counts no span passed over no instant that holds the point
deeper than `2 * dip + ε`. -/
theorem spans_zero {ρ ε : K} (hρ : ρ ≤ 1) (hε : 0 ≤ ε) (hdip : 0 ≤ dip)
    (hstep : ∀ t s, t ≤ s → s ≤ next t |g t| → |g s - g t| ≤ max (ρ * |g t|) ε) {fuel : ℕ}
    (h : spans next still rides dip g a b fuel = some 0) :
    ∀ s ∈ Icc a b, -(2 * dip + ε) ≤ g s := by
  sorry

/-- A walk whose count has gone up found an instant that holds the point. -/
theorem spansFrom_pos (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d) :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ), t ≤ b →
      spansFrom next still rides dip g b n t inside count riding = some c → count < c →
      ∃ s ∈ Icc t b, g s < 0 := by
  sorry

/-- **A count above zero.** A walk that counts a span found an instant that holds the point
within the body. -/
theorem spans_pos (hab : a ≤ b) (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d) {c fuel : ℕ}
    (h : spans next still rides dip g a b fuel = some (c + 1)) : ∃ s ∈ Icc a b, g s < 0 := by
  sorry

/-- With a least step above zero that is never `still`, the walk ends: in as many steps as
that step goes into the time left, and one more. -/
theorem spansFrom_ends {σ : K} (hσ : 0 < σ) (hnext : ∀ t d, t + σ ≤ next t d)
    (hstill : ∀ d, still d = false) :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding : ℕ), b - t ≤ n * σ →
      spansFrom next still rides dip g b (n + 1) t inside count riding ≠ none := by
  sorry

/-- **The walk ends.** With a least step `σ` above zero that is never `still`, the walk
ends from any fuel above the number of such steps in the motion's time. -/
theorem spans_ends [FloorSemiring K] {σ : K} (hσ : 0 < σ) (hnext : ∀ t d, t + σ ≤ next t d)
    (hstill : ∀ d, still d = false) {fuel : ℕ} (hfuel : ⌈(b - a) / σ⌉₊ < fuel) :
    spans next still rides dip g a b fuel ≠ none := by
  sorry

/-- The spans the walk counts from an instant on, each with an instant that holds the
point deeper than `dip`, and between each two an instant at which the point is farther out
than `dip`. -/
theorem spansFrom_witnesses (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d) :
    ∀ (n : ℕ) (t : K) (inside : Bool) (count riding c : ℕ), t ≤ b →
      spansFrom next still rides dip g b n t inside count riding = some c →
      ∃ l : List K, count + l.length = c ∧ (∀ s ∈ l, s ∈ Icc t b ∧ g s < -dip) ∧
        l.IsChain (fun s s' => ∃ u, s < u ∧ u < s' ∧ dip < g u) ∧
        (inside = true → ∀ s ∈ l.head?, ∃ u, t ≤ u ∧ u < s ∧ dip < g u) := by
  sorry

/-- **The spans one by one.** A walk that counts `c` spans passed, in order, `c` instants
that hold the point within the body, and between each two of them an instant at which the
point is farther out of the body than `dip`. -/
theorem spans_witnesses (hab : a ≤ b) (hdip : 0 ≤ dip) (hmono : ∀ t d, t ≤ next t d)
    {c fuel : ℕ} (h : spans next still rides dip g a b fuel = some c) :
    ∃ l : List K, l.length = c ∧ (∀ s ∈ l, s ∈ Icc a b ∧ g s < 0) ∧
      l.IsChain fun s s' => ∃ u, s < u ∧ u < s' ∧ dip < g u := by
  sorry

/-- **The step.** Where the point's distance out of the body changes no faster
than `L`, a step of the share `ρ` of that distance over `L`, and no shorter than `σ`, goes
forward and loses no more of the distance than its share `ρ`, or `L * σ`. -/
theorem stepBound_of_lipschitz {L : NNReal} (hL : 0 < L) {σ ρ : ℝ} (hσ : 0 ≤ σ) {g : ℝ → ℝ}
    (hg : LipschitzWith L g) :
    (∀ t d : ℝ, t ≤ t + max σ (ρ * d / L)) ∧
      ∀ t s : ℝ, t ≤ s → s ≤ t + max σ (ρ * |g t| / L) →
        |g s - g t| ≤ max (ρ * |g t|) (L * σ) := by
  sorry

variable {E : Type*}

/-- A walk that counts no span tells that no instant holds the point deeper than
`2 * dip + ε`: the point is not within the sweep of the body shrunk by that much. -/
theorem not_mem_buried_of_spans {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {next : ℝ → ℝ → ℝ}
    {still : ℝ → Bool} {rides : ℕ} {dip ρ ε : ℝ} (hρ : ρ ≤ 1) (hε : 0 ≤ ε) (hdip : 0 ≤ dip)
    (hstep : ∀ t s, t ≤ s → s ≤ next t |g x t| → |g x s - g x t| ≤ max (ρ * |g x t|) ε)
    {fuel : ℕ} (h : spans next still rides dip (g x) a b fuel = some 0) :
    x ∉ buried fun x (t : Icc a b) => g x t + (2 * dip + ε) := by
  sorry

/-- The same for that step: the point is not within the sweep of the body shrunk
by `2 * dip + L * σ`. -/
theorem not_mem_buried_of_spans_lipschitz {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {L : NNReal}
    (hL : 0 < L) {σ ρ dip : ℝ} (hσ : 0 ≤ σ) (hρ : ρ ≤ 1) (hdip : 0 ≤ dip)
    (hg : LipschitzWith L (g x)) {still : ℝ → Bool} {rides fuel : ℕ}
    (h : spans (fun t d => t + max σ (ρ * d / L)) still rides dip (g x) a b fuel = some 0) :
    x ∉ buried fun x (t : Icc a b) => g x t + (2 * dip + L * σ) := by
  sorry

/-- A walk that counts a span tells that an instant holds the point within the body. -/
theorem mem_buried_of_spans {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {next : ℝ → ℝ → ℝ}
    {still : ℝ → Bool} {rides : ℕ} {dip : ℝ} (hab : a ≤ b) (hdip : 0 ≤ dip)
    (hmono : ∀ t d, t ≤ next t d) {c fuel : ℕ}
    (h : spans next still rides dip (g x) a b fuel = some (c + 1)) :
    x ∈ buried fun x (t : Icc a b) => g x t := by
  sorry

/-- A walk that counts a span tells that the point is in the sweep. -/
theorem mem_swept_of_spans {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {next : ℝ → ℝ → ℝ}
    {still : ℝ → Bool} {rides : ℕ} {dip : ℝ} (hab : a ≤ b) (hdip : 0 ≤ dip)
    (hmono : ∀ t d, t ≤ next t d) {c fuel : ℕ}
    (h : spans next still rides dip (g x) a b fuel = some (c + 1)) :
    x ∈ swept fun x (t : Icc a b) => g x t := by
  sorry

/-- The walk run over `ℚ` goes as the walk over `ℝ` does. -/
theorem spansFrom_cast {nextq : ℚ → ℚ → ℚ} {nextr : ℝ → ℝ → ℝ} {stillq : ℚ → Bool}
    {stillr : ℝ → Bool} {gq : ℚ → ℚ} {gr : ℝ → ℝ} (hnext : ∀ t d : ℚ, nextr t d = nextq t d)
    (hstill : ∀ d : ℚ, stillr d = stillq d) (hg : ∀ q : ℚ, gr q = gq q) (rides : ℕ)
    (dip b : ℚ) :
    ∀ (n : ℕ) (t : ℚ) (inside : Bool) (count riding : ℕ),
      spansFrom nextr stillr rides (dip : ℝ) gr (b : ℝ) n (t : ℝ) inside count riding =
        spansFrom nextq stillq rides dip gq b n t inside count riding := by
  sorry

/-- **The walk over the rationals is the walk over the reals.** What is run over `ℚ` is
what the theorems over `ℝ` are about. -/
theorem spans_cast {nextq : ℚ → ℚ → ℚ} {nextr : ℝ → ℝ → ℝ} {stillq : ℚ → Bool}
    {stillr : ℝ → Bool} {gq : ℚ → ℚ} {gr : ℝ → ℝ} (hnext : ∀ t d : ℚ, nextr t d = nextq t d)
    (hstill : ∀ d : ℚ, stillr d = stillq d) (hg : ∀ q : ℚ, gr q = gq q) (rides : ℕ)
    (dip a b : ℚ) (fuel : ℕ) :
    spans nextr stillr rides (dip : ℝ) gr (a : ℝ) (b : ℝ) fuel =
      spans nextq stillq rides dip gq a b fuel := by
  sorry

end Exec

end BRep
