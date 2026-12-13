import Mathlib.Topology.Connected.Clopen
import Mathlib.Topology.MetricSpace.Thickening
import Mathlib.Algebra.BigOperators.Group.Finset.Basic

/-!
# Two cuts that lie along each other

Near a point of three faces their three crossings may run from one node to another within a
tolerance of each other. Laid as two cuts of one face they bound nothing between them. Here:
one of the two may stand for both. What the one cut parts stays parted with the other beside
it, what is joined clear of the two is joined either way, and a closed shell stays closed when
edges are taken as one.
-/

open Set

namespace BRep

section Cuts

variable {E : Type*}

/-- Two points one cut parts are parted by it and any other beside it. -/
theorem parted_of_parted [TopologicalSpace E] {D A B : Set E} {x y : E}
    (h : y ∉ connectedComponentIn (D \ A) x) : y ∉ connectedComponentIn (D \ (A ∪ B)) x :=
  fun hy => h (connectedComponentIn_mono x (sdiff_subset_sdiff_right subset_union_left) hy)

/-- Two points joined within the face clear of a cut by more than `r` are joined with a second
cut laid within `r` of the first, and without it. -/
theorem joined_of_clear [PseudoEMetricSpace E] {D A B S : Set E} {r : ℝ} {x y : E}
    (hB : B ⊆ Metric.cthickening r A) (hS : IsPreconnected S) (hD : S ⊆ D)
    (hclear : Disjoint S (Metric.cthickening r A)) (hx : x ∈ S) (hy : y ∈ S) :
    y ∈ connectedComponentIn (D \ (A ∪ B)) x ∧ y ∈ connectedComponentIn (D \ A) x := by
  have hboth : S ⊆ D \ (A ∪ B) := fun z hz => ⟨hD hz, fun h => disjoint_left.mp hclear hz
    (h.elim (fun a => Metric.self_subset_cthickening A a) (fun b => hB b))⟩
  exact ⟨hS.subset_connectedComponentIn hx hboth hy,
    hS.subset_connectedComponentIn hx (hboth.trans (sdiff_subset_sdiff_right subset_union_left)) hy⟩

end Cuts

section Shell

variable {Piece Edge Edge' G : Type*} [AddCommMonoid G] [Fintype Edge] [DecidableEq Edge']

/-- What a piece runs along an edge, where `f` says which edges are taken as one. -/
def taken (f : Edge → Edge') (d : Piece → Edge → G) (p : Piece) (e' : Edge') : G :=
  ∑ e with f e = e', d p e

/-- **Taking edges as one opens nothing**: pieces that close about every edge close about every
edge after. -/
theorem closed_taken (f : Edge → Edge') {d : Piece → Edge → G} {s : Finset Piece}
    (h : ∀ e, ∑ p ∈ s, d p e = 0) (e' : Edge') : ∑ p ∈ s, taken f d p e' = 0 := by
  unfold taken
  rw [Finset.sum_comm]
  exact Finset.sum_eq_zero fun e _ => h e

end Shell

end BRep
