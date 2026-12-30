use crate::*;

impl App {
    pub(crate) fn begin_rename(&mut self) {
        // The rename prompt is local; the WRITE is delegated in `submit_rename`, so a remote row is
        // renamed with the same keys and the same field as a local one.
        let Some(view) = self.selected_view() else {
            self.status = "R renames a session (nothing is selected)".into();
            return;
        };
        let id = view.id.clone();
        let current = view.display_name.clone();
        let input = Field::from(current.clone().unwrap_or_default());
        let host = view.host.clone();
        self.mode = UiMode::Renaming {
            host,
            id,
            current,
            input,
        };
    }

    pub(crate) fn submit_rename(&mut self) {
        let (host, id, input) = match &self.mode {
            UiMode::Renaming {
                host, id, input, ..
            } => (host.clone(), id.clone(), input.as_str().to_string()),
            _ => return,
        };
        let name = match agent_manager::registry::normalize_display_name(&input) {
            Ok(name) => name,
            Err(error) => {
                self.status = error.into();
                return;
            }
        };
        // A REMOTE row's label lives in the far host's registry, so the far host writes it. The
        // prompt above was local, so the human renamed it with the same keys and the same field.
        // THE HOST THE PROMPT CAPTURED. Reading the live selection here let `refresh` clamp onto
        // the local namesake while the field was open, and `Registry::update` below then wrote THIS
        // machine's entry under the remote id. `delegate_for_id` answers a REMOTE `Delegation`
        // for any key with a host, so the fall-through is local-only by construction.
        if host.is_some() {
            let typed = name.clone().unwrap_or_default();
            // DISPATCHED: the answer only reports, so nothing here waits for it. But the field
            // CLOSES ONLY IF SOMETHING WENT — a refusal is immediate, and closing on it threw away
            // the typed name with nothing on the wire. Reported by `pmtui-codex`.
            match self.dispatch_for_id(&(host, id.clone()), &["--rename", &typed]) {
                crate::app::Delegation::Refused => return,
                outcome if outcome.is_remote() => {
                    self.mode = UiMode::Normal;
                    self.refresh();
                    return;
                }
                _ => {}
            }
        }
        // What the screen called the row before this rename; the new label is `name` itself.
        let before = self.shown_name(None, &id);
        let mut found = false;
        let stored = name.clone();
        if let Err(error) = Registry::update(&self.registry_path, |registry| {
            if let Some(entry) = registry.projects.iter_mut().find(|entry| entry.id == id) {
                entry.display_name = stored;
                found = true;
            }
        }) {
            self.status = format!("could not rename {before}: {error}");
            return;
        }
        if !found {
            self.status = format!("{id} is gone from the session list");
            self.finish_rename();
            self.refresh();
            return;
        }
        self.finish_rename();
        self.refresh();
        self.status = match name {
            Some(name) => format!("renamed {before} to {name}"),
            None => format!("cleared the name for {}", self.shown_name(None, &id)),
        };
    }

    pub(crate) fn cancel_rename(&mut self) {
        self.finish_rename();
        self.status = "name unchanged".into();
    }

    fn finish_rename(&mut self) {
        self.mode = if self.return_to_board_after_action {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        self.return_to_board_after_action = false;
    }
}
