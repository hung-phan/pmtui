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
/// HOW THE RECIPIENT ANSWERS, which differs by whether the reply can be a send back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply<'a> {
    /// Same fleet: the reply is an ordinary send to the sender's id.
    ToPeer(&'a str),
    /// ANOTHER HOST: the sender is not reachable from there, so the reply is written to an outbox
    /// under this token and collected by the sender's own dashboard. Never `--to`: an unreachable
    /// `--to` must keep failing loudly, or a typo becomes an entry nobody collects.
    WithToken(&'a str),
    /// No route home — say so rather than print a command that cannot work.
    None,
}

/// The envelope the recipient sees.
///
/// A peer's message arrives as an ordinary user turn, which the recipient cannot otherwise tell
/// from its own human's. ADVISORY, not a security control — but "labelled" beats "indistinguishable".
///
/// THE REPLY LINE IS THE PART THAT MUST BE RUNNABLE AS WRITTEN. A bare id resolves in the
/// RECIPIENT's own registry, so on a machine holding a session of the sender's name a `--to`
/// reply would go to the wrong session with no error — the `(host, id)` collision, in the
/// messaging layer. See `docs/decisions.md`.
pub fn envelope(from: &str, reply: Reply<'_>, hop: u32, text: &str) -> String {
    let line = match reply {
        Reply::ToPeer(id) => format!("reply with: pmtui message --to {id} --message \"...\""),
        Reply::WithToken(t) => {
            format!("reply with: pmtui message --reply {t} --message \"...\"")
        }
        Reply::None => "no reply route: this machine is not in your hosts list".to_string(),
    };
    format!("[message from session {from} \u{b7} hop {hop}/{HOP_MAX} \u{b7} {line}]\n\n{text}")
}

/// WHAT A FAR AGENT REPLIES WITH. A cross-host reply cannot be a send back — the side that can
/// open the connection does all the work, and a laptop that reaches a devbox is usually not
/// reachable FROM it (measured: inbound 22 blocked). So the recipient writes its reply to an
/// OUTBOX on its own host and the sender's dashboard collects it on the poll it already runs.
///
/// THE TOKEN, NOT `--to`. An unreachable `--to` must still fail loudly, or a typo becomes an
/// outbox entry nobody collects. `<id>.<nonce>` where `id` is the SENDER's session: the id routes
/// the reply to the right local pane, and the nonce means only a reply to a message that was
/// actually sent is accepted — without it any host could drop a file naming a session and have
/// text typed into that pane. See `docs/decisions.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyToken {
    /// The sender's session id — which local pane the reply belongs to.
    pub id: String,
    /// Unguessable, so an outbox entry cannot be forged for a conversation that never happened.
    pub nonce: String,
}

impl ReplyToken {
    /// A fresh token for one outgoing cross-host message.
    pub fn mint(id: &str, nonce: String) -> Self {
        ReplyToken {
            id: id.to_string(),
            nonce,
        }
    }

    /// `<id>.<nonce>`. The nonce is last, and the id may itself contain dots (a session id is a
    /// sanitized folder name), so the split below is on the LAST dot.
    pub fn as_str(&self) -> String {
        format!("{}.{}", self.id, self.nonce)
    }

    /// Parse what a far agent passed to `--reply`. `None` when it is not a token at all, so the
    /// far side can refuse rather than write an outbox entry nobody will read.
    ///
    /// THE ID IS A SINGLE PATH COMPONENT, and that is a TRUST BOUNDARY rather than tidiness: a
    /// token is joined onto a directory to name a file, the id half is chosen by whoever sent the
    /// message, and `Path::join` with an ABSOLUTE id discards the directory entirely. An earlier
    /// version checked only the nonce, so `/tmp/x.<16 hex>` and `../../etc/passwd.<16 hex>` both
    /// parsed — arbitrary write through `--reply` (`write_atomic` does `create_dir_all`) and
    /// arbitrary delete through `--ack`. The test that was supposed to cover this passed for the
    /// wrong reason: every input it tried was refused by the NONCE check.
    /// → `docs/decisions.md`, "a reply token's id is one path component".
    pub fn parse(s: &str) -> Option<Self> {
        let (id, nonce) = s.rsplit_once('.')?;
        // A nonce is hex and fixed-width; anything else is a typo or a forgery attempt, and
        // accepting it would create an entry no poller matches.
        if nonce.len() != NONCE_HEX_LEN || !nonce.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        if !id_is_one_component(id) {
            return None;
        }
        Some(ReplyToken {
            id: id.to_string(),
            nonce: nonce.to_string(),
        })
    }
}

/// Is `id` usable as ONE path component? Rejects empty, the two directory names, any separator
/// (both kinds, because a token crosses machines and the far host's rules are not ours), NUL and
/// control bytes, and anything long enough to be an attack on the filesystem rather than a name.
fn id_is_one_component(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && id.len() <= ID_MAX
        && !id
            .chars()
            .any(|c| c == '/' || c == '\\' || c == '\0' || c.is_control())
}

/// The longest session id a token may name. A session id is a sanitized folder name, so this is
/// generous; past it the argument is a filesystem probe rather than an address.
pub const ID_MAX: usize = 128;

/// Hex characters in a reply nonce. 16 hex = 64 bits, which is unguessable for this purpose and
/// still short enough that the envelope's reply line stays one line.
pub const NONCE_HEX_LEN: usize = 16;

/// WHAT THE SENDER REMEMBERS about one outgoing cross-host message, so that a reply can be
/// accepted. Written under the sender's own `PMTUI_STATE_DIR`, keyed by the token.
///
/// The record is the INVITATION. Without it the poller would have to accept any outbox entry that
/// named a local session, and any host this dashboard polls could then have text typed into a
/// pane. With it, only a reply to a message this session actually sent is delivered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplyInvite {
    /// The ssh TARGET the message went to — where its reply will be waiting.
    ///
    /// NEVER THE LABEL, though `--to <peer>@<host>` accepts either spelling. The collector knows
    /// only its own machine's config, so recording what the agent typed left it comparing a label
    /// against an ssh target and ACKING AWAY a genuine reply. An ssh target is also the unique
    /// one: two configured entries may share a label. → `docs/decisions.md`, "a collected reply is
    /// authenticated by its invitation".
    pub host: String,
    /// The peer's session id on that host, so a collected reply can name who answered.
    pub peer: String,
    /// The LOCAL session that sent it, which is the pane a reply is typed into.
    pub from: String,
    pub at: Epoch,
}

/// How long an unanswered invitation is honoured. A reply after this is DROPPED rather than typed
/// into a pane whose conversation has moved on — the same reasoning as [`HOP_WINDOW_S`], one order
/// up: a peer that answers an hour later is starting a new topic, not continuing this one.
pub const INVITE_TTL_S: i64 = 3600;

impl ReplyInvite {
    /// Is this invitation still open at `now`? An expired one is not an error, just not delivered.
    pub fn is_open(&self, now: Epoch) -> bool {
        now.saturating_sub(self.at) < INVITE_TTL_S
    }
}

/// A REPLY WAITING TO BE COLLECTED, written by the far agent under its own state directory.
///
/// Cross-host only, and the cost is stated where it is paid: this is a MAILBOX, which `DESIGN.md`
/// forbids within one fleet because there a reply is just a send back. Across hosts it cannot be —
/// the side that can open the connection does all the work. So a cross-host reply arrives only
/// while the sender's dashboard is running, and `message` otherwise needs none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutboxReply {
    /// The token from the envelope. The sender matches it against its own invitations, so an entry
    /// nobody invited is dropped rather than typed into a pane.
    pub token: String,
    /// The session that is answering, for the envelope the sender will wrap this in.
    pub from: String,
    pub text: String,
    pub at: Epoch,
}

/// The longest reply that may wait in an outbox. A reply is one turn of prose; past this it is a
/// file being used as a transport, and it is REFUSED at write time so the far agent is told rather
/// than discovering later that nothing arrived.
///
/// IT MUST LEAVE ROOM FOR THE ENVELOPE INSIDE THE PANE GATE. A collected reply is typed into a
/// pane as `envelope(..) + text`, and that gate refuses anything over `send::SEND_MAX_BYTES`
/// (8 KiB) — a refusal that, unlike an attached human or an open dialog, NEVER becomes satisfiable.
/// At 8 KiB this cap admitted a reply whose framed form could not be typed: the far agent was told
/// "delivered", the dashboard re-refused it twice a second for an hour, and then the invitation
/// expired and acked it away. So the cap is the gate MINUS [`ENVELOPE_RESERVE`], and the far agent
/// is refused at write time where it can still split the reply. A test in the dashboard holds the
/// arithmetic against `SEND_MAX_BYTES`, which this crate cannot see.
pub const OUTBOX_TEXT_MAX: usize = 6 * 1024;

/// Room kept for the envelope [`envelope`] wraps a collected reply in, inside the pane gate.
///
/// The envelope is about 110 fixed bytes plus the peer address twice (once in the `from` field,
/// once in the runnable reply line). An id is at most [`ID_MAX`] and an ssh target is a hostname,
/// so 2 KiB is several times the worst case — and over-reserving costs a long reply nothing it
/// could otherwise have used, while under-reserving loses the whole reply.
pub const ENVELOPE_RESERVE: usize = 2 * 1024;

/// How many replies one session may have waiting. Past this the oldest is dropped: an outbox that
/// grows without bound is a disk leak on somebody else's machine.
pub const OUTBOX_MAX_ENTRIES: usize = 16;

/// The largest outbox FILE a collector will read. [`OUTBOX_TEXT_MAX`] bounds what `--reply` will
/// WRITE, which is no bound at all on what a collector READS: an outbox directory is ordinary
/// agent-writable state, so a file can be planted without the CLI. Generous against the text cap,
/// because the file carries the token, sender and timestamp too.
pub const OUTBOX_FILE_MAX: usize = OUTBOX_TEXT_MAX + 4 * 1024;

/// THE DUPLEX CHANNEL's wire format: one JSON object per line, both ways.
///
/// WHY A CHANNEL AT ALL, when the outbox can be polled. Because the poll costs a round trip per
/// host per interval and delivers a reply no sooner than the next one, while a connection that is
/// already open costs nothing to listen to and delivers the moment the far agent answers. WHY IT
/// IS STDIO AND NOT A SOCKET: the side that can open the connection does all the work. Measured on
/// this pair — the devbox cannot route to the laptop on ANY port — so a dashboard that listens is
/// unreachable, and a listening socket would not fix that, it would only move the socket. ssh is
/// already authenticated, already multiplexed, and already crosses the NAT.
///
/// IT DOES NOT REPLACE THE OUTBOX, IT TAILS IT. The outbox stays the durable queue, so a reply
/// written while no dashboard runs is still there later; the channel is the fast path. That also
/// bounds what this protocol has to promise: losing the channel loses latency, never a reply.
///
/// `protocol` IS THE SKEW DISCRIMINATOR, for the reason `pmtui session` carries `"command"`: an
/// older far binary answers an unknown argument with its own usage error, and a new build's usage
/// error looks the same, so the two can never be told apart by wording.
pub const SERVE_PROTOCOL: u32 = 1;

/// One line from a far host's `serve --stdio` to the dashboard that spawned it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ServeLine {
    /// The channel is up, and what it speaks. FIRST line always, so a client can tell "connected"
    /// from "still connecting" without a timeout, and can refuse a protocol it does not know
    /// rather than misreading its frames.
    Ready { protocol: u32 },
    /// A reply is waiting. It carries the WHOLE record, so the client needs no second round trip —
    /// which is the entire point of holding the connection open.
    Reply { reply: OutboxReply },
}

/// One line from the dashboard to a far `serve --stdio`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ClientLine {
    /// Delivered — drop it. Sent ONLY after the text is in the human's pane: acking first turns a
    /// failed delivery into a lost reply, which is the one failure this design must not have.
    Ack { token: String },
}

impl ServeLine {
    /// One line, newline included, ready to write. Serialization cannot fail for these types.
    pub fn to_line(&self) -> String {
        format!("{}\n", serde_json::to_string(self).unwrap_or_default())
    }

    /// Parse one line from a far `serve`. `None` for anything unreadable.
    ///
    /// THE CLIENT ENDS THE CHANNEL ON `None`, which is the opposite of what the far side does with
    /// an unreadable frame from us. The asymmetry is deliberate: a frame this side cannot parse
    /// means the far end is not speaking a protocol we know, and its next frame could be a REPLY
    /// whose payload would be typed into a human's pane. The poll remains, so ending the channel
    /// costs latency and never a reply.
    pub fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim()).ok()
    }
}

impl ClientLine {
    pub fn to_line(&self) -> String {
        format!("{}\n", serde_json::to_string(self).unwrap_or_default())
    }

    /// Parse one line from the dashboard. `None` for anything unreadable — a far `serve` must not
    /// die on a frame it cannot parse, because the dashboard would then lose the channel for every
    /// session on that host.
    pub fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line.trim()).ok()
    }
}

impl OutboxReply {
    /// Why this reply cannot be written, or `None` when it may be.
    pub fn refusal(&self) -> Option<String> {
        if self.text.trim().is_empty() {
            return Some("a reply needs text".to_string());
        }
        if self.text.len() > OUTBOX_TEXT_MAX {
            return Some(format!(
                "a reply is at most {OUTBOX_TEXT_MAX} bytes; this is {}",
                self.text.len()
            ));
        }
        if ReplyToken::parse(&self.token).is_none() {
            return Some(format!(
                "{:?} is not a reply token — use the one the message gave you",
                self.token
            ));
        }
        None
    }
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
