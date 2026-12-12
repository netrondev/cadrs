/-
The sweep of a moving body, told by how far out of the body each point is at each instant.

`g x t` is the distance of the point `x` out of the body at the instant `t`: negative within
the body, zero on its boundary. The kernel's `Env::outside` is this function. Everything the
trim decides is a statement about `g`, so the theorems here hold for any body and any
motion, rigid or not.
-/
module

public import Mathlib

@[expose] public section

namespace Sweep

variable {E T : Type*}

/-- The sweep: the points the body holds at some instant. -/
def swept (g : E → T → ℝ) : Set E := {x | ∃ t, g x t ≤ 0}

/-- The points the body holds within itself at some instant. -/
def buried (g : E → T → ℝ) : Set E := {x | ∃ t, g x t < 0}

/-- A point is bare where no instant holds it within the body. -/
def Bare (g : E → T → ℝ) (x : E) : Prop := ∀ t, 0 ≤ g x t

/-- The skin: the points the body touches and never holds within itself. -/
def skin (g : E → T → ℝ) : Set E := {x | Bare g x ∧ ∃ t, g x t = 0}

/-- The creases: the bare points that two instants touch. -/
def crease (g : E → T → ℝ) : Set E :=
  {x | Bare g x ∧ ∃ s t, s ≠ t ∧ g x s = 0 ∧ g x t = 0}

theorem not_bare_iff {g : E → T → ℝ} {x : E} : ¬ Bare g x ↔ x ∈ buried g := by
  simp [Bare, buried]

theorem buried_subset_swept (g : E → T → ℝ) : buried g ⊆ swept g :=
  fun _ ⟨t, ht⟩ => ⟨t, ht.le⟩

theorem skin_subset_swept (g : E → T → ℝ) : skin g ⊆ swept g :=
  fun _ ⟨_, t, ht⟩ => ⟨t, ht.le⟩

theorem crease_subset_skin (g : E → T → ℝ) : crease g ⊆ skin g :=
  fun _ ⟨hb, _, t, _, _, ht⟩ => ⟨hb, t, ht⟩

/-- The skin is the sweep less what is buried. -/
theorem skin_eq (g : E → T → ℝ) : skin g = swept g \ buried g := by
  ext x
  constructor
  · rintro ⟨hb, t, ht⟩
    exact ⟨⟨t, ht.le⟩, fun ⟨s, hs⟩ => absurd (hb s) (not_le.mpr hs)⟩
  · rintro ⟨⟨t, ht⟩, hx⟩
    have hb : Bare g x := fun s => not_lt.mp fun hs => hx ⟨s, hs⟩
    exact ⟨hb, t, le_antisymm ht (hb t)⟩

theorem bare_iff_not_buried {g : E → T → ℝ} {x : E} : Bare g x ↔ x ∉ buried g := by
  rw [← not_bare_iff, not_not]

/-- A point of the sweep is buried or on the skin. -/
theorem swept_eq_buried_union_skin (g : E → T → ℝ) : swept g = buried g ∪ skin g := by
  ext x
  constructor
  · intro hx
    by_cases hb : x ∈ buried g
    · exact Or.inl hb
    · exact Or.inr (by rw [skin_eq]; exact ⟨hx, hb⟩)
  · rintro (h | h)
    · exact buried_subset_swept g h
    · exact skin_subset_swept g h

/-- Clear of the sweep, a point is out of the body at every instant. -/
theorem compl_swept (g : E → T → ℝ) : (swept g)ᶜ = {x | ∀ t, 0 < g x t} := by
  ext x
  constructor
  · intro h t
    exact not_le.mp fun ht => h ⟨t, ht⟩
  · rintro h ⟨t, ht⟩
    exact absurd (h t) (not_lt.mpr ht)

/-- The sweep through the instants of `W` alone. -/
def sweptOn (g : E → T → ℝ) (W : Set T) : Set E := {x | ∃ t ∈ W, g x t ≤ 0}

/-- The sweep through a span of time is the sweep of the motion cut down to it. -/
theorem sweptOn_eq_swept (g : E → T → ℝ) (W : Set T) :
    sweptOn g W = swept fun x (t : W) => g x t := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    exact ⟨⟨t, ht⟩, h⟩
  · rintro ⟨⟨t, ht⟩, h⟩
    exact ⟨t, ht, h⟩

theorem sweptOn_iUnion {ι : Type*} (g : E → T → ℝ) (W : ι → Set T) :
    sweptOn g (⋃ i, W i) = ⋃ i, sweptOn g (W i) := by
  ext x
  constructor
  · rintro ⟨t, ht, h⟩
    obtain ⟨i, hi⟩ := Set.mem_iUnion.mp ht
    exact Set.mem_iUnion.mpr ⟨i, t, hi, h⟩
  · intro hx
    obtain ⟨i, t, hi, h⟩ := Set.mem_iUnion.mp hx
    exact ⟨t, Set.mem_iUnion.mpr ⟨i, hi⟩, h⟩

/-- A bare point's touching instants are where its distance out of the body is least. -/
theorem Bare.isMinOn {g : E → T → ℝ} {x : E} (hb : Bare g x) {t : T} (ht : g x t = 0)
    (s : Set T) : IsMinOn (g x) s t :=
  fun u _ => by simpa [ht] using hb u

section Rigid

variable [PseudoMetricSpace E]

/-- A body, told by how far out of it each point is, carried by a rigid motion: the point's
distance out of the body at an instant is that of the point brought back into the body's
frame. -/
def outside (f : E → ℝ) (place : T → E ≃ᵢ E) (x : E) (t : T) : ℝ :=
  f ((place t).symm x)

/-- The sweep of a rigid motion is the union of the body's places. -/
theorem swept_outside (f : E → ℝ) (place : T → E ≃ᵢ E) :
    swept (outside f place) = ⋃ t, place t '' {y | f y ≤ 0} := by
  ext x
  constructor
  · rintro ⟨t, ht⟩
    exact Set.mem_iUnion.mpr ⟨t, (place t).symm x, ht, by simp⟩
  · intro hx
    obtain ⟨t, y, hy, rfl⟩ := Set.mem_iUnion.mp hx
    exact ⟨t, by simpa [outside] using hy⟩

end Rigid

end Sweep
