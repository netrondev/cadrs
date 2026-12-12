/-
The trim, and what it is proved to give.

The contact set is cut along curves that hold every crease, into pieces. Beside each piece,
on the side its own instants leave open, lies a collar clear of every sheet, and one point
of the collar, the piece's witness, is asked whether the sweep holds it. The piece is kept
where it does not. Off the cuts, what is kept is exactly the sweep's boundary.
-/
module

public import Sweep.Trim

@[expose] public section

namespace Sweep

open Set Topology

variable {E T : Type*} [TopologicalSpace E] [TopologicalSpace T]

/-- A piece of the contact set as the trim decides it. -/
structure Piece (g : E → T → ℝ) where
  /-- The piece's points. -/
  pts : Set E
  /-- The instant at which the body touches each of them. -/
  inst : E → T
  /-- A set beside the piece, on the side its own instants leave open. -/
  collar : Set E
  /-- The point of the collar that is asked whether the sweep holds it. -/
  witness : E
  touch : ∀ x ∈ pts, g x (inst x) = 0
  conn : IsPreconnected collar
  clear : Disjoint collar (skin g)
  beside : pts ⊆ closure collar
  opens : ∀ x ∈ pts, OpenAt g collar (inst x) x
  mem : witness ∈ collar

/-- A piece is kept where its witness is clear of the sweep. -/
def Piece.Kept {g : E → T → ℝ} (p : Piece g) : Prop := p.witness ∉ swept g

variable [CompactSpace T] {g : E → T → ℝ}

/-- A piece that is kept is on the sweep's boundary, all of it. -/
theorem Piece.subset_frontier (p : Piece g) (hg : Continuous (Function.uncurry g))
    (hk : p.Kept) : p.pts ⊆ frontier (swept g) :=
  subset_frontier_of_collar hg p.conn p.clear p.beside
    (fun x hx => ⟨p.inst x, (p.touch x hx).le⟩) p.mem hk

/-- A piece that is dropped is buried, all of it off the cuts. -/
theorem Piece.subset_buried (p : Piece g) (hg : Continuous (Function.uncurry g)) {C : Set E}
    (hC : crease g ⊆ C) (hk : ¬ p.Kept) : p.pts \ C ⊆ buried g := by
  refine subset_buried_of_collar hg p.inst p.conn p.clear
    (sdiff_subset.trans p.beside) (fun x hx hb t ht => ?_) (fun x hx => p.opens x hx.1) p.mem
    (not_not.mp hk)
  by_contra hne
  exact hx.2 (hC ⟨hb, t, p.inst x, hne, ht, p.touch x hx.1⟩)

/-- **The trim.** Cut along a set `C` that holds every crease, into pieces that hold what
is left of the sweep's boundary. Off `C`, the boundary is exactly the pieces whose witness
is clear of the sweep. -/
theorem trim_eq_frontier (hg : Continuous (Function.uncurry g)) {C : Set E}
    (hC : crease g ⊆ C) {ι : Type*} (p : ι → Piece g)
    (hcover : frontier (swept g) \ C ⊆ ⋃ i, (p i).pts) :
    frontier (swept g) \ C = (⋃ i ∈ {i | (p i).Kept}, (p i).pts) \ C := by
  apply Subset.antisymm
  · rintro x ⟨hx, hxC⟩
    obtain ⟨i, hi⟩ := mem_iUnion.mp (hcover ⟨hx, hxC⟩)
    have hkept : (p i).Kept := by
      by_contra hk
      exact hx.2 (buried_subset_interior (continuous_at_instant hg)
        ((p i).subset_buried hg hC hk ⟨hi, hxC⟩))
    exact ⟨mem_iUnion₂.mpr ⟨i, hkept, hi⟩, hxC⟩
  · rintro x ⟨hx, hxC⟩
    obtain ⟨i, hi, hxi⟩ := mem_iUnion₂.mp hx
    exact ⟨(p i).subset_frontier hg hi hxi, hxC⟩

/-- The pieces need hold only the skin off the cuts: the contact set holds all of it. -/
theorem trim_eq_frontier_of_skin (hg : Continuous (Function.uncurry g)) {C : Set E}
    (hC : crease g ⊆ C) {ι : Type*} (p : ι → Piece g)
    (hcover : skin g \ C ⊆ ⋃ i, (p i).pts) :
    frontier (swept g) \ C = (⋃ i ∈ {i | (p i).Kept}, (p i).pts) \ C :=
  trim_eq_frontier hg hC p fun _ hx => hcover ⟨frontier_swept_subset_skin hg hx.1, hx.2⟩

end Sweep
