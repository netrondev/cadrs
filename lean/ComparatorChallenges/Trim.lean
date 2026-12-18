import Mathlib

/-! The trim of a compact family: the statements of `BRep/Trim.lean`. -/

namespace BRep

/-! The definitions of `BRep/Family.lean`. -/

section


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

variable [TopologicalSpace X] [TopologicalSpace T]


end

/-! The definitions of `BRep/Boolean.lean`. -/

section


open Set Topology Filter

variable {X : Type*} [TopologicalSpace X] {A B : Set X}


end

/-! The statements of `BRep/Trim.lean`. -/


open Set Topology Filter

variable {X T : Type*} [TopologicalSpace X] [TopologicalSpace T] {F : X → T → ℝ}

/-- `x` is on a crease: no member holds it strictly inside, and a member other than `τ`
touches it. Two sheets of the union's boundary meet there. -/
def Crease (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  (∀ t, 0 ≤ F x t) ∧ ∃ t, t ≠ τ ∧ F x t = 0

/-- The contact at `x` with the member `τ` has not folded along `P`: at the points of `P`
near `x`, no member near `τ` holds the point strictly inside. -/
def Unfolded (F : X → T → ℝ) (P : Set X) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∀ᶠ y in 𝓝[P] x, ∀ t ∈ W, 0 ≤ F y t

/-- The lobe of `τ` does not fill a neighbourhood of `x`: points as near `x` as wished are
held strictly away by every member near `τ`. -/
def Outward (F : X → T → ℝ) (τ : T) (x : X) : Prop :=
  ∃ W ∈ 𝓝 τ, ∃ᶠ y in 𝓝 x, ∀ t ∈ W, 0 < F y t

omit [TopologicalSpace X] in
/-- At a point no member holds strictly inside and that is not on a crease, every member
outside a neighbourhood of `τ` is strictly away. -/
theorem pos_off_of_not_crease {x : X} {τ : T} (hx : ∀ t, 0 ≤ F x t)
    (hcrease : ¬ Crease F τ x) {W : Set T} (hW : W ∈ 𝓝 τ) :
    ∀ t ∉ interior W, 0 < F x t := by
  sorry

/-- If every parameter outside an open set `W` holds `x` strictly away, the same is so of
every point near `x`. -/
theorem eventually_pos_off [CompactSpace T] (hF : Continuous (Function.uncurry F)) {x : X}
    {W : Set T} (hW : IsOpen W) (hpos : ∀ t ∉ W, 0 < F x t) :
    ∀ᶠ y in 𝓝 x, ∀ t ∉ W, 0 < F y t := by
  sorry

/-- **Where a sheet leaves the boundary.** A point no member holds strictly inside, that is
not on a crease and whose contact has not folded, has only such points near it on its
piece. So a sheet passes from the shell into the union's inside only across a crease or a
fold. -/
theorem eventually_unburied [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P : Set X} {τ : T} {x : X} (hx : ∀ t, 0 ≤ F x t) (hfold : Unfolded F P τ x)
    (hcrease : ¬ Crease F τ x) : ∀ᶠ y in 𝓝[P] x, ∀ t, 0 ≤ F y t := by
  sorry

/-- **A piece is one bit.** A connected piece of a sheet that meets no crease and no fold is
wholly buried or wholly on the shell. -/
theorem piece_buried_or_unburied [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P : Set X} (τ : X → T) (hP : IsPreconnected P)
    (hfold : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Unfolded F P (τ x) x)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x) :
    P ⊆ buried F ∨ ∀ x ∈ P, ∀ t, 0 ≤ F x t := by
  sorry

/-- A connected set that meets no point of the shell lies wholly in the union's inside or
wholly outside the union. -/
theorem collar_subset [CompactSpace T] (hF : Continuous (Function.uncurry F)) {Q : Set X}
    (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) :
    Q ⊆ buried F ∨ Q ⊆ (swept F)ᶜ := by
  sorry

/-- **Keeping is sound.** A piece of a sheet with a connected collar beside it that meets no
point of the shell is on the union's boundary, if one point of the collar is outside the
union. -/
theorem piece_subset_frontier_of_collar [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {P Q : Set X} (hQ : IsPreconnected Q)
    (hclear : Disjoint Q (shell F)) (hadj : P ⊆ closure Q) (htouch : P ⊆ swept F) {w : X}
    (hw : w ∈ Q) (hout : w ∉ swept F) : P ⊆ frontier (swept F) := by
  sorry

/-- **Dropping is sound.** A piece of a sheet with a connected collar beside it that meets
no point of the shell, and lies out of each of the piece's own members near the piece, is
inside the union if one point of the collar is in the union: no point of it is on the
union's boundary. -/
theorem piece_subset_buried_of_collar [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {P Q : Set X} (τ : X → T)
    (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) (hadj : P ⊆ closure Q)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x) (hout : ∀ x ∈ P, Unfolded F Q (τ x) x) {w : X}
    (hw : w ∈ Q) (hin : w ∈ swept F) : P ⊆ buried F := by
  sorry

/-- **The trim.** Cut the sheets along a set `C` that holds every crease, into pieces `P i`,
each with a connected collar `Q i` beside it that meets no point of the shell and lies out
of the piece's own members, and a witness `w i` in the collar. Off `C`, the union's boundary
is exactly the pieces whose witness is outside the union. -/
theorem trim_correct [CompactSpace T] (hF : Continuous (Function.uncurry F)) {ι : Type*}
    (C : Set X) (P Q : ι → Set X) (τ : ι → X → T) (w : ι → X)
    (hcover : frontier (swept F) \ C ⊆ ⋃ i, P i)
    (htouch : ∀ i, P i ⊆ swept F)
    (hcrease : ∀ i, ∀ x ∈ P i, x ∉ C → ¬ Crease F (τ i x) x)
    (hQ : ∀ i, IsPreconnected (Q i))
    (hclear : ∀ i, Disjoint (Q i) (shell F))
    (hadj : ∀ i, P i ⊆ closure (Q i))
    (hout : ∀ i, ∀ x ∈ P i, x ∉ C → Unfolded F (Q i) (τ i x) x)
    (hw : ∀ i, w i ∈ Q i) :
    frontier (swept F) \ C = (⋃ i ∈ {i | w i ∉ swept F}, P i) \ C := by
  sorry

/-- **One witness along a path.** A point `x` that the member `τ` touches and that is not on
a crease, with a path from it that meets no point of the shell and stays out of the members
near `τ`: `x` is on the union's boundary exactly when the path's far end is outside the
union. -/
theorem frontier_swept_iff_witness [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {x : X} {τ : T} (hτ : F x τ = 0) (hcrease : ¬ Crease F τ x) {γ : ℝ → X}
    (hγ : ContinuousOn γ (Icc 0 1)) (h0 : γ 0 = x)
    (hclear : ∀ s ∈ Ioc (0 : ℝ) 1, γ s ∉ shell F)
    (hout : ∃ W ∈ 𝓝 τ, ∀ s ∈ Ioc (0 : ℝ) 1, ∀ t ∈ W, 0 ≤ F (γ s) t) :
    x ∈ frontier (swept F) ↔ γ 1 ∉ swept F := by
  sorry

/-- **A regular point of the shell is on the boundary.** A point that a member touches, that
no member holds strictly inside, that is not on a crease, and whose own lobe does not fill a
neighbourhood of it, is on the union's boundary. -/
theorem mem_frontier_swept_of_outward [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {x : X} {τ : T} (hτ : F x τ = 0) (hx : ∀ t, 0 ≤ F x t) (hcrease : ¬ Crease F τ x)
    (hout : Outward F τ x) : x ∈ frontier (swept F) := by
  sorry

/-- **A regular piece is kept or dropped whole.** A connected piece of a sheet that meets no
crease and no fold, and whose lobes fill no neighbourhood of its points, lies wholly on the
union's boundary or wholly inside the union. -/
theorem piece_frontier_or_interior [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P : Set X} (τ : X → T) (hP : IsPreconnected P) (htouch : ∀ x ∈ P, F x (τ x) = 0)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x)
    (hfold : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Unfolded F P (τ x) x)
    (hout : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Outward F (τ x) x) :
    P ⊆ frontier (swept F) ∨ P ⊆ interior (swept F) := by
  sorry

/-- **One probe tells for a regular piece.** From one point `x` of a regular piece a
connected probe `Q` runs out to a witness `w`, meeting no point of the shell and leaving `x`
out of the member that touches it. If the witness is outside the union the whole piece is on
the union's boundary; if it is in the union the whole piece is inside. -/
theorem piece_trim_probe [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {P Q : Set X} (τ : X → T) (hP : IsPreconnected P) (htouch : ∀ x ∈ P, F x (τ x) = 0)
    (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x)
    (hfold : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Unfolded F P (τ x) x)
    (hout : ∀ x ∈ P, (∀ t, 0 ≤ F x t) → Outward F (τ x) x) {x : X} (hx : x ∈ P)
    (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) (hadj : x ∈ closure Q)
    (hprobe : Unfolded F Q (τ x) x) {w : X} (hw : w ∈ Q) :
    (w ∉ swept F → P ⊆ frontier (swept F)) ∧ (w ∈ swept F → P ⊆ interior (swept F)) := by
  sorry

/-- **The trim of regular pieces.** Cut the sheets along a set `C` into connected pieces
`P i` that meet no crease and no fold and whose lobes fill no neighbourhood of their points.
Off `C`, the union's boundary is exactly the pieces with one point that no member holds
strictly inside. -/
theorem trim_regular [CompactSpace T] (hF : Continuous (Function.uncurry F)) {ι : Type*}
    (C : Set X) (P : ι → Set X) (τ : ι → X → T)
    (hcover : frontier (swept F) \ C ⊆ ⋃ i, P i)
    (hP : ∀ i, IsPreconnected (P i)) (hPC : ∀ i, Disjoint (P i) C)
    (htouch : ∀ i, ∀ x ∈ P i, F x (τ i x) = 0)
    (hcrease : ∀ i, ∀ x ∈ P i, ¬ Crease F (τ i x) x)
    (hfold : ∀ i, ∀ x ∈ P i, (∀ t, 0 ≤ F x t) → Unfolded F (P i) (τ i x) x)
    (hout : ∀ i, ∀ x ∈ P i, (∀ t, 0 ≤ F x t) → Outward F (τ i x) x) :
    frontier (swept F) \ C = ⋃ i ∈ {i | ∃ x ∈ P i, ∀ t, 0 ≤ F x t}, P i := by
  sorry

/-- If every parameter outside an open set `W` holds `x` strictly away, then near `x` the
union is the union over `W` alone. -/
theorem eventually_mem_swept_iff_sweptOn [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {x : X} {W : Set T} (hW : IsOpen W)
    (hpos : ∀ t ∉ W, 0 < F x t) : ∀ᶠ y in 𝓝 x, (y ∈ swept F ↔ y ∈ sweptOn F W) := by
  sorry

/-- **A crease is a Boolean.** Cover the parameters that touch `x` by open windows `W i`.
Then `x` is on the union's boundary exactly when it is on the boundary of the Boolean union
of the windows' own unions. -/
theorem mem_frontier_swept_iff_lobes [CompactSpace T] (hF : Continuous (Function.uncurry F))
    {x : X} {ι : Type*} (W : ι → Set T) (hW : ∀ i, IsOpen (W i))
    (hpos : ∀ t ∉ ⋃ i, W i, 0 < F x t) :
    x ∈ frontier (swept F) ↔ x ∈ frontier (⋃ i, sweptOn F (W i)) := by
  sorry

/-- **One piece, told by its witness.** A piece of a sheet that meets no crease, with a
connected collar beside it that meets no point of the shell and lies out of the piece's own
members, and a witness in the collar. If the witness is outside the union the whole piece is
on the union's boundary; if it is in the union no point of the piece is. -/
theorem piece_trim [CompactSpace T] (hF : Continuous (Function.uncurry F)) {P Q : Set X}
    (τ : X → T) (hQ : IsPreconnected Q) (hclear : Disjoint Q (shell F)) (hadj : P ⊆ closure Q)
    (htouch : P ⊆ swept F) (hcrease : ∀ x ∈ P, ¬ Crease F (τ x) x)
    (hout : ∀ x ∈ P, Unfolded F Q (τ x) x) {w : X} (hw : w ∈ Q) :
    (w ∉ swept F → P ⊆ frontier (swept F)) ∧
      (w ∈ swept F → Disjoint P (frontier (swept F))) := by
  sorry

/-- **The union is the closure of its interior**, if every point a member holds is come up
to by points that some member holds strictly inside. -/
theorem closure_interior_swept [CompactSpace T] (hF : Continuous (Function.uncurry F))
    (hreg : swept F ⊆ closure (buried F)) : closure (interior (swept F)) = swept F := by
  sorry

omit [TopologicalSpace X] [TopologicalSpace T] in
theorem sweptOn_eq_swept_restrict (F : X → T → ℝ) (K : Set T) :
    sweptOn F K = swept fun x (t : K) => F x t := by
  sorry

omit [TopologicalSpace X] [TopologicalSpace T] in
theorem sweptOn_subset_swept (W : Set T) : sweptOn F W ⊆ swept F := by
  sorry

/-- The union over a compact set of parameters is closed. -/
theorem isClosed_sweptOn (hF : Continuous (Function.uncurry F)) {K : Set T}
    (hK : IsCompact K) : IsClosed (sweptOn F K) := by
  sorry

/-- Near `x` the union's boundary is the boundary of any set between the union over the
parameters that touch `x` and the whole union. -/
theorem eventually_frontier_swept_iff_of_between [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {x : X} {W : Set T} (hW : IsOpen W)
    (hpos : ∀ t ∉ W, 0 < F x t) {A : Set X} (h1 : sweptOn F W ⊆ A) (h2 : A ⊆ swept F) :
    ∀ᶠ y in 𝓝 x, (y ∈ frontier (swept F) ↔ y ∈ frontier A) := by
  sorry

/-- **Across a crease.** Two compact windows of parameters hold, within them, every
parameter that touches `x`. Near `x`, off the two lobes' common boundary, a point is on the
union's boundary exactly when it is on one lobe's boundary and outside the other lobe: each
sheet is kept up to the crease and dropped past it. -/
theorem eventually_frontier_swept_iff_two_lobes [CompactSpace T]
    (hF : Continuous (Function.uncurry F)) {x : X} {K₁ K₂ : Set T} (hK₁ : IsCompact K₁)
    (hK₂ : IsCompact K₂) (hpos : ∀ t ∉ interior K₁ ∪ interior K₂, 0 < F x t) :
    ∀ᶠ y in 𝓝 x, y ∉ frontier (sweptOn F K₁) ∩ frontier (sweptOn F K₂) →
      (y ∈ frontier (swept F) ↔ y ∈ (frontier (sweptOn F K₁) \ sweptOn F K₂) ∪
        (frontier (sweptOn F K₂) \ sweptOn F K₁)) := by
  sorry


end BRep
