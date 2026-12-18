import Mathlib

/-! The walk through time: the statements of `BRep/Walk.lean`. -/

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

/-! The statements of `BRep/Walk.lean`. -/


open Set

section Rigid

variable {E T : Type*} [PseudoMetricSpace E]

/-- A solid, told by how far out of it each point is, carried by a rigid motion: the point's
distance out of the solid at an instant is that of the point brought back into the solid's
frame. -/
def outside (f : E → ℝ) (place : T → E ≃ᵢ E) (x : E) (t : T) : ℝ :=
  f ((place t).symm x)

/-- The sweep of a rigid motion is the union of the solid's places. -/
theorem swept_outside (f : E → ℝ) (place : T → E ≃ᵢ E) :
    swept (outside f place) = ⋃ t, place t '' {y | f y ≤ 0} := by
  sorry

end Rigid

/-- The motion cut down to its span of time. -/
abbrev during {E : Type*} (g : E → ℝ → ℝ) (a b : ℝ) : E → Icc a b → ℝ := fun x t => g x t

/-- From an instant at which a point is out of the body it stays out for as long as it
takes to move that far. -/
theorem pos_of_near {L : NNReal} {g : ℝ → ℝ} (hg : LipschitzWith L g) {t s : ℝ}
    (h : L * |s - t| < g t) : 0 < g s := by
  sorry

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

/-- A walk that ends out of the body passed over no dip into it deeper than its least step
allows: none at all where the least step is zero. -/
theorem walk_true {L : NNReal} (hL : 0 < L) {σ ρ : ℝ} (hσ : 0 ≤ σ) (hρ : ρ < 1) {g : ℝ → ℝ}
    (hg : LipschitzWith L g) {b : ℝ} :
    ∀ (n : ℕ) (t : ℝ), walk L σ ρ g b n t = some true → ∀ s ∈ Icc t b, -(L * σ) < g s := by
  sorry

/-- A walk that ends at an instant holding the point found one. -/
theorem walk_false {L σ ρ : ℝ} (hσ : 0 ≤ σ) {g : ℝ → ℝ} {b : ℝ} :
    ∀ (n : ℕ) (t : ℝ), t ≤ b → walk L σ ρ g b n t = some false → ∃ s ∈ Icc t b, g s ≤ 0 := by
  sorry

/-- With a least step above zero the walk ends: in as many steps as that step goes into
the time left, and one more. -/
theorem walk_ends {L σ ρ : ℝ} (hσ : 0 < σ) {g : ℝ → ℝ} {b : ℝ} :
    ∀ (n : ℕ) (t : ℝ), b - t ≤ n * σ → walk L σ ρ g b (n + 1) t ≠ none := by
  sorry

variable {E : Type*}

/-- A walk from the motion's start that ends out of the body, with no least step, tells
that the point is clear of the sweep. -/
theorem not_mem_swept_of_walk {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {L : NNReal} (hL : 0 < L)
    {ρ : ℝ} (hρ : ρ < 1) (hg : LipschitzWith L (g x)) {n : ℕ}
    (h : walk L 0 ρ (g x) b n a = some true) :
    x ∉ swept fun x (t : Icc a b) => g x t := by
  sorry

/-- A walk from the motion's start that ends at an instant holding the point tells that the
point is in the sweep. -/
theorem mem_swept_of_walk {g : E → ℝ → ℝ} {a b : ℝ} {x : E} {L σ ρ : ℝ} (hσ : 0 ≤ σ)
    (hab : a ≤ b) {n : ℕ} (h : walk L σ ρ (g x) b n a = some false) :
    x ∈ swept fun x (t : Icc a b) => g x t := by
  sorry

/-- A body's distance function changes along a point's path through the body's frame no
faster than the point moves: the rate the walk steps by. -/
theorem outside_lipschitz_time [PseudoMetricSpace E] {K v : NNReal} {f : E → ℝ}
    (hf : LipschitzWith K f) (place : ℝ → E ≃ᵢ E) (x : E)
    (hv : LipschitzWith v fun t => (place t).symm x) :
    LipschitzWith (K * v) fun t => outside f place x t := by
  sorry

/-- **The probe test, run.** A walk over the instants `[0, 1]` that ends out of the solid
tells that the point is not in the sweep. -/
theorem notMem_sweptI_of_walk {G : E → ℝ → ℝ} {x : E} {L : NNReal} (hL : 0 < L) {ρ : ℝ}
    (hρ : ρ < 1) (hg : LipschitzWith L (G x)) {n : ℕ}
    (h : walk L 0 ρ (G x) 1 n 0 = some true) : x ∉ sweptI G := by
  sorry

/-- A walk over the instants `[0, 1]` that ends at an instant holding the point tells that
the point is in the sweep. -/
theorem mem_sweptI_of_walk {G : E → ℝ → ℝ} {x : E} {L σ ρ : ℝ} (hσ : 0 ≤ σ) {n : ℕ}
    (h : walk L σ ρ (G x) 1 n 0 = some false) : x ∈ sweptI G := by
  sorry

/-- With no least step the walk still ends where the point keeps a margin from the solid:
each step is at least the share `ρ` of the margin over the rate. -/
theorem walk_ends_of_margin {L ρ m : ℝ} (hL : 0 < L) (hρ : 0 < ρ) {g : ℝ → ℝ}
    {b : ℝ} : ∀ (n : ℕ) (t : ℝ), b - t ≤ n * (ρ * m / L) → (∀ s ∈ Icc t b, m ≤ g s) →
      walk L 0 ρ g b (n + 1) t ≠ none := by
  sorry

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


end BRep
