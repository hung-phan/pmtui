//! The SENDER's side of a cross-host reply: deciding what to do with what a far host offers.
//!
//! The far host writes replies to an outbox and either lists them (`message --outbox`) or pushes
//! them (`serve --stdio`). Both arrive here as [`OutboxReply`] values, and both are UNAUTHENTICATED
//! until this module checks them: an outbox directory is ordinary agent-writable state on a machine
//! this dashboard does not own, so any agent there can plant a file naming any token.
//!
//! WHAT MAKES A REPLY REAL IS THE INVITATION. `message --to <peer>@<host>` records a
//! [`ReplyInvite`] under this session's own state directory, keyed by a token carrying a 64-bit
//! nonce. A reply is delivered only if this dashboard holds an OPEN invitation for its token — so
//! a forgery has to guess the nonce, and a reply to a conversation that has moved on is dropped
//! rather than typed into a pane. Without this check the nonce is decoration.
//!
//! THE REPLIER IS NAMED BY THE INVITATION, NOT BY THE FILE. `OutboxReply::from` is declared by
//! whoever wrote it, so it can claim to be any session; the invitation records who was actually
//! messaged.
//!
//! NOTHING HERE TOUCHES A PANE. This module decides; the caller delivers through the same gate a
//! human's `s` uses, and acks only once the text is in the pane.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use agent_manager::clock::Epoch;
use agent_manager::message::{OutboxReply, ReplyInvite, ReplyToken};

/// Where this session keeps the invitations it has issued.
pub(crate) fn invite_dir(state_dir: &Path) -> PathBuf {
    state_dir.join("reply-invites")
}

/// Every invitation this session holds, by token.
///
/// IT ENUMERATES AND COMPARES; it never joins a token onto a path. The tokens it is asked about
/// come from a FAR HOST's outbox, and joining one would be the arbitrary-path bug this repo already
/// shipped once on the ack path — see `docs/decisions.md`, "a reply token's id is one path
/// component". Reading the directory once per collection is also cheaper than one open per reply.
pub(crate) fn load_invites(state_dir: &Path) -> BTreeMap<String, ReplyInvite> {
    let mut found = BTreeMap::new();
    let Ok(items) = std::fs::read_dir(invite_dir(state_dir)) else {
        return found;
    };
    for item in items.flatten() {
        let file = item.path();
        if file.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        // Our OWN file, so the name is the token — but the name is still only a hint: the token is
        // taken from the stem and must parse, so a hand-edited directory cannot inject a path.
        let Some(token) = file.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if ReplyToken::parse(token).is_none() {
            continue;
        }
        if let Ok(invite) = agent_manager::state::read_json::<ReplyInvite>(&file) {
            found.insert(token.to_string(), invite);
        }
    }
    found
}

/// The one drop reason a caller branches on: it is the only one that loses prose a human wrote,
/// so it is the only one worth a status line. A CONSTANT rather than a matched literal, because a
/// reworded reason would otherwise silently stop being reported.
pub(crate) const DROP_TOO_LONG: &str = "too long to type into a pane";

/// What the dashboard should do with one reply a far host offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Collected {
    /// Type it into the local session's pane, then ack.
    Deliver(Delivery),
    /// Nobody invited it, or the invitation has expired. Ack it so the far host stops offering it,
    /// but deliver NOTHING. This is the arm that makes the nonce worth having.
    Drop { token: String, why: &'static str },
}

/// One reply that may be typed into a pane, addressed from its INVITATION rather than from the
/// file — `OutboxReply::from` is declared by whoever wrote it and can claim to be any session.
///
/// A STRUCT rather than six positional arguments, which is what the delivering function grew into
/// and what clippy refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Delivery {
    /// The local session that sent the original message, so the reply lands in its pane.
    pub(crate) to: String,
    /// The peer that was messaged, for the envelope.
    pub(crate) peer: String,
    pub(crate) host: String,
    pub(crate) text: String,
    pub(crate) token: String,
    /// How this delivery is remembered, computed by [`plan`] because only it still holds the whole
    /// reply. A caller rebuilding it from parts would have to carry `at` too, and dropping `at` is
    /// precisely what makes a second reply under one token look already-delivered.
    pub(crate) key: String,
}

/// Decide what to do with everything a far host is offering.
///
/// `delivered` is what this dashboard has already typed into a pane, keyed the way
/// [`delivery_key`] keys it. PURE, because every rule worth getting wrong is here.
pub(crate) fn plan(
    invites: &BTreeMap<String, ReplyInvite>,
    delivered: &std::collections::HashSet<String>,
    host: &str,
    replies: &[OutboxReply],
    now: Epoch,
) -> Vec<Collected> {
    let mut plan = Vec::new();
    for reply in replies {
        let token = reply.token.clone();
        // ALREADY TYPED INTO A PANE. Ack again rather than deliver again: the previous ack may
        // have been lost (the channel dropped, the far host unreachable), and the far side
        // re-offers until it is acked. Dropping it is right — the text is already there.
        if delivered.contains(&delivery_key(host, reply)) {
            plan.push(Collected::Drop {
                token,
                why: "already delivered",
            });
            continue;
        }
        let Some(invite) = invites.get(&token) else {
            // THE FORGERY ARM. A planted file naming a token this dashboard never issued.
            plan.push(Collected::Drop {
                token,
                why: "nobody invited it",
            });
            continue;
        };
        // A REPLY MUST COME FROM THE HOST IT WAS SENT TO. The token is unguessable, but a second
        // configured host should not be able to answer a conversation held with the first.
        //
        // BOTH SIDES OF THIS COMPARISON ARE THE ssh TARGET, never the label. `message --to
        // <peer>@<host>` accepts either spelling, so comparing against the label dropped — and
        // acked away — a genuine reply to a message addressed by ssh target. And a label is not
        // unique: two entries may share one, which would let host B answer an invitation issued to
        // host A. → `docs/decisions.md`, "a collected reply is authenticated by its invitation".
        if invite.host != host {
            plan.push(Collected::Drop {
                token,
                why: "came from the wrong host",
            });
            continue;
        }
        // LONGER THAN THE FAR SIDE MAY WRITE, so it is a planted file or a mismatched build — and
        // it CANNOT be typed into a pane, because the gate's length refusal never clears. Dropping
        // it is the only alternative to re-refusing it every frame until the invitation expires.
        if reply.text.len() > agent_manager::message::OUTBOX_TEXT_MAX {
            plan.push(Collected::Drop {
                token,
                why: DROP_TOO_LONG,
            });
            continue;
        }
        // EMPTY IS NOT A REPLY. `message --reply` refuses it at the write, so an empty outbox file
        // is hand-planted; delivering it spends one of a peer's turns on an envelope with no body.
        // Dropped SILENTLY (not reported): nothing a human wrote is being lost.
        if reply.text.trim().is_empty() {
            plan.push(Collected::Drop {
                token,
                why: "empty",
            });
            continue;
        }
        if !invite.is_open(now) {
            // Not an error: a peer answering an hour later is starting a new topic, not
            // continuing this one.
            plan.push(Collected::Drop {
                token,
                why: "the invitation expired",
            });
            continue;
        }
        plan.push(Collected::Deliver(Delivery {
            to: invite.from.clone(),
            peer: invite.peer.clone(),
            host: host.to_string(),
            text: reply.text.clone(),
            key: delivery_key(host, reply),
            token,
        }));
    }
    plan
}

/// How a delivered reply is remembered.
///
/// `(host, token, at, text)` AND NOT THE TOKEN ALONE. The far outbox names its file after the
/// token, so a peer that replies twice under one token OVERWRITES the first file — keying on the
/// token would make the second reply look already-delivered and silently lose it. That is the exact
/// defect the far side's own cache had; see `docs/decisions.md`, "the far side keeps no memory of
/// what it announced". The host is included because a token is only unique per invitation.
pub(crate) fn delivery_key(host: &str, reply: &OutboxReply) -> String {
    format!(
        "{host}\0{}\0{}\0{}",
        reply.token,
        reply.at,
        text_fingerprint(&reply.text)
    )
}

/// A short, stable stand-in for the body, so the delivered-set does not hold every reply's prose
/// for the life of the dashboard.
fn text_fingerprint(text: &str) -> String {
    // FNV-1a, the same one `ProjectPaths` uses for a session segment: this needs to separate
    // different prose, not to resist an adversary choosing a collision. A forged reply that
    // collided here would be read as already-delivered and acked — which is what an UNINVITED
    // reply gets anyway, so the collision buys an attacker nothing.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Drop invitations nobody can answer any more.
///
/// The outbox has a 16-entry cap; this directory had NO bound at all, so a session that messaged
/// peers all day accumulated a file per message for ever. An expired invitation is exactly as
/// useless as a deleted one — [`plan`] refuses it either way — so this only reclaims space.
pub(crate) fn prune_invites(state_dir: &Path, now: Epoch) -> usize {
    let dir = invite_dir(state_dir);
    let Ok(items) = std::fs::read_dir(&dir) else {
        return 0;
    };
    let mut gone = 0;
    for item in items.flatten() {
        let file = item.path();
        if file.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        let expired = agent_manager::state::read_json::<ReplyInvite>(&file)
            .map(|invite| !invite.is_open(now))
            // A file we cannot read is not an invitation anyone can answer either.
            .unwrap_or(true);
        if expired && std::fs::remove_file(&file).is_ok() {
            gone += 1;
        }
    }
    gone
}

#[cfg(test)]
#[path = "tests/collect.rs"]
mod tests;
