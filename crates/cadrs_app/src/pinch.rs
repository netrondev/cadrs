//! A touchpad's pinch on Wayland, read off the compositor by hand.
//!
//! winit 0.30 sends a pinch on macOS and iOS only: its Wayland backend never asks for
//! `zwp_pointer_gestures_v1`, so on a Wayland session pinching did nothing. This module is that
//! missing half. It writes the [`PinchGesture`] Bevy writes for winit's, so a pinch takes one
//! path from there on (`cadrs_ui::gesture`). It reads winit's connection as the file drops do
//! (`crate::wayland`).
//!
//! - **The same scale as macOS.** There each event says how much larger than at the event before
//!   (0.1: a tenth larger), and a view multiplies by 1 + that. Wayland says the scale since the
//!   fingers landed, so each event's is divided by the last one's ([`Pinching::to`]).
//! - **Wakes the app.** The compositor sends no pointer motion with a pinch, so winit has nothing
//!   to run a frame for while the app sleeps (`cadrs_harness::idle`): the thread wakes it.
//! - **Two fingers on the window itself**, as on macOS and in winit 0.31: more fingers are the
//!   desktop's gestures.
//! - **A cancelled pinch keeps its zoom**, as elsewhere: the compositor cancels one when
//!   another finger lands, and jumping back would be a surprise.
//!
//! On X11 a pinch still does nothing: XInput 2.4 has gesture events, but winit doesn't select
//! them.
//!
//! winit 0.31 sends Wayland's pinches itself: this module goes when Bevy moves to it, or a pinch
//! would count twice.

use std::os::unix::net::UnixStream;

use bevy::input::gestures::PinchGesture;
use bevy::prelude::*;
use bevy::window::{PrimaryWindow, RawHandleWrapper};
use bevy::winit::{EventLoopProxyWrapper, WinitUserEvent};
use cadrs_ui::gesture::GestureSystems;
use raw_window_handle::RawWindowHandle;
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gesture_pinch_v1::{
    self, ZwpPointerGesturePinchV1,
};
use wayland_protocols::wp::pointer_gestures::zv1::client::zwp_pointer_gestures_v1::ZwpPointerGesturesV1;

use crate::wayland::{Listener, pump, stop_on_exit};

pub struct PinchPlugin;

impl Plugin for PinchPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<PinchGesture>()
            // (Before the gesture layer: a pinch zooms in the frame it woke.)
            .add_systems(First, (listen, deliver).chain().before(GestureSystems))
            .add_systems(Last, stop_on_exit::<Pinched>);
    }
}

/// How much larger the fingers' spread became, in a [`PinchGesture`]'s terms.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pinched(f32);

/// Starts the listener once there is a window on Wayland (at build time there is none).
fn listen(
    window: Query<&RawHandleWrapper, With<PrimaryWindow>>,
    existing: Option<Res<Listener<Pinched>>>,
    proxy: Option<Res<EventLoopProxyWrapper>>,
    mut commands: Commands,
) {
    if existing.is_some() {
        return;
    }
    let Ok(handle) = window.single() else { return };
    let RawWindowHandle::Wayland(surface) = handle.get_window_handle() else {
        return;
    };
    let surface = surface.surface.as_ptr() as usize;
    let proxy = proxy.map(|p| (**p).clone());
    let wake_app = move || {
        if let Some(proxy) = &proxy {
            // (An error: the event loop has ended, and the app with it.)
            let _ = proxy.send_event(WinitUserEvent::WakeUp);
        }
    };
    if let Some(listener) = Listener::on_window("pinch", handle, move |connection, tx, wake| {
        run(&connection, surface, &wake, move |pinched| {
            if tx.send(pinched).is_ok() {
                wake_app();
            }
        });
    }) {
        commands.insert_resource(listener);
    }
}

/// Turns what the listener heard into [`PinchGesture`] messages.
fn deliver(listener: Option<Res<Listener<Pinched>>>, mut out: MessageWriter<PinchGesture>) {
    let Some(listener) = listener else { return };
    out.write_batch(listener.heard().into_iter().map(|p| PinchGesture(p.0)));
}

/// A pinch in progress: its scale so far, since the fingers landed.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Pinching {
    scale: f64,
}

impl Pinching {
    /// Fingers just landed are as far apart as they are.
    const LANDED: Self = Self { scale: 1.0 };

    /// The fingers are now at `scale`: how much larger than before, less one. `None` for a scale
    /// no fingers have (zero: they'd be at one point, and nothing is larger than that by a
    /// factor).
    fn to(&mut self, scale: f64) -> Option<Pinched> {
        if scale <= 0.0 {
            return None;
        }
        let before = std::mem::replace(&mut self.scale, scale);
        Some(Pinched((scale / before - 1.0) as f32))
    }
}

/// The fingers of a pinch that zooms.
const FINGERS: u32 = 2;

/// The listener: the pinches over `surface` (the window's `wl_surface`), until the connection
/// fails or a byte comes on `wake`.
fn run(
    connection: &Connection,
    surface: usize,
    wake: &UnixStream,
    tell: impl Fn(Pinched) + 'static,
) {
    let mut queue = connection.new_event_queue();
    let handle = queue.handle();
    // A registry of our own: the compositor announces every global to each registry, so this
    // sees the seat without touching winit's.
    let _registry = connection.display().get_registry(&handle, ());
    let mut state = State {
        surface,
        seat: None,
        gestures: None,
        pointer: None,
        pinch: None,
        going: None,
        tell: Box::new(tell),
    };
    pump(&mut queue, &mut state, wake, |state| state.arm(&handle));
}

struct State {
    /// The window's `wl_surface`, as an address to compare.
    surface: usize,
    seat: Option<WlSeat>,
    gestures: Option<ZwpPointerGesturesV1>,
    /// The seat's pointer, while it has one.
    pointer: Option<WlPointer>,
    /// The pointer's pinches.
    pinch: Option<ZwpPointerGesturePinchV1>,
    /// The pinch over the window, if any.
    going: Option<Pinching>,
    tell: Box<dyn Fn(Pinched)>,
}

impl State {
    /// Asks for the pointer's pinches as soon as there are a pointer and a manager to ask.
    fn arm(&mut self, handle: &QueueHandle<Self>) {
        if self.pinch.is_some() {
            return;
        }
        if let (Some(pointer), Some(gestures)) = (&self.pointer, &self.gestures) {
            self.pinch = Some(gestures.get_pinch_gesture(pointer, handle, ()));
            info!("pinch: listening for Wayland touchpad pinches");
        }
    }
}

impl Dispatch<WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        if interface == WlSeat::interface().name && state.seat.is_none() {
            // Version 3 for a pointer's `release`.
            state.seat = Some(registry.bind(name, version.min(3), handle, ()));
        } else if interface == ZwpPointerGesturesV1::interface().name {
            // Version 1 has the pinch; the later ones add a `release` and holds.
            state.gestures = Some(registry.bind(name, 1, handle, ()));
        }
    }
}

impl Dispatch<WlSeat, ()> for State {
    /// A seat's pointer comes and goes with its devices (a touchpad switched off), and asking a
    /// seat that never had one is a protocol error, which would close the app.
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        else {
            return;
        };
        if !has.contains(wl_seat::Capability::Pointer) {
            state.going = None;
            if let Some(pinch) = state.pinch.take() {
                pinch.destroy();
            }
            if let Some(pointer) = state.pointer.take()
                && pointer.version() >= 3
            {
                pointer.release();
            }
        } else if state.pointer.is_none() {
            state.pointer = Some(seat.get_pointer(handle, ()));
        }
    }
}

impl Dispatch<ZwpPointerGesturePinchV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpPointerGesturePinchV1,
        event: zwp_pointer_gesture_pinch_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwp_pointer_gesture_pinch_v1::Event;
        match event {
            Event::Begin {
                surface, fingers, ..
            } => {
                let here = surface.id().as_ptr() as usize == state.surface;
                state.going = (here && fingers == FINGERS).then_some(Pinching::LANDED);
            }
            Event::Update { scale, .. } => {
                if let Some(pinched) = state.going.as_mut().and_then(|p| p.to(scale)) {
                    (state.tell)(pinched);
                }
            }
            Event::End { .. } => state.going = None,
            _ => {}
        }
    }
}

// (Where the pointer is, winit says.)
wayland_client::delegate_noop!(State: ignore WlPointer);
wayland_client::delegate_noop!(State: ZwpPointerGesturesV1);

#[cfg(test)]
mod tests;
