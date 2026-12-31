//! `s` — the send field, from opening it to the bytes reaching the pane. The target
//! is resolved once when the field opens and probed only at submit, because a human
//! may spend a minute typing; the decision itself is `send_decision`'s, so this is the
//! impure half: probe, deliver under the chat interlock, and report.

use crate::*;

/// WHICH REMOTE SEND IS IN FLIGHT. The ACTUAL ssh target and registry, not the label a row shows:
/// two configured hosts can share a label, and typing a human's prose at the wrong machine is the
/// mistake this whole path is built to avoid.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SendKey {
    pub(crate) ssh: String,
    pub(crate) registry: String,
    pub(crate) id: String,
}

/// One dispatched send, and what it needs to finish itself later.
#[derive(Debug, Clone)]
pub(crate) struct SendSlot {
    /// WHICH SUBMISSION THIS IS — half of what lets an answer close a composer.
    ///
    /// The ROW cannot do it: `pmtui-codex` dispatched "yes", pressed `Esc`, reopened the same row and
    /// retyped an identical "yes", and the first answer closed the SECOND composer with the first
    /// one's return route. Two hosts sharing a label but answering different registries are likewise
    /// two legitimate sends under one `RowKey`.
    pub(crate) tag: u64,
    /// THE TEXT AS SUBMITTED — the other half, and the draft this answer may clear.
    ///
    /// The tag cannot do it alone either: the composer STAYS OPEN after a dispatch, so a person keeps
    /// typing into it. Submitting "yes" and then adding words to that same composer let the first
    /// answer close the form and discard words that were never sent. Also measured by `pmtui-codex`.
    pub(crate) text: String,
    /// The row, for the draft the answer may clear.
    pub(crate) key: RowKey,
    pub(crate) done: Option<std::result::Result<String, String>>,
}

/// WHAT BECAME OF ONE `s`.
///
/// "Dispatched to a far host" is neither delivered nor failed: nothing may be cleared on it, and
/// nothing may be acked. The `Option<String>` this replaced could not hold that, because the state
/// it would have borrowed — `None` — already means LOCAL.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Delivered {
    /// Written into a pane on this machine, under the local gate's receipt.
    Locally,
    /// HANDED TO A FAR HOST AND NOT YET ANSWERED, under this submission tag. The draft stays, the
    /// composer stays, and no ack is queued: a human's prose is not spent until something says it
    /// arrived.
    Dispatched(u64),
}

impl App {
    /// `s` — open the send field for the selected row.
    ///
    /// Resolves the target ONCE here (registry lookup + the deterministic session name)
    /// and probes NOTHING: liveness is checked at submit time, because the human may
    /// spend a minute typing and a probe taken now would be stale by then.
    pub(crate) fn begin_send(&mut self) {
        // A NEW COMPOSER HAS SUBMITTED NOTHING. Any send still in flight keeps running and still
        // reports, but it may no longer close THIS form — which is the whole point of the tag.
        self.send_submission = None;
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
                    instance: self.remote_instance_id(&host, &id),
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
                instance: e.instance_id.clone(),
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
                // THE SEND IS SPENT: clear the draft, close the composer, say so.
                Ok(Delivered::Locally) => {
                    // `receipt` is the LOCAL gate's wording; a remote send never passed that gate.
                    // Both are worded with the id where the CLI shares them; name the row instead.
                    let said = match receipt.strip_prefix("sent → ") {
                        Some(rest) => format!(
                            "sent → {}",
                            super::naming::lead_with_name(rest, &target.id, &name)
                        ),
                        None => receipt,
                    };
                    self.finish_send(&target, said);
                }
                // NOT SPENT. The draft stays, the composer stays open holding what was typed, and
                // only the answer decides. Clearing here is how a human loses prose to a far host
                // that then refuses it.
                Ok(Delivered::Dispatched(tag)) => {
                    self.send_submission = Some(tag);
                    self.status = format!("sending to {name}\u{2026}");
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
    /// WHAT BECAME OF IT, as a type rather than an `Option`.
    ///
    /// This used to answer `Option<String>`, where `None` MEANT LOCAL and fell through to
    /// `write_to_pane` below. That is a contract no signature stated, and it is the trap waiting for
    /// the change that moves the remote arm off the render thread: a DISPATCHED send answering
    /// `None` would type a human's prose into the local pane and report it delivered — the exact
    /// misdelivery the resolver note in `deliver_remote` exists to prevent. [`Delivered`] makes that
    /// state unrepresentable instead of documented, and every caller must now say what it does
    /// about a send that has not landed yet.
    pub(crate) fn deliver(&mut self, t: &SendTarget, text: &str) -> Result<Delivered> {
        // A REMOTE TARGET IS DELIVERED BY ITS OWN HOST, through that host's `pmtui message --to`.
        // Not typed from here: the pane is on another machine, and the remote command takes that
        // host's `input.lock` and runs that host's own pane gate — so a message can still never
        // type over an attached human or interleave with a pmd nudge.
        // `None` from `deliver_remote` means NOT A REMOTE TARGET, which is the one place that
        // reading survives — and it is contained here, where the next line is the local write.
        if let Some(outcome) = self.deliver_remote(t, text)? {
            return Ok(outcome);
        }
        // A LOCAL SEND NEEDS THE SAME PRECONDITION, and it cannot borrow the far side's: the bytes
        // are typed on the next line, by this process, with no `pmtui session` in between to
        // compare anything. `session` and `root` were resolved when the field opened and
        // `session_name` is a pure function of `(id, root)`, so a replacement at the same address
        // has the IDENTICAL pane name — the composer's prose would land in the new session's agent.
        // → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
        if let Some(expected) = t.instance.as_deref()
            && !self.row_still_carries(&t.id, expected)
        {
            anyhow::bail!(
                "{} is not the session this message was composed for — its identity changed, so \
                 nothing was sent. Review the session now at that name first.",
                self.sentence_name(None, &t.id)
            );
        }
        send::write_to_pane(&*self.agent_tmux, t, text).map(|()| Delivered::Locally)
    }

    /// EVERYTHING A DISPATCHED SEND STILL HAS TO SAY when the dashboard stops.
    ///
    /// QUITTING CANCELS NOTHING. The ssh may already have delivered, or may deliver after this
    /// process is gone, and nothing is left here to collect the answer — so the only honest thing is
    /// to name each destination and say the fate is unknown. Saying nothing reads as "cancelled",
    /// which is how a person sends their prose a second time.
    ///
    /// AND AN ANSWER THAT LANDED TOO LATE TO BE DRAWN IS STILL AN ANSWER. `q` breaks the loop before
    /// the frame's drain, so a send that finished since the last one has its result sitting in the
    /// slot — a refusal, possibly. Reporting only the PENDING ones dropped it with no screen and no
    /// log line. Both halves are snapshotted together here, and the finished ones are logged, because
    /// the status pane is already gone. Both reported by `pmtui-codex`.
    /// → `docs/decisions.md`, "a remote send is dispatched, and only its own answer spends it".
    pub(crate) fn report_sends_at_exit(&self) -> Option<String> {
        let (answered, pending): (Vec<String>, Vec<String>) = {
            let map = self.sending_messages.lock().ok()?;
            let answered = map
                .values()
                .filter_map(|slot| match &slot.done {
                    Some(Ok(said)) => Some(said.clone()),
                    Some(Err(why)) => Some(why.clone()),
                    None => None,
                })
                .collect();
            let pending = map
                .values()
                .filter(|slot| slot.done.is_none())
                .map(|slot| match &slot.key {
                    (Some(host), id) => format!("{id} on {host}"),
                    (None, id) => id.clone(),
                })
                .collect();
            (answered, pending)
        };
        // AND THE DELEGATED WRITES, which are a second registry and were MISSED when this was
        // written: a dispatched `--rename` or `--directive` in flight at `q` reported nothing at
        // all, answered or pending. Found by `pmtui-codex`.
        let (answered, pending) = {
            let (mut answered, mut pending) = (answered, pending);
            if let Ok(map) = self.sending_writes.lock() {
                for (key, slot) in map.iter() {
                    match &slot.done {
                        Some(crate::app::schedule::WriteDone::Answered { detail, .. })
                        | Some(crate::app::schedule::WriteDone::Created { detail, .. })
                        | Some(crate::app::schedule::WriteDone::Unknown { detail }) => {
                            answered.push(detail.clone());
                        }
                        // A CREATE'S KEY ID IS A CONSTANT, so it names nothing a human would
                        // recognise; the slot carries the destination for exactly this line.
                        None => pending.push(
                            slot.pending_detail
                                .clone()
                                .unwrap_or_else(|| format!("{} on {}", key.id, key.ssh)),
                        ),
                    }
                }
            }
            (answered, pending)
        };
        let mut lines: Vec<String> = Vec::new();
        for said in &answered {
            // THE LOG IS THE ONLY PLACE LEFT. The dashboard that would have drawn this is gone.
            self.log_line(said);
            lines.push(said.clone());
        }
        if !pending.is_empty() {
            lines.push(format!(
                "pmtui exited with {} change(s) still on their way: {}. Each may or may not have \
                 arrived — read the far session before sending or pressing it again.",
                pending.len(),
                pending.join(", ")
            ));
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// COLLECT every dispatched remote send that has answered, once per frame.
    ///
    /// A SEND'S ANSWER SPENDS ONLY THAT SEND. The composer may have moved on — `Esc` puts the draft
    /// back, a second `s` on the same row takes it out again, and the text may have been edited —
    /// so the answer closes the composer ONLY when it still holds the very text that was submitted,
    /// for the same row. Anything else gets the status and nothing more: closing a form this answer
    /// is not about is how a human loses prose they are still writing.
    ///
    /// A FAILURE SPENDS NOTHING AT ALL. The draft and the composer stay exactly as they are, and an
    /// ssh loss is reported as unknown rather than failed — the far pane is the only place that can
    /// say whether it arrived.
    /// → `docs/decisions.md`, "a remote send is dispatched, and only its own answer spends it".
    pub(crate) fn drain_sent_messages(&mut self) {
        let Ok(mut map) = self.sending_messages.lock() else {
            return;
        };
        let finished: Vec<SendSlot> = map
            .iter()
            .filter(|(_, slot)| slot.done.is_some())
            .map(|(_, slot)| slot.clone())
            .collect();
        map.retain(|_, slot| slot.done.is_none());
        drop(map);
        for slot in finished {
            let Some(done) = slot.done.clone() else {
                continue;
            };
            match done {
                Ok(said) => {
                    // STILL THE SAME SUBMISSION, AND STILL THE SAME TEXT? BOTH are needed, and
                    // `pmtui-codex` measured the loss from each half alone.
                    //
                    // The TAG, because a reopened composer retyped to identical bytes is a
                    // different submission: `send_submission` holds the tag of the send the OPEN
                    // composer made, and `begin_send` clears it.
                    //
                    // The TEXT, because the same composer stays open after a dispatch and a person
                    // KEEPS TYPING INTO IT. Submitting "yes", then adding words to that very
                    // composer, then letting the first answer land, closed the form and discarded
                    // words that had never been sent.
                    let composing_this = self.send_submission == Some(slot.tag)
                        && matches!(
                            &self.mode,
                            UiMode::Sending { input, .. } if input.text() == slot.text
                        );
                    if composing_this {
                        let target = match &self.mode {
                            UiMode::Sending { target, .. } => target.clone(),
                            _ => continue,
                        };
                        // The return route is the LIVE composer's, never a captured copy: the
                        // composer this closes is the one that made this submission.
                        self.send_submission = None;
                        self.finish_send(&target, said);
                    } else {
                        // The composer moved on, so only the DRAFT of this very text is spent.
                        //
                        // shortcut: a draft SAVED AGAIN with byte-identical text after this send
                        // went out is cleared too, since only a generation counter on every draft
                        // could tell the two apart. That is UNSENT INTENT lost, not merely
                        // keystrokes — `pmtui-codex` was right to refuse the softer wording: an
                        // identical draft can be a second turn a person meant to send. Upgrade this
                        // when drafts gain a version for any reason.
                        let spent = self
                            .message_drafts
                            .get(&slot.key)
                            .is_some_and(|draft| draft.text() == slot.text);
                        if spent {
                            self.message_drafts.remove(&slot.key);
                        }
                        self.status = said;
                    }
                }
                Err(why) => self.status = why,
            }
            // RECORDED PER ANSWER, not once per frame. Two sends to DIFFERENT rows can answer in
            // the same frame, and the status line holds one line — so the frame's own
            // `record_status` would log only the last of them, and a person who sent two messages
            // could not learn that one was refused.
            self.record_status();
        }
    }

    /// EVERYTHING A SPENT SEND DOES, in one place: the draft goes, the composer closes, the status
    /// reports, and the board re-reads.
    ///
    /// Named because a DISPATCHED remote send applies these later, from its answer, and doing them
    /// in two places is how one send's success comes to close another send's form.
    fn finish_send(&mut self, target: &SendTarget, said: String) {
        self.message_drafts
            .remove(&(target.host.clone(), target.id.clone()));
        self.mode = if self.return_to_board_after_send {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        self.return_to_board_after_send = false;
        self.status = said;
        self.refresh();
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
