//! Kernel backends: `native`, the pure-Rust B-rep kernel, and with the `protocol` feature
//! `protocol`, any kernel behind a brep-conformance adapter.

/// The native (pure Rust) kernel: [`NativeKernel`](crate::native::NativeKernel).
pub mod native {
    pub use crate::native::NativeKernel;
}
#[cfg(feature = "protocol")]
pub mod protocol;
