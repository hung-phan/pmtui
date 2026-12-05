//! The conversation id codex reported for itself.
//!
//! Codex has no caller-chosen id: there is no equivalent of `claude --session-id <uuid>`, so a
//! launcher cannot name the conversation it is about to start and resume that name later. What it
//! can do is listen. Codex's `notify` hook fires on `agent-turn-complete` with a payload carrying
//! `thread_id`, and [`crate::worker`] wires that hook to write the id beside the turn signal.
//!
//! ONE RULE, TWO READERS, like [`super::turn_signal`]: pmd adopts the id into its ledger so a
//! relaunch RESUMES instead of starting over, and pmtui reads it so `Enter` resumes instead of
//! opening a second conversation. Both were blind before — a codex session that had run for hours
//! still looked never-woken to each of them.

use std::path::Path;

/// The UUID shape BOTH the capture hook's `grep -E` and [`parse`] accept — one contract, so the
/// writer and the reader cannot drift. RFC 4122 layout, version nibble `1-8` rather than `7`:
/// codex mints v7 today but types `thread_id` as a plain STRING, and the only job this value has is
/// being safe to pass as `codex resume <id>`. Either hex case, per RFC 4122.
pub const UUID_ERE: &str =
    "[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[1-8][0-9a-fA-F]{3}-[89abAB][0-9a-fA-F]{3}-[0-9a-fA-F]{12}";

/// Byte offsets of the four dashes, the version nibble and the variant nibble, and the total
/// length — [`parse`]'s transcription of [`UUID_ERE`].
const DASHES: [usize; 4] = [8, 13, 18, 23];
const VERSION: usize = 14;
const VARIANT: usize = 19;
const LEN: usize = 36;

/// The id recorded for the session at `paths`, or `None` when the hook has not written one yet (no
/// turn has completed) or what it wrote is no longer usable.
///
/// Read-only and panic-free: a missing file, an unreadable one and a permission error all mean the
/// same thing — nothing to adopt — and none is a reason to fail a tick or an attach.
pub fn read(paths: &super::ProjectPaths) -> Option<String> {
    read_at(&paths.codex_conversation_id())
}

/// [`read`] against an explicit path, for a caller that already holds one.
pub fn read_at(path: &Path) -> Option<String> {
    parse(&std::fs::read_to_string(path).ok()?).map(str::to_string)
}

/// Accept a recorded id only while it still is one: [`UUID_ERE`], checked position by position —
/// the LAYOUT, not "36 characters drawn from hex and dashes", which admitted 36 dashes. The cost of
/// believing a truncated or tampered file is `codex resume <garbage>`, a launch that dies and takes
/// a human's `Enter` (or a daemon's relaunch) with it. `the_shell_and_the_validator_agree` holds
/// this against the hook's `grep -E`. Trailing whitespace is tolerated.
pub fn parse(raw: &str) -> Option<&str> {
    let id = raw.trim();
    // ASCII first: every byte offset below is a character position only while that holds, and a
    // multi-byte character would otherwise be measured in the wrong units.
    if id.len() != LEN || !id.is_ascii() {
        return None;
    }
    for (i, c) in id.bytes().enumerate() {
        let ok = match i {
            _ if DASHES.contains(&i) => c == b'-',
            VERSION => c.is_ascii_digit() && (b'1'..=b'8').contains(&c),
            VARIANT => matches!(c, b'8' | b'9' | b'a' | b'b' | b'A' | b'B'),
            _ => c.is_ascii_hexdigit(),
        };
        if !ok {
            return None;
        }
    }
    Some(id)
}
