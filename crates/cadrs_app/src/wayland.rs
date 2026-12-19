//! Reading off winit's Wayland connection what winit doesn't: files dropped
//! ([`crate::file_drop`]) and pinches on a touchpad ([`crate::pinch`]).
//!
//! - **winit's connection, not a new one.** The compositor sends a surface's input to the client
//!   that owns it; a second `wl_display` connection would be a second client and hear nothing.
//!   So the `wl_display` is taken from the window's raw display handle and wrapped with
//!   `Backend::from_foreign_display`, sharing winit's socket. Each [`Listener`] reads its events
//!   on an event queue of its own: a proxy belongs to the queue it was made on, so nobody
//!   consumes another's events.
//! - **Stopped before winit lets go of the display.** The connection is winit's: when its event
//!   loop ends it disconnects the `wl_display` and frees it. A thread still reading it then reads
//!   freed memory (an `Io error` and a segfault as the app closed, which the next start reported
//!   as a crash). So the thread waits on the socket and on a stop pipe together ([`pump`]), and
//!   the frame that writes [`AppExit`] stops it and waits for it to end ([`stop_on_exit`]).

use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use bevy::prelude::*;
use bevy::window::RawHandleWrapper;
use raw_window_handle::RawDisplayHandle;
use wayland_client::backend::{Backend, WaylandError};
use wayland_client::{Connection, EventQueue};

/// A thread reading the Wayland connection: the channel from it, and what stops it.
#[derive(Resource)]
pub struct Listener<E: Send + 'static> {
    /// What it is for, in the log.
    what: &'static str,
    events: Mutex<Receiver<E>>,
    /// A byte written here ends the thread's wait.
    stop: UnixStream,
    /// Closed (it sends nothing) when the thread has ended.
    ended: Mutex<Receiver<()>>,
}

/// How long closing waits for a thread: it answers at once unless it is busy (a drop's source
/// still writing the paths), which a closing app needn't wait for.
const STOP_WAIT: Duration = Duration::from_millis(500);

impl<E: Send + 'static> Listener<E> {
    /// Runs `run` on a thread with the window's connection, if the window is on Wayland. It
    /// reads with [`pump`], and tells the app what it hears through the sender.
    pub fn on_window(
        what: &'static str,
        window: &RawHandleWrapper,
        run: impl FnOnce(Connection, Sender<E>, UnixStream) + Send + 'static,
    ) -> Option<Self> {
        let RawDisplayHandle::Wayland(wayland) = window.get_display_handle() else {
            return None;
        };
        // SAFETY: the `wl_display` is the one winit created. `from_foreign_display` borrows it
        // (it doesn't disconnect it when dropped), so winit stays its only owner, and it
        // outlives the thread as long as [`stop_on_exit`] ends that first.
        let backend = unsafe { Backend::from_foreign_display(wayland.display.as_ptr().cast()) };
        Self::spawn(what, Connection::from_backend(backend), run)
    }

    /// Runs `run` on a thread with this connection.
    pub fn spawn(
        what: &'static str,
        connection: Connection,
        run: impl FnOnce(Connection, Sender<E>, UnixStream) + Send + 'static,
    ) -> Option<Self> {
        let start = || -> std::io::Result<Self> {
            let (stop, wake) = UnixStream::pair()?;
            let (tx, rx) = channel();
            let (ended_tx, ended_rx) = channel::<()>();
            std::thread::Builder::new()
                .name(format!("wayland {what}"))
                .spawn(move || {
                    run(connection, tx, wake);
                    drop(ended_tx);
                })?;
            Ok(Self {
                what,
                events: Mutex::new(rx),
                stop,
                ended: Mutex::new(ended_rx),
            })
        };
        start()
            .inspect_err(|e| warn!("{what}: cannot start the Wayland listener: {e}"))
            .ok()
    }

    /// What the thread heard since this was last asked.
    pub fn heard(&self) -> Vec<E> {
        self.events
            .lock()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default()
    }

    /// Whether the thread has returned.
    #[cfg(test)]
    pub fn has_ended(&self) -> bool {
        self.ended.lock().unwrap().try_recv() == Err(std::sync::mpsc::TryRecvError::Disconnected)
    }

    /// Ends the thread, and waits until it has.
    pub fn stop(&self) {
        if (&self.stop).write_all(&[1]).is_err() {
            return;
        }
        if let Ok(ended) = self.ended.lock() {
            // Disconnected: the thread has returned. A timeout: it is busy.
            if let Err(RecvTimeoutError::Timeout) = ended.recv_timeout(STOP_WAIT) {
                warn!("{}: the Wayland listener didn't stop in time", self.what);
            }
        }
    }
}

/// Ends a listener in the frame the app is told to close, while winit's display is still there
/// (the event loop disconnects it once the frame is done).
pub fn stop_on_exit<E: Send + 'static>(
    mut exits: MessageReader<AppExit>,
    listener: Option<Res<Listener<E>>>,
) {
    if exits.read().count() == 0 {
        return;
    }
    if let Some(listener) = listener {
        listener.stop();
    }
}

/// Reads a queue's events into `state` until the connection fails or a byte comes on `wake`
/// ([`Listener::stop`]). `settle` runs after each batch, before what was asked of the
/// compositor is sent: for objects made once several globals are known.
pub fn pump<S>(
    queue: &mut EventQueue<S>,
    state: &mut S,
    wake: &UnixStream,
    mut settle: impl FnMut(&mut S),
) {
    loop {
        if queue.dispatch_pending(state).is_err() {
            return;
        }
        settle(state);
        if queue.flush().is_err() {
            return;
        }
        // None: events came in meanwhile, to dispatch first.
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let mut fds = [
            libc::pollfd {
                fd: guard.connection_fd().as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: wake.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        // SAFETY: two valid pollfds, both descriptors open while `guard` and `wake` live.
        let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) };
        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        // The app is closing (or the stop pipe's other end is gone with it). Dropping the
        // guard cancels the read while the display is still there.
        if fds[1].revents != 0 {
            return;
        }
        if fds[0].revents & libc::POLLIN != 0 {
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                // The connection is gone.
                Err(_) => return,
            }
        } else if fds[0].revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return;
        }
    }
}
