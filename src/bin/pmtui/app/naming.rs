//! What a status line calls a session: the name the screen shows, never an id the screen hides.
//!
//! The list, the preview title and every overlay draw `ProjectView::label`. A status line that said
//! the id instead talked about a session the human could not see (`selected needs-review` for a row
//! drawn as `Release Gate`). The CLI and its JSON keep the id: an agent addresses a session by it.

use super::App;

impl App {
    /// The name the screen shows for `(host, id)`: its label, else its id. A row no longer in the
    /// list has nothing on screen to match, so the id is the only name left.
    pub(crate) fn shown_name(&self, host: Option<&str>, id: &str) -> String {
        // The empty id is the parent of a scheduled task's job: no session.
        if id.is_empty() {
            return "the scheduler".into();
        }
        self.projects
            .iter()
            .find(|v| v.host.as_deref() == host && v.id == id)
            .map_or_else(|| id.to_string(), |v| v.label().to_string())
    }
}

impl App {
    /// THE ROW AS A SENTENCE NAMES IT, disambiguated only when it has to be.
    ///
    /// Chrome names the LABEL and not the id — that rule is why `shown_name` exists. But some
    /// sentences are the only record an answer leaves, and `record_status` drops a repeat of the
    /// newest line, so two rows wording themselves identically lose one answer from the log as well
    /// as the screen. Found by `pmtui-codex` on the remote send's refusals, where a far `detail` such
    /// as "attached there — type it in that pane" carries no id at all. So the id is added ONLY when
    /// another row shows the same label, which is the only case where the label cannot stand alone.
    pub(crate) fn sentence_name(&self, host: Option<&str>, id: &str) -> String {
        let label = self.shown_name(host, id);
        let shared = self
            .projects
            .iter()
            .filter(|v| v.label() == label.as_str())
            .count();
        if shared > 1 && label != id {
            format!("{label} ({id})")
        } else {
            label
        }
    }
}

/// `detail` WITH THE ROW NAMED EXACTLY ONCE, and never a byte of prose removed.
///
/// A far `detail` comes in three shapes, and only two of them name the row. `session_ops::describe`
/// emits `"<id>: <what>"` and `"<id> was already <what>"`; everything else names no row at all
/// ("attached there — type it in that pane", "no agent running — press Enter to open one"). A caller
/// that must name the row needs all three handled, because an answer that names no row is identical
/// for two rows and `record_status` drops a repeat of the newest line.
///
/// ONLY THOSE TWO EXACT FORMS ARE TOUCHED. A first cut stripped any leading `id`, and `pmtui-codex`
/// measured what that does to a row whose id is `no`: "no agent running — press Enter to open one"
/// came out as "agent running — press Enter to open one". A word-boundary test does not save it,
/// because "no" IS a whole leading word. So the prefix must carry `describe`'s own punctuation.
pub(crate) fn with_row_named(detail: &str, id: &str, row: &str) -> String {
    if let Some(rest) = detail.strip_prefix(&format!("{id}: ")) {
        return format!("{row}: {rest}");
    }
    // This form already names the row, in a sentence that reads through it.
    if let Some(rest) = detail.strip_prefix(&format!("{id} was already ")) {
        return format!("{row} was already {rest}");
    }
    format!("{row}: {detail}")
}

/// `text` with a LEADING `id` replaced by `name`. For wording built where only the id is known:
/// `session_ops` (shared with the CLI's JSON `detail`) and a far host's own `detail`. Only a whole
/// leading word is renamed, so an id that is a prefix of another word is left alone.
pub(crate) fn lead_with_name(text: &str, id: &str, name: &str) -> String {
    match text.strip_prefix(id) {
        Some(rest)
            if id != name
                && rest
                    .chars()
                    .next()
                    .is_none_or(|c| c == ':' || c == ' ' || c == '\'') =>
        {
            format!("{name}{rest}")
        }
        _ => text.to_string(),
    }
}
