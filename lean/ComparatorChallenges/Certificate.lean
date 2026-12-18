import Mathlib

/-! Finite certificates: the statements of `BRep/Certificate.lean`. -/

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

/-! The statements of `BRep/Certificate.lean`. -/


open Set Topology

/-- **A witness is out, by finitely many evaluations.** If the solid's distance from a point
changes in time no faster than `L`, and every instant is within reach of a sampled instant
`s` at which the distance is more than `L` times the gap, the solid is strictly away from
the point at every instant. -/
theorem pos_of_lipschitz_samples {g : ℝ → ℝ} {L : ℝ}
    (hL : ∀ s t, |g s - g t| ≤ L * |s - t|) (S : Set ℝ)
    (hcover : ∀ t ∈ Icc (0 : ℝ) 1, ∃ s ∈ S, L * |s - t| < g s) :
    ∀ t ∈ Icc (0 : ℝ) 1, 0 < g t := by
  sorry

variable {X : Type*} [PseudoMetricSpace X] {G : X → ℝ → ℝ} {K r : ℝ}

/-- **A ball out of the sweep, by its centre.** If the solid's distance changes in space no
faster than `K`, and at every instant it is more than `K r` at the centre, the ball of
radius `r` about the centre meets the sweep nowhere. -/
theorem ball_disjoint_sweptI (hK0 : 0 ≤ K) (hK : ∀ x y t, |G x t - G y t| ≤ K * dist x y)
    {w : X} (hw : ∀ t ∈ Icc (0 : ℝ) 1, K * r < G w t) :
    Disjoint (Metric.ball w r) (sweptI G) := by
  sorry

/-- **A ball within the sweep, by its centre.** If the solid's distance changes in space no
faster than `K`, and at one instant it is below `-K r` at the centre, the ball of radius `r`
about the centre is in the sweep's interior: no point of it is on the sweep's boundary. -/
theorem ball_subset_interior_sweptI (hG : Continuous (Function.uncurry G)) (hK0 : 0 ≤ K)
    (hK : ∀ x y t, |G x t - G y t| ≤ K * dist x y) {w : X} {t : ℝ}
    (ht : t ∈ Icc (0 : ℝ) 1) (hw : G w t < -(K * r)) :
    Metric.ball w r ⊆ interior (sweptI G) := by
  sorry

/-- **Two boxes that cannot meet.** If the image of one box stays within `ρ₁` of a point,
the image of another within `ρ₂` of a second point, and the two points are further apart
than `ρ₁ + ρ₂`, the two images share no point: no crossing of the two patches lies on this
pair of boxes. -/
theorem disjoint_image_of_far {V₁ V₂ E : Type*} [PseudoMetricSpace E] {σ₁ : V₁ → E}
    {σ₂ : V₂ → E} {Q₁ : Set V₁} {Q₂ : Set V₂} {c₁ c₂ : E} {ρ₁ ρ₂ : ℝ}
    (h₁ : ∀ u ∈ Q₁, dist (σ₁ u) c₁ ≤ ρ₁) (h₂ : ∀ w ∈ Q₂, dist (σ₂ w) c₂ ≤ ρ₂)
    (hfar : ρ₁ + ρ₂ < dist c₁ c₂) : Disjoint (σ₁ '' Q₁) (σ₂ '' Q₂) := by
  sorry

/-- **A search by exclusion misses no crossing.** Cover each of two patches by boxes, and
let `R` hold every pair of boxes not shown unable to meet. Then every crossing is on the
first patch over a box that is in some pair of `R`: that union is a region, which a kernel
holds as a list of boxes, and the crossings are all within it. It has area, so it is where
to look for the cut and not the cut itself (see `Arrangement.isBRep_probes`, whose cuts must
be thin). -/
theorem inter_image_subset_unexcluded {V₁ V₂ E κ₁ κ₂ : Type*} {σ₁ : V₁ → E} {σ₂ : V₂ → E}
    {D₁ : Set V₁} {D₂ : Set V₂} {Q₁ : κ₁ → Set V₁} {Q₂ : κ₂ → Set V₂}
    (hc₁ : D₁ ⊆ ⋃ a, Q₁ a) (hc₂ : D₂ ⊆ ⋃ b, Q₂ b) (R : Set (κ₁ × κ₂))
    (hex : ∀ a b, (a, b) ∉ R → Disjoint (σ₁ '' Q₁ a) (σ₂ '' Q₂ b)) :
    σ₁ '' D₁ ∩ σ₂ '' D₂ ⊆ ⋃ p ∈ R, σ₁ '' Q₁ p.1 := by
  sorry

/-- **Near misses are near crossings.** Any open set of parameter pairs that holds every
crossing of two compact patches also holds every pair of parameters whose points are closer
than some positive distance. Compactness is enough: the patches may touch, cross along a
curve or overlap. -/
theorem exists_dist_lt_mem {V₁ V₂ E : Type*} [TopologicalSpace V₁] [TopologicalSpace V₂]
    [MetricSpace E] {σ₁ : V₁ → E} {σ₂ : V₂ → E} {D₁ : Set V₁} {D₂ : Set V₂}
    (h₁ : IsCompact D₁) (h₂ : IsCompact D₂) (hσ₁ : ContinuousOn σ₁ D₁)
    (hσ₂ : ContinuousOn σ₂ D₂) {N : Set (V₁ × V₂)} (hN : IsOpen N)
    (hsub : ∀ u ∈ D₁, ∀ w ∈ D₂, σ₁ u = σ₂ w → (u, w) ∈ N) :
    ∃ ε > 0, ∀ u ∈ D₁, ∀ w ∈ D₂, dist (σ₁ u) (σ₂ w) < ε → (u, w) ∈ N := by
  sorry

/-- **Finer boxes close in on the crossings.** Let every box's image be within `ρ` of a
point, and keep a pair of boxes only when those points are within `2 ρ`. Once `4 ρ` is less
than the distance the last theorem gives for `N`, every pair of parameters in a kept pair of
boxes is in `N`. So the kept region shrinks to the crossings as the boxes do. -/
theorem kept_pairs_subset {V₁ V₂ E : Type*} [PseudoMetricSpace E] {σ₁ : V₁ → E} {σ₂ : V₂ → E}
    {D₁ : Set V₁} {D₂ : Set V₂} {N : Set (V₁ × V₂)} {ε ρ : ℝ}
    (hε : ∀ u ∈ D₁, ∀ w ∈ D₂, dist (σ₁ u) (σ₂ w) < ε → (u, w) ∈ N) (hρ : 4 * ρ < ε)
    {Q₁ : Set V₁} {Q₂ : Set V₂} (hQ₁ : Q₁ ⊆ D₁) (hQ₂ : Q₂ ⊆ D₂) {c₁ c₂ : E}
    (h₁ : ∀ u ∈ Q₁, dist (σ₁ u) c₁ ≤ ρ) (h₂ : ∀ w ∈ Q₂, dist (σ₂ w) c₂ ≤ ρ)
    (hkeep : dist c₁ c₂ ≤ 2 * ρ) : Q₁ ×ˢ Q₂ ⊆ N := by
  sorry


end BRep
