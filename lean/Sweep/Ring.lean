module

public import Sweep.Fold
public import Sweep.Boundary
public import Mathlib.Analysis.Convex.Topology

/-!
# A face across a ring of open edges

Where two sheets' crossing runs nearer their edge than the sheets' fit it is not found, and the
pieces on either side of it stop at the edges about it: a closed ring of edges of one face each
(`boundary` of the pieces there are). One face with those edges the other way round closes
them (`closed_across`). It is no guess where it lies: with a point of the sweep one way off
each of its points and a point out of the sweep the other way, both within `r`, the sweep's
boundary passes between the two, within `r` of it (`frontier_near_of_between`).
-/

@[expose] public section

namespace Sweep

open Finset

/-- **One face across the ring closes the shell.** -/
theorem closed_across {Piece Edge G : Type*} [AddCommGroup G] [DecidableEq Piece]
    {d : Piece → Edge → G} {s : Finset Piece} {a : Piece} (ha : a ∉ s)
    (h : d a = -boundary d s) : boundary d (insert a s) = 0 := by
  unfold boundary at *
  rw [sum_insert ha, h, neg_add_cancel]

/-- **An edge in two parts leaves the shell closed.** The edges `Edge'` are the old ones with
each in its parts (`whole` takes a part to the edge it is of), and every piece runs along a
part as it did along the whole: nothing open before is open after, and the other way round. -/
theorem closed_split {Piece Edge Edge' G : Type*} [AddCommGroup G]
    {d : Piece → Edge → G} {s : Finset Piece} {whole : Edge' → Edge}
    (hw : Function.Surjective whole) :
    boundary (fun p e => d p (whole e)) s = 0 ↔ boundary d s = 0 := by
  have key : boundary (fun p e => d p (whole e)) s = boundary d s ∘ whole := by
    funext e
    simp [boundary, Finset.sum_apply]
  rw [key]
  constructor
  · intro h
    funext e
    obtain ⟨e', rfl⟩ := hw e
    exact congrFun h e'
  · intro h
    rw [h]
    rfl

/-- **The boundary passes between a point in and a point out.** -/
theorem frontier_near_of_between {E : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]
    {S : Set E} {p a b : E} {r : ℝ} (ha : a ∈ S) (hb : b ∉ S) (hpa : dist a p ≤ r)
    (hpb : dist b p ≤ r) : ∃ x ∈ frontier S, dist x p ≤ r := by
  have hseg : segment ℝ a b ⊆ Metric.closedBall p r :=
    (convex_closedBall p r).segment_subset (Metric.mem_closedBall.mpr hpa)
      (Metric.mem_closedBall.mpr hpb)
  have hc : IsPreconnected (segment ℝ a b) := (convex_segment a b).isPreconnected
  obtain ⟨x, hx, hf⟩ : (segment ℝ a b ∩ frontier S).Nonempty := by
    by_contra hne
    have hdis : Disjoint (segment ℝ a b) (frontier S) :=
      Set.disjoint_iff_inter_eq_empty.mpr (Set.not_nonempty_iff_eq_empty.mp hne)
    have hin := hc.subset_or_subset isOpen_interior (isOpen_compl_iff.mpr isClosed_closure)
      (Set.disjoint_left.mpr fun x hx hx' => hx' (subset_closure (interior_subset hx)))
      (fun x hx => by
        by_cases h : x ∈ interior S
        · exact Or.inl h
        · exact Or.inr fun hcl => Set.disjoint_left.mp hdis hx ⟨hcl, h⟩)
    rcases hin with h | h
    · exact hb (interior_subset (h (right_mem_segment ℝ a b)))
    · exact h (left_mem_segment ℝ a b) (subset_closure ha)
  exact ⟨x, hf, Metric.mem_closedBall.mp (hseg hx)⟩

/-- The same of the sweep: held at some instant one way, bare at all of them the other. -/
theorem swept_frontier_near {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]
    {g : E → T → ℝ} {p a b : E} {r : ℝ} (ha : a ∈ swept g) (hb : b ∉ swept g)
    (hpa : dist a p ≤ r) (hpb : dist b p ≤ r) : ∃ x ∈ frontier (swept g), dist x p ≤ r :=
  frontier_near_of_between ha hb hpa hpb

end Sweep
