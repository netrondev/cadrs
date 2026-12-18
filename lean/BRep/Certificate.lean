/-
Finite certificates for the tests the trim makes of a point: that the solid is strictly away
from it at every instant, and that a whole ball about it is out of the sweep or within it.
A kernel that evaluates the solid's distance at finitely many instants, with a bound on how
fast it changes, decides the trim's tests by these.
-/
import BRep.Contact

namespace BRep

open Set Topology

/-- **A witness is out, by finitely many evaluations.** If the solid's distance from a point
changes in time no faster than `L`, and every instant is within reach of a sampled instant
`s` at which the distance is more than `L` times the gap, the solid is strictly away from
the point at every instant. -/
theorem pos_of_lipschitz_samples {g : ℝ → ℝ} {L : ℝ}
    (hL : ∀ s t, |g s - g t| ≤ L * |s - t|) (S : Set ℝ)
    (hcover : ∀ t ∈ Icc (0 : ℝ) 1, ∃ s ∈ S, L * |s - t| < g s) :
    ∀ t ∈ Icc (0 : ℝ) 1, 0 < g t := by
  intro t ht
  obtain ⟨s, -, hs⟩ := hcover t ht
  have h := (abs_le.1 (hL s t)).2
  linarith

variable {X : Type*} [PseudoMetricSpace X] {G : X → ℝ → ℝ} {K r : ℝ}

/-- **A ball out of the sweep, by its centre.** If the solid's distance changes in space no
faster than `K`, and at every instant it is more than `K r` at the centre, the ball of
radius `r` about the centre meets the sweep nowhere. -/
theorem ball_disjoint_sweptI (hK0 : 0 ≤ K) (hK : ∀ x y t, |G x t - G y t| ≤ K * dist x y)
    {w : X} (hw : ∀ t ∈ Icc (0 : ℝ) 1, K * r < G w t) :
    Disjoint (Metric.ball w r) (sweptI G) := by
  rw [Set.disjoint_left]
  rintro y hy ⟨t, ht, hle⟩
  have h1 := (abs_le.1 (hK w y t)).2
  have h2 : dist w y < r := by
    rw [dist_comm]
    exact Metric.mem_ball.1 hy
  have h3 : K * dist w y ≤ K * r := mul_le_mul_of_nonneg_left h2.le hK0
  linarith [hw t ht]

/-- **A ball within the sweep, by its centre.** If the solid's distance changes in space no
faster than `K`, and at one instant it is below `-K r` at the centre, the ball of radius `r`
about the centre is in the sweep's interior: no point of it is on the sweep's boundary. -/
theorem ball_subset_interior_sweptI (hG : Continuous (Function.uncurry G)) (hK0 : 0 ≤ K)
    (hK : ∀ x y t, |G x t - G y t| ≤ K * dist x y) {w : X} {t : ℝ}
    (ht : t ∈ Icc (0 : ℝ) 1) (hw : G w t < -(K * r)) :
    Metric.ball w r ⊆ interior (sweptI G) := by
  intro y hy
  rw [sweptI_eq_swept]
  refine buried_subset_interior_swept (continuous_onInterval hG) ⟨⟨t, ht⟩, ?_⟩
  have h1 := (abs_le.1 (hK y w t)).2
  have h2 : dist y w < r := Metric.mem_ball.1 hy
  have h3 : K * dist y w ≤ K * r := mul_le_mul_of_nonneg_left h2.le hK0
  show G y t < 0
  linarith

/-! ### Certificates for the cuts -/

/-- **Two boxes that cannot meet.** If the image of one box stays within `ρ₁` of a point,
the image of another within `ρ₂` of a second point, and the two points are further apart
than `ρ₁ + ρ₂`, the two images share no point: no crossing of the two patches lies on this
pair of boxes. -/
theorem disjoint_image_of_far {V₁ V₂ E : Type*} [PseudoMetricSpace E] {σ₁ : V₁ → E}
    {σ₂ : V₂ → E} {Q₁ : Set V₁} {Q₂ : Set V₂} {c₁ c₂ : E} {ρ₁ ρ₂ : ℝ}
    (h₁ : ∀ u ∈ Q₁, dist (σ₁ u) c₁ ≤ ρ₁) (h₂ : ∀ w ∈ Q₂, dist (σ₂ w) c₂ ≤ ρ₂)
    (hfar : ρ₁ + ρ₂ < dist c₁ c₂) : Disjoint (σ₁ '' Q₁) (σ₂ '' Q₂) := by
  rw [Set.disjoint_left]
  rintro _ ⟨u, hu, rfl⟩ ⟨w, hw, he⟩
  have h3 : dist (σ₁ u) c₂ ≤ ρ₂ := by
    rw [← he]
    exact h₂ w hw
  have h4 : dist c₁ (σ₁ u) ≤ ρ₁ := by
    rw [dist_comm]
    exact h₁ u hu
  linarith [dist_triangle c₁ (σ₁ u) c₂]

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
  rintro x ⟨⟨u, hu, rfl⟩, ⟨w, hw, he⟩⟩
  obtain ⟨a, ha⟩ := mem_iUnion.1 (hc₁ hu)
  obtain ⟨b, hb⟩ := mem_iUnion.1 (hc₂ hw)
  have hR : (a, b) ∈ R := by
    by_contra hno
    exact Set.disjoint_left.1 (hex a b hno) ⟨u, ha, rfl⟩ ⟨w, hb, he⟩
  exact mem_iUnion₂.2 ⟨(a, b), hR, u, ha, rfl⟩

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
  have hK : IsCompact ((D₁ ×ˢ D₂) \ N) := (h₁.prod h₂).diff hN
  have hc : ContinuousOn (fun p : V₁ × V₂ => dist (σ₁ p.1) (σ₂ p.2)) ((D₁ ×ˢ D₂) \ N) :=
    continuous_dist.comp_continuousOn
      ((hσ₁.comp continuousOn_fst
          fun (p : V₁ × V₂) (hp : p ∈ (D₁ ×ˢ D₂) \ N) => hp.1.1).prodMk
        (hσ₂.comp continuousOn_snd
          fun (p : V₁ × V₂) (hp : p ∈ (D₁ ×ˢ D₂) \ N) => hp.1.2))
  rcases ((D₁ ×ˢ D₂) \ N).eq_empty_or_nonempty with he | hne
  · refine ⟨1, one_pos, fun u hu w hw _ => by_contra fun hno => ?_⟩
    have h : (u, w) ∈ (D₁ ×ˢ D₂) \ N := ⟨⟨hu, hw⟩, hno⟩
    rw [he] at h
    exact h
  · obtain ⟨p, hp, hmin⟩ := hK.exists_isMinOn hne hc
    refine ⟨dist (σ₁ p.1) (σ₂ p.2), dist_pos.2 fun h => hp.2 (hsub _ hp.1.1 _ hp.1.2 h), ?_⟩
    intro u hu w hw hd
    by_contra hno
    have h : (u, w) ∈ (D₁ ×ˢ D₂) \ N := ⟨⟨hu, hw⟩, hno⟩
    exact absurd (hmin h) (not_le.2 hd)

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
  rintro ⟨u, w⟩ ⟨hu, hw⟩
  refine hε u (hQ₁ hu) w (hQ₂ hw) ?_
  have h3 := dist_triangle4 (σ₁ u) c₁ c₂ (σ₂ w)
  have h4 := h₂ w hw
  rw [dist_comm] at h4
  linarith [h₁ u hu]

end BRep
