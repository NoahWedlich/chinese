#![warn(clippy::all)]

pub mod hanzi;
pub mod reference;

#[cfg(target_arch = "wasm32")]
pub mod wasm;