/-
A family of solids over a compact space of parameters, and its union.

Each member is `{x | F x t ≤ 0}` for a parameter `t`. Two members make a Boolean union, the
instants of a motion make a sweep, the points of a second solid make a Minkowski sum: the
union's boundary is told the same way in all of them.
-/
import Mathlib

namespace BRep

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

theorem buried_subset_swept : buried F ⊆ swept F := fun _ ⟨t, ht⟩ => ⟨t, ht.le⟩

theorem shell_subset_swept : shell F ⊆ swept F := fun _ ⟨_, t, ht⟩ => ⟨t, ht.le⟩

theorem disjoint_buried_shell : Disjoint (buried F) (shell F) :=
  Set.disjoint_left.2 fun _ ⟨t, ht⟩ ⟨h, _⟩ => absurd ht (not_lt.2 (h t))

/-- A point of the union is buried or on the shell. -/
theorem swept_eq_buried_union_shell : swept F = buried F ∪ shell F := by
  apply Subset.antisymm
  · rintro x ⟨t, ht⟩
    by_cases h : ∃ s, F x s < 0
    · exact Or.inl h
    · have h' : ∀ s, 0 ≤ F x s := fun s => not_lt.1 fun hs => h ⟨s, hs⟩
      exact Or.inr ⟨h', t, le_antisymm ht (h' t)⟩
  · rintro x (h | h)
    · exact buried_subset_swept h
    · exact shell_subset_swept h

/-- Outside the union every member is strictly away. -/
theorem compl_swept : (swept F)ᶜ = {x | ∀ t, 0 < F x t} := by
  ext x
  constructor
  · intro h t
    exact not_le.1 fun ht => h ⟨t, ht⟩
  · rintro h ⟨t, ht⟩
    exact absurd (h t) (not_lt.2 ht)

theorem not_mem_buried_iff {x : X} : x ∉ buried F ↔ ∀ t, 0 ≤ F x t := by
  constructor
  · intro h t
    exact not_lt.1 fun ht => h ⟨t, ht⟩
  · rintro h ⟨t, ht⟩
    exact absurd ht (not_lt.2 (h t))

theorem sweptOn_univ : sweptOn F univ = swept F := by
  ext x
  constructor
  · rintro ⟨t, -, ht⟩
    exact ⟨t, ht⟩
  · rintro ⟨t, ht⟩
    exact ⟨t, mem_univ t, ht⟩

theorem sweptOn_iUnion {ι : Type*} (W : ι → Set T) :
    sweptOn F (⋃ i, W i) = ⋃ i, sweptOn F (W i) := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    obtain ⟨i, hi⟩ := mem_iUnion.1 ht
    exact mem_iUnion.2 ⟨i, t, hi, h⟩
  · intro hx
    obtain ⟨i, t, hi, h⟩ := mem_iUnion.1 hx
    exact ⟨t, mem_iUnion.2 ⟨i, hi⟩, h⟩

variable [TopologicalSpace X] [TopologicalSpace T]

/-- The buried points are open. -/
theorem isOpen_buried (hF : Continuous (Function.uncurry F)) : IsOpen (buried F) := by
  have h : buried F = Prod.fst '' {p : X × T | Function.uncurry F p < 0} := by
    ext x
    constructor
    · rintro ⟨t, ht⟩
      exact ⟨(x, t), ht, rfl⟩
    · rintro ⟨⟨x', t⟩, ht, rfl⟩
      exact ⟨t, ht⟩
  rw [h]
  exact isOpenMap_fst _ (isOpen_lt hF continuous_const)

/-- Over a compact space of parameters the union is closed. -/
theorem isClosed_swept [CompactSpace T] (hF : Continuous (Function.uncurry F)) :
    IsClosed (swept F) := by
  have h : swept F = Prod.fst '' {p : X × T | Function.uncurry F p ≤ 0} := by
    ext x
    constructor
    · rintro ⟨t, ht⟩
      exact ⟨(x, t), ht, rfl⟩
    · rintro ⟨⟨x', t⟩, ht, rfl⟩
      exact ⟨t, ht⟩
  rw [h]
  exact isClosedMap_fst_of_compactSpace _ (isClosed_le hF continuous_const)

/-- A buried point is inside the union. -/
theorem buried_subset_interior_swept (hF : Continuous (Function.uncurry F)) :
    buried F ⊆ interior (swept F) :=
  interior_maximal buried_subset_swept (isOpen_buried hF)

/-- **The boundary lies on the shell.** At a point of the union's boundary no member holds
the point strictly inside, and some member touches it. -/
theorem frontier_swept_subset_shell [CompactSpace T] (hF : Continuous (Function.uncurry F)) :
    frontier (swept F) ⊆ shell F := by
  intro x hx
  have hmem : x ∈ swept F := by
    have h := frontier_subset_closure hx
    rwa [(isClosed_swept hF).closure_eq] at h
  have hx' : x ∈ closure (swept F) \ interior (swept F) := hx
  have hnb : x ∉ buried F := fun h => hx'.2 (buried_subset_interior_swept hF h)
  rw [swept_eq_buried_union_shell] at hmem
  exact hmem.resolve_left hnb

/-- The boundary is the part of the shell that points outside the union come up to. -/
theorem frontier_swept_eq [CompactSpace T] (hF : Continuous (Function.uncurry F)) :
    frontier (swept F) = shell F ∩ closure (swept F)ᶜ := by
  apply Subset.antisymm
  · intro x hx
    refine ⟨frontier_swept_subset_shell hF hx, ?_⟩
    rw [frontier_eq_closure_inter_closure] at hx
    exact hx.2
  · rintro x ⟨hs, hc⟩
    rw [frontier_eq_closure_inter_closure]
    exact ⟨subset_closure (shell_subset_swept hs), hc⟩

/-- A boundary point of a closed union of sets is a boundary point of a member that holds
it. -/
theorem frontier_iUnion_subset_of_isClosed {ι : Type*} {A : ι → Set X}
    (h : IsClosed (⋃ i, A i)) : frontier (⋃ i, A i) ⊆ ⋃ i, (A i ∩ frontier (A i)) := by
  intro x hx
  have hmem : x ∈ ⋃ i, A i := by
    have h' := frontier_subset_closure hx
    rwa [h.closure_eq] at h'
  have hx' : x ∈ closure (⋃ i, A i) \ interior (⋃ i, A i) := hx
  obtain ⟨i, hi⟩ := mem_iUnion.1 hmem
  refine mem_iUnion.2 ⟨i, hi, subset_closure hi, fun hint => hx'.2 ?_⟩
  exact interior_mono (subset_iUnion A i) hint

/-- Whether a point is on a set's boundary is told by the set near the point. -/
theorem mem_frontier_iff_of_eventuallyEq {A B : Set X} {x : X}
    (h : ∀ᶠ y in 𝓝 x, (y ∈ A ↔ y ∈ B)) : x ∈ frontier A ↔ x ∈ frontier B := by
  have hcl : ∀ {C D : Set X}, (∀ᶠ y in 𝓝 x, (y ∈ C ↔ y ∈ D)) → x ∈ closure C → x ∈ closure D := by
    intro C D hCD hC
    rw [mem_closure_iff_frequently] at hC ⊢
    exact (hC.and_eventually hCD).mono fun y hy => hy.2.1 hy.1
  have hint : ∀ {C D : Set X}, (∀ᶠ y in 𝓝 x, (y ∈ C ↔ y ∈ D)) → x ∈ interior C →
      x ∈ interior D := by
    intro C D hCD hC
    rw [mem_interior_iff_mem_nhds] at hC ⊢
    filter_upwards [hC, hCD] with y hy hyCD using hyCD.1 hy
  have h' : ∀ᶠ y in 𝓝 x, (y ∈ B ↔ y ∈ A) := h.mono fun y hy => hy.symm
  constructor
  · rintro ⟨h1, h2⟩
    exact ⟨hcl h h1, fun h3 => h2 (hint h' h3)⟩
  · rintro ⟨h1, h2⟩
    exact ⟨hcl h' h1, fun h3 => h2 (hint h h3)⟩

end BRep
