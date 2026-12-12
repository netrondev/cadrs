/-
Writes the test vectors: cases of the computable layer (`Sweep.Exec`) with their answers, as
JSON under `vectors/`, for the kernel's port of each function to be held against.

Run `lake exe vectors` from this directory. The cases come from a fixed linear congruential
generator, so the files are the same on every run. A rational is written as the pair
`[numerator, denominator]` of whole numbers, in lowest terms, the denominator above zero.
-/
import Sweep.Exec

open Sweep.Exec

namespace Vectors

/-! ### A fixed generator -/

abbrev Gen := StateM UInt64

/-- The next number of the generator: 31 bits. -/
def next : Gen Nat := do
  let s := (← get) * 6364136223846793005 + 1442695040888963407
  set s
  return (s >>> 33).toNat

/-- A number below `n`. -/
def below (n : Nat) : Gen Nat := do
  return (← next) % n

/-- A whole number from `lo` to `hi`, both included. -/
def between (lo hi : Int) : Gen Int := do
  return lo + ((← below (hi - lo + 1).toNat) : Nat)

/-- One of `xs`. -/
def pick {α : Type} [Inhabited α] (xs : Array α) : Gen α := do
  return xs[(← below xs.size)]!

/-- True `num` times in `den`. -/
def chance (num den : Nat) : Gen Bool := do
  return (← below den) < num

/-- The rational `n / d`. -/
def q (n : Int) (d : Nat) : ℚ := mkRat n d

/-! ### JSON -/

def jRat (x : ℚ) : String := s!"[{x.num},{x.den}]"

def jArr (xs : List String) : String := "[" ++ ",".intercalate xs ++ "]"

def jObj (fields : List (String × String)) : String :=
  "{" ++ ",".intercalate (fields.map fun (k, v) => s!"\"{k}\":{v}") ++ "}"

def jBool (b : Bool) : String := if b then "true" else "false"

def jOptNat : Option ℕ → String
  | none => "null"
  | some n => toString n

/-- A file of cases, one to a line. -/
def jFile (cases : List String) : String :=
  "{\"cases\":[\n" ++ ",\n".intercalate cases ++ "\n]}\n"

/-! ### `spans` -/

/-- The piecewise linear function through the knots: the first knot's value before it, the
last knot's after it. -/
def through : List (ℚ × ℚ) → ℚ → ℚ
  | [], _ => 0
  | [(_, v)], _ => v
  | (t0, v0) :: (t1, v1) :: rest, t =>
    if t ≤ t0 then v0
    else if t ≤ t1 then v0 + (v1 - v0) * (t - t0) / (t1 - t0)
    else through ((t1, v1) :: rest) t

structure SpansCase where
  knots : List (ℚ × ℚ)
  lip : ℚ
  least : ℚ
  share : ℚ
  dip : ℚ
  rides : ℕ
  fuel : ℕ
  a : ℚ
  b : ℚ

def SpansCase.next (c : SpansCase) (t d : ℚ) : ℚ := t + max c.least (c.share * d / c.lip)

def SpansCase.still (c : SpansCase) (d : ℚ) : Bool := decide (c.share * d / c.lip < c.least)

/-- The case's answer. -/
def SpansCase.count (c : SpansCase) : Option ℕ :=
  spans c.next c.still c.rides c.dip (through c.knots) c.a c.b c.fuel

/-- How a walk ended. -/
inductive Ended
  | counted
  | fuel
  | rides
  deriving BEq

/-- A copy of `spansFrom` that also tells how the walk ended and the least `|x - y|` over
the comparisons `x < y`, `x ≤ y` it made on values a walk in floating point would not have
exactly: the room the case is decided with. `exact` tells whether `t` is such a value: the
walk's start, its end, or a least step on from one. A tie between values that are not exact
leaves no room. -/
def watchFrom (c : SpansCase) : ℕ → ℚ → Bool → Bool → ℕ → ℕ → ℚ → Option ℕ × Ended × ℚ
  | 0, _, _, _, _, _, room => (none, .fuel, room)
  | n + 1, t, exact, inside, count, riding, room =>
    let room := if t = c.b then room else min room |c.b - t|
    if c.b ≤ t then (some count, .counted, room)
    else
      let d := |through c.knots t|
      let room := min room |c.share * d / c.lip - c.least|
      let riding := if c.still d then riding + 1 else 0
      if c.rides < riding then (none, .rides, room)
      else
        let t1 := c.next t d
        let exact1 := exact && c.still d
        let room := if t1 = c.b then (if exact1 then room else 0) else min room |c.b - t1|
        let t' := min c.b t1
        let exact' := if c.b ≤ t1 then true else exact1
        let g' := through c.knots t'
        if inside then
          let room := min room |g' - c.dip|
          if c.dip < g' then watchFrom c n t' exact' false count riding room
          else watchFrom c n t' exact' true count riding room
        else
          let room := min room |g' + c.dip|
          if g' < -c.dip then watchFrom c n t' exact' true (count + 1) riding room
          else watchFrom c n t' exact' false count riding room

/-- The watched walk of a case. -/
def SpansCase.watch (c : SpansCase) : Option ℕ × Ended × ℚ :=
  let ga := through c.knots c.a
  watchFrom c c.fuel c.a true (decide (ga < 0)) (if ga < 0 then 1 else 0) 0 |ga|

/-- The steepest slope between knots. -/
def steepest : List (ℚ × ℚ) → ℚ
  | (t0, v0) :: (t1, v1) :: rest => max (|v1 - v0| / (t1 - t0)) (steepest ((t1, v1) :: rest))
  | _ => 0

/-- The least power of two, from a half up, that is no less than `x`. -/
def powerAbove (x : ℚ) : ℚ := Id.run do
  let mut p : ℚ := 1 / 2
  for _ in [0:8] do
    if x ≤ p then break
    p := p * 2
  return p

def genSpansCase : Gen SpansCase := do
  let nk := 2 + (← below 6)
  let turning ← chance 1 2
  let fine ← chance 1 4
  let mut t := q (← between (-8) 8) 4
  let mut sign : Int := if (← chance 1 2) then 1 else -1
  let mut knots : Array (ℚ × ℚ) := #[]
  for _ in [0:nk] do
    let v ←
      if turning then do
        let m ← between 2 16
        pure (q (sign * m) 8)
      else if fine then do
        pure (q (← between (-64) 64) 32)
      else do
        pure (q (← between (-16) 16) 8)
    knots := knots.push (t, v)
    if ← chance 3 4 then sign := -sign
    t := t + q (← between 1 8) 4
  let first := knots[0]!.1
  let last := knots.back!.1
  let a := first + q (← between (-2) 2) 4
  let b ←
    if ← chance 1 40 then do pure (a - q (← between 0 2) 4)
    else do pure (last + q (← between (-2) 3) 4)
  let lip0 := powerAbove (steepest knots.toList)
  let lip := match ← below 16 with
    | 0 => lip0 / 2
    | 1 => lip0 / 4
    | 2 | 3 => lip0 * 2
    | _ => lip0
  let least ← pick #[0, q 1 64, q 1 64, q 1 32, q 1 32, q 1 16, q 1 16, q 1 8]
  let share ← pick #[q 1 4, q 1 2, q 3 4]
  let dip ← pick #[0, q 1 64, q 1 32, q 1 16, q 1 8, q 1 4]
  let rides ← pick #[0, 1, 2, 3, 4, 6, 8, 12, 20, 100]
  let fuel ← pick #[3, 6, 12, 25, 50, 100, 200, 400, 800]
  return { knots := knots.toList, lip, least, share, dip, rides, fuel, a, b }

def SpansCase.json (c : SpansCase) : String :=
  jObj [("knots", jArr (c.knots.map fun (t, v) => jArr [jRat t, jRat v])),
    ("lip", jRat c.lip), ("least", jRat c.least), ("share", jRat c.share), ("dip", jRat c.dip),
    ("rides", toString c.rides), ("fuel", toString c.fuel), ("from", jRat c.a),
    ("until", jRat c.b), ("count", jOptNat c.count)]

/-- The cases kept; how many of each kind (no span, one, two, more, ended by fuel of 6 at
most, of 25 at most, of more, ended by rides); how many with nowhere to walk; how many were
tried; and whether the watched walk gave the answer of `spans` every time. -/
structure SpansSet where
  cases : Array SpansCase := #[]
  kinds : Array ℕ := #[0, 0, 0, 0, 0, 0, 0, 0]
  flat : ℕ := 0
  tried : ℕ := 0
  agree : Bool := true

/-- How many of each kind are kept. -/
def spansWanted : Array ℕ := #[35, 40, 35, 30, 8, 10, 12, 30]

/-- The room a kept case is decided with, at the least. -/
def room : ℚ := 1 / 1048576

def genSpans : Gen SpansSet := do
  let mut s : SpansSet := {}
  for _ in [0:100000] do
    if s.kinds == spansWanted then break
    let c ← genSpansCase
    s := { s with tried := s.tried + 1 }
    let (count, ended, least) := c.watch
    if least < room then continue
    let flat := decide (c.b ≤ c.a)
    if flat && s.flat == 6 then continue
    let kind : ℕ :=
      match ended, count with
      | .fuel, _ => if c.fuel ≤ 6 then 4 else if c.fuel ≤ 25 then 5 else 6
      | .rides, _ => 7
      | .counted, some 0 => 0
      | .counted, some 1 => 1
      | .counted, some 2 => 2
      | .counted, _ => 3
    if s.kinds[kind]! == spansWanted[kind]! then continue
    s := { s with cases := s.cases.push c, kinds := s.kinds.modify kind (· + 1),
                  flat := if flat then s.flat + 1 else s.flat,
                  agree := s.agree && count == c.count }
  return s

/-! ### `about` -/

/-- The flags of `n` written in `len` binary digits, the lowest first. -/
def flags (len n : ℕ) : List Bool := (List.range len).map fun i => n.testBit i

/-- `k` flags up and `k` down, shuffled. -/
def genClosing (k : ℕ) : Gen (List Bool) := do
  let mut xs : Array Bool := (Array.replicate k true) ++ (Array.replicate k false)
  for i in [0:xs.size] do
    let j := i + (← below (xs.size - i))
    let x := xs[i]!
    xs := xs.set! i xs[j]!
    xs := xs.set! j x
  return xs.toList

/-- Every list of up to five flags, then lists of six to eight, most of the even ones made
to close up. -/
def genAbout : Gen (Array (List Bool)) := do
  let mut cases : Array (List Bool) := #[]
  for len in [0:6] do
    for n in [0:2 ^ len] do
      cases := cases.push (flags len n)
  for _ in [0:2000] do
    if cases.size == 200 then break
    let len ← pick #[6, 6, 7, 8, 8, 8]
    let ups ←
      if len % 2 == 0 && (← chance 3 4) then genClosing (len / 2)
      else do pure (flags len (← below (2 ^ len)))
    if cases.contains ups then continue
    cases := cases.push ups
  return cases

def aboutJson (ups : List Bool) : String :=
  jObj [("ups", jArr (ups.map jBool)),
    ("lows", match about ups with
      | none => "null"
      | some lows => jArr (lows.map toString))]

/-! ### `spread` -/

structure SpreadCase where
  low : Array (Option ℕ)
  edges : Array (List (ℕ × ℤ))
  /-- Made to agree: the edges' entries are true counts above a common base. -/
  sound : Bool

/-- A case whose edges agree with one count a piece, the seeds among them. With `bent`,
some entries or seeds are then changed. -/
def genSpreadSound (bent : Bool) : Gen SpreadCase := do
  let pieces := 4 + (← below 9)
  let mut truth : Array ℕ := #[]
  for _ in [0:pieces] do
    truth := truth.push (← pick #[0, 0, 0, 0, 0, 1, 1, 1, 2, 2])
  let mut low : Array (Option ℕ) := #[]
  for k in [0:pieces] do
    low := low.push (if ← chance 2 5 then some truth[k]! else none)
  let nedges := 2 + (← below 7)
  let mut edges : Array (List (ℕ × ℤ)) := #[]
  for _ in [0:nedges] do
    let n ← below 7
    let base ← between (-2) 0
    let mut l : List (ℕ × ℤ) := []
    for _ in [0:n] do
      let k ← below pieces
      l := l ++ [(k, (truth[k]! : ℤ) + base)]
    edges := edges.push l
  if bent then
    for _ in [0:1 + (← below 2)] do
      if ← chance 1 3 then
        let k ← below pieces
        low := low.set! k (some (← pick #[0, 0, 1, 2]))
      else
        let i ← below nedges
        let l := edges[i]!
        if l.length > 0 then
          let j ← below l.length
          let above ← between (-2) 2
          edges := edges.set! i (l.set j (l[j]!.1, above))
  return { low, edges, sound := !bent }

/-- A case with nothing made to agree. -/
def genSpreadLoose : Gen SpreadCase := do
  let pieces := 4 + (← below 9)
  let mut low : Array (Option ℕ) := #[]
  for _ in [0:pieces] do
    low := low.push
      (← pick #[none, none, none, none, none, some 0, some 0, some 0, some 1, some 2])
  let nedges := 2 + (← below 7)
  let mut edges : Array (List (ℕ × ℤ)) := #[]
  for _ in [0:nedges] do
    let n ← below 7
    let mut l : List (ℕ × ℤ) := []
    for _ in [0:n] do
      l := l ++ [(← below pieces, ← between (-2) 2)]
    edges := edges.push l
  return { low, edges, sound := false }

def genSpread : Gen (Array SpreadCase) := do
  let mut cases : Array SpreadCase := #[]
  for i in [0:200] do
    let c ←
      match i % 10 with
      | 0 | 1 | 2 | 3 => genSpreadSound false
      | 4 | 5 | 6 => genSpreadSound true
      | _ => genSpreadLoose
    cases := cases.push c
  return cases

def jOptNats (xs : Array (Option ℕ)) : String := jArr (xs.toList.map jOptNat)

def SpreadCase.json (c : SpreadCase) : String :=
  let (told, torn) := spread c.edges c.low
  jObj [("low", jOptNats c.low),
    ("edges", jArr (c.edges.toList.map fun l =>
      jArr (l.map fun (k, above) => jArr [toString k, toString above]))),
    ("told", jOptNats told),
    ("torn", jArr (torn.map fun (i, j, k) => jArr [toString i, toString j, toString k]))]

/-! ### `find` -/

structure FindCase where
  box : Box
  pts : List (ℚ × ℚ)
  eps : ℚ
  fuel : ℕ

/-- A coordinate for a point sought, by the side `[lo, hi]` of the box: within it, on its
end, on its middle, or outside it. -/
def genCoord (lo hi : ℚ) : Gen ℚ := do
  match ← below 10 with
  | 0 => pure lo
  | 1 => pure hi
  | 2 => pure ((lo + hi) / 2)
  | 3 => pure (lo - q (← between 1 8) 4)
  | 4 => pure (hi + q (← between 1 8) 4)
  | _ => pure (lo + q (← between 0 (Rat.floor (64 * (hi - lo)))) 64)

def genFindCase : Gen FindCase := do
  let x ← between (-32) 32
  let y ← between (-32) 32
  let sides : Array ℚ := #[q 1 2, 1, q 3 2, 2, 3, 4, 5, 8]
  let w ← if ← chance 1 25 then pure 0 else pick sides
  let h ← if ← chance 1 25 then pure 0 else pick sides
  let lo : ℚ × ℚ := (q x 4, q y 4)
  let hi : ℚ × ℚ := (lo.1 + w, lo.2 + h)
  let n ← below 7
  let mut pts : List (ℚ × ℚ) := []
  for _ in [0:n] do
    pts := pts ++ [(← genCoord lo.1 hi.1, ← genCoord lo.2 hi.2)]
  let eps ← pick #[q 1 16, q 1 8, q 1 4, q 1 2, 1, 2, 4]
  let fuel ← pick #[0, 1, 2, 3, 4, 6, 8, 10, 14, 20, 30]
  return { box := ⟨lo, hi⟩, pts, eps, fuel }

def FindCase.found (c : FindCase) : List Box := find c.pts c.eps c.fuel c.box

def jBox (b : Box) : String := jArr [jRat b.lo.1, jRat b.lo.2, jRat b.hi.1, jRat b.hi.2]

def FindCase.json (c : FindCase) : String :=
  jObj [("box", jBox c.box), ("pts", jArr (c.pts.map fun p => jArr [jRat p.1, jRat p.2])),
    ("eps", jRat c.eps), ("fuel", toString c.fuel), ("found", jArr (c.found.map jBox))]

def genFind : Gen (Array FindCase) := do
  let mut cases : Array FindCase := #[]
  for _ in [0:200] do
    cases := cases.push (← genFindCase)
  return cases

/-! ### `inSlide` -/

structure SlideCase where
  faces : List (Vec × ℚ)
  v : Vec
  points : List (Vec × Bool)
  /-- Whether the body grown, the body shrunk and the body itself gave one answer at every
  point kept. -/
  agree : Bool

/-- The six faces of the box from `lo` to `hi`. -/
def boxFaces (lo hi : Vec) : List (Vec × ℚ) :=
  [((1, 0, 0), hi.1), ((-1, 0, 0), -lo.1), ((0, 1, 0), hi.2.1), ((0, -1, 0), -lo.2.1),
    ((0, 0, 1), hi.2.2), ((0, 0, -1), -lo.2.2)]

/-- The body with every face moved out by `d`. -/
def grown (faces : List (Vec × ℚ)) (d : ℚ) : List (Vec × ℚ) :=
  faces.map fun (n, c) => (n, c + d)

/-- Unit normals with rational parts. -/
def normals : Array Vec :=
  #[(q 3 5, q 4 5, 0), (q 4 5, q 3 5, 0), (0, q 3 5, q 4 5), (q 3 5, 0, q 4 5), (q 4 5, 0, q 3 5),
    (0, q 4 5, q 3 5), (q 2 3, q 2 3, q 1 3), (q 1 3, q 2 3, q 2 3), (q 2 3, q 1 3, q 2 3),
    (q 2 7, q 3 7, q 6 7), (q 6 7, q 2 7, q 3 7), (q 3 7, q 6 7, q 2 7), (q 1 9, q 4 9, q 8 9),
    (q 4 9, q 7 9, q 4 9), (q 5 13, q 12 13, 0), (0, q 5 13, q 12 13)]

/-- `x` to the nearest quarter. -/
def toQuarter (x : ℚ) : ℚ := q (Rat.floor (4 * x + 1 / 2)) 4

/-- The vector's part along the axis `j`. -/
def part (a : Vec) (j : ℕ) : ℚ := if j = 0 then a.1 else if j = 1 then a.2.1 else a.2.2

/-- The vector with `x` for its part along the axis `j`. -/
def setPart (a : Vec) (j : ℕ) (x : ℚ) : Vec :=
  if j = 0 then (x, a.2.1, a.2.2) else if j = 1 then (a.1, x, a.2.2) else (a.1, a.2.1, x)

/-- A point to ask about: anywhere about the swept box, or beside the box's own side at some
instant of the slide. -/
def genPoint (lo hi v : Vec) : Gen Vec := do
  if ← chance 1 3 then
    let mut x : Vec := (0, 0, 0)
    for j in [0:3] do
      let a := min (part lo j) (part lo j + part v j) - 2
      let b := max (part hi j) (part hi j + part v j) + 2
      let n := Rat.floor (2 * (b - a))
      x := setPart x j (q (Rat.floor (2 * a)) 2 + q (← between 0 n) 2)
    return x
  else
    let t := q (← between 0 8) 8
    let j ← below 3
    let mut y : Vec := (0, 0, 0)
    for i in [0:3] do
      y := setPart y i (part lo i + (part hi i - part lo i) * q (← between 0 8) 8)
    y := setPart y j (if ← chance 1 2 then part lo j else part hi j)
    let off ← pick #[-2, -1, q (-1) 2, q (-1) 4, q 1 4, q 1 2, 1, 2]
    let mut x : Vec := (0, 0, 0)
    for i in [0:3] do
      x := setPart x i (toQuarter (part y i + t * part v i + (if i = j then off else 0)))
    return x

/-- The points of a case: of forty asked about, those whose answer is the same for the body
grown by 1/64 and shrunk by 1/64. -/
def genPoints (faces : List (Vec × ℚ)) (lo hi v : Vec) : Gen (List (Vec × Bool) × Bool) := do
  let mut points : List (Vec × Bool) := []
  let mut agree := true
  for _ in [0:40] do
    let x ← genPoint lo hi v
    let more := inSlide (grown faces (q 1 64)) v x
    let less := inSlide (grown faces (q (-1) 64)) v x
    if more != less then continue
    let is := inSlide faces v x
    if is != more then agree := false
    if points.any fun p => p.1 == x then continue
    points := points ++ [(x, is)]
  return (points, agree)

/-- A slide with no part zero, along no face. -/
def genSlide (faces : List (Vec × ℚ)) : Gen Vec := do
  let mut v : Vec := (1, 1, 1)
  for _ in [0:100] do
    let mut w : Vec := (0, 0, 0)
    for j in [0:3] do
      let n ← between 1 24
      let d ← pick #[1, 1, 2, 3, 4]
      w := setPart w j (q (if ← chance 1 2 then n else -n) d)
    v := w
    if faces.all fun f => dot f.1 v != 0 then break
  return v

def genSlideCase (i : ℕ) : Gen SlideCase := do
  if i < 2 then
    let lo : Vec := (-10, -6, 0)
    let hi : Vec := (10, 6, 8)
    let v : Vec := if i = 0 then (7, 3, 2) else (-4, 9, 5)
    let faces := boxFaces lo hi
    let (points, agree) ← genPoints faces lo hi v
    return { faces, v, points, agree }
  let mut lo : Vec := (0, 0, 0)
  let mut hi : Vec := (0, 0, 0)
  for j in [0:3] do
    let a := q (← between (-24) 8) 2
    lo := setPart lo j a
    hi := setPart hi j (a + q (← between 2 40) 2)
  let mut faces := boxFaces lo hi
  let extra := match ← below 10 with
    | 0 => 1
    | 1 => 2
    | _ => 0
  for _ in [0:extra] do
    let mut n ← pick normals
    for j in [0:3] do
      if ← chance 1 2 then n := setPart n j (-(part n j))
    let mut top : ℚ := 0
    let mut bottom : ℚ := 0
    for j in [0:3] do
      top := top + max (part n j * part lo j) (part n j * part hi j)
      bottom := bottom + min (part n j * part lo j) (part n j * part hi j)
    let c := toQuarter (top - (top - bottom) * q (← between 1 3) 8)
    faces := faces ++ [(n, c)]
  let v ← genSlide faces
  let (points, agree) ← genPoints faces lo hi v
  return { faces, v, points, agree }

def jVec (a : Vec) : String := jArr [jRat a.1, jRat a.2.1, jRat a.2.2]

def SlideCase.json (c : SlideCase) : String :=
  jObj [("faces", jArr (c.faces.map fun (n, d) =>
      jArr [jRat n.1, jRat n.2.1, jRat n.2.2, jRat d])),
    ("slide", jVec c.v),
    ("points", jArr (c.points.map fun (x, is) => jObj [("at", jVec x), ("in", jBool is)]))]

def genSlides : Gen (Array SlideCase) := do
  let mut cases : Array SlideCase := #[]
  for i in [0:200] do
    cases := cases.push (← genSlideCase i)
  return cases

end Vectors

open Vectors in
def main : IO Unit := do
  IO.FS.createDirAll "vectors"
  -- `spans`
  let (spans, seed) := genSpans.run 20261212
  unless spans.agree do throw <| IO.userError "spans: the watched walk and `spans` disagree"
  IO.FS.writeFile "vectors/spans.json" (jFile (spans.cases.toList.map SpansCase.json))
  let k := spans.kinds
  IO.println <| s!"spans.json: {spans.cases.size} cases of {spans.tried} tried: " ++
    s!"{k[0]!} with no span, {k[1]!} with one, {k[2]!} with two, {k[3]!} with more, " ++
    s!"{k[4]! + k[5]! + k[6]!} ended by fuel (null; {k[4]!} with fuel of 6 at most, " ++
    s!"{k[5]!} of 25 at most, {k[6]!} of more), {k[7]!} ended by rides (null); " ++
    s!"{spans.flat} with until at or before from"
  -- `about`
  let (abouts, seed) := genAbout.run seed
  IO.FS.writeFile "vectors/about.json" (jFile (abouts.toList.map aboutJson))
  let closing := (abouts.filter fun ups => (about ups).isSome).size
  IO.println <| s!"about.json: {abouts.size} cases: {closing} close up, " ++
    s!"{abouts.size - closing} do not (null)"
  -- `spread`
  let (spreads, seed) := genSpread.run seed
  for c in spreads do
    if c.sound && !(spread c.edges c.low).2.isEmpty then
      throw <| IO.userError "spread: a case made to agree is torn"
  IO.FS.writeFile "vectors/spread.json" (jFile (spreads.toList.map SpreadCase.json))
  let torn := (spreads.filter fun c => !(spread c.edges c.low).2.isEmpty).size
  let grew := (spreads.filter fun c => (spread c.edges c.low).1 != c.low).size
  IO.println <| s!"spread.json: {spreads.size} cases: {torn} with torn, " ++
    s!"{spreads.size - torn} with none; {grew} tell a piece its count"
  -- `find`
  let (finds, seed) := genFind.run seed
  IO.FS.writeFile "vectors/find.json" (jFile (finds.toList.map FindCase.json))
  let none := (finds.filter fun c => c.found.isEmpty).size
  let short := (finds.filter fun c => c.found.any fun b => !Box.small c.eps b).size
  IO.println <| s!"find.json: {finds.size} cases: {none} find nothing, " ++
    s!"{short} run out of fuel before a box is small"
  -- `inSlide`
  let (slides, _) := genSlides.run seed
  unless slides.all (·.agree) do
    throw <| IO.userError "slide: the body's answer is not that of the body grown and shrunk"
  IO.FS.writeFile "vectors/slide.json" (jFile (slides.toList.map SlideCase.json))
  let points := slides.foldl (fun n c => n + c.points.length) 0
  let inside := slides.foldl (fun n c => n + (c.points.filter (·.2)).length) 0
  let cut := (slides.filter fun c => c.faces.length > 6).size
  IO.println <| s!"slide.json: {slides.size} cases, {cut} with faces beyond the box's six: " ++
    s!"{points} points, {inside} in, {points - inside} out"
