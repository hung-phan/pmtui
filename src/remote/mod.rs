//! Reaching ANOTHER dashboard's fleet over ssh.
//!
//! A remote host already runs its own `pmtui` and its own `pmd`, so nothing here manages those
//! sessions: it reads them, shows them beside the local ones, attaches a human to one, and hands
//! a message to the remote `pmtui` to deliver. The far side's `pmd` stays the sole writer of its
//! own `state.json`, which is why this module has no lifecycle verbs at all.
//!
//! [`host`] owns every command line (and the quoting that makes one safe); [`fleet`] owns the
//! polling and what the UI is allowed to believe about a host it cannot currently see.

pub mod fleet;
pub mod host;
pub mod view;

#[cfg(test)]
mod tests;

pub use fleet::{
    HostSnapshot, POLL_INTERVAL, RemoteFleet, RemoteSchedules, STALE_AFTER, fetch_schedules,
};
pub use host::{DEFAULT_BIN, DEFAULT_SOCKET, RemoteHost};
