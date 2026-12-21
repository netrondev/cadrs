// cadrs port: wgpu 30's `Texture: Send + Sync` proof is deeper than the default limit of 128
// (rustc warns of overflow on `Res<OxrSwapchainImages>`); 256 is what rustc suggests.
#![recursion_limit = "256"]

#[cfg(not(target_family = "wasm"))]
mod openxr;
#[cfg(not(target_family = "wasm"))]
pub use openxr::*;
