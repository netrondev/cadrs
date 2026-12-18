//! STEP surfaces swept from a parabola or a hyperbola (`SURFACE_OF_LINEAR_EXTRUSION`,
//! `SURFACE_OF_REVOLUTION`): the curves have no ends, so the face's boundary says how much of
//! them it needs. Such faces used to be left out of the body. Files written by hand, volumes
//! from the curves' integrals.

use cadrs_kernel::native::{NativeKernel, step};
use cadrs_kernel::*;

/// The records of a file being written; each call gives its record's number.
#[derive(Default)]
struct File(Vec<String>);

impl File {
    fn add(&mut self, record: String) -> usize {
        self.0.push(record);
        self.0.len()
    }
    fn xyz(&mut self, kind: &str, [x, y, z]: [f64; 3]) -> usize {
        self.add(format!("{kind}('',({x:?},{y:?},{z:?}))"))
    }
    /// A placement at `o`, its z and x axes.
    fn axes(&mut self, o: [f64; 3], z: [f64; 3], x: [f64; 3]) -> usize {
        let o = self.xyz("CARTESIAN_POINT", o);
        let (z, x) = (self.xyz("DIRECTION", z), self.xyz("DIRECTION", x));
        self.add(format!("AXIS2_PLACEMENT_3D('',#{o},#{z},#{x})"))
    }
    fn vertex(&mut self, p: [f64; 3]) -> usize {
        let p = self.xyz("CARTESIAN_POINT", p);
        self.add(format!("VERTEX_POINT('',#{p})"))
    }
    fn vector(&mut self, d: [f64; 3]) -> usize {
        let d = self.xyz("DIRECTION", d);
        self.add(format!("VECTOR('',#{d},1.)"))
    }
    fn line(&mut self, o: [f64; 3], d: [f64; 3]) -> usize {
        let (o, d) = (self.xyz("CARTESIAN_POINT", o), self.vector(d));
        self.add(format!("LINE('',#{o},#{d})"))
    }
    fn edge(&mut self, a: usize, b: usize, curve: usize) -> usize {
        self.add(format!("EDGE_CURVE('',#{a},#{b},#{curve},.T.)"))
    }
    /// A face on `surface` round one loop of edges, each along it or not.
    fn face(&mut self, surface: usize, edges: &[(usize, bool)], same: bool) -> usize {
        let flag = |x: bool| if x { ".T." } else { ".F." };
        let l: Vec<String> = edges
            .iter()
            .map(|&(e, along)| {
                let o = self.add(format!("ORIENTED_EDGE('',*,*,#{e},{})", flag(along)));
                format!("#{o}")
            })
            .collect();
        let l = self.add(format!("EDGE_LOOP('',({}))", l.join(",")));
        let bound = self.add(format!("FACE_OUTER_BOUND('',#{l},.T.)"));
        self.add(format!(
            "ADVANCED_FACE('',(#{bound}),#{surface},{})",
            flag(same)
        ))
    }
    /// The solid of `faces`, read back: its volume and its faces, sound and nothing left out.
    fn read(mut self, faces: &[usize]) -> (f64, usize) {
        let f: Vec<String> = faces.iter().map(|f| format!("#{f}")).collect();
        let shell = self.add(format!("CLOSED_SHELL('',({}))", f.join(",")));
        let solid = self.add(format!("MANIFOLD_SOLID_BREP('',#{shell})"));
        let mm = self.add("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))".into());
        let context = self.add(format!(
            "(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm}))REPRESENTATION_CONTEXT('',''))"
        ));
        self.add(format!(
            "ADVANCED_BREP_SHAPE_REPRESENTATION('',(#{solid}),#{context})"
        ));
        let mut text = String::from(
            "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('AUTOMOTIVE_DESIGN'));\nENDSEC;\nDATA;\n",
        );
        for (i, r) in self.0.iter().enumerate() {
            text += &format!("#{}={r};\n", i + 1);
        }
        text += "ENDSEC;\nEND-ISO-10303-21;\n";
        let m = step::read(text.as_bytes()).unwrap();
        assert!(m.warnings.is_empty(), "{:?}", m.warnings);
        let body = m.parts[0].body.clone();
        assert!(body.check().is_empty(), "{:?}", body.check());
        let mut k = NativeKernel::new();
        let faces = body.faces.len();
        let id = k.insert(body);
        (k.mass_properties(id).unwrap().volume, faces)
    }
}

const X: [f64; 3] = [1.0, 0.0, 0.0];
const Y: [f64; 3] = [0.0, 1.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];

/// The prism 3 high between a conic's points (x, ∓y) and the chord through them.
fn prism(conic: &str, x: f64, y: f64) -> (f64, usize) {
    let mut f = File::default();
    let ends = [[x, -y], [x, y]];
    let v = [0.0, 3.0].map(|z| ends.map(|[x, y]| f.vertex([x, y, z])));
    let [low, high] = [0.0, 3.0].map(|z| {
        let at = f.axes([0.0, 0.0, z], Z, X);
        f.add(conic.replace("AT", &format!("#{at}")))
    });
    let arcs = [
        f.edge(v[0][0], v[0][1], low),
        f.edge(v[1][0], v[1][1], high),
    ];
    let chords = [0, 1].map(|i| {
        let l = f.line([x, -y, 3.0 * i as f64], Y);
        f.edge(v[i][0], v[i][1], l)
    });
    let ups = [0, 1].map(|j| {
        let l = f.line([x, ends[j][1], 0.0], Z);
        f.edge(v[0][j], v[1][j], l)
    });
    let up = f.vector(Z);
    let wall = f.add(format!("SURFACE_OF_LINEAR_EXTRUSION('',#{low},#{up})"));
    let round = |e: [usize; 2]| [(e[0], false), (ups[0], true), (e[1], true), (ups[1], false)];
    let wall = f.face(wall, &round(arcs), false);
    let flat = |f: &mut File, o: [f64; 3], n: [f64; 3], x: [f64; 3]| {
        let at = f.axes(o, n, x);
        f.add(format!("PLANE('',#{at})"))
    };
    let side = flat(&mut f, [x, 0.0, 0.0], X, Y);
    let turned = round(chords).map(|(e, along)| (e, !along));
    let side = f.face(side, &[turned[3], turned[2], turned[1], turned[0]], true);
    let floor = flat(&mut f, [0.0; 3], Z, X);
    let floor = f.face(floor, &[(arcs[0], true), (chords[0], false)], false);
    let top = flat(&mut f, [0.0, 0.0, 3.0], Z, X);
    let top = f.face(top, &[(chords[1], true), (arcs[1], false)], true);
    f.read(&[wall, side, floor, top])
}

/// The bowl a conic in the xz plane (its own axis z) makes turned about z, up to its points
/// at radius `r`, height `h`.
fn bowl(conic: &str, r: f64, h: f64) -> (f64, usize) {
    let mut f = File::default();
    let at = f.axes([0.0; 3], [0.0, -1.0, 0.0], Z);
    let conic = f.add(conic.replace("AT", &format!("#{at}")));
    let v = f.vertex([r, 0.0, h]);
    let top = f.axes([0.0, 0.0, h], Z, X);
    let rim = f.add(format!("CIRCLE('',#{top},{r:?})"));
    let rim = f.edge(v, v, rim);
    let (o, z) = (f.xyz("CARTESIAN_POINT", [0.0; 3]), f.xyz("DIRECTION", Z));
    let axis = f.add(format!("AXIS1_PLACEMENT('',#{o},#{z})"));
    let wall = f.add(format!("SURFACE_OF_REVOLUTION('',#{conic},#{axis})"));
    let wall = f.face(wall, &[(rim, false)], true);
    let lid = f.add(format!("PLANE('',#{top})"));
    let lid = f.face(lid, &[(rim, true)], true);
    f.read(&[wall, lid])
}

fn close(got: (f64, usize), want: f64, faces: usize) {
    assert!(
        (got.0 - want).abs() < 1e-6 * want,
        "{} mm³, want {want}",
        got.0
    );
    assert_eq!(got.1, faces);
}

/// x = y²/4 to x = 1: two thirds of the box round it.
#[test]
fn a_wall_extruded_from_a_parabola_reads() {
    close(prism("PARABOLA('',AT,1.)", 1.0, 2.0), 8.0, 4);
}

/// x² − y² = 1 to y = ± sinh 1: cosh 1 sinh 1 − 1 of area.
#[test]
fn a_wall_extruded_from_a_hyperbola_reads() {
    let (c, s) = (1f64.cosh(), 1f64.sinh());
    close(
        prism("HYPERBOLA('',AT,1.,1.)", c, s),
        3.0 * (c * s - 1.0),
        4,
    );
}

/// z = r²/4 to z = 1: half the cylinder round it.
#[test]
fn a_paraboloid_reads() {
    let want = std::f64::consts::PI * 2.0;
    close(bowl("PARABOLA('',AT,1.)", 2.0, 1.0), want, 2);
}

/// z² − r² = 1 from z = 1 to cosh 1: the integral of π(z² − 1).
#[test]
fn a_bowl_turned_from_a_hyperbola_reads() {
    let (c, s) = (1f64.cosh(), 1f64.sinh());
    let want = std::f64::consts::PI * (c.powi(3) / 3.0 - c + 2.0 / 3.0);
    close(bowl("HYPERBOLA('',AT,1.,1.)", s, c), want, 2);
}
