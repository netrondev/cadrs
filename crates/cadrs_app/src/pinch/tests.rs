//! The listener against a compositor of the tests' own ([`Compositor`]): the few messages a pinch
//! takes, written as the Wayland wire has them, so no session and no touchpad are needed.

use std::io::{Read, Write};
use std::time::{Duration, Instant};

use bevy::camera::RenderTarget;
use bevy::picking::pointer::{Location, PointerId, PointerLocation, PointerMap};
use cadrs_ui::gesture::{GesturePlugin, ViewGesture};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_surface::WlSurface;

use super::*;

/// How long a test waits for the other side before it fails.
const PATIENCE: Duration = Duration::from_secs(10);

const DISPLAY: &str = "wl_display";
const REGISTRY: &str = "wl_registry";
const COMPOSITOR: &str = "wl_compositor";
const SURFACE: &str = "wl_surface";
const SEAT: &str = "wl_seat";
const POINTER: &str = "wl_pointer";
const GESTURES: &str = "zwp_pointer_gestures_v1";
const PINCH: &str = "zwp_pointer_gesture_pinch_v1";

/// What the compositor offers, by name (its place here, from 1), and the version.
const GLOBALS: [(&str, u32); 3] = [(COMPOSITOR, 4), (SEAT, 7), (GESTURES, 3)];

/// The compositor's end of the connection: what the client made, by its number.
struct Compositor {
    socket: UnixStream,
    objects: Vec<(u32, String)>,
    /// Whether its seat has a pointer.
    pointer: bool,
}

/// A message's arguments, read in order.
struct Args(std::collections::VecDeque<u32>);

impl Args {
    fn int(&mut self) -> u32 {
        self.0.pop_front().expect("an argument")
    }

    fn string(&mut self) -> String {
        let len = self.int() as usize;
        let bytes: Vec<u8> = (0..len.div_ceil(4))
            .flat_map(|_| self.int().to_ne_bytes())
            .collect();
        // (Its length counts the zero that ends it.)
        String::from_utf8(bytes[..len - 1].to_vec()).expect("a name")
    }
}

/// A string argument's words: its length with the zero that ends it, then its bytes.
fn words(text: &str) -> Vec<u32> {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    let len = bytes.len() as u32;
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    std::iter::once(len)
        .chain(
            bytes
                .chunks_exact(4)
                .map(|w| u32::from_ne_bytes([w[0], w[1], w[2], w[3]])),
        )
        .collect()
}

/// A `fixed` argument: 24 bits before the point and 8 after.
fn fixed(x: f64) -> u32 {
    ((x * 256.0).round() as i32) as u32
}

impl Compositor {
    fn new(pointer: bool) -> (Self, Connection) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_read_timeout(Some(PATIENCE)).unwrap();
        let compositor = Self {
            socket: ours,
            objects: vec![(1, DISPLAY.into())],
            pointer,
        };
        (compositor, Connection::from_socket(theirs).unwrap())
    }

    fn send(&mut self, object: u32, opcode: u32, args: &[u32]) {
        let size = 4 * (2 + args.len() as u32);
        let message: Vec<u8> = [object, size << 16 | opcode]
            .iter()
            .chain(args)
            .flat_map(|w| w.to_ne_bytes())
            .collect();
        self.socket.write_all(&message).unwrap();
    }

    fn word(&mut self) -> u32 {
        let mut word = [0; 4];
        self.socket.read_exact(&mut word).expect("a request");
        u32::from_ne_bytes(word)
    }

    /// Answers the client's next request.
    fn serve(&mut self) {
        let object = self.word();
        let head = self.word();
        let (size, opcode) = (head >> 16, head & 0xffff);
        let mut args = Args((2..size / 4).map(|_| self.word()).collect());
        let at = self.objects.iter().position(|(id, _)| *id == object);
        let at = at.expect("a request of an object that is there");
        let of = self.objects[at].1.clone();
        let mut made = |id: u32, what: &str| self.objects.push((id, what.into()));
        match (of.as_str(), opcode) {
            (DISPLAY, 1) => {
                let registry = args.int();
                made(registry, REGISTRY);
                for (name, (interface, version)) in (1..).zip(GLOBALS) {
                    let args: Vec<u32> = std::iter::once(name)
                        .chain(words(interface))
                        .chain([version])
                        .collect();
                    self.send(registry, 0, &args);
                }
            }
            (REGISTRY, 0) => {
                let (_name, interface, _version, id) =
                    (args.int(), args.string(), args.int(), args.int());
                made(id, &interface);
                if interface == SEAT {
                    self.send(id, 0, &[u32::from(self.pointer)]);
                }
            }
            (COMPOSITOR, 0) => made(args.int(), SURFACE),
            (SEAT, 0) => {
                made(args.int(), POINTER);
                assert!(self.pointer, "asked a seat without one for its pointer");
            }
            (GESTURES, 1) => made(args.int(), PINCH),
            (POINTER, 1) | (PINCH, 0) => {
                self.objects.remove(at);
            }
            other => panic!("a request the test doesn't know: {other:?}"),
        }
    }

    fn find(&self, what: &str) -> Option<u32> {
        let found = self.objects.iter().find(|(_, w)| w == what);
        found.map(|(id, _)| *id)
    }

    /// Serves the client until it has (or no longer has) such an object.
    fn until(&mut self, what: &str, there: bool) {
        while self.find(what).is_some() != there {
            self.serve();
        }
    }

    /// The seat's pointer comes or goes.
    fn set_pointer(&mut self, pointer: bool) {
        self.pointer = pointer;
        let seat = self.find(SEAT).unwrap();
        self.send(seat, 0, &[u32::from(pointer)]);
    }

    /// A whole pinch over a surface: the fingers land, go to each scale, and lift.
    fn pinch(&mut self, surface: &WlSurface, fingers: u32, scales: &[f64], cancelled: bool) {
        let pinch = self.find(PINCH).unwrap();
        self.send(pinch, 0, &[1, 0, surface.id().protocol_id(), fingers]);
        for scale in scales {
            // (Moved and turned too: a pinch only zooms.)
            let args = [0, fixed(3.0), fixed(-2.0), fixed(*scale), fixed(5.0)];
            self.send(pinch, 1, &args);
        }
        self.send(pinch, 2, &[2, 0, u32::from(cancelled)]);
    }
}

/// winit's side of the connection: what makes the window.
struct Winit;

wayland_client::delegate_noop!(Winit: ignore WlRegistry);
wayland_client::delegate_noop!(Winit: ignore WlCompositor);
wayland_client::delegate_noop!(Winit: ignore WlSurface);

/// An app with a window, its pointer at `at`, and the listener on a compositor: the window's
/// surface and another.
fn app(pointer: bool, at: Vec2) -> (App, Compositor, [WlSurface; 2]) {
    let (compositor, connection) = Compositor::new(pointer);
    let queue = connection.new_event_queue::<Winit>();
    let handle = queue.handle();
    let registry = connection.display().get_registry(&handle, ());
    let (name, version) = (1, GLOBALS[0].1);
    let globals: WlCompositor = registry.bind(name, version, &handle, ());
    let surfaces = [(); 2].map(|()| globals.create_surface(&handle, ()));
    let window = surfaces[0].id().as_ptr() as usize;
    let listener = Listener::spawn("pinch", connection, move |connection, tx, wake| {
        run(&connection, window, &wake, move |pinched| {
            let _ = tx.send(pinched);
        });
    })
    .unwrap();

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, GesturePlugin, PinchPlugin))
        // (A pointer enters itself there.)
        .init_resource::<PointerMap>()
        .insert_resource(listener);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow))
        .id();
    let target = RenderTarget::default().normalize(Some(window)).unwrap();
    app.world_mut().spawn((
        PointerId::Mouse,
        PointerLocation::new(Location {
            target,
            position: at,
        }),
    ));
    (app, compositor, surfaces)
}

/// The next `count` gestures the app's views are given.
fn gestures(app: &mut App, count: usize) -> Vec<ViewGesture> {
    let mut out = Vec::new();
    let start = Instant::now();
    while out.len() < count {
        assert!(start.elapsed() < PATIENCE, "only {out:?}");
        app.update();
        let mut messages = app.world_mut().resource_mut::<Messages<ViewGesture>>();
        out.extend(messages.drain());
        std::thread::sleep(Duration::from_millis(1));
    }
    out
}

fn zoom(gestures: &[ViewGesture]) -> f32 {
    gestures.iter().map(|g| g.zoom).product()
}

/// Whatever steps a pinch comes in, what its events multiply to is how much further apart the
/// fingers ended than they landed; apart is positive and together negative, as on macOS.
#[test]
fn a_pinchs_steps_multiply_to_its_scale() {
    for scales in [
        &[2.0][..],
        &[1.25, 1.5, 2.0],
        &[0.5, 0.25],
        &[1.5, 0.75, 1.0],
    ] {
        let mut pinching = Pinching::LANDED;
        let mut before = 1.0;
        let mut total = 1.0;
        for scale in scales {
            let Pinched(by) = pinching.to(*scale).unwrap();
            assert_eq!(by > 0.0, *scale > before, "{before} to {scale}: {by}");
            before = *scale;
            total *= 1.0 + f64::from(by);
        }
        let end = scales.last().unwrap();
        assert!(
            (total - end).abs() < f64::from(f32::EPSILON) * 4.0,
            "{total} {end}"
        );
    }
}

/// Fingers at one point have no scale to go on from: the event is passed over, and the next is
/// from the last that had one.
#[test]
fn a_scale_of_nothing_is_passed_over() {
    let mut pinching = Pinching::LANDED;
    assert_eq!(pinching.to(0.0), None);
    assert_eq!(pinching.to(2.0), Some(Pinched(1.0)));
}

/// A pinch the compositor reports over the window zooms the view about the pointer, by as much
/// as the fingers went apart; each pinch starts anew. One over another surface, one of three
/// fingers, and one without its window's beginning do nothing.
#[test]
fn a_compositors_pinch_zooms_the_view() {
    let at = Vec2::new(300.0, 200.0);
    let (mut app, mut compositor, [window, other]) = app(true, at);
    compositor.until(PINCH, true);

    compositor.pinch(&other, 2, &[3.0], false);
    compositor.pinch(&window, 3, &[3.0], false);
    compositor.pinch(&window, 2, &[1.25, 1.5, 2.0], false);
    let apart = gestures(&mut app, 3);
    assert_eq!(zoom(&apart), 2.0);
    assert!(
        apart
            .iter()
            .all(|g| g.at == at && g.pan == Vec2::ZERO && g.rotate == Vec2::ZERO && g.roll == 0.0)
    );

    // A cancelled one zoomed all the same.
    compositor.pinch(&window, 2, &[0.5], true);
    compositor.pinch(&window, 2, &[0.5], false);
    assert_eq!(zoom(&gestures(&mut app, 2)), 0.25);
}

/// A seat is asked for its pointer only while it has one (it is a protocol error otherwise), and
/// anew when it comes back: a touchpad switched off and on still pinches.
#[test]
fn a_touchpad_that_comes_back_still_pinches() {
    let (mut app, mut compositor, [window, _]) = app(false, Vec2::ZERO);
    compositor.until(SEAT, true);
    compositor.until(GESTURES, true);
    compositor.set_pointer(true);
    compositor.until(PINCH, true);
    compositor.set_pointer(false);
    compositor.until(PINCH, false);
    compositor.until(POINTER, false);
    compositor.set_pointer(true);
    compositor.until(PINCH, true);
    compositor.pinch(&window, 2, &[2.0], false);
    assert_eq!(zoom(&gestures(&mut app, 1)), 2.0);
}

/// The frame the app closes in ends the thread: winit frees the connection right after it.
#[test]
fn closing_ends_the_listener() {
    let (mut app, mut compositor, _) = app(true, Vec2::ZERO);
    compositor.until(PINCH, true);
    assert!(!app.world().resource::<Listener<Pinched>>().has_ended());
    app.world_mut().write_message(AppExit::Success);
    app.update();
    assert!(app.world().resource::<Listener<Pinched>>().has_ended());
}
