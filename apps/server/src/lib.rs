//! The Heem server.

pub mod assistants;
pub mod bootstrap;
pub mod connection;
pub mod conversation;
pub mod db;
pub mod identity;
pub mod mail;
pub mod pairing;
pub mod setup;
pub mod tls;
pub mod vault;

mod calendar;
mod files;
mod network;

pub use bootstrap::{AppState, RunningServer, ServerConfig, StartError, start};
