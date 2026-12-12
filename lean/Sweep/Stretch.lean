module

public import Mathlib.Topology.Connected.Basic

/-!
# The stretches of a crossing

Two cells' crossing less its nodes falls into stretches, each a connected component of it. A
trace finds a stretch from one of its points, so a crossing traced from two starts gives the
same stretch twice. These say when two found stretches are one: where they share a point. As
many stretches may run between the same two nodes as there are, so equal ends do not tell it.
-/

@[expose] public section

namespace Sweep

variable {E : Type*} [TopologicalSpace E]

/-- The stretch of the crossing `C`, less its nodes `N`, through `x`. -/
noncomputable def stretch (C N : Set E) (x : E) : Set E := connectedComponentIn (C \ N) x

/-- **Two stretches that share a point are one.** -/
theorem stretch_eq_of_mem {C N : Set E} {x y z : E} (hx : z ∈ stretch C N x)
    (hy : z ∈ stretch C N y) : stretch C N x = stretch C N y :=
  (connectedComponentIn_eq hx).trans (connectedComponentIn_eq hy).symm

/-- A traced arc, connected and off the nodes, lies whole in the stretch through any of its
points: a point of it on another stretch puts both in one. -/
theorem arc_subset_stretch {C N A : Set E} {x : E} (hA : IsPreconnected A) (hC : A ⊆ C \ N)
    (hx : x ∈ A) : A ⊆ stretch C N x :=
  hA.subset_connectedComponentIn hx hC

/-- **A stretch found twice is one cut.** Of two traced arcs, one's point on the stretch of the
other puts both on that stretch. -/
theorem same_stretch {C N A B : Set E} {a b : E} (hA : IsPreconnected A) (hAC : A ⊆ C \ N)
    (ha : a ∈ A) (hB : IsPreconnected B) (hBC : B ⊆ C \ N) (hb : b ∈ B)
    (h : a ∈ stretch C N b) : A ∪ B ⊆ stretch C N b := by
  have e : stretch C N b = stretch C N a := connectedComponentIn_eq h
  exact Set.union_subset (e ▸ arc_subset_stretch hA hAC ha) (arc_subset_stretch hB hBC hb)

end Sweep
