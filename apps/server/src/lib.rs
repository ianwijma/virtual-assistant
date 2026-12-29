//! The Heem server.

pub mod a2ui;
pub mod about_you;
pub mod access_log;
pub mod admin;
pub mod admin_logs;
pub mod approvals;
pub mod assistants;
pub mod audit;
pub mod bootstrap;
pub mod clipboard;
pub mod connection;
pub mod conversation;
pub mod db;
pub mod email;
pub mod enrolment;
pub mod feedback;
pub mod figures;
pub mod glance;
pub mod google_sign_in;
pub mod harness;
pub mod identity;
pub mod layouts;
pub mod lists;
pub mod live_information;
pub mod mail;
pub mod media;
pub mod models;
pub mod notifications;
pub mod pairing;
pub mod settings;
pub mod setup;
pub mod summoning;
pub mod tags;
pub mod timers;
pub mod tls;
pub mod update;
pub mod usage_limits;
pub mod vault;
pub mod vendor_tools;
pub mod voice;
pub mod wallpapers;

mod calendar;
mod files;
mod network;

pub use bootstrap::{AppState, RunningServer, ServerConfig, StartError, start};
