/-
The sweep's boundary lies in its skin.

A point of the boundary is touched by the body at some instant and held within it at none:
that instant is where its distance out of the body is least over the whole motion. This is
the fact the trim keeps a piece by.
-/
module

public import Sweep.Basic

@[expose] public section

namespace Sweep

open Set

variable {E T : Type*}

/-- A motion that is continuous is continuous in the point at each instant. -/
theorem continuous_at_instant [TopologicalSpace E] [TopologicalSpace T] {g : E → T → ℝ}
    (hg : Continuous (Function.uncurry g)) (t : T) : Continuous fun x => g x t :=
  hg.comp (Continuous.prodMk continuous_id continuous_const)

/-- What the body holds within itself is open. -/
theorem isOpen_buried [TopologicalSpace E] {g : E → T → ℝ}
    (hg : ∀ t, Continuous fun x => g x t) : IsOpen (buried g) := by
  have h : buried g = ⋃ t, (fun x => g x t) ⁻¹' Iio 0 := by
    ext x
    simp [buried]
  rw [h]
  exact isOpen_iUnion fun t => isOpen_Iio.preimage (hg t)

/-- What is buried is inside the sweep. -/
theorem buried_subset_interior [TopologicalSpace E] {g : E → T → ℝ}
    (hg : ∀ t, Continuous fun x => g x t) : buried g ⊆ interior (swept g) :=
  interior_maximal (buried_subset_swept g) (isOpen_buried hg)

/-- The sweep through a compact span of time is closed. -/
theorem isClosed_swept [TopologicalSpace E] [TopologicalSpace T] [CompactSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) : IsClosed (swept g) := by
  have h : swept g = Prod.fst '' (Function.uncurry g ⁻¹' Iic 0) := by
    ext x
    simp [swept]
  rw [h]
  exact isClosedMap_fst_of_compactSpace _ (isClosed_Iic.preimage hg)

/-- The sweep's boundary lies in its skin: each of its points is touched by the body and
held within it at no instant. -/
theorem frontier_swept_subset_skin [TopologicalSpace E] [TopologicalSpace T] [CompactSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) : frontier (swept g) ⊆ skin g := by
  intro x hx
  have hcont := continuous_at_instant hg
  rw [skin_eq]
  refine ⟨?_, fun hb => hx.2 (buried_subset_interior hcont hb)⟩
  have := hx.1
  rwa [(isClosed_swept hg).closure_eq] at this

/-- The sweep's boundary is the part of its skin that points clear of the sweep come up
to. -/
theorem frontier_swept_eq [TopologicalSpace E] [TopologicalSpace T] [CompactSpace T]
    {g : E → T → ℝ} (hg : Continuous (Function.uncurry g)) :
    frontier (swept g) = skin g ∩ closure (swept g)ᶜ := by
  apply Subset.antisymm
  · intro x hx
    refine ⟨frontier_swept_subset_skin hg hx, ?_⟩
    rw [frontier_eq_closure_inter_closure] at hx
    exact hx.2
  · rintro x ⟨hs, hc⟩
    rw [frontier_eq_closure_inter_closure]
    exact ⟨subset_closure (skin_subset_swept g hs), hc⟩

/-- A point whose own instant is not where its distance out of the body is least nearby has
folded in: it is buried. -/
theorem buried_of_not_isLocalMin [TopologicalSpace T] {g : E → T → ℝ} {x : E} {t : T}
    (ht : g x t = 0) (hfold : ¬ IsLocalMin (g x) t) : x ∈ buried g := by
  rw [← not_bare_iff]
  intro hb
  exact hfold (Filter.Eventually.of_forall fun s => by simpa [ht] using hb s)

end Sweep
