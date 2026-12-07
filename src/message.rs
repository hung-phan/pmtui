//! The agent-to-agent message protocol: the bound, the envelope and the hop arithmetic.
//!
//! PURE, and in the library rather than beside the command, because the skill text that DOCUMENTS
//! the limit is embedded here too ([`crate::skills::MESSAGE_SKILL_MD`]) — so a test can hold the
//! prose and the enforced number against each other. `pmtui message` owns everything with effect.

use serde::{Deserialize, Serialize};

use crate::clock::Epoch;

/// Sends to ONE peer allowed inside [`HOP_WINDOW_S`] before the sender is refused.
///
/// Enforced in the SENDER's own state and never carried in the envelope: a hop count an agent has
/// to echo back is reset by an agent that omits the flag, which is no bound at all.
pub const HOP_MAX: u32 = 6;
/// Quiet time after which a peer's hop count starts over.
pub const HOP_WINDOW_S: i64 = 600;

/// The envelope the recipient sees.
///
/// A peer's message arrives as an ordinary user turn, which the recipient cannot otherwise tell
/// from its own human's. ADVISORY, not a security control — but "labelled" beats "indistinguishable".
/// WHO A MESSAGE IS FOR: a session id, and the machine it is on when that is not ours.
///
/// `id@host` names a peer in ANOTHER fleet; a bare `id` means this one. An id is unique within ONE
/// registry only, so the pair is the address for the same reason `RowKey` is in the dashboard —
/// see `docs/decisions.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub id: String,
    /// The host label (or ssh target) the SENDER knows the machine by, or `None` for our own fleet.
    pub host: Option<String>,
}

impl Address {
    /// Parse `id` or `id@host`. The host is everything after the FIRST `@`, because an ssh target
    /// is itself `user@machine` and is a legitimate host part.
    pub fn parse(s: &str) -> Self {
        match s.split_once('@') {
            Some((id, host)) if !id.is_empty() && !host.is_empty() => Address {
                id: id.to_string(),
                host: Some(host.to_string()),
            },
            // A leading or trailing `@` names no machine; keep the whole string as an id so the
            // caller's "no session with that id" path reports what was actually typed.
            _ => Address {
                id: s.to_string(),
                host: None,
            },
        }
    }

    /// The address as written, and the key the hop ledger uses: six sends to `bot@devbox` must not
    /// spend the budget for a local `bot`.
    pub fn as_key(&self) -> String {
        match &self.host {
            Some(host) => format!("{}@{}", self.id, host),
            None => self.id.clone(),
        }
    }
}

/// `reply_to` is the sender's address AS THE RECIPIENT MUST TYPE IT, which for a cross-host message
/// is `id@<ssh target>` — never the bare id. A bare id resolves in the RECIPIENT's own registry, so
/// on a machine that holds a session of the sender's name the reply would go to the WRONG session
/// with no error: the `(host, id)` collision, in the messaging layer. `None` when the sender knows
/// no route home, and the envelope then says so rather than print a command that cannot work.
pub fn envelope(from: &str, reply_to: Option<&str>, hop: u32, text: &str) -> String {
    let reply = match reply_to {
        Some(addr) => format!("reply with: pmtui message --to {addr} --message \"...\""),
        None => "no reply route: this machine is not in your hosts list".to_string(),
    };
    format!("[message from session {from} \u{b7} hop {hop}/{HOP_MAX} \u{b7} {reply}]\n\n{text}")
}

/// The hop ledger for one peer: how many sends inside the current window, and when it opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hops {
    pub count: u32,
    pub opened_at: Epoch,
}

/// The hop this send would be, given the ledger — `None` once the limit is reached.
pub fn next_hop(previous: Option<Hops>, now: Epoch) -> Option<Hops> {
    match previous {
        // A quiet window has closed: this is a new conversation, not hop 7 of the old one.
        Some(h) if now.saturating_sub(h.opened_at) >= HOP_WINDOW_S => Some(Hops {
            count: 1,
            opened_at: now,
        }),
        Some(h) if h.count >= HOP_MAX => None,
        Some(h) => Some(Hops {
            count: h.count + 1,
            opened_at: h.opened_at,
        }),
        None => Some(Hops {
            count: 1,
            opened_at: now,
        }),
    }
}

#[cfg(test)]
#[path = "message/tests.rs"]
mod tests;
