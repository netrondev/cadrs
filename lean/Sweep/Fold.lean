module

public import Mathlib.Algebra.BigOperators.Group.Finset.Basic
public import Mathlib.Topology.MetricSpace.HausdorffDistance
public import Mathlib.Analysis.Calculus.Deriv.MeanValue
public import Mathlib.Analysis.Calculus.Deriv.Pow

/-!
# A fold taken out of a shell

Three sheets lie on one another: `A`, a strip `M` that runs back, and `B`. The strip doubles
a part `D` of `B`. Taking the strip and that part out leaves `A` and the rest of `B`, whose
edges are `B`'s and the strip's together, the one they shared gone. Here: the shell's boundary
is the same as before, so what was closed is closed still; and what is left is as near the old
sheets as twice the strip's depth. The strip need not have been kept: what is closed is the
three together.

How deep the strip is: a point of the edge is at a face's height zero, and stays there to
first order, at the instant that face touches it (`height_le`).
-/

@[expose] public section

namespace Sweep

open Finset

section Boundary

variable {Piece Edge G : Type*} [AddCommGroup G]

/-- The boundary of some pieces, each with its edges counted by the way it runs along them
(or mod 2): the sum of theirs. -/
def boundary (d : Piece → Edge → G) (s : Finset Piece) : Edge → G := ∑ p ∈ s, d p

/-- Pieces `b` and `m` made one piece `b'` that has both their edges: the boundary is the
same. An edge the two run along opposite ways is none of the new piece's. -/
theorem boundary_merge [DecidableEq Piece] {d : Piece → Edge → G} {s : Finset Piece}
    {b m b' : Piece} (hb : b ∉ s) (hm : m ∉ s) (hbm : b ≠ m) (hb' : b' ∉ s)
    (h : d b' = d b + d m) :
    boundary d (insert b' s) = boundary d (insert b (insert m s)) := by
  unfold boundary
  rw [sum_insert hb', sum_insert (by simp [hbm, hb]), sum_insert hm, h, add_assoc]

/-- So the shell is closed after if the three sheets closed it before, whether or not the
strip was one of the pieces kept. -/
theorem closed_merge [DecidableEq Piece] {d : Piece → Edge → G} {s : Finset Piece}
    {b m b' : Piece} (hb : b ∉ s) (hm : m ∉ s) (hbm : b ≠ m) (hb' : b' ∉ s)
    (h : d b' = d b + d m) (hc : boundary d (insert b (insert m s)) = 0) :
    boundary d (insert b' s) = 0 :=
  (boundary_merge hb hm hbm hb' h).trans hc

/-- The edge the strip shared with the sheet it is taken out of is gone from it. -/
theorem shared_gone {d : Piece → Edge → G} {b m b' : Piece} {e : Edge}
    (h : d b' = d b + d m) (he : d m e = -d b e) : d b' e = 0 := by
  rw [h, Pi.add_apply, he, add_neg_cancel]

/-- A part `t` taken off one piece and given to another, the two it is taken off and given to
the only ones changed: the shell's boundary is the same, and what was closed is closed. -/
theorem closed_handed [DecidableEq Piece] {d : Piece → Edge → G} {s : Finset Piece}
    {a b a' b' : Piece} {t : Edge → G} (ha : a ∉ insert b s) (hb : b ∉ s)
    (ha' : a' ∉ insert b' s) (hb' : b' ∉ s) (h : d a' = d a - t) (h' : d b' = d b + t)
    (hc : boundary d (insert a (insert b s)) = 0) :
    boundary d (insert a' (insert b' s)) = 0 := by
  rw [← hc]
  unfold boundary
  rw [sum_insert ha', sum_insert hb', sum_insert ha, sum_insert hb, h, h']
  abel

end Boundary

section Near

variable {X : Type*} [PseudoMetricSpace X] {A R D M : Set X} {r s : ℝ}

omit [PseudoMetricSpace X] in
/-- What is left is part of what was there. -/
theorem left_subset : A ∪ R ⊆ A ∪ (R ∪ D) ∪ M := fun _ hx =>
  Or.inl (hx.imp id Or.inl)

/-- Every point of the old sheets is near what is left: one of the strip within its depth
under `A`, one of the part it doubled within that and its depth over the strip. -/
theorem old_near (hMA : ∀ x ∈ M, ∃ y ∈ A, dist x y ≤ r) (hDM : ∀ x ∈ D, ∃ y ∈ M, dist x y ≤ s)
    (hr : 0 ≤ r) (hs : 0 ≤ s) :
    ∀ x ∈ A ∪ (R ∪ D) ∪ M, ∃ y ∈ A ∪ R, dist x y ≤ s + r := by
  rintro x ((hx | hx | hx) | hx)
  · exact ⟨x, Or.inl hx, by rw [dist_self]; positivity⟩
  · exact ⟨x, Or.inr hx, by rw [dist_self]; positivity⟩
  · obtain ⟨y, hy, h⟩ := hDM x hx
    obtain ⟨z, hz, h'⟩ := hMA y hy
    exact ⟨z, Or.inl hz, (dist_triangle x y z).trans (add_le_add h h')⟩
  · obtain ⟨y, hy, h⟩ := hMA x hx
    exact ⟨y, Or.inl hy, by linarith⟩

/-- **A fold taken out moves the shell by no more than twice its depth.** -/
theorem hausdorffDist_fold_le (hMA : ∀ x ∈ M, ∃ y ∈ A, dist x y ≤ r)
    (hDM : ∀ x ∈ D, ∃ y ∈ M, dist x y ≤ r) (hr : 0 ≤ r) :
    Metric.hausdorffDist (A ∪ (R ∪ D) ∪ M) (A ∪ R) ≤ 2 * r := by
  refine Metric.hausdorffDist_le_of_mem_dist (by positivity) ?_ ?_
  · intro x hx
    obtain ⟨y, hy, h⟩ := old_near hMA hDM hr hr x hx
    exact ⟨y, hy, by linarith⟩
  · intro x hx
    exact ⟨x, left_subset hx, by rw [dist_self]; positivity⟩

/-- **A strip between two sheets, the one carried on over it instead.** Where the body is bent
out by little the edge's strip `M` joins the sheets `A` and `B` and doubles neither. With `B`
carried on over it (`E`) and the strip left out, the shell has moved by no more than the two
lie apart: the height a face's contact gains past its edge (`height_le`). -/
theorem hausdorffDist_strip_le {B E : Set X} (hME : ∀ x ∈ M, ∃ y ∈ E, dist x y ≤ r)
    (hEM : ∀ x ∈ E, ∃ y ∈ M, dist x y ≤ r) (hr : 0 ≤ r) :
    Metric.hausdorffDist (A ∪ B ∪ M) (A ∪ B ∪ E) ≤ r := by
  refine Metric.hausdorffDist_le_of_mem_dist hr ?_ ?_
  · rintro x (hx | hx)
    · exact ⟨x, Or.inl hx, by rwa [dist_self]⟩
    · obtain ⟨y, hy, h⟩ := hME x hx
      exact ⟨y, Or.inr hy, h⟩
  · rintro x (hx | hx)
    · exact ⟨x, Or.inl hx, by rwa [dist_self]⟩
    · obtain ⟨y, hy, h⟩ := hEM x hx
      exact ⟨y, Or.inr hy, h⟩

end Near

section Depth

variable {h l g : ℝ → ℝ} {a b G : ℝ}

/-- **How deep a fold is.** A height `h` whose rate is the lead `l`, both zero at `a`, where
the lead's own rate is at most `G`, is at most `G (t - a)² / 2` from `a` on. (The other way
round for `-h`, and back in time for `h (-t)`.) -/
theorem height_le (hh : ∀ x ∈ Set.Icc a b, HasDerivAt h (l x) x)
    (hl : ∀ x ∈ Set.Icc a b, HasDerivAt l (g x) x) (hg : ∀ x ∈ Set.Icc a b, g x ≤ G)
    (h0 : h a = 0) (l0 : l a = 0) : ∀ t ∈ Set.Icc a b, h t ≤ G * (t - a) ^ 2 / 2 := by
  have up : ∀ {f f' : ℝ → ℝ}, (∀ x ∈ Set.Icc a b, HasDerivAt f (f' x) x) →
      (∀ x ∈ Set.Icc a b, f' x ≤ 0) → f a = 0 → ∀ t ∈ Set.Icc a b, f t ≤ 0 := by
    intro f f' hf hn f0 t ht
    have anti : AntitoneOn f (Set.Icc a b) := by
      refine antitoneOn_of_deriv_nonpos (convex_Icc a b)
        (fun x hx => (hf x hx).continuousAt.continuousWithinAt) ?_ ?_
      · intro x hx
        exact (hf x (interior_subset hx)).differentiableAt.differentiableWithinAt
      · intro x hx
        rw [(hf x (interior_subset hx)).deriv]
        exact hn x (interior_subset hx)
    have := anti (Set.left_mem_Icc.2 (ht.1.trans ht.2)) ht ht.1
    rwa [f0] at this
  have lead : ∀ x ∈ Set.Icc a b, l x ≤ G * (x - a) := by
    intro x hx
    have := up (f := fun x => l x - G * (x - a)) (f' := fun x => g x - G)
      (fun x hx => by
        have line : HasDerivAt (fun x => G * (x - a)) G x :=
          (((hasDerivAt_id' x).sub_const a).const_mul G).congr_deriv (mul_one G)
        exact (hl x hx).fun_sub line)
      (fun x hx => sub_nonpos.2 (hg x hx)) (by simp [l0]) x hx
    linarith
  intro t ht
  have := up (f := fun x => h x - G * (x - a) ^ 2 / 2) (f' := fun x => l x - G * (x - a))
    (fun x hx => by
      have sq : HasDerivAt (fun x => G * (x - a) ^ 2 / 2) (G * (x - a)) x := by
        have := ((((hasDerivAt_id' x).sub_const a).fun_pow 2).const_mul G).div_const 2
        refine this.congr_deriv ?_
        norm_num
        ring
      exact (hh x hx).fun_sub sq)
    (fun x hx => sub_nonpos.2 (lead x hx)) (by simp [h0]) t ht
  linarith

end Depth

section Bridge

variable {X : Type*} [PseudoMetricSpace X] {A B : Set X} {s : ℝ}

/-- A line on the one of two sheets that lies within `s` of the other all along is within `s`
of both, whether or not it is where they cross. -/
theorem bridge_near {L : Set X} (hL : L ⊆ A) (hB : ∀ x ∈ L, ∃ y ∈ B, dist x y ≤ s)
    (hs : 0 ≤ s) : ∀ x ∈ L, (∃ y ∈ A, dist x y ≤ s) ∧ ∃ y ∈ B, dist x y ≤ s :=
  fun x hx => ⟨⟨x, hL hx, by rwa [dist_self]⟩, hB x hx⟩

end Bridge

end Sweep
