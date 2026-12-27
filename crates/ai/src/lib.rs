//! The AI provider clients and the AI command-line drivers.
//!
//! Only the server runs a provider, so the providers are not built for the
//! browser. The crate itself still builds there, empty.

#[cfg(not(target_arch = "wasm32"))]
pub mod cli;
#[cfg(not(target_arch = "wasm32"))]
mod later_notes;
#[cfg(not(target_arch = "wasm32"))]
pub mod limits;
#[cfg(not(target_arch = "wasm32"))]
pub mod ollama;
#[cfg(not(target_arch = "wasm32"))]
pub mod openrouter;
