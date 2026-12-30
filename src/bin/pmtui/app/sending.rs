//! `s` — the send field, from opening it to the bytes reaching the pane. The target
//! is resolved once when the field opens and probed only at submit, because a human
//! may spend a minute typing; the decision itself is `send_decision`'s, so this is the
//! impure half: probe, deliver under the chat interlock, and report.

use crate::*;

impl App {
    /// `s` — open the send field for the selected row.
    ///
    /// Resolves the target ONCE here (registry lookup + the deterministic session name)
    /// and probes NOTHING: liveness is checked at submit time, because the human may
    /// spend a minute typing and a probe taken now would be stale by then.
    pub(crate) fn begin_send(&mut self) {
        let Some(v) = self.selected_view() else {
            self.status = "s sends text to a session's agent (nothing is selected)".into();
            return;
        };
        // BEFORE the remote arm: a far job crosses as a job row too, and its host would only
        // refuse after the human had typed.
        if v.job {
            self.status = super::forking::job_refusal(&v.id);
            return;
        }
        let (id, mode, tier, enabled) = (v.id.clone(), v.mode, v.tier, v.enabled);
        // A REMOTE row is not in the local registry, so the read below would call it gone. The
        // send itself is delegated (`deliver_remote`), and the field it fills is the same one, so
        // only the TARGET is built differently: from the view plus the root the listing carries.
        if let Some(host) = v.host.clone() {
            let engine = v.engine;
            let Some((_, root)) = self.remote_session_root(&host, &id) else {
                self.status = format!(
                    "{}: {host} has not answered yet",
                    self.shown_name(Some(&host), &id)
                );
                return;
            };
            let root = std::path::PathBuf::from(root);
            let session = session_name(&id, &root);
            let input = self
                .message_drafts
                .remove(&(Some(host.clone()), id.clone()))
                .unwrap_or_default();
            self.mode = UiMode::Sending {
                target: SendTarget {
                    id,
                    host: Some(host),
                    root,
                    session,
                    agent_loop: mode == Mode::AgentLoop,
                    driven: enabled && daemon::pmd_drives_row(mode, tier),
                    in_chat: false,
                    engine,
                },
                input,
            };
            return;
        }
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(e) = reg.projects.iter().find(|p| p.id == id) else {
            // Same shape as `request_attach`/`cycle_tier`: drop the stale row, or every
            // later press takes this branch forever with nothing changing.
            self.status = format!("{id} is gone from the list");
            self.refresh();
            return;
        };
        if self.refuse_unstartable(e) {
            return;
        }
        let session = session_name(&id, &e.root);
        let input = self
            .message_drafts
            .remove(&(None, id.clone()))
            .unwrap_or_default();
        self.mode = UiMode::Sending {
            target: SendTarget {
                id,
                // A LOCAL row, decided here rather than re-derived at delivery from an id that
                // another machine may share.
                host: None,
                root: e.root.clone(),
                session,
                agent_loop: true,
                driven: e.enabled && daemon::pmd_drives_row(mode, tier),
                // Resolved at SUBMIT, not here: a chat can open or close while the human types.
                in_chat: false,
                engine: e.engine,
            },
            input,
        };
    }

    /// Close the inline composer without losing its unsent text. Empty fields do not
    /// create placeholder drafts; non-empty fields retain the caret as well as the bytes.
    pub(crate) fn park_send_draft(&mut self) {
        let draft = match &self.mode {
            UiMode::Sending { target, input } => {
                Some(((target.host.clone(), target.id.clone()), input.clone()))
            }
            _ => None,
        };
        let Some((key, input)) = draft else {
            return;
        };
        if input.is_empty() {
            self.message_drafts.remove(&key);
            self.status = "message cancelled".into();
        } else {
            let name = self.shown_name(key.0.as_deref(), &key.1);
            self.message_drafts.insert(key, input);
            self.status = format!("draft saved for {name}");
        }
        self.mode = if self.return_to_board_after_send {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        self.return_to_board_after_send = false;
    }

    pub(crate) fn restore_send_draft(&mut self, key: RowKey, input: Composer) {
        if !input.is_empty() {
            self.message_drafts.insert(key, input);
        }
    }

    /// Point `t.session` at the pane that currently HOLDS this conversation: the loop pane when it
    /// is up (pmd owns it), else a live chat pane, which survives Ctrl+q by design. Mirrors
    /// `preview_log_source`. A human ATTACHED to whichever pane we land on is still refused by
    /// `send_decision`.
    pub(crate) fn resolve_send_pane(&self, t: &mut SendTarget) {
        if !t.agent_loop {
            return;
        }
        let d = &*self.agent_tmux;
        if d.is_alive(&t.session).unwrap_or(false) {
            return; // the loop pane is up and owns the conversation
        }
        let chat = session_name(&t.id, &t.root);
        if d.is_alive(&chat).unwrap_or(false) {
            t.session = chat;
            t.in_chat = true;
        }
    }

    /// Probe the target and decide. Split from [`App::submit_send`] so the decision is
    /// one pure function ([`send_decision`]) over observed facts.
    pub(crate) fn plan_send(&mut self, t: &SendTarget, text: &str) -> SendPlan {
        if let Some(refusal) = send_precheck(text) {
            return refusal;
        }
        // AN OPEN STOP IS A REFUSAL, not a warning, and this is the one place `s` could
        // wedge autopilot. While `run == Blocked`, every tick re-emits `Escalated` until
        // `answers.json` carries an answer for the open stop id; only `nudge` clears
        // `open_stops`, and `on_blocked` never consults the chat marker. So a human who
        // ANSWERS THE QUESTION with `s` gets a happy agent and a row that stays "needs
        // you" while pmd never nudges again — the exact complaint this project started
        // from, reproduced by its newest feature. Entry through `s` now routes to the
        // Answer surface; this guard still closes the race where a stop opens after
        // the Message composer was already open.
        if self
            .projects
            .iter()
            // BY HOST AND ID TOGETHER. An id alone could match the other machine's row, so a
            // send to this pane was refused for a decision open on a different one.
            .find(|view| view.id == t.id && view.host == t.host)
            .is_some_and(|view| !view.stops.is_empty())
        {
            return SendPlan::Refuse("stop open — cancel, then press s to answer it".into());
        }
        // The attach-intent marker closes the mark-before-client window and self-clears. Only
        // reachable now when a marker is active but its session is not yet alive, i.e. a REPL is
        // starting on this conversation, so typing into the loop pane would race a launch.
        //
        // Deliberately NOT the driver lease: pmd acquires `driver.lock` once and holds it
        // for the runner's whole life, so gating on it would make `s` refuse exactly when
        // autopilot is ON. A reviewer will propose it; this is why not.
        // A REMOTE TARGET'S PANE IS ON ANOTHER MACHINE. The local driver reports it dead, so every
        // local gate below — the probe, and the chat lock, which reads a path that is not this
        // machine's — refuses a send that is perfectly deliverable. The gate that matters is the
        // far host's own, and `deliver_remote` carries its refusal back with its exit code.
        if let Some(host) = t.host.as_deref() {
            let name = self.shown_name(Some(host), &t.id);
            return SendPlan::Send(format!("sent to {name} on {host}"));
        }
        if t.agent_loop && !t.in_chat {
            let paths = ProjectPaths::for_session(&t.root, &t.id);
            if chat_lock::is_active(&paths, SystemClock.now()) {
                return SendPlan::Refuse("a chat is opening on this session — try again".into());
            }
        }
        send_decision(t, &send::probe(&*self.agent_tmux, t))
    }

    /// Enter in the send field: plan, then deliver. The field STAYS OPEN with the text
    /// intact unless the bytes actually reached the pane.
    pub(crate) fn submit_send(&mut self) {
        let (target, text) = match &self.mode {
            UiMode::Sending { target, input } => (target.clone(), input.text()),
            _ => return,
        };
        let mut target = target;
        self.resolve_send_pane(&mut target);
        let name = self.shown_name(target.host.as_deref(), &target.id);
        match self.plan_send(&target, &text) {
            SendPlan::Refuse(why) => self.status = why,
            SendPlan::Send(receipt) => match self.deliver(&target, &text) {
                Ok(reply) => {
                    self.message_drafts
                        .remove(&(target.host.clone(), target.id.clone()));
                    self.mode = if self.return_to_board_after_send {
                        UiMode::Board
                    } else {
                        UiMode::Normal
                    };
                    self.return_to_board_after_send = false;
                    // The HOST'S OWN WORDS when it delivered it; `receipt` is the local gate's,
                    // and a remote send never passed through that gate.
                    // Both are worded with the id where the CLI shares them; name the row instead.
                    self.status = match reply {
                        Some(reply) => super::naming::lead_with_name(&reply, &target.id, &name),
                        None => match receipt.strip_prefix("sent → ") {
                            Some(rest) => format!(
                                "sent → {}",
                                super::naming::lead_with_name(rest, &target.id, &name)
                            ),
                            None => receipt,
                        },
                    };
                    self.refresh();
                }
                // Reported VERBATIM. Every keybar status is drawn green, which would
                // paint a failure as a success, so `keybar_line` now colours a failure red.
                Err(e) => self.status = format!("send failed: {e}"),
            },
        }
    }

    /// Write the bytes. The ONE place `s` touches a pane.
    ///
    /// Not a C1 ("one conversation, one writer") violation: this launches and resumes nothing, it
    /// writes to the pty of the one already-running process. `s` writes no ledger and no
    /// `answers.json`. The `input.lock` and the final pane recheck are `send::write_to_pane`'s.
    /// `Some(reply)` when another host delivered it, in that host's own words.
    ///
    /// `None` MEANS LOCAL, and that is a CONTRACT rather than a convenience: this function falls
    /// through to `write_to_pane` on it. So a remote send that is DISPATCHED rather than finished
    /// must never answer `None` — that would type a human's prose into the local pane and call it
    /// delivered, which is the exact misdelivery the resolver note in `deliver_remote` exists to
    /// prevent. Named here because moving the remote arm off the render thread is the change that
    /// would reach for it.
    /// → `docs/review-backlog.md`, "`session --message` off the render thread".
    pub(crate) fn deliver(&mut self, t: &SendTarget, text: &str) -> Result<Option<String>> {
        // A REMOTE TARGET IS DELIVERED BY ITS OWN HOST, through that host's `pmtui message --to`.
        // Not typed from here: the pane is on another machine, and the remote command takes that
        // host's `input.lock` and runs that host's own pane gate — so a message can still never
        // type over an attached human or interleave with a pmd nudge.
        if let Some(reply) = self.deliver_remote(t, text)? {
            return Ok(Some(reply));
        }
        send::write_to_pane(&*self.agent_tmux, t, text).map(|()| None)
    }

    /// Ctrl+E in the send field: hand off to `$EDITOR`, seeded with what has been typed.
    ///
    /// Mirrors the goal field's escalation, with two deliberate differences. It needs its
    /// OWN parser: a message goes through `tmux::sanitize_send_text`, which maps the raw ESC
    /// (arrives as shift+tab and cycles claude's permission mode) and the lone CR (submits a
    /// second turn) that a pane-bound message must not carry — control handling the goal's
    /// plain-text parser has no reason to do. And its own temp filename, so a concurrent goal
    /// edit cannot collide with it.
    pub(crate) fn escalate_send(&mut self) {
        let (target, input, cursor) = match &self.mode {
            UiMode::Sending { target, input } => (target.clone(), input.text(), input.cursor()),
            _ => return,
        };
        // The overlay closes first: `run()` restores the terminal into whatever mode is
        // current when the editor returns.
        self.mode = if self.return_to_board_after_send {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        self.pending_send = Some(SendReq {
            target,
            seed: input,
            cursor,
        });
    }
}
