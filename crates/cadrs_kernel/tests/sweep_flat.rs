//! The flat sweep ([`sweep_profile`]) on shapes with a known answer and on the bench's boat seen
//! from the side, each checked at points by the sweep's own meaning: a point is in it where the
//! profile passes over the point.
use cadrs_kernel::native::NativeKernel;
use cadrs_kernel::*;
use nalgebra::{Point2, Point3, Rotation2, Unit, Vector2, Vector3};
use std::f64::consts::{PI, TAU};

type Q = Point2<f64>;
type W = Vector2<f64>;

/// The plane a boat is seen from the side on: x along it, z up.
fn side() -> Plane {
    Plane {
        origin: Point3::origin(),
        x_dir: Vector3::x_axis(),
        normal: Unit::new_unchecked(-Vector3::y()),
    }
}

fn line(a: (f64, f64), b: (f64, f64)) -> Curve2 {
    Curve2::Line {
        a: Q::new(a.0, a.1),
        b: Q::new(b.0, b.1),
        source: None,
    }
}

/// An arc about `c` from the angle `from` to `to`, in degrees.
fn arc(c: (f64, f64), radius: f64, from: f64, to: f64) -> Curve2 {
    Curve2::Arc {
        center: Q::new(c.0, c.1),
        radius,
        start_angle: from.to_radians(),
        sweep: (to - from).to_radians(),
        source: None,
    }
}

fn polygon(pts: &[(f64, f64)]) -> Loop {
    let curves = (0..pts.len())
        .map(|i| line(pts[i], pts[(i + 1) % pts.len()]))
        .collect();
    Loop { curves }
}

fn profile(outer: Loop, holes: Vec<Loop>) -> Profile {
    let region = Region {
        outer,
        holes,
        source: None,
    };
    Profile::new(side(), vec![region])
}

/// The bench's boat from the side: hull with a round bow, deck, wheelhouse with an arched
/// window and an overhanging roof, chimney, a porthole.
pub fn boat() -> Profile {
    let (sin, cos) = (-24f64).to_radians().sin_cos();
    let bow = (36.0 + 26.0 * cos, 26.0 + 26.0 * sin);
    let outer = Loop {
        curves: vec![
            line((2.0, 0.0), (36.0, 0.0)),
            arc((36.0, 26.0), 26.0, -90.0, -24.0),
            line(bow, (58.0, 17.5)),
            line((58.0, 17.5), (52.0, 15.5)),
            line((52.0, 15.5), (44.0, 15.5)),
            arc((44.0, 17.5), 2.0, -90.0, -180.0),
            line((42.0, 17.5), (42.0, 35.0)),
            line((42.0, 35.0), (45.0, 35.0)),
            line((45.0, 35.0), (45.0, 36.5)),
            arc((43.5, 36.5), 1.5, 0.0, 90.0),
            line((43.5, 38.0), (30.0, 38.0)),
            line((30.0, 38.0), (30.0, 46.0)),
            line((30.0, 46.0), (24.0, 46.0)),
            line((24.0, 46.0), (24.0, 38.0)),
            line((24.0, 38.0), (17.0, 38.0)),
            line((17.0, 38.0), (17.0, 35.0)),
            line((17.0, 35.0), (20.0, 35.0)),
            line((20.0, 35.0), (20.0, 15.5)),
            line((20.0, 15.5), (1.0, 15.5)),
            line((1.0, 15.5), (2.0, 0.0)),
        ],
    };
    let window = Loop {
        curves: vec![
            line((25.0, 21.0), (25.0, 27.0)),
            arc((30.5, 27.0), 5.5, 180.0, 0.0),
            line((36.0, 27.0), (36.0, 21.0)),
            line((36.0, 21.0), (25.0, 21.0)),
        ],
    };
    let porthole = Loop {
        curves: vec![Curve2::Circle {
            center: Q::new(50.0, 9.0),
            radius: 2.0,
            source: None,
        }],
    };
    profile(outer, vec![window, porthole])
}

/// A step of a motion in the plane's coordinates, its amount even from `from` to `to`.
#[derive(Clone, Copy)]
enum Step {
    Turn {
        about: (f64, f64),
        from: f64,
        to: f64,
    },
    Slide {
        from: (f64, f64),
        to: (f64, f64),
    },
}

/// Steps one after another at each instant, as [`PlanarStep`]s are.
#[derive(Clone)]
struct Motion(Vec<Step>);

/// A turn about a point while it slides: x ↦ R(turn·t)(x − about) + about + slide·t.
fn tumble(about: (f64, f64), turn: f64, slide: (f64, f64)) -> Motion {
    Motion(vec![
        Step::Turn {
            about,
            from: 0.0,
            to: turn,
        },
        Step::Slide {
            from: (0.0, 0.0),
            to: slide,
        },
    ])
}

impl Motion {
    fn steps(&self, plane: &Plane) -> Vec<PlanarStep> {
        let model = |(x, y): (f64, f64)| plane.to_model(Q::new(x, y));
        self.0
            .iter()
            .map(|s| match *s {
                Step::Turn { about, from, to } => PlanarStep::Turn {
                    about: model(about),
                    from,
                    to,
                },
                Step::Slide { from, to } => PlanarStep::Slide {
                    from: model(from) - plane.origin,
                    to: model(to) - plane.origin,
                },
            })
            .collect()
    }

    fn place(&self, t: f64, x: &Q) -> Q {
        self.0.iter().fold(*x, |x, s| match *s {
            Step::Turn { about, from, to } => {
                let c = Q::new(about.0, about.1);
                c + Rotation2::new(from + (to - from) * t) * (x - c)
            }
            Step::Slide { from, to } => {
                let (v0, v1) = (W::new(from.0, from.1), W::new(to.0, to.1));
                x + v0 + (v1 - v0) * t
            }
        })
    }

    fn unplace(&self, t: f64, p: &Q) -> Q {
        self.0.iter().rev().fold(*p, |x, s| match *s {
            Step::Turn { about, from, to } => {
                let c = Q::new(about.0, about.1);
                c + Rotation2::new(-(from + (to - from) * t)) * (x - c)
            }
            Step::Slide { from, to } => {
                let (v0, v1) = (W::new(from.0, from.1), W::new(to.0, to.1));
                x - v0 - (v1 - v0) * t
            }
        })
    }

    /// The whole turn's rate, and the most the origin's place moves for a unit of t.
    fn rates(&self) -> (f64, f64) {
        // (How far the origin gets, and how fast it goes, after each step.)
        let (mut turn, mut far, mut fast) = (0.0, 0.0f64, 0.0f64);
        for s in &self.0 {
            match *s {
                Step::Turn { about, from, to } => {
                    let c = W::new(about.0, about.1).norm();
                    fast += (to - from).abs() * (far + c);
                    far += 2.0 * c;
                    turn += to - from;
                }
                Step::Slide { from, to } => {
                    let (v0, v1) = (W::new(from.0, from.1), W::new(to.0, to.1));
                    far += v0.norm().max(v1.norm());
                    fast += (v1 - v0).norm();
                }
            }
        }
        (turn, fast)
    }

    /// The whole turn at t.
    fn turn(&self, t: f64) -> f64 {
        self.0
            .iter()
            .map(|s| match *s {
                Step::Turn { from, to, .. } => from + (to - from) * t,
                Step::Slide { .. } => 0.0,
            })
            .sum()
    }
}

/// A profile's loops as closed runs of chords, an arc's within 1e-6 of it.
fn chords(p: &Profile) -> Vec<Vec<Q>> {
    let run = |lp: &Loop| -> Vec<Q> {
        lp.curves
            .iter()
            .flat_map(|c| {
                let n = match c {
                    Curve2::Line { .. } => 1,
                    _ => 2048,
                };
                (0..n).map(move |i| c.point_at(i as f64 / n as f64))
            })
            .collect()
    };
    p.regions
        .iter()
        .flat_map(|r| std::iter::once(&r.outer).chain(&r.holes))
        .map(run)
        .collect()
}

fn distance(loops: &[Vec<Q>], x: &Q) -> f64 {
    let mut least = f64::INFINITY;
    for lp in loops {
        for i in 0..lp.len() {
            let (a, ab) = (lp[i], lp[(i + 1) % lp.len()] - lp[i]);
            let s = ((x - a).dot(&ab) / ab.norm_squared().max(1e-300)).clamp(0.0, 1.0);
            least = least.min((a + ab * s - x).norm());
        }
    }
    least
}

/// Whether x is in the loops' region: a ray from it crosses them an odd number of times.
fn inside(loops: &[Vec<Q>], x: &Q) -> bool {
    let d = W::new(0.7431, 0.6692);
    let mut crossings = 0;
    for lp in loops {
        for i in 0..lp.len() {
            let (a, ab) = (lp[i], lp[(i + 1) % lp.len()] - lp[i]);
            let den = d.perp(&ab);
            if den == 0.0 {
                continue;
            }
            let (lam, mu) = ((a - x).perp(&ab) / den, (a - x).perp(&d) / den);
            crossings += usize::from(lam > 0.0 && (0.0..1.0).contains(&mu));
        }
    }
    crossings % 2 == 1
}

/// Whether the profile passes over `p`, deeper than `depth` at some instant: the point's way
/// through the profile's frame, walked no farther at a time than its distance from the outline.
fn passed_over(outline: &[Vec<Q>], m: &Motion, p: &Q, depth: f64) -> bool {
    let (turn, fast) = m.rates();
    let mut t = 0.0;
    loop {
        let x = m.unplace(t, p);
        let d = distance(outline, &x);
        if d > depth && inside(outline, &x) {
            return true;
        }
        if t >= 1.0 {
            return false;
        }
        let speed = turn.abs() * (x.coords.norm() + d) + fast;
        t = (t + (d.max(0.25 * depth) / speed).max(1e-9)).min(1.0);
    }
}

/// The area the profile's loops enclose: lines and arcs in closed form, a spline by chords at
/// two finenesses, the finer's error taken out by the coarser's.
fn area(p: &Profile) -> f64 {
    let by_chords = |c: &Curve2, n: usize| -> f64 {
        (0..n)
            .map(|i| {
                let at = |i: usize| c.point_at(i as f64 / n as f64).coords;
                0.5 * at(i).perp(&at(i + 1))
            })
            .sum()
    };
    p.regions
        .iter()
        .flat_map(|r| std::iter::once(&r.outer).chain(&r.holes))
        .flat_map(|lp| &lp.curves)
        .map(|c| match c {
            Curve2::Arc {
                center,
                radius,
                sweep,
                ..
            } => 0.5 * (center.coords.perp(&(c.end() - c.start())) + radius * radius * sweep),
            Curve2::Line { .. } => by_chords(c, 1),
            _ => (4.0 * by_chords(c, 4096) - by_chords(c, 2048)) / 3.0,
        })
        .sum()
}

struct Swept {
    profile: Profile,
    area: f64,
    /// Of the points tried, how many the sweep and the profile's passing disagree on.
    wrong: usize,
}

/// `p` swept by `m`, checked at `points` points across its box and at two beside every curve
/// of its boundary; `CADRS_FLAT_OUT=<dir>` keeps a drawing and the swept region as a plate.
fn swept(name: &str, p: &Profile, m: &Motion, points: usize) -> Swept {
    /// How far from a boundary a point is tried: the chords are within 1e-6 of their curves.
    const CLEAR: f64 = 1e-4;
    let t0 = std::time::Instant::now();
    let out = sweep_profile(p, &m.steps(&p.plane)).unwrap();
    let took = t0.elapsed();
    let (outline, bound) = (chords(p), chords(&out));
    let (mut lo, mut hi) = (bound[0][0], bound[0][0]);
    for q in bound.iter().flatten() {
        (lo, hi) = (lo.inf(q), hi.sup(q));
    }
    let mut wrong = 0;
    let mut tried = 0;
    let mut check = |q: Q| {
        if distance(&bound, &q) < CLEAR {
            return;
        }
        tried += 1;
        let within = inside(&bound, &q);
        // (In the sweep: passed over at all. Outside it: not even grazed.)
        let passed = passed_over(&outline, m, &q, if within { 0.0 } else { 0.5 * CLEAR });
        if within != passed {
            wrong += 1;
            if wrong <= 5 {
                eprintln!("{name}: at {q} the sweep says {within}, the profile's passing {passed}");
            }
        }
    };
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut random = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    for _ in 0..points {
        let (u, v) = (random(), random());
        check(Q::new(lo.x + (hi.x - lo.x) * u, lo.y + (hi.y - lo.y) * v));
    }
    let curves: Vec<&Curve2> = out
        .regions
        .iter()
        .flat_map(|r| std::iter::once(&r.outer).chain(&r.holes))
        .flat_map(|lp| &lp.curves)
        .collect();
    for c in &curves {
        let (a, b) = (c.point_at(0.5 - 1e-4), c.point_at(0.5 + 1e-4));
        let n = W::new((b - a).y, -(b - a).x).normalize();
        let mid = c.point_at(0.5);
        check(mid + n * 1e-3);
        check(mid - n * 1e-3);
    }
    let area = area(&out);
    let (lines, arcs) = curves.iter().fold((0, 0), |(l, a), c| match c {
        Curve2::Line { .. } => (l + 1, a),
        Curve2::Arc { .. } => (l, a + 1),
        _ => (l, a),
    });
    eprintln!(
        "{name}: {} regions, {} holes, {} curves ({lines} lines, {arcs} arcs, {} splines of {} \
         poles), area {area:.9}, {wrong} wrong of {tried} points, {took:.2?}",
        out.regions.len(),
        out.regions.iter().map(|r| r.holes.len()).sum::<usize>(),
        curves.len(),
        curves.len() - lines - arcs,
        curves
            .iter()
            .map(|c| match c {
                Curve2::Spline { poles, .. } => poles.len(),
                _ => 0,
            })
            .sum::<usize>(),
    );
    if let Ok(dir) = std::env::var("CADRS_FLAT_OUT") {
        std::fs::create_dir_all(&dir).unwrap();
        draw(&format!("{dir}/{name}.svg"), &bound, &outline, m);
        plate(&format!("{dir}/{name}"), p, &out, m);
    }
    Swept {
        profile: out,
        area,
        wrong,
    }
}

/// The swept region filled, the profile where the motion starts and ends over it.
fn draw(file: &str, swept: &[Vec<Q>], outline: &[Vec<Q>], m: &Motion) {
    let all = || swept.iter().flatten();
    let (lo, hi) = all().fold((swept[0][0], swept[0][0]), |(lo, hi), q| {
        (lo.inf(q), hi.sup(q))
    });
    let path = |loops: &[Vec<Q>], at: &dyn Fn(&Q) -> Q| -> String {
        loops
            .iter()
            .map(|lp| {
                let pts: Vec<String> = lp
                    .iter()
                    .map(|q| {
                        let q = at(q);
                        format!("{:.4},{:.4}", q.x, -q.y)
                    })
                    .collect();
                format!("M{}Z", pts.join("L"))
            })
            .collect()
    };
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{} {} {} {}'>\n",
        lo.x - 5.0,
        -hi.y - 5.0,
        hi.x - lo.x + 10.0,
        hi.y - lo.y + 10.0
    );
    svg += "<rect x='-1000' y='-1000' width='3000' height='3000' fill='white'/>\n";
    svg += &format!(
        "<path d='{}' fill='#9cc4e4' fill-rule='evenodd' stroke='#1b4f72' stroke-width='0.3'/>\n",
        path(swept, &|q| *q)
    );
    for t in [0.0, 1.0] {
        svg += &format!(
            "<path d='{}' fill='#f5b041' fill-opacity='0.6' fill-rule='evenodd' stroke='#7e5109' \
             stroke-width='0.2'/>\n",
            path(outline, &|q| m.place(t, q))
        );
    }
    svg += "</svg>\n";
    std::fs::write(file, svg).unwrap();
}

/// `p` where the motion `m` has it at t.
fn placed(p: &Profile, m: &Motion, t: f64) -> Profile {
    let mut out = p.clone();
    let turn = m.turn(t);
    let curves = out
        .regions
        .iter_mut()
        .flat_map(|r| std::iter::once(&mut r.outer).chain(&mut r.holes))
        .flat_map(|lp| &mut lp.curves);
    for c in curves {
        match c {
            Curve2::Line { a, b, .. } => (*a, *b) = (m.place(t, a), m.place(t, b)),
            Curve2::Arc {
                center,
                start_angle,
                ..
            } => {
                *center = m.place(t, center);
                *start_angle += turn;
            }
            Curve2::Circle { center, .. } => *center = m.place(t, center),
            _ => unreachable!("a profile of lines, arcs and circles"),
        }
    }
    out
}

/// STEP files of the swept region as a plate 2 mm thick: alone, and with the profile where
/// the motion starts and ends standing half a millimetre proud of it.
fn plate(stem: &str, p: &Profile, swept: &Profile, m: &Motion) {
    let mut k = NativeKernel::new();
    let mut extrude = |p: &Profile, from: f64, depth: f64| {
        let mut spec = ExtrudeSpec::blind(p.plane.normal, depth);
        spec.start_offset = from;
        k.extrude_with(p, &spec).unwrap().bodies[0]
    };
    let region = extrude(swept, 0.0, 2.0);
    let ends = [
        extrude(&placed(p, m, 0.0), -0.5, 3.0),
        extrude(&placed(p, m, 1.0), -0.5, 3.0),
    ];
    let mass = k.mass_properties(region).unwrap();
    eprintln!(
        "{stem}: a plate of {:.6} mm³ in {} faces",
        mass.volume,
        k.faces(region).unwrap().len()
    );
    std::fs::write(
        format!("{stem}-swept.step"),
        k.export_step(&[region]).unwrap(),
    )
    .unwrap();
    let all = [region, ends[0], ends[1]];
    std::fs::write(format!("{stem}.step"), k.export_step(&all).unwrap()).unwrap();
}

#[test]
fn a_square_turned_sixty_degrees() {
    let p = profile(
        polygon(&[(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]),
        vec![],
    );
    let m = tumble((0.0, 0.0), PI / 3.0, (0.0, 0.0));
    let s = swept("square", &p, &m, 2000);
    // Four corners' arcs of 60° at √2, and between them the start's and the end's sides.
    let wanted = 4.0 * PI / 3.0 + 4.0 * (1.0 - 1.0 / 3f64.sqrt());
    assert!((s.area - wanted).abs() < 1e-9, "{} for {wanted}", s.area);
    assert_eq!(s.wrong, 0);
    // A turn about one point makes arcs and lines only.
    let curves = &s.profile.regions[0].outer.curves;
    assert!(
        curves
            .iter()
            .all(|c| matches!(c, Curve2::Line { .. } | Curve2::Arc { .. }))
    );
}

#[test]
fn a_disc_slid_while_it_turns() {
    let disc = Loop {
        curves: vec![Curve2::Circle {
            center: Q::new(1.0, 2.0),
            radius: 3.0,
            source: None,
        }],
    };
    let m = tumble((1.0, 2.0), 2.0, (30.0, 15.0));
    let s = swept("disc", &profile(disc, vec![]), &m, 2000);
    let wanted = PI * 9.0 + 6.0 * (30f64 * 30.0 + 15.0 * 15.0).sqrt();
    assert!((s.area - wanted).abs() < 1e-6, "{} for {wanted}", s.area);
    assert_eq!(s.wrong, 0);
}

#[test]
fn a_ring_slid_keeps_no_hole() {
    let circle = |radius: f64| Loop {
        curves: vec![Curve2::Circle {
            center: Q::origin(),
            radius,
            source: None,
        }],
    };
    let ring = profile(circle(5.0), vec![circle(3.0)]);
    // Slid by less than its hole is wide, a lens of the hole is never passed over.
    let short = swept(
        "ring-short",
        &ring,
        &tumble((0.0, 0.0), 0.0, (4.0, 0.0)),
        2000,
    );
    let lens = 2.0 * 9.0 * (2f64 / 3.0).acos() - 2.0 * 5f64.sqrt() * 2.0;
    let wanted = PI * 25.0 + 40.0 - lens;
    assert!(
        (short.area - wanted).abs() < 1e-9,
        "{} for {wanted}",
        short.area
    );
    assert_eq!((short.wrong, short.profile.regions[0].holes.len()), (0, 1));
    let long = swept(
        "ring-long",
        &ring,
        &tumble((0.0, 0.0), 0.0, (8.0, 0.0)),
        2000,
    );
    assert!(
        (long.area - (PI * 25.0 + 80.0)).abs() < 1e-9,
        "{}",
        long.area
    );
    assert_eq!((long.wrong, long.profile.regions[0].holes.len()), (0, 0));
}

#[test]
fn an_l_tumbled() {
    let l = polygon(&[
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, 10.0),
        (10.0, 10.0),
        (10.0, 40.0),
        (0.0, 40.0),
    ]);
    for (name, turn) in [("l-quarter", PI / 2.0), ("l-whole", TAU), ("l-back", -PI)] {
        let m = tumble((0.0, 15.0), turn, (120.0, 40.0));
        assert_eq!(
            swept(name, &profile(l.clone(), vec![]), &m, 3000).wrong,
            0,
            "{name}"
        );
    }
}

#[test]
fn the_boat_from_the_side_tumbled() {
    // The bench's tumble seen from the side: a turn about (0, 15) while it travels.
    for (name, turn) in [("boat-half-turn", PI), ("boat-whole-turn", TAU)] {
        let m = tumble((0.0, 15.0), turn, (200.0, 60.0));
        assert_eq!(swept(name, &boat(), &m, 4000).wrong, 0, "{name}");
    }
}

/// The bench's `swept/square-on-a-planet-carrier`: three kernels agree on its volume (through a
/// height of 2) to 5e-9 of it.
#[test]
fn a_square_on_a_planet_carrier() {
    let p = profile(
        polygon(&[(4.0, -1.0), (6.0, -1.0), (6.0, 1.0), (4.0, 1.0)]),
        vec![],
    );
    let m = Motion(vec![
        Step::Turn {
            about: (5.0, 0.0),
            from: 0.0,
            to: -3.0 * TAU,
        },
        Step::Turn {
            about: (0.0, 0.0),
            from: 0.0,
            to: TAU,
        },
    ]);
    let s = swept("planet", &p, &m, 4000);
    assert_eq!(s.wrong, 0);
    let wanted = 155.3366775343 / 2.0;
    assert!((s.area - wanted).abs() < 1e-6, "{} for {wanted}", s.area);
}

/// A prism moved in its planes fills its section's sweep through its height.
#[test]
fn a_bar_on_a_planet_carrier() {
    let mut p = profile(
        polygon(&[(4.0, -1.0), (6.0, -1.0), (6.0, 1.0), (4.0, 1.0)]),
        vec![],
    );
    p.plane = Plane::top();
    let m = Motion(vec![
        Step::Turn {
            about: (5.0, 0.0),
            from: 0.0,
            to: -3.0 * TAU,
        },
        Step::Turn {
            about: (0.0, 0.0),
            from: 0.0,
            to: TAU,
        },
    ]);
    let mut k = NativeKernel::new();
    let bar = k
        .extrude_with(&p, &ExtrudeSpec::blind(p.plane.normal, 2.0))
        .unwrap()
        .bodies[0];
    let motion = SolidMotion::Planar {
        normal: p.plane.normal,
        steps: m.steps(&p.plane),
    };
    let solid = k.sweep_solid(bar, &motion).unwrap().bodies[0];
    let volume = k.mass_properties(solid).unwrap().volume;
    eprintln!("planet: a bar's sweep of {volume:.9} mm³, for 155.3366775343");
    assert!((volume - 155.3366775343).abs() < 1e-6, "{volume}");
    // (The section's sweep in closed form, not the sampled route it falls back to.)
    let flat = area(&sweep_profile(&p, &m.steps(&p.plane)).unwrap());
    assert!(
        (volume - 2.0 * flat).abs() < 1e-8,
        "{volume} for twice {flat}"
    );
    let problems = k
        .get(solid)
        .unwrap()
        .check_with(cadrs_kernel::native::topo::CheckLevel::Full);
    assert!(problems.is_empty(), "{problems:?}");
}

/// The bench's `swept/rack-cut-tooth-space` whole: the tooth's sweep cut from a gear blank
/// (two kernels agree on what is left to 8e-11 of it).
#[test]
fn a_tooth_space_cut_by_a_rack() {
    let mut k = NativeKernel::new();
    let at = |y: f64| Plane::new(Point3::new(0.0, y, 0.0), Vector3::x(), -Vector3::y());
    let mut extrude = |p: &Profile, depth: f64| {
        k.extrude_with(p, &ExtrudeSpec::normal_to(p, depth))
            .unwrap()
            .bodies[0]
    };
    let blank = extrude(
        &Profile::of(at(0.0), vec![Loop::circle([0.0, 0.0], 22.0)]),
        -6.0,
    );
    let tooth = [
        [18.0, -0.842856],
        [24.0, -3.026666],
        [24.0, 3.026666],
        [18.0, 0.842856],
    ];
    let rack = extrude(&Profile::of(at(-2.0), vec![Loop::polygon(&tooth)]), -10.0);
    let (f0, f1) = (-PI / 3.0, PI / 3.0);
    let motion = SolidMotion::Planar {
        normal: Vector3::y_axis(),
        steps: vec![
            PlanarStep::Slide {
                from: Vector3::z() * (20.0 * f0),
                to: Vector3::z() * (20.0 * f1),
            },
            PlanarStep::Turn {
                about: Point3::origin(),
                from: f0,
                to: f1,
            },
        ],
    };
    let swept = k.sweep_solid(rack, &motion).unwrap().bodies[0];
    let left = k.boolean(BoolOp::Subtract, blank, &[swept]).unwrap().bodies[0];
    let volume = k.mass_properties(left).unwrap().volume;
    eprintln!("rack: {volume:.9} left of the blank, for 9042.502788955");
    assert!((volume - 9042.502788955).abs() < 1e-5, "{volume}");
}

/// The bench's `swept/plus-cut-wheel` whole: the plus's sweep cut from a wheel (two kernels
/// agree on what is left to 1e-11 of it).
#[test]
fn a_wheel_cut_by_a_plus() {
    let mut k = NativeKernel::new();
    let mut extrude = |p: &Profile, depth: f64| {
        k.extrude_with(p, &ExtrudeSpec::normal_to(p, depth))
            .unwrap()
            .bodies[0]
    };
    let wheel = extrude(
        &Profile::of(Plane::xy(-8.0), vec![Loop::circle([-50.0, 0.0], 40.0)]),
        6.0,
    );
    let plus = [
        [30.0, -4.0],
        [30.0, 4.0],
        [4.0, 4.0],
        [4.0, 30.0],
        [-4.0, 30.0],
        [-4.0, 4.0],
        [-30.0, 4.0],
        [-30.0, -4.0],
        [-4.0, -4.0],
        [-4.0, -30.0],
        [4.0, -30.0],
        [4.0, -4.0],
    ];
    let tool = extrude(
        &Profile::of(Plane::xy(-10.0), vec![Loop::polygon(&plus)]),
        10.0,
    );
    let motion = SolidMotion::Planar {
        normal: Vector3::z_axis(),
        steps: vec![
            PlanarStep::Turn {
                about: Point3::origin(),
                from: 0.0,
                to: 3.0 * PI,
            },
            PlanarStep::Turn {
                about: Point3::new(-50.0, 0.0, 0.0),
                from: 0.0,
                to: TAU,
            },
        ],
    };
    let swept = k.sweep_solid(tool, &motion).unwrap().bodies[0];
    let left = k.boolean(BoolOp::Subtract, wheel, &[swept]).unwrap().bodies[0];
    let volume = k.mass_properties(left).unwrap().volume;
    eprintln!("plus: {volume:.9} left of the blank, for 17485.5244499");
    assert!((volume - 17485.5244499).abs() < 1e-5, "{volume}");
}

/// The bench's `swept/rack-cut-tooth-space`: a rack's tooth rolled on a pitch circle.
#[test]
fn a_rack_tooth_rolled_on_its_pitch_circle() {
    let tooth = [
        (18.0, -0.842856),
        (24.0, -3.026666),
        (24.0, 3.026666),
        (18.0, 0.842856),
    ];
    let (f0, f1) = (-PI / 3.0, PI / 3.0);
    let m = Motion(vec![
        Step::Slide {
            from: (0.0, 20.0 * f0),
            to: (0.0, 20.0 * f1),
        },
        Step::Turn {
            about: (0.0, 0.0),
            from: f0,
            to: f1,
        },
    ]);
    assert_eq!(
        swept("rack", &profile(polygon(&tooth), vec![]), &m, 4000).wrong,
        0
    );
}

/// The bench's `swept/plus-cut-wheel`: a plus turning one and a half times while its frame
/// turns once.
#[test]
fn a_plus_in_mesh_with_a_wheel() {
    let plus = [
        (30.0, -4.0),
        (30.0, 4.0),
        (4.0, 4.0),
        (4.0, 30.0),
        (-4.0, 30.0),
        (-4.0, 4.0),
        (-30.0, 4.0),
        (-30.0, -4.0),
        (-4.0, -4.0),
        (-4.0, -30.0),
        (4.0, -30.0),
        (4.0, -4.0),
    ];
    let m = Motion(vec![
        Step::Turn {
            about: (0.0, 0.0),
            from: 0.0,
            to: 3.0 * PI,
        },
        Step::Turn {
            about: (-50.0, 0.0),
            from: 0.0,
            to: TAU,
        },
    ]);
    assert_eq!(
        swept("plus", &profile(polygon(&plus), vec![]), &m, 4000).wrong,
        0
    );
}

#[test]
fn a_profile_of_other_curves_is_refused() {
    let mut p = profile(polygon(&[(0.0, 0.0), (4.0, 0.0), (4.0, 3.0)]), vec![]);
    p.regions[0].outer.curves[0] = Curve2::Spline {
        degree: 1,
        knots: vec![0.0, 0.0, 1.0, 1.0],
        poles: vec![Q::new(0.0, 0.0), Q::new(4.0, 0.0)],
        weights: vec![],
        source: None,
    };
    let m = tumble((0.0, 0.0), 1.0, (0.0, 0.0));
    assert!(matches!(
        sweep_profile(&p, &m.steps(&p.plane)),
        Err(KernelError::Unsupported(_))
    ));
}
