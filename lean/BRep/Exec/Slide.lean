/-
An exact test of the simplest sweep: a convex body slid along a straight line.

The body is the common part of half spaces, each a face `(n, c)` holding the points `y`
with `n ⬝ y ≤ c`. Slid by `t • v` for `t` from 0 to 1, it holds the point `x` at the
instants `t` with `n ⬝ x - c ≤ t * (n ⬝ v)` for every face: a span of instants, narrowed
face by face. Over the rationals this is exact, so it tells what the kernel's sweep of such
a body must hold.
Brought over from the kernel's own library (`cadrs/lean`, library `Sweep`) and restated on this
library's definitions.
-/
import BRep.Walk
import BRep.Extrude

namespace BRep.Exec

open Set

/-- A vector of three rationals. -/
abbrev Vec := ℚ × ℚ × ℚ

/-- The scalar product. -/
def dot (a b : Vec) : ℚ := a.1 * b.1 + a.2.1 * b.2.1 + a.2.2 * b.2.2

/-- Whether the body with the faces `(n, c)` (it holds the points `y` with `dot n y ≤ c`),
slid by `t • v` for `t` from 0 to 1, holds `x` at some instant. -/
def inSlide (faces : List (Vec × ℚ)) (v x : Vec) : Bool :=
  let r := faces.foldl
    (fun (r : ℚ × ℚ × Bool) f =>
      let a := dot f.1 v
      let b := dot f.1 x - f.2
      if a = 0 then (r.1, r.2.1, r.2.2 && decide (b ≤ 0))
      else if 0 < a then (max r.1 (b / a), r.2.1, r.2.2)
      else (r.1, min r.2.1 (b / a), r.2.2))
    (0, 1, true)
  r.2.2 && decide (r.1 ≤ r.2.1)

section Field

variable {K : Type*} [Field K] [LinearOrder K] [IsStrictOrderedRing K]

/-- The faces narrow a span of instants to those at which every one of them holds the
point. -/
theorem foldl_slide (v x : Vec) (t : K) (faces : List (Vec × ℚ)) :
    ∀ r r' : ℚ × ℚ × Bool,
      faces.foldl
        (fun (r : ℚ × ℚ × Bool) f =>
          let a := dot f.1 v
          let b := dot f.1 x - f.2
          if a = 0 then (r.1, r.2.1, r.2.2 && decide (b ≤ 0))
          else if 0 < a then (max r.1 (b / a), r.2.1, r.2.2)
          else (r.1, min r.2.1 (b / a), r.2.2)) r = r' →
      ((r'.2.2 = true ∧ (r'.1 : K) ≤ t ∧ t ≤ (r'.2.1 : K)) ↔
        (r.2.2 = true ∧ (r.1 : K) ≤ t ∧ t ≤ (r.2.1 : K)) ∧
          ∀ f ∈ faces, ((dot f.1 x - f.2 : ℚ) : K) ≤ t * ((dot f.1 v : ℚ) : K)) := by
  induction faces with
  | nil =>
    rintro r r' rfl
    simp
  | cons f faces ih =>
    intro r r' h
    rw [List.foldl_cons] at h
    rw [ih _ r' h, List.forall_mem_cons]
    refine (and_congr_left' ?_).trans and_assoc
    dsimp only
    by_cases ha : dot f.1 v = 0
    · simp only [ha, ite_true, Bool.and_eq_true, decide_eq_true_eq, Rat.cast_zero, mul_zero,
        Rat.cast_nonpos]
      tauto
    · by_cases hpos : 0 < dot f.1 v
      · have hpos' : (0 : K) < ((dot f.1 v : ℚ) : K) := Rat.cast_pos.mpr hpos
        simp only [ha, hpos, ite_true, ite_false, Rat.cast_max, max_le_iff, Rat.cast_div,
          div_le_iff₀ hpos']
        tauto
      · have hneg : ((dot f.1 v : ℚ) : K) < 0 :=
          Rat.cast_lt_zero.mpr (lt_of_le_of_ne (not_lt.mp hpos) ha)
        simp only [ha, hpos, ite_false, Rat.cast_min, le_min_iff, Rat.cast_div,
          le_div_iff_of_neg hneg]
        tauto

/-- The test is true exactly where an instant of the slide, in any ordered field, has
every face hold the point. -/
theorem inSlide_iff_cast (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      ∃ t : K, 0 ≤ t ∧ t ≤ 1 ∧
        ∀ f ∈ faces, ((dot f.1 x - f.2 : ℚ) : K) ≤ t * ((dot f.1 v : ℚ) : K) := by
  have key := fun t : K => foldl_slide v x t faces (0, 1, true) _ rfl
  unfold inSlide
  simp only [Bool.and_eq_true, decide_eq_true_eq]
  constructor
  · rintro ⟨hok, hle⟩
    obtain ⟨⟨-, h0, h1⟩, hall⟩ := (key _).mp ⟨hok, le_rfl, Rat.cast_le.mpr hle⟩
    exact ⟨_, by simpa using h0, by simpa using h1, hall⟩
  · rintro ⟨t, h0, h1, hall⟩
    obtain ⟨hok, hlo, hhi⟩ := (key t).mpr ⟨⟨rfl, by simpa using h0, by simpa using h1⟩, hall⟩
    exact ⟨hok, Rat.cast_le.mp (hlo.trans hhi)⟩

end Field

/-- **The test is exact.** It is true exactly where an instant of the slide has every face
hold the point. -/
theorem inSlide_iff (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      ∃ t : ℚ, 0 ≤ t ∧ t ≤ 1 ∧ ∀ f ∈ faces, dot f.1 x - f.2 ≤ t * dot f.1 v := by
  simpa using inSlide_iff_cast (K := ℚ) faces v x

/-- A real instant does as well as a rational one. -/
theorem inSlide_iff_real (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      ∃ t : ℝ, 0 ≤ t ∧ t ≤ 1 ∧
        ∀ f ∈ faces, ((dot f.1 x - f.2 : ℚ) : ℝ) ≤ t * ((dot f.1 v : ℚ) : ℝ) :=
  inSlide_iff_cast faces v x

/-! ### The slide as a sweep -/

/-- A rational vector among the real ones. -/
noncomputable def toReal (a : Vec) : ℝ × ℝ × ℝ := (a.1, a.2.1, a.2.2)

/-- The scalar product of real vectors. -/
def dotR (a b : ℝ × ℝ × ℝ) : ℝ := a.1 * b.1 + a.2.1 * b.2.1 + a.2.2 * b.2.2

/-- The body with the faces `(n, c)`: the points `y` with `n ⬝ y ≤ c` for every face. -/
def body (faces : List (Vec × ℚ)) : Set (ℝ × ℝ × ℝ) :=
  {y | ∀ f ∈ faces, dotR (toReal f.1) y ≤ f.2}

/-- How far a point is out of the body: the greatest of `n ⬝ y - c` over the faces, and
`-1` where there are none. -/
noncomputable def outOf : List (Vec × ℚ) → ℝ × ℝ × ℝ → ℝ
  | [], _ => -1
  | [f], y => dotR (toReal f.1) y - f.2
  | f :: fs, y => max (dotR (toReal f.1) y - f.2) (outOf fs y)

/-- The body's place at the instant `t` of the slide by `v`: moved by `t • v`. -/
noncomputable def slide (v : ℝ × ℝ × ℝ) (t : ℝ) : (ℝ × ℝ × ℝ) ≃ᵢ (ℝ × ℝ × ℝ) :=
  IsometryEquiv.addRight (t • v)

/-- The body is where the point is not out of it. -/
theorem outOf_nonpos_iff (faces : List (Vec × ℚ)) (y : ℝ × ℝ × ℝ) :
    outOf faces y ≤ 0 ↔ y ∈ body faces := by
  induction faces with
  | nil => simp [outOf, body]
  | cons f fs ih =>
    cases fs with
    | nil => simp [outOf, body]
    | cons f' fs =>
      rw [outOf, max_le_iff, ih]
      · simp [body]
      · simp

theorem dotR_toReal (a b : Vec) : dotR (toReal a) (toReal b) = (dot a b : ℚ) := by
  simp [dotR, toReal, dot]

/-- A face's reach at the point brought back into the body's frame. -/
theorem dotR_slide_symm (n v x : Vec) (t : ℝ) :
    dotR (toReal n) ((slide (toReal v) t).symm (toReal x)) =
      (dot n x : ℚ) - t * (dot n v : ℚ) := by
  simp only [slide, IsometryEquiv.addRight_symm, IsometryEquiv.addRight_apply, dotR, toReal,
    dot, Prod.fst_add, Prod.snd_add, Prod.fst_neg, Prod.snd_neg, Prod.smul_fst, Prod.smul_snd,
    smul_eq_mul]
  push_cast
  ring

/-- **The test tells the sweep.** A rational point is in the sweep of the body slid by
`t • v` for `t` from 0 to 1 exactly where the test says so. -/
theorem inSlide_iff_mem_swept (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      toReal x ∈ swept (during (outside (outOf faces) (slide (toReal v))) 0 1) := by
  rw [inSlide_iff_real]
  have hface : ∀ (t : ℝ) (f : Vec × ℚ),
      dotR (toReal f.1) ((slide (toReal v) t).symm (toReal x)) ≤ f.2 ↔
        ((dot f.1 x - f.2 : ℚ) : ℝ) ≤ t * ((dot f.1 v : ℚ) : ℝ) := by
    intro t f
    rw [dotR_slide_symm, Rat.cast_sub]
    constructor <;> intro h <;> linarith
  constructor
  · rintro ⟨t, h0, h1, h⟩
    refine ⟨⟨t, h0, h1⟩, ?_⟩
    change outOf faces ((slide (toReal v) t).symm (toReal x)) ≤ 0
    rw [outOf_nonpos_iff]
    exact fun f hf => (hface t f).mpr (h f hf)
  · rintro ⟨⟨t, h0, h1⟩, h⟩
    change outOf faces ((slide (toReal v) t).symm (toReal x)) ≤ 0 at h
    rw [outOf_nonpos_iff] at h
    exact ⟨t, h0, h1, fun f hf => (hface t f).mp (h f hf)⟩

/-- The same in the body's places: the point is in the body moved by `t • v` for some `t`
from 0 to 1. -/
theorem inSlide_iff_mem_places (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔
      toReal x ∈ ⋃ t : Icc (0 : ℝ) 1, slide (toReal v) t '' body faces := by
  have hbody : {y | outOf faces y ≤ 0} = body faces := by
    ext y
    exact outOf_nonpos_iff faces y
  rw [inSlide_iff_mem_swept, ← hbody]
  exact Set.ext_iff.mp
    (swept_outside (outOf faces) fun t : Icc (0 : ℝ) 1 => slide (toReal v) t) (toReal x)

/-- **The test tells the extrusion.** A rational point is in the solid pushed along `v`,
as this library's `extrude` has it, exactly where the test says so. So the one question the
trim asks of a pushed convex solid, whether it holds a probe, is answered exactly. -/
theorem inSlide_iff_mem_extrude (faces : List (Vec × ℚ)) (v x : Vec) :
    inSlide faces v x = true ↔ toReal x ∈ extrude (body faces) (toReal v) := by
  rw [inSlide_iff_real, mem_extrude]
  have hface : ∀ (t : ℝ) (f : Vec × ℚ),
      dotR (toReal f.1) (toReal x - t • toReal v) ≤ f.2 ↔
        ((dot f.1 x - f.2 : ℚ) : ℝ) ≤ t * ((dot f.1 v : ℚ) : ℝ) := by
    intro t f
    have h : dotR (toReal f.1) (toReal x - t • toReal v) =
        (dot f.1 x : ℚ) - t * (dot f.1 v : ℚ) := by
      simp only [dotR, toReal, dot, Prod.fst_sub, Prod.snd_sub, Prod.smul_fst, Prod.smul_snd,
        smul_eq_mul]
      push_cast
      ring
    rw [h, Rat.cast_sub]
    constructor <;> intro h' <;> linarith
  constructor
  · rintro ⟨t, h0, h1, h⟩
    exact ⟨t, ⟨h0, h1⟩, fun f hf => (hface t f).mpr (h f hf)⟩
  · rintro ⟨t, ⟨h0, h1⟩, h⟩
    exact ⟨t, h0, h1, fun f hf => (hface t f).mp (h f hf)⟩

end BRep.Exec
