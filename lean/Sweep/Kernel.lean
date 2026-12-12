/-
The trim of a sweep through a span of time `[a, b]`, in the terms the kernel checks.

The candidates are the contact set: the points the body touches with its distance at rest,
and those it touches at the motion's two ends while coming or going. A contact whose
distance curves up in time is open. A piece is kept where its witness is out of the body
at every instant.
-/
module

public import Sweep.Algorithm
public import Sweep.Contact

@[expose] public section

namespace Sweep

open Set Filter Topology

variable {E : Type*} {g : E → ℝ → ℝ} {a b : ℝ}

/-- The motion cut down to its span of time. -/
abbrev during (g : E → ℝ → ℝ) (a b : ℝ) : E → Icc a b → ℝ := fun x t => g x t

/-- The contact set of a sweep through `[a, b]`: the candidates for its boundary. Within
the span the point's distance out of the body is at rest, at the start it is not falling,
at the end it is not rising. -/
def contacts (g : E → ℝ → ℝ) (a b : ℝ) : Set E :=
  {x | ∃ t ∈ Icc a b, g x t = 0 ∧ (t ∈ Ioo a b → deriv (g x) t = 0) ∧
    (t = a → 0 ≤ deriv (g x) t) ∧ (t = b → deriv (g x) t ≤ 0)}

/-- **The candidates are complete.** The contact set holds all of the skin, and so all of
the sweep's boundary. -/
theorem skin_subset_contacts (hab : a < b)
    (hdiff : ∀ x, DifferentiableAt ℝ (g x) a ∧ DifferentiableAt ℝ (g x) b) :
    skin (during g a b) ⊆ contacts g a b := by
  rintro x ⟨hb, t, ht⟩
  have hall : ∀ s ∈ Icc a b, 0 ≤ g x s := fun s hs => hb ⟨s, hs⟩
  refine ⟨t, t.2, ht, fun hin => ?_, fun hta => ?_, fun htb => ?_⟩
  · exact deriv_eq_zero_of_least hin fun s hs => by simpa [ht] using hall s hs
  · have h0 : g x a = 0 := by
      rw [← hta]
      exact ht
    rw [hta]
    exact deriv_nonneg_of_least_at_start hab (fun s hs => by simpa [h0] using hall s hs)
      (hdiff x).1.hasDerivAt.hasDerivWithinAt
  · have h0 : g x b = 0 := by
      rw [← htb]
      exact ht
    rw [htb]
    exact deriv_nonpos_of_least_at_end hab (fun s hs => by simpa [h0] using hall s hs)
      (hdiff x).2.hasDerivAt.hasDerivWithinAt

/-- A distance that curves up through a span of time is least where it is at rest. -/
theorem le_of_convex_of_deriv_eq_zero {f : ℝ → ℝ} {S : Set ℝ} (hc : ConvexOn ℝ S f)
    {τ t : ℝ} (hτ : τ ∈ S) (ht : t ∈ S) (hd : DifferentiableAt ℝ f τ) (h1 : deriv f τ = 0) :
    f τ ≤ f t := by
  rcases lt_trichotomy τ t with h | h | h
  · have h2 := hc.deriv_le_slope hτ ht h hd
    rw [h1, slope_def_field] at h2
    have h3 : 0 * (t - τ) ≤ f t - f τ := (le_div_iff₀ (sub_pos.mpr h)).mp h2
    linarith
  · rw [h]
  · have h2 := hc.slope_le_deriv ht hτ h hd
    rw [h1, slope_def_field] at h2
    have h3 : f τ - f t ≤ 0 * (τ - t) := (div_le_iff₀ (sub_pos.mpr h)).mp h2
    linarith

/-- **A contact that curves up in time is open.** Along `P` near `x`, every point has an
instant in a window about `t₀` at which its distance out of the body is at rest and not
below zero, and through the window that distance curves up. Then no instant of the window
holds a point of `P` near `x` within the body.

With `P` a piece of a sheet the instant is the point's own, where the distance is zero.
With `P` a collar it is the instant the body comes nearest the collar's point. -/
theorem openAt_of_convex [TopologicalSpace E] {P : Set E} {x : E} {t₀ : Icc a b} {c d : ℝ}
    (hcd : (t₀ : ℝ) ∈ Ioo c d)
    (hconv : ∀ᶠ y in 𝓝[P] x, ∃ τ ∈ Ioo c d, 0 ≤ g y τ ∧ deriv (g y) τ = 0 ∧
      DifferentiableAt ℝ (g y) τ ∧ ConvexOn ℝ (Ioo c d) (g y)) :
    OpenAt (during g a b) P t₀ x := by
  refine ⟨{t : Icc a b | (t : ℝ) ∈ Ioo c d}, ?_, ?_⟩
  · exact (isOpen_Ioo.preimage continuous_subtype_val).mem_nhds hcd
  · filter_upwards [hconv] with y hy t ht
    obtain ⟨τ, hτ, h0, h1, hd, hc⟩ := hy
    exact h0.trans (le_of_convex_of_deriv_eq_zero hc hτ ht hd h1)

/-- **The trim of a sweep.** The contact set is cut along a set `C` that holds every
crease, into pieces, each with its collar and its witness. Off `C`, the sweep's boundary is
exactly the pieces whose witness is out of the body at every instant. -/
theorem trim_sweep [TopologicalSpace E] (hab : a < b) (hg : Continuous (Function.uncurry g))
    (hdiff : ∀ x, DifferentiableAt ℝ (g x) a ∧ DifferentiableAt ℝ (g x) b) {C : Set E}
    (hC : crease (during g a b) ⊆ C) {ι : Type*} (p : ι → Piece (during g a b))
    (hcover : contacts g a b \ C ⊆ ⋃ i, (p i).pts) :
    frontier (swept (during g a b)) \ C =
      (⋃ i ∈ {i | ∀ t ∈ Icc a b, 0 < g (p i).witness t}, (p i).pts) \ C := by
  have hgd : Continuous (Function.uncurry (during g a b)) :=
    hg.comp (continuous_fst.prodMk (continuous_subtype_val.comp continuous_snd))
  have hkept : {i | ∀ t ∈ Icc a b, 0 < g (p i).witness t} = {i | (p i).Kept} := by
    ext i
    constructor
    · rintro h ⟨⟨t, ht⟩, hle⟩
      exact absurd hle (not_le.mpr (h t ht))
    · intro h t ht
      exact not_le.mp fun hle => h ⟨⟨t, ht⟩, hle⟩
  rw [hkept]
  exact trim_eq_frontier_of_skin hgd hC p fun x hx =>
    hcover ⟨skin_subset_contacts hab hdiff hx.1, hx.2⟩

end Sweep
