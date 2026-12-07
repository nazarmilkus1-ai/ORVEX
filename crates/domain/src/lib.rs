//! Core ORVEX domain types and invariants.
//!
//! This crate must remain independent of HTTP, database, and runtime frameworks.

/// Stable identifier for a connected Minecraft server.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ServerId(pub uuid::Uuid);
