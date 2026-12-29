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
