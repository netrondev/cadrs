/-
The sweep of a solid by a motion: it is closed, its boundary is swept by the solid's
boundary, and where the solid has a smooth face the face's normal is square to the point's
velocity there (the lead is zero).
-/
import BRep.Contact

namespace BRep

open Set Topology Filter

section Sweep

variable {E : Type*} [TopologicalSpace E] {B : Set E} {ψ : ℝ → E → E}

/-- The sweep of the solid `B` by a motion over the instants `[0, 1]`. `ψ t` takes a point
of space to where it sits in the solid's own frame at the instant `t`: the solid is at
`ψ t ⁻¹' B` then. Any maps will do, turning and sliding or not. -/
def sweep (B : Set E) (ψ : ℝ → E → E) : Set E := {x | ∃ t ∈ Icc (0 : ℝ) 1, ψ t x ∈ B}

omit [TopologicalSpace E] in
theorem sweep_eq_iUnion (B : Set E) (ψ : ℝ → E → E) :
    sweep B ψ = ⋃ t ∈ Icc (0 : ℝ) 1, ψ t ⁻¹' B := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    exact mem_iUnion₂.2 ⟨t, ht, h⟩
  · intro hx
    obtain ⟨t, ht, h⟩ := mem_iUnion₂.1 hx
    exact ⟨t, ht, h⟩

omit [TopologicalSpace E] in
/-- The sweep of a solid given by a function is the sweep of that function along the
motion. -/
theorem sweep_sublevel (φ : E → ℝ) (ψ : ℝ → E → E) :
    sweep {y | φ y ≤ 0} ψ = sweptI fun x t => φ (ψ t x) :=
  rfl

/-- The sweep of a closed solid by a continuous motion is closed. -/
theorem isClosed_sweep (hB : IsClosed B) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) :
    IsClosed (sweep B ψ) := by
  have h : sweep B ψ = Prod.fst '' {p : E × Icc (0 : ℝ) 1 | ψ p.2 p.1 ∈ B} := by
    ext x
    constructor
    · rintro ⟨t, ht, h⟩
      exact ⟨(x, ⟨t, ht⟩), h, rfl⟩
    · rintro ⟨⟨x', t⟩, h, rfl⟩
      exact ⟨t, t.2, h⟩
  rw [h]
  have hc : Continuous fun p : E × Icc (0 : ℝ) 1 => ψ p.2 p.1 :=
    hψ.comp (continuous_fst.prodMk (continuous_subtype_val.comp continuous_snd))
  exact isClosedMap_fst_of_compactSpace _ (hB.preimage hc)

/-- **The sweep's boundary is swept by the solid's boundary.** Every point of it is a point
of the solid's boundary at some instant. -/
theorem frontier_sweep_subset (hB : IsClosed B) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) :
    frontier (sweep B ψ) ⊆ sweep (frontier B) ψ := by
  intro x hx
  have hmem : x ∈ sweep B ψ := by
    have h := frontier_subset_closure hx
    rwa [(isClosed_sweep hB hψ).closure_eq] at h
  have hx' : x ∈ closure (sweep B ψ) \ interior (sweep B ψ) := hx
  obtain ⟨t, ht, h⟩ := hmem
  refine ⟨t, ht, subset_closure h, fun hint => hx'.2 ?_⟩
  have hct : Continuous (ψ t) := hψ.comp (continuous_id.prodMk continuous_const)
  have hopen : IsOpen (ψ t ⁻¹' interior B) := isOpen_interior.preimage hct
  have hsub : ψ t ⁻¹' interior B ⊆ sweep B ψ := fun y hy => ⟨t, ht, interior_subset hy⟩
  exact interior_maximal hsub hopen hint

/-- **The sweep of a solid is a solid.** A closed set that is the closure of its interior,
swept by a motion of the whole space (each instant's map is open), is again the closure of
its interior: the sweep has no stray sheets or threads. -/
theorem closure_interior_sweep (hB : IsClosed B) (hreg : B ⊆ closure (interior B))
    (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) (hopen : ∀ t, IsOpenMap (ψ t)) :
    closure (interior (sweep B ψ)) = sweep B ψ := by
  apply Subset.antisymm
  · exact (closure_mono interior_subset).trans (isClosed_sweep hB hψ).closure_subset
  · rintro x ⟨t, ht, hx⟩
    have hc : Continuous (ψ t) := hψ.comp (continuous_id.prodMk continuous_const)
    have h1 : x ∈ closure (ψ t ⁻¹' interior B) :=
      (hopen t).preimage_closure_subset_closure_preimage (hreg hx)
    have h2 : ψ t ⁻¹' interior B ⊆ interior (sweep B ψ) :=
      interior_maximal (fun y hy => ⟨t, ht, interior_subset hy⟩)
        (isOpen_interior.preimage hc)
    exact closure_mono h2 h1

end Sweep

section Lead

variable {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E] {φ : E → ℝ} {ψ : ℝ → E → E}

/-- **The lead is zero.** The solid is `{y | φ y ≤ 0}`. Where it touches a point `x` of the
sweep's boundary at an instant within the motion, the slope of `φ` there (the face's normal)
is square to the velocity `v` of `x` through the solid's frame. -/
theorem lead_eq_zero (hφ : Continuous φ) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) {x : E}
    (hx : x ∈ frontier (sweep {y | φ y ≤ 0} ψ)) {t : ℝ} (ht : t ∈ Ioo (0 : ℝ) 1)
    (h0 : φ (ψ t x) = 0) {φ' : E →L[ℝ] ℝ} (hd : HasFDerivAt φ φ' (ψ t x)) {v : E}
    (hv : HasDerivAt (fun s => ψ s x) v t) : φ' v = 0 :=
  contact_interior (G := fun x t => φ (ψ t x)) (hφ.comp hψ) hx ht h0
    (hd.comp_hasDerivAt t hv)

/-- At the motion's start the point is not moving into the solid. -/
theorem lead_start (hφ : Continuous φ) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) {x : E}
    (hx : x ∈ frontier (sweep {y | φ y ≤ 0} ψ)) (h0 : φ (ψ 0 x) = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (ψ 0 x)) {v : E} (hv : HasDerivAt (fun s => ψ s x) v 0) :
    0 ≤ φ' v :=
  contact_start (G := fun x t => φ (ψ t x)) (hφ.comp hψ) hx h0 (hd.comp_hasDerivAt 0 hv)

/-- At the motion's end the point is not moving out of the solid. -/
theorem lead_end (hφ : Continuous φ) (hψ : Continuous fun p : E × ℝ => ψ p.2 p.1) {x : E}
    (hx : x ∈ frontier (sweep {y | φ y ≤ 0} ψ)) (h0 : φ (ψ 1 x) = 0) {φ' : E →L[ℝ] ℝ}
    (hd : HasFDerivAt φ φ' (ψ 1 x)) {v : E} (hv : HasDerivAt (fun s => ψ s x) v 1) :
    φ' v ≤ 0 :=
  contact_end (G := fun x t => φ (ψ t x)) (hφ.comp hψ) hx h0 (hd.comp_hasDerivAt 1 hv)

end Lead

end BRep
