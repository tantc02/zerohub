//! Shared by the helper, the desktop app and the command line client.
//!
//! - [`model`]: networks, their state and the requests the helper accepts
//! - [`provider`]: the interface every kind of client implements, and NetBird
//! - [`arbiter`]: who gets a route or a domain that several networks want
//! - [`dns`]: which names go to which resolver
//! - [`ipc`]: the connection between the app and the helper

pub mod arbiter;
pub mod dns;
pub mod ipc;
pub mod model;
pub mod provider;
