/-
A face shown to be a sweep's boundary all over, from finitely many of its points.

`g t x` is how far `x` is out of the body at the instant `t` (negative inside), and moves by no
more than `x` does. A point of the face looked at one way out and one way in then speaks for
all the points about it, as far as it is out and in.
-/
import BRep.Back

namespace BRep

variable {E T : Type*} [NormedAddCommGroup E] [NormedSpace ℝ E]

/-- The points the body holds at some instant. -/
def sweptBy (g : T → E → ℝ) : Set E := {x | ∃ t, g t x ≤ 0}

omit [NormedSpace ℝ E] in
/-- **Out by `c` at every instant**, so is all nearer than `c`. -/
theorem bare_about {g : T → E → ℝ} (hg : ∀ t x y, |g t x - g t y| ≤ ‖x - y‖) {b x : E} {c : ℝ}
    (hb : ∀ t, c ≤ g t b) (hx : ‖x - b‖ < c) : x ∉ sweptBy g := by
  rintro ⟨t, ht⟩
  have h1 := (abs_le.mp (hg t x b)).1
  have h2 := hb t
  linarith

omit [NormedSpace ℝ E] in
/-- **In by `d` at one instant**, so is all no farther than `d`. -/
theorem held_about {g : T → E → ℝ} (hg : ∀ t x y, |g t x - g t y| ≤ ‖x - y‖) {a x : E} {d : ℝ}
    {t : T} (ha : g t a ≤ -d) (hx : ‖x - a‖ ≤ d) : x ∈ sweptBy g := by
  refine ⟨t, ?_⟩
  have h1 := (abs_le.mp (hg t x a)).2
  linarith

/-- Between a point of a set and one out of it the set's boundary passes. -/
theorem frontier_between {S : Set E} {a b p : E} {r : ℝ} (ha : a ∈ S) (hb : b ∉ S)
    (hpa : dist a p ≤ r) (hpb : dist b p ≤ r) : ∃ x ∈ frontier S, dist x p ≤ r := by
  have hseg : segment ℝ a b ⊆ Metric.closedBall p r :=
    (convex_closedBall p r).segment_subset (Metric.mem_closedBall.mpr hpa)
      (Metric.mem_closedBall.mpr hpb)
  have hc : IsPreconnected (segment ℝ a b) := (convex_segment a b).isPreconnected
  obtain ⟨x, hx, hf⟩ : (segment ℝ a b ∩ frontier S).Nonempty := by
    by_contra hne
    have hdis : Disjoint (segment ℝ a b) (frontier S) :=
      Set.disjoint_iff_inter_eq_empty.mpr (Set.not_nonempty_iff_eq_empty.mp hne)
    rcases hc.subset_or_subset isOpen_interior (isOpen_compl_iff.mpr isClosed_closure)
      (Set.disjoint_left.mpr fun x hx hx' => hx' (subset_closure (interior_subset hx)))
      (fun x hx => by
        by_cases h : x ∈ interior S
        · exact Or.inl h
        · exact Or.inr fun hcl => Set.disjoint_left.mp hdis hx ⟨hcl, h⟩) with h | h
    · exact hb (interior_subset (h (right_mem_segment ℝ a b)))
    · exact h (left_mem_segment ℝ a b) (subset_closure ha)
  exact ⟨x, hf, Metric.mem_closedBall.mp (hseg hx)⟩

/-- **A flat face, all over.** Its points `P`, its way out `n` of length `r`. Each point of it is
within some `s q` of a point `q` looked at, where `q + n` is out of the body by more than `s q` at
every instant and `q - n` is in it by `s q` at one. Then the sweep's boundary is within `r` of
every point of the face. -/
theorem flat_face_near {g : T → E → ℝ} (hg : ∀ t x y, |g t x - g t y| ≤ ‖x - y‖) {P Q : Set E}
    {n : E} {r : ℝ} (hn : ‖n‖ = r) (s : E → ℝ)
    (hcover : ∀ p ∈ P, ∃ q ∈ Q, ‖p - q‖ ≤ s q)
    (hout : ∀ q ∈ Q, ∃ c, s q < c ∧ ∀ t, c ≤ g t (q + n))
    (hin : ∀ q ∈ Q, ∃ t, g t (q - n) ≤ -s q) :
    ∀ p ∈ P, ∃ x ∈ frontier (sweptBy g), dist x p ≤ r := by
  intro p hp
  obtain ⟨q, hq, hpq⟩ := hcover p hp
  obtain ⟨c, hc, hb⟩ := hout q hq
  obtain ⟨t, ht⟩ := hin q hq
  have h1 : p + n ∉ sweptBy g := by
    refine bare_about hg hb (lt_of_le_of_lt ?_ hc)
    rwa [add_sub_add_right_eq_sub]
  have h2 : p - n ∈ sweptBy g := by
    refine held_about hg ht ?_
    rwa [sub_sub_sub_cancel_right]
  refine frontier_between h2 h1 ?_ ?_
  · rw [dist_eq_norm, sub_sub_cancel_left, norm_neg, hn]
  · rw [dist_eq_norm, add_sub_cancel_left, hn]

end BRep
