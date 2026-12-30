//! The guest's side of one PrivateGoat room.
//!
//! - [`ticket`]: reads a `goatroom://` ticket.
//! - [`wire`]: the bytes of a request and its answer.
//! - [`guest`]: the encrypted connection to the engine that sent the invitation.
//! - `mcp`: the two tools an agent gets (the `goat-join` program).
//! - `web`: the same guest for the page in `web/`.

#![forbid(unsafe_code)]

pub mod guest;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcp;
pub mod ticket;
#[cfg(target_arch = "wasm32")]
mod web;
pub mod wire;
