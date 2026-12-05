//! Routing escalations to transports. The scheduler decides WHEN to escalate (exactly once per
//! stop, via its `RunState`), so there is no dedup here; this module decides HOW LOUD (severity
//! from the loudest stop) and delivers.
//!
//! `message` is what the human is told, `transport` is how it leaves the process, `test_support`
//! is the capture notifier `daemon`'s tests share. Each item is re-exported by NAME below.

mod message;
mod transport;

#[cfg(test)]
pub mod test_support;
#[cfg(test)]
mod tests;

pub use message::{Escalation, Severity, severity_for_stops};
pub use transport::{
    Composite, DEFAULT_TRANSPORTS, LogNotifier, Notifier, OscNotifier, ProgramNotifier, Transport,
    Wire,
};
