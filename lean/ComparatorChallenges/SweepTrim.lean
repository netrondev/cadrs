import Mathlib

/-! The trim of a smooth sweep: the statements of `BRep/SweepTrim.lean`. -/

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

/-! The statements of `BRep/SweepTrim.lean`. -/


open Set Topology Filter

/-- A function on an open interval whose second derivative is nowhere negative is least
where its derivative is zero. -/
theorem le_of_deriv_eq_zero_of_deriv2_nonneg {f : ℝ → ℝ} {a b τ : ℝ} (hτ : τ ∈ Ioo a b)
    (hf : DifferentiableOn ℝ f (Ioo a b)) (hf' : DifferentiableOn ℝ (deriv f) (Ioo a b))
    (h2 : ∀ t ∈ Ioo a b, 0 ≤ deriv (deriv f) t) (h1 : deriv f τ = 0) {t : ℝ}
    (ht : t ∈ Ioo a b) : f τ ≤ f t := by
  sorry

section General

variable {X : Type*} [TopologicalSpace X] {G : X → ℝ → ℝ}

/-- **A contact that is convex in time has not folded.** Along `P` near `x`, every point has
an instant in a window about `t₀` at which its distance from the solid is level and not
negative, and through the window the distance's second derivative in time is not negative.
Then no instant in the window holds a point of `P` near `x` strictly inside.
With `P` a piece of a sheet the level instant is the piece's own, where the distance is
zero. With `P` a collar it is the instant the solid comes nearest the collar's point, where
the distance is positive. -/
theorem unfolded_of_convex {P : Set X} {x : X} {t₀ : Icc (0 : ℝ) 1} {a b : ℝ}
    (hab : (t₀ : ℝ) ∈ Ioo a b)
    (hconv : ∀ᶠ y in 𝓝[P] x, ∃ τ ∈ Ioo a b, 0 ≤ G y τ ∧ deriv (G y) τ = 0 ∧
      DifferentiableOn ℝ (G y) (Ioo a b) ∧ DifferentiableOn ℝ (deriv (G y)) (Ioo a b) ∧
      ∀ t ∈ Ioo a b, 0 ≤ deriv (deriv (G y)) t) :
    Unfolded (onInterval G) P t₀ x := by
  sorry

/-- **A contact with positive exposure has not folded.** Along a piece `P` whose points
have their contacts at instants `τ` that vary continuously, at a point where the second
derivative in time of the solid's distance is positive, the contact has not folded. -/
theorem unfolded_of_exposure_pos {P : Set X} {x : X} {τ : X → Icc (0 : ℝ) 1}
    (hτ : ContinuousWithinAt τ P x)
    (hlevel : ∀ᶠ y in 𝓝[P] x, 0 ≤ G y (τ y) ∧ deriv (G y) (τ y) = 0)
    (hd1 : ∀ y t, DifferentiableAt ℝ (G y) t)
    (hd2 : ∀ y t, DifferentiableAt ℝ (deriv (G y)) t)
    (hc2 : ContinuousAt (fun p : X × ℝ => deriv (deriv (G p.1)) p.2) (x, (τ x : ℝ)))
    (hpos : 0 < deriv (deriv (G x)) (τ x)) : Unfolded (onInterval G) P (τ x) x := by
  sorry

/-- A cap at the motion's start has not folded where the solid's distance does not fall
through the first instants. -/
theorem unfolded_start_of_monotone {P : Set X} {x : X} {ε : ℝ} (hε : 0 < ε)
    (hmono : ∀ᶠ y in 𝓝[P] x, 0 ≤ G y 0 ∧ MonotoneOn (G y) (Icc 0 ε)) :
    Unfolded (onInterval G) P ⟨0, left_mem_Icc.2 zero_le_one⟩ x := by
  sorry

/-- A cap at the motion's end has not folded where the solid's distance does not rise
through the last instants. -/
theorem unfolded_end_of_antitone {P : Set X} {x : X} {ε : ℝ} (hε : 0 < ε)
    (hanti : ∀ᶠ y in 𝓝[P] x, 0 ≤ G y 1 ∧ AntitoneOn (G y) (Icc (1 - ε) 1)) :
    Unfolded (onInterval G) P ⟨1, right_mem_Icc.2 zero_le_one⟩ x := by
  sorry

/-- **A cap at the start that the solid is leaving has not folded.** Along a piece whose
points have their contacts at instants `τ` that vary continuously, at a point of the start
cap where the solid's distance is rising. -/
theorem unfolded_start_of_deriv_pos {P : Set X} {x : X} {τ : X → Icc (0 : ℝ) 1}
    (hτ : ContinuousWithinAt τ P x) (hτx : (τ x : ℝ) = 0)
    (hcontact : ∀ y ∈ P, ContactAt G y (τ y))
    (hd1 : ∀ y t, DifferentiableAt ℝ (G y) t)
    (hc1 : ContinuousAt (fun p : X × ℝ => deriv (G p.1) p.2) (x, 0))
    (hpos : 0 < deriv (G x) 0) : Unfolded (onInterval G) P (τ x) x := by
  sorry

/-- **A cap at the end that the solid is coming to has not folded.** Along a piece whose
points have their contacts at instants `τ` that vary continuously, at a point of the end cap
where the solid's distance is falling. -/
theorem unfolded_end_of_deriv_neg {P : Set X} {x : X} {τ : X → Icc (0 : ℝ) 1}
    (hτ : ContinuousWithinAt τ P x) (hτx : (τ x : ℝ) = 1)
    (hcontact : ∀ y ∈ P, ContactAt G y (τ y))
    (hd1 : ∀ y t, DifferentiableAt ℝ (G y) t)
    (hc1 : ContinuousAt (fun p : X × ℝ => deriv (G p.1) p.2) (x, 1))
    (hneg : deriv (G x) 1 < 0) : Unfolded (onInterval G) P (τ x) x := by
  sorry

/-- **The trim of a sweep, by witnesses.** The candidate sheets (the contact set) are cut
along a set `C` that holds every crossing of them, into pieces `P i`. Each piece has a
connected collar `Q i` beside it that meets no candidate sheet and lies out of the solid at
the piece's own instants, and a witness `w i` in the collar. Off `C`, the sweep's boundary
is exactly the pieces whose witness is strictly out of the solid at every instant. -/
theorem trim_sweptI_correct (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {ι : Type*} (C : Set X) (P Q : ι → Set X)
    (τ : ι → X → Icc (0 : ℝ) 1) (w : ι → X)
    (hC : crossingSet G ⊆ C)
    (hcover : contactSet G \ C ⊆ ⋃ i, P i)
    (htouch : ∀ i, ∀ x ∈ P i, G x (τ i x) = 0)
    (hQ : ∀ i, IsPreconnected (Q i))
    (hclear : ∀ i, Disjoint (Q i) (contactSet G))
    (hadj : ∀ i, P i ⊆ closure (Q i))
    (hout : ∀ i, ∀ x ∈ P i, x ∉ C → Unfolded (onInterval G) (Q i) (τ i x) x)
    (hw : ∀ i, w i ∈ Q i) :
    frontier (sweptI G) \ C =
      (⋃ i ∈ {i | ∀ t ∈ Icc (0 : ℝ) 1, 0 < G (w i) t}, P i) \ C := by
  sorry

/-- **The trim of a sweep, regular pieces.** The candidate sheets are cut along a set `C`
that holds every crossing of them, into connected pieces `P i` clear of `C`, on which the
contact has not folded and the solid's lobe fills no neighbourhood of a point. Off `C`, the
sweep's boundary is exactly the pieces with one point that the solid holds strictly inside
at no instant: one point of a piece tells for all of it. -/
theorem trim_sweptI_regular (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {ι : Type*} (C : Set X) (P : ι → Set X)
    (τ : ι → X → Icc (0 : ℝ) 1)
    (hC : crossingSet G ⊆ C)
    (hcover : contactSet G \ C ⊆ ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i)) (hPC : ∀ i, Disjoint (P i) C)
    (htouch : ∀ i, ∀ x ∈ P i, G x (τ i x) = 0)
    (hfold : ∀ i, ∀ x ∈ P i, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) →
      Unfolded (onInterval G) (P i) (τ i x) x)
    (hout : ∀ i, ∀ x ∈ P i, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) →
      Outward (onInterval G) (τ i x) x) :
    frontier (sweptI G) \ C =
      ⋃ i ∈ {i | ∃ x ∈ P i, ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t}, P i := by
  sorry

end General

section Outward

variable {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] [TopologicalSpace T]
  {F : E → T → ℝ}

/-- A point no member holds strictly inside, from which a step along `n` takes every member
near `τ` strictly farther: its lobe fills no neighbourhood of it. -/
theorem outward_of_increasing {x : E} {τ : T} (hx : ∀ t, 0 ≤ F x t) (n : E) {W : Set T}
    (hW : W ∈ 𝓝 τ) (hinc : ∀ᶠ ε in 𝓝[>] (0 : ℝ), ∀ t ∈ W, F x t < F (x + ε • n) t) :
    Outward F τ x := by
  sorry

/-- **A regular face has an outside.** A point no member holds strictly inside, with a
direction `n` along which every member near `τ` has slope at least `c > 0` over a short
step: its lobe fills no neighbourhood of it. For a solid with a smooth face there, `n` is
the face's normal at the instant of contact. -/
theorem outward_of_deriv_pos {x : E} {τ : T} (hx : ∀ t, 0 ≤ F x t) (n : E) {W : Set T}
    (hW : W ∈ 𝓝 τ) {ε₀ c : ℝ} (hε₀ : 0 < ε₀) (hc : 0 < c)
    (hcont : ∀ t ∈ W, ContinuousOn (fun s : ℝ => F (x + s • n) t) (Icc 0 ε₀))
    (hdiff : ∀ t ∈ W, DifferentiableOn ℝ (fun s : ℝ => F (x + s • n) t) (Ioo 0 ε₀))
    (hder : ∀ t ∈ W, ∀ s ∈ Ioo 0 ε₀, c ≤ deriv (fun s : ℝ => F (x + s • n) t) s) :
    Outward F τ x := by
  sorry

end Outward

section Smooth

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {G : E → ℝ → ℝ}

/-- Where a candidate sheet has no normal: the contacts at which the solid's distance has no
slope in space. -/
def flatSet (G : E → ℝ → ℝ) : Set E :=
  {x | ∃ t ∈ Icc (0 : ℝ) 1, ContactAt G x t ∧ fderiv ℝ (fun y => G y t) x = 0}

/-- **A sheet with a normal has an outside.** At a point the solid holds strictly inside at
no instant, where the solid's distance has a slope in space at the instant `τ`, the solid's
lobe fills no neighbourhood of the point. -/
theorem outward_of_fderiv_ne_zero {x : E} {τ : Icc (0 : ℝ) 1}
    (hx : ∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t)
    (hdx : ∀ y t, DifferentiableAt ℝ (fun z => G z t) y)
    (hcx : Continuous fun p : E × ℝ => fderiv ℝ (fun z => G z p.2) p.1)
    (hne : fderiv ℝ (fun z => G z τ) x ≠ 0) : Outward (onInterval G) τ x := by
  sorry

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

/-- **One probe tells for a regular piece of a sweep.** From one point `x` of a regular
piece, a straight probe runs to a witness `w`, meeting no candidate sheet after it leaves
`x`, and leaving `x` out of the solid at the instants near the point's own. If the solid is
strictly away from the witness at every instant, the whole piece is on the sweep's
boundary; if the solid holds the witness at some instant, the whole piece is inside. -/
theorem sweptI_piece_probe (hG : Continuous (Function.uncurry G))
    (hdiff : ∀ x t, DifferentiableAt ℝ (G x) t) {P : Set E} (τ : E → Icc (0 : ℝ) 1)
    (hP : IsPreconnected P) (htouch : ∀ x ∈ P, G x (τ x) = 0)
    (hcross : Disjoint P (crossingSet G))
    (hfold : ∀ x ∈ P, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) → Unfolded (onInterval G) P (τ x) x)
    (hout : ∀ x ∈ P, (∀ t ∈ Icc (0 : ℝ) 1, 0 ≤ G x t) → Outward (onInterval G) (τ x) x)
    {x w : E} (hx : x ∈ P)
    (hclear : ∀ s ∈ Ioc (0 : ℝ) 1, x + s • (w - x) ∉ contactSet G)
    (hprobe : Unfolded (onInterval G) ((fun s : ℝ => x + s • (w - x)) '' Ioc 0 1) (τ x) x) :
    ((∀ t ∈ Icc (0 : ℝ) 1, 0 < G w t) → P ⊆ frontier (sweptI G)) ∧
      ((∃ t ∈ Icc (0 : ℝ) 1, G w t ≤ 0) → P ⊆ interior (sweptI G)) := by
  sorry

end Smooth


end BRep
