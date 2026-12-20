//! Kernel backends: `native`, the pure-Rust B-rep kernel, and with the `protocol` feature
//! `protocol`, any kernel behind a brep-conformance adapter.

/// The native (pure Rust) kernel: [`NativeKernel`](crate::native::NativeKernel).
pub mod native {
    pub use crate::native::NativeKernel;
}
#[cfg(feature = "protocol")]
pub mod protocol;
#[cfg(feature = "protocol")]
mod session;

/// The kernel of a session that takes the one the program was started with: the native one,
/// but with the `protocol` feature the adapter's that `CADRS_KERNEL_ADAPTER` names.
#[cfg(not(feature = "protocol"))]
pub use crate::native::NativeKernel as SessionKernel;
#[cfg(feature = "protocol")]
pub use session::SessionKernel;
