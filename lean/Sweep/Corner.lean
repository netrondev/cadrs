module

public import Mathlib.Analysis.Calculus.MeanValue

/-!
# One instant for the curves that meet at a corner

The body's corner touches each face's contact sheet at that face's own instant. Where the
faces about the corner are all but smooth across their edges those instants differ a little,
and the curves between the sheets ended at three places of the corner's path. Ended at one of
them instead, a curve leaves its sheets by no more than the corner goes in or out between the
two instants: the greatest rate times the time between (`off_sheet_le`), which is of second
order, the rate being zero at the sheet's own instant (`off_sheet_sq`).
-/

@[expose] public section

namespace Sweep

/-- `h t` is how far out of the sheet the corner is at `t`, on it at the sheet's own instant
`a`, its rate no more than `M` between the two. -/
theorem off_sheet_le {h h' : ℝ → ℝ} {a t M : ℝ}
    (hd : ∀ s ∈ Set.uIcc a t, HasDerivAt h (h' s) s) (ha : h a = 0)
    (hM : ∀ s ∈ Set.uIcc a t, |h' s| ≤ M) : |h t| ≤ M * |t - a| := by
  have := (convex_uIcc a t).norm_image_sub_le_of_norm_hasDerivWithin_le
    (f := h) (f' := h') (C := M) (fun s hs => (hd s hs).hasDerivWithinAt)
    (fun s hs => by simpa using hM s hs) Set.left_mem_uIcc Set.right_mem_uIcc
  simpa [ha] using this

/-- The rate zero at the sheet's own instant and itself changing by no more than `K`: the
corner leaves the sheet by no more than `K` times the time squared. -/
theorem off_sheet_sq {h h' h'' : ℝ → ℝ} {a t K : ℝ} (hK : 0 ≤ K)
    (hd : ∀ s ∈ Set.uIcc a t, HasDerivAt h (h' s) s) (ha : h a = 0)
    (hd' : ∀ s ∈ Set.uIcc a t, HasDerivAt h' (h'' s) s) (ha' : h' a = 0)
    (hb : ∀ s ∈ Set.uIcc a t, |h'' s| ≤ K) : |h t| ≤ K * |t - a| ^ 2 := by
  have key : ∀ s ∈ Set.uIcc a t, |h' s| ≤ K * |t - a| := by
    intro s hs
    have sub : Set.uIcc a s ⊆ Set.uIcc a t := Set.uIcc_subset_uIcc_left hs
    have h1 := off_sheet_le (fun x hx => hd' x (sub hx)) ha' (fun x hx => hb x (sub hx))
    refine h1.trans (mul_le_mul_of_nonneg_left ?_ hK)
    simpa [abs_sub_comm] using Set.abs_sub_left_of_mem_uIcc hs
  have h2 := off_sheet_le hd ha key
  calc |h t| ≤ K * |t - a| * |t - a| := h2
    _ = K * |t - a| ^ 2 := by ring

end Sweep
