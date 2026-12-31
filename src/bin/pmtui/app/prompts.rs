//! The overlays that ask the human for one thing and write it: Answer (`s` on an open
//! stop) and `g` (the session's goal). Both open and both refuse when nothing would act
//! on what was typed. Marker stops keep the field open when text is required; unsafe
//! pane dialogs close it and direct the human to attach.

use crate::*;
use agent_manager::pmstate::OpenStop;

enum AnswerResolution {
    Answer(String),
    NeedText,
    RequireAttach,
}

fn load_agent_loop_stop(entry: &ProjectEntry, stop_id: &str) -> Option<OpenStop> {
    job::load(&entry_state_paths(entry))
        .ok()
        .flatten()?
        .open_stops
        .into_iter()
        .find(|stop| stop.id == stop_id)
}

fn pane_dialog_requires_attach(stop: &OpenStop) -> bool {
    stop.requires_attach()
}

fn resolve_answer(
    input: String,
    choice: usize,
    options: &[String],
    pane_dialog: bool,
) -> AnswerResolution {
    if pane_dialog {
        if !input.is_empty() {
            return AnswerResolution::RequireAttach;
        }
        // CLAMPED like the marker-stop arm below, so this sends the option the renderer
        // HIGHLIGHTED: `render_answer` clamps `choice` the same way, and an unclamped read here
        // refused a dialog whose last option was on screen under the cursor. Not reachable today —
        // every writer of a pane-dialog stop mints a fresh id and replaces the whole list, so one
        // id's options never shrink — but render and submit disagreeing is the defect this overlay
        // was just fixed for. → `docs/decisions.md`.
        return match options.get(choice.min(options.len().saturating_sub(1))) {
            Some(option) if agent_manager::tmux::dialog_option_is_concrete(option) => {
                AnswerResolution::Answer(option.clone())
            }
            _ => AnswerResolution::RequireAttach,
        };
    }
    if !input.is_empty() {
        AnswerResolution::Answer(input)
    } else if let Some(option) = options.get(choice.min(options.len().saturating_sub(1))) {
        AnswerResolution::Answer(option.clone())
    } else {
        AnswerResolution::NeedText
    }
}

fn attach_for_dialog_status(name: &str) -> String {
    format!("{name}: press Enter to attach and finish this dialog")
}

impl App {
    /// `s` on an open stop: open the answer overlay for the selected row's open stop.
    ///
    /// Refuses when nothing would deliver the answer: with autopilot off nobody runs
    /// `JobScheduler::on_blocked`, so `answers.json` would be written and never read. The
    /// deliverability check runs BEFORE the emptiness check, or a row that visibly needs the human
    /// answers with "no question". Submission re-reads the ledger: pmd can move a pane dialog to
    /// `Held` while the overlay is up.
    pub(crate) fn begin_answer(&mut self) {
        self.answering_stop_id = None;
        // The HOST travels with the id and the stop, read from ONE view: a second lookup by id
        // could land on another machine's row of the same name.
        let selected = self.selected_view().map(|view| {
            (
                view.id.clone(),
                view.mode,
                view.tier,
                view.stops.first().cloned(),
                view.host.clone(),
            )
        });
        match selected {
            // DELIVERABILITY IS TESTED BEFORE EMPTINESS, and the order is the fix.
            //
            // `view::read_agent_loop` now reads `needs-you.json` on an autopilot-OFF row
            // and reports `NeedsYou` while deliberately leaving `stops` EMPTY (pmd skips
            // the whole tick for such a row, so nothing is answerable — only the glyph and
            // the tally become honest). With the emptiness arm first, that row answered `a`
            // with "no question to answer" while the row itself displayed "needs you" — a
            // flat contradiction, and the least useful thing to say to somebody looking at
            // an agent that is visibly waiting on them.
            Some((id, mode, tier, _, host)) if !answer_reaches_the_agent(mode, tier) => {
                // SHORT and front-loaded: `keybar_line` reserves at most a third of the
                // bar and truncates the TAIL, so the verdict has to come first.
                // Points at `m`, not Enter. `a` writes `answers.json`, which only pmd reads, so
                // turning the dial back on is what makes an answer deliverable AND what clears the
                // stop (only a nudge clears `open_stops`). Enter does reach the agent — you can
                // settle it in conversation — but the row keeps reading "needs you" afterwards,
                // which is the wrong place to send somebody looking at a blocked session.
                //
                // Only reachable when the HUMAN turned autopilot off with a stop open: since m45 the
                // harness never flips the dial itself (that was the m36 stand-down, and it made this
                // refusal fire on a question the harness had just raised).
                let name = self.shown_name(host.as_deref(), &id);
                self.status = format!("{name}: autopilot off — press m, then s");
            }
            Some((_, _, _, None, _)) => self.status = "no question to answer".to_string(),
            // A REMOTE ROW'S LEDGER IS ON ANOTHER MACHINE, so the two reads below cannot run: the
            // registry has no entry for it and `load_agent_loop_stop` has no file to open. The
            // listing already carries the question and its options, which is everything the
            // overlay draws, and the submit is delegated. A PANE DIALOG still refuses: answering
            // one needs the keys pressed in the pane, and `Enter` goes there.
            Some((id, _, _, Some(display_stop), Some(host))) => {
                if display_stop.needs_attach {
                    self.status = attach_for_dialog_status(&self.shown_name(Some(&host), &id));
                    return;
                }
                self.answering_stop_id = Some(display_stop.id.clone());
                self.answer_scroll_top.set(0);
                self.mode = UiMode::Answering {
                    input: Field::new(),
                    choice: 0,
                    scroll: 0,
                };
            }
            Some((id, mode, _, Some(display_stop), None)) => {
                let reg = Registry::load(&self.registry_path).unwrap_or_default();
                let Some(entry) = reg.projects.iter().find(|entry| entry.id == id) else {
                    self.status = format!("{id} is gone from the list — nothing was answered");
                    self.refresh();
                    return;
                };
                if mode == Mode::AgentLoop {
                    let name = self.shown_name(None, &id);
                    let Some(stop) = load_agent_loop_stop(entry, &display_stop.id) else {
                        self.status = attach_for_dialog_status(&name);
                        return;
                    };
                    if pane_dialog_requires_attach(&stop) {
                        self.status = attach_for_dialog_status(&name);
                        return;
                    }
                }
                self.answering_stop_id = Some(display_stop.id.clone());
                self.answer_scroll_top.set(0);
                self.mode = UiMode::Answering {
                    input: Field::new(),
                    choice: 0,
                    scroll: 0,
                };
            }
            // Nothing selected — the same formerly-silent dead end as `Enter`/`d`/`m`.
            None => self.status = "s answers a session's question (nothing is selected)".into(),
        }
    }

    pub(crate) fn submit_answer(&mut self) {
        let (input, choice) = match &self.mode {
            UiMode::Answering { input, choice, .. } => (input.trim().to_string(), *choice),
            _ => return,
        };
        // Both dead ends are reachable because the overlay outlives one refresh tick:
        // the stop can be answered/cleared, or the whole row deleted, while it is open.
        // Neither wrote anything, so say so — a typed answer that silently evaporates
        // is the same "it said nothing and nothing happened" failure as a dead key.
        //
        // THROUGH `answering_stop`, the SAME lookup the renderer and the keys use. A fourth
        // hand-rolled copy of it is how the render/submit split arose in the first place: the next
        // edit to the rule (pinning the row by `(host, id)` is the obvious one) has to reach every
        // reader or the overlay goes back to drawing one stop and sending another.
        // The HOST comes from the SAME view as the id and the stop, read with nothing mutating in
        // between. A re-lookup by id could land on another machine's row of that name.
        let found = self.answering_stop().cloned().and_then(|stop| {
            let view = self.selected_view()?;
            Some((view.id.clone(), view.mode, stop, view.host.clone()))
        });
        self.answering_stop_id = None;
        let return_to_board = self.return_to_board_after_answer;
        self.mode = if return_to_board {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        self.return_to_board_after_answer = false;
        let Some((id, mode, stop, host)) = found else {
            // "NO LONGER OPEN", not "already answered": an answer is one cause among several (a
            // park replaces `open_stops` wholesale, autopilot going off empties it, a removed row
            // moves the selection), and the overlay's own notice says the same thing.
            self.status = "that question is no longer open — nothing was sent".into();
            return;
        };
        let name = self.shown_name(host.as_deref(), &id);
        // A REMOTE ROW'S ANSWER IS WRITTEN BY ITS OWN HOST. The two reads below want a local
        // registry entry and a local ledger, and a remote row has neither — so the resolution
        // runs here, over the options the listing carried, and only the chosen TEXT crosses.
        if host.is_some() {
            if stop.needs_attach {
                self.status = attach_for_dialog_status(&name);
                return;
            }
            // KEPT for the refusal arm below, which must hand the prose back.
            let typed = input.clone();
            match resolve_answer(input, choice, stop.options.as_slice(), false) {
                AnswerResolution::Answer(answer) => {
                    // THE ROW THE STOP CAME FROM, not the selection a third time.
                    // `dispatch_if_remote` re-reads `selected_view()`, so the id, the host, the
                    // stop and the delegation target were four separate reads of a selection
                    // `refresh` can move — and the stop id was the only thing keeping them on one
                    // machine. `src/job_engine/marker.rs` mints a stop id with no uuid, so two
                    // namesakes CAN collide there — though the id also carries `{now}`, so it
                    // needs the same epoch SECOND as well. See `docs/decisions.md`.
                    // DISPATCHED, like every other far write. Nothing here reads the answer: the
                    // overlay is already closed (above), the resolution happened locally over the
                    // listing's options, and the far host's own words arrive through the drain. The
                    // inline twin also discarded `Unreached::after_spawn`, so a lost answer was
                    // reported as "could not reach" over a stop that may already have been written.
                    // → `docs/decisions.md`, "the last inline write leaves the render thread".
                    //
                    // A REFUSAL WROTE NOTHING, so the prose comes back. `submit_answer` closes the
                    // overlay before the write goes out, and the per-session gate can refuse this
                    // one outright — another verb for that far session already out. Letting that
                    // fall through discarded what the human had typed, under a status line saying
                    // nothing was sent. `pmtui-codex` drove it: held a rename, typed an answer,
                    // Enter, and got `Normal` with no `--answer` across the wire. Reopened on the
                    // SAME stop WITH the text, which is what the `NeedText` arm below already does
                    // for its own dead end.
                    if self.dispatch_for_id(
                        &(host.clone(), id.clone()),
                        &["--answer", &answer, "--stop", &stop.id],
                    ) == Delegation::Refused
                    {
                        self.mode = UiMode::Answering {
                            input: Field::from(typed),
                            choice,
                            scroll: 0,
                        };
                        self.return_to_board_after_answer = return_to_board;
                        self.answering_stop_id = Some(stop.id.clone());
                    }
                }
                // Reopen on the SAME stop, exactly as the local path does: the human meant to
                // answer, and sending them back to the dashboard to press `s` again is a dead end.
                AnswerResolution::NeedText => {
                    self.status = format!("type an answer for {} (esc cancels)", stop.id);
                    self.mode = UiMode::Answering {
                        input: Field::new(),
                        choice,
                        scroll: 0,
                    };
                    self.return_to_board_after_answer = return_to_board;
                    self.answering_stop_id = Some(stop.id.clone());
                }
                AnswerResolution::RequireAttach => self.status = attach_for_dialog_status(&name),
            }
            return;
        }
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(entry) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list — nothing was answered");
            self.refresh();
            return;
        };
        let ledger_stop = if mode == Mode::AgentLoop {
            let Some(ledger_stop) = load_agent_loop_stop(entry, &stop.id) else {
                self.status = attach_for_dialog_status(&name);
                self.refresh();
                return;
            };
            if pane_dialog_requires_attach(&ledger_stop) {
                self.status = attach_for_dialog_status(&name);
                self.refresh();
                return;
            }
            Some(ledger_stop)
        } else {
            None
        };
        let (stop_id, options, pane_dialog) = if let Some(ledger_stop) = ledger_stop.as_ref() {
            (
                ledger_stop.id.clone(),
                ledger_stop.options.as_slice(),
                ledger_stop.is_pane_dialog(),
            )
        } else {
            (stop.id.clone(), stop.options.as_slice(), false)
        };
        // WHAT gets sent, in the order the human's intent is expressed:
        //   1. a pane dialog accepts only its highlighted concrete option, verbatim;
        //   2. otherwise typed marker-stop text wins ("none of these, do X instead");
        //   3. otherwise send the highlighted marker-stop option, verbatim;
        //   4. with no marker-stop option and nothing typed, REFUSE.
        // (3) is never a literal "ok": a reflex Enter on a `hard confirm_done` must not approve a
        // session's completion with a keystroke that looks like "open the field".
        let answer = match resolve_answer(input, choice, options, pane_dialog) {
            AnswerResolution::Answer(answer) => answer,
            AnswerResolution::NeedText => {
                self.status = format!("type an answer for {stop_id} (esc cancels)");
                // Reopen on the SAME stop rather than dropping to the dashboard: the human meant
                // to answer, and making them press `s` again to be told the same thing is a dead
                // end wearing a status line.
                self.mode = UiMode::Answering {
                    input: Field::new(),
                    choice,
                    scroll: 0,
                };
                self.return_to_board_after_answer = return_to_board;
                self.answering_stop_id = Some(stop_id);
                return;
            }
            AnswerResolution::RequireAttach => {
                self.status = attach_for_dialog_status(&name);
                self.refresh();
                return;
            }
        };
        let ans = Answer {
            stop_id: stop_id.clone(),
            answer,
            note: None,
            answered_by: "user".to_string(),
            answered_at: SystemClock.now(),
        };
        // Append to the per-session answers.json so `JobScheduler::on_blocked` observes
        // the answer at/after the park's `since` and resumes the loop.
        match state::try_append_answer(&entry_state_paths(entry), &ans) {
            Ok(()) => self.status = format!("answered {stop_id}"),
            // A CONTENDED INBOX MUST NOT EAT THE PROSE. The inbox has a second writer now (a far
            // dashboard's delegated `--answer`), and a status line is where a human's typed
            // sentence went to die: the mode has already left `Answering` by here. Reopen on the
            // SAME stop with the text seeded, the way `NeedText` above does, so Enter retries it.
            Err(e) if e.is_retryable() => {
                self.status = format!("{stop_id}: {e} — press Enter to try again");
                let mut input = Field::new();
                input.insert_str(&ans.answer);
                self.mode = UiMode::Answering {
                    input,
                    choice,
                    scroll: 0,
                };
                self.return_to_board_after_answer = return_to_board;
                self.answering_stop_id = Some(stop_id);
                return;
            }
            Err(e) => self.status = format!("{name}: could not answer {stop_id}: {e}"),
        }
        self.refresh();
    }

    /// Ctrl+E on the create form's Message/Goal field: queue an edit in the
    /// external editor (drained by `run()`), seeded with the current text so the
    /// user can extend a partial one-liner rather than start over. A no-op off the
    /// Goal field, so the key can only fire where inline typing already lives —
    /// which is what makes writing a real multi-paragraph brief easy.
    pub(crate) fn request_brief_edit(&mut self) {
        if let UiMode::Creating(form) = &self.mode
            && form.field == CreateForm::GOAL
        {
            self.pending_brief_edit = Some(BriefEdit {
                goal: form.goal.as_str().to_string(),
                target: BriefEditTarget::CreateForm,
            });
        }
    }

    /// Resolve the selected row to `(id, brief path, goal on disk)` — the ONE place
    /// either goal key decides WHICH file it edits, so `g` ($EDITOR) and `G` (inline)
    /// can never target different paths for the same row.
    ///
    /// Returns `None` after leaving an explanatory status (never a bare return) on the
    /// dead ends — nothing selected, or a selected row with no registry entry and
    /// therefore no brief path to write — matching `cycle_tier`'s style. `what`
    /// describes the pressed key's job, so each key's refusal names itself.
    pub(crate) fn selected_brief(&mut self, what: &str) -> Option<(String, PathBuf, String)> {
        // PRECONDITION: THE SELECTED ROW IS LOCAL. The lookup below matches on the id ALONE,
        // while `refresh` keys the selection on `(host, id)` precisely because two hosts can hold
        // one id — so on a collision this resolves the LOCAL session's `brief.md` from a remote
        // row's selection, which is a wrong-machine WRITE and not merely the "gone from the list"
        // a human would see. This used to refuse here, and that refusal is GONE because both
        // callers now return above it: `begin_goal_edit` and `begin_autopilot_goal` send a remote
        // row to `open_remote_goal` instead, so the guard was unreachable — a dead branch the
        // coverage gate counts and a future reader would trust. A THIRD CALLER MUST GATE ON
        // `host` ITSELF before calling this.
        // → `docs/decisions.md`, "the goal is delegated like the dial".
        let Some(id) = self.selected_view().map(|v| v.id.clone()) else {
            self.status = format!("{what} (nothing is selected)");
            return None;
        };
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(entry) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list — no brief to edit");
            self.refresh();
            return None;
        };
        // Per-session brief for an AgentLoop session (root brief for others) — the
        // same `entry_state_paths` subtree the loop itself reads each wake.
        let brief = entry_state_paths(entry).brief();
        // A missing/unreadable brief is not a refusal: the field/editor simply opens
        // empty and the save creates it (the create path seeds one, but a hand-made
        // session may not have it, and an empty goal is exactly what this fixes).
        let goal = std::fs::read_to_string(&brief).unwrap_or_default();
        Some((id, brief, goal))
    }

    /// `g` on a Normal-mode row: open the inline goal field, seeded with `brief.md` as it stands.
    ///
    /// An empty save keeps the previous goal; `^X^E` hands the buffer to `$EDITOR`.
    pub(crate) fn begin_goal_edit(&mut self) {
        // AUTOPILOT-ONLY, matching the chip (`Applies::Autopilot`) and the create form, whose
        // shared intent row is Goal only on Autopilot (Standard uses it for the launch Message).
        // The goal is `brief.md`, and the only thing that reads it is
        // the harness-owned nudge prompt pmd injects each heartbeat — which never runs on a row pmd
        // does not drive. On Standard the human at the keyboard IS the steering, so this field would
        // edit a file nothing consults. Refuses and names the key that makes it matter, exactly as
        // `c` does, because a hidden chip over a working key is the same lie in reverse.
        //
        // `m`'s own goal prompt is a SEPARATE entry point ([`App::begin_autopilot_goal`]), so
        // turning autopilot on can still ask for a goal while the row is still Standard.
        let undriven = self
            .selected_view()
            .filter(|v| !agent_manager::daemon::pmd_drives_row(v.mode, v.tier))
            .map(|v| (v.host.clone(), v.id.clone()));
        if let Some((host, id)) = undriven {
            let name = self.shown_name(host.as_deref(), &id);
            self.status = format!("{name}: the goal steers autopilot — press m to turn it on");
            return;
        }
        // A REMOTE ROW IS EDITED HERE AND WRITTEN THERE, which is the same split every other
        // delegated verb uses. It cannot go through `selected_brief`: that resolves `brief.md` out
        // of THIS machine's registry, so for a far row it either found nothing or — on an id
        // collision — the local namesake's file. It used to refuse outright, which left a far
        // autopilot session with no way to be given a direction from the dashboard.
        if let Some((id, host)) = self.remote_goal_target() {
            self.open_remote_goal(id, host, false);
            return;
        }
        let Some((id, brief, current)) = self.selected_brief("g edits a session's goal") else {
            return;
        };
        let input = Composer::seeded(current.trim().to_string(), composer::GOAL);
        self.mode = UiMode::EditingGoal {
            id,
            host: None,
            brief,
            current,
            input,
            then_autopilot: false,
        };
    }

    /// Save a goal that belongs to another machine: delegate `--goal`, then the dial if `m` asked.
    ///
    /// AN EMPTY SAVE CHANGES NOTHING, exactly as it does locally — and here it CANNOT be sent,
    /// because `--goal` refuses empty text on purpose (over ssh an empty argument is far more
    /// likely a shell that expanded to nothing than a human meaning "leave it alone"). On the
    /// autopilot path an empty save is the one case that still needs the dial, so the flip is sent
    /// on its own.
    ///
    /// A FAILED GOAL MUST NOT FLIP THE DIAL. Same rule as the local path, same reason: autopilot
    /// armed over an unwritten goal nudges the OLD direction, under a status that said otherwise.
    /// `Delegation::Sent` REQUIRES exit 0, so a contended far lease (exit 3) is not a write.
    pub(crate) fn submit_remote_goal(
        &mut self,
        id: &str,
        host: &str,
        typed: &str,
        then_autopilot: bool,
    ) {
        let key = (Some(host.to_string()), id.to_string());
        // BOTH STAGES IN ONE OPERATION, off the render thread. The dial is armed only by the goal's
        // CONFIRMED success, which two chained dispatches could not promise — and every outcome,
        // including a refused dial, still says what became of the goal.
        //
        // THE FIELD CLOSES ONLY IF SOMETHING WENT, the same rule the directive field has. A refusal
        // is immediate — another write to this session is still out — and closing first threw away
        // a goal the human had typed with nothing on the wire. `pmtui-codex` found this one still
        // open after I had fixed the other two fields in the same change.
        if self.dispatch_goal_for_id(&key, typed, then_autopilot) == Delegation::Refused {
            return;
        }
        self.mode = if self.return_to_board_after_action {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        // CLEARED LIKE EVERY OTHER TERMINAL PATH. Leaving it set made the NEXT overlay — on a
        // local row, opened from the session list — draw the Task Board behind it and dump the
        // human into a view they had not asked for. `Esc` and the local submit both clear it;
        // this one did not, which a review caught.
        self.return_to_board_after_action = false;
    }

    /// The selected row's `(id, host)` when it belongs to ANOTHER machine, else `None`.
    pub(crate) fn remote_goal_target(&mut self) -> Option<(String, String)> {
        self.selected_view()
            .and_then(|v| v.host.clone().map(|h| (v.id.clone(), h)))
    }

    /// Open the goal composer for a row on `host`, seeded with the goal READ FROM THAT HOST
    /// (`--steering`), so the human edits what is there rather than retyping it blind. A failed
    /// read still opens the field, EMPTY, with the status saying why: an empty save keeps the far
    /// goal, so the hazard is replacing a goal you cannot see, never blanking one.
    pub(crate) fn open_remote_goal(&mut self, id: String, host: String, then_autopilot: bool) {
        let key = (Some(host.clone()), id.clone());
        let current = self
            .fetch_remote_steering(&key)
            .map(|s| s.goal.trim().to_string())
            .unwrap_or_default();
        self.mode = UiMode::EditingGoal {
            id,
            host: Some(host),
            // Never read or written on this path; the far host resolves its own.
            brief: PathBuf::new(),
            input: Composer::seeded(current.clone(), composer::GOAL),
            current,
            then_autopilot,
        };
    }

    /// Enter in the inline goal field: apply the typed goal to `brief.md` and close.
    ///
    /// Routes through [`apply_goal_edit`] — the SAME (and only) `brief.md` write path
    /// the editor half uses, so the atomic write that keeps a concurrent nudge from
    /// reading a half-written mandate is not duplicated or forgotten here.
    ///
    /// An empty/whitespace-only save KEEPS the previous goal. That is the editor path's
    /// rule too (`edit_brief` returns `Ok(None)` for an empty buffer, and its seed
    /// comment promises it), and diverging would make `G` the one key that can blank a
    /// session's mandate by accident.
    pub(crate) fn submit_goal_edit(&mut self) {
        let UiMode::EditingGoal {
            id,
            host,
            brief,
            input,
            current,
            then_autopilot,
        } = &self.mode
        else {
            return;
        };
        let (id, host, brief, typed, then_autopilot) = (
            id.clone(),
            host.clone(),
            brief.clone(),
            input.text().trim().to_string(),
            *then_autopilot,
        );
        let had_goal = !current.trim().is_empty();
        // THE FAR HOST WRITES ITS OWN FILES, so this leg delegates and returns before every local
        // path below — `brief` names nothing on this machine. Goal FIRST, then the dial, for the
        // same reason the local path orders them that way: a pmd sweep between the two must never
        // nudge with the mandate the human was replacing.
        if let Some(host) = host {
            // AN UNEDITED SAVE SENDS NO `--goal`: the field was seeded from that host, so the same
            // text is no change, and only the dial (if `m` asked) still needs to cross.
            let typed = if typed == current.trim() {
                String::new()
            } else {
                typed
            };
            self.submit_remote_goal(&id, &host, &typed, then_autopilot);
            return;
        }
        // AUTOPILOT WITH NO DIRECTION IS REFUSED, and the field STAYS OPEN — the one case where
        // this does not close. Closing on a refusal would drop the human back to a dashboard that
        // looks unchanged, having silently swallowed the only thing they were asked for.
        let name = self.shown_name(None, &id);
        if then_autopilot && typed.is_empty() && !had_goal {
            self.status = format!(
                "{name}: autopilot needs a goal to steer by — type one, or esc to stay on Standard"
            );
            return;
        }
        self.mode = if self.return_to_board_after_action {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        // THE GOAL FIRST, then the flip, so pmd can never take a sweep between the two and nudge
        // with the mandate the human was in the middle of replacing. An empty save KEEPS what is
        // on disk, so it is not a failure — on the autopilot path it means "the old goal stands".
        // EXACTLY ONE write attempt, whatever the status ends up saying: `apply_goal_edit` is not
        // idempotent bookkeeping, it is the file write.
        let mut write_failed = None;
        self.status = if typed.is_empty() {
            format!("{name} goal kept (empty save changes nothing)")
        } else {
            let outcome = apply_goal_edit(&brief, &typed);
            if let Err(e) = &outcome {
                write_failed = Some(e.to_string());
            }
            self.goal_edit_status(&id, outcome)
        };
        if then_autopilot {
            self.status = match write_failed {
                // A FAILED WRITE MUST NOT FLIP. Turning autopilot on with the new goal unwritten
                // is precisely the stale-mandate failure this prompt exists to prevent: pmd would
                // start nudging the OLD direction, under a status that said the goal was saved.
                Some(e) => format!("{name}: goal write failed ({e}) — autopilot NOT turned on"),
                // The flip leads: it is what the human pressed `m` for. The goal half is named
                // exactly (`saved` vs `kept`) rather than assumed.
                None => {
                    let goal_half = if typed.is_empty() {
                        "goal kept"
                    } else {
                        "goal saved"
                    };
                    // NO CADENCE RECORDED ⇒ ASK FOR IT, and let THAT submit do the flip. User:
                    // *"we need to prompt user for cadence if the value is not set"*. A Standard
                    // session has none (the form does not ask), so turning the heartbeat on is
                    // exactly when the number starts to matter. The goal is already written at this
                    // point, which is what makes the hand-off safe: cancelling the cadence prompt
                    // loses the FLIP, never the goal.
                    if let Some(root) = self
                        .session_root(&id)
                        .filter(|_| self.recorded_cadence(&id).is_none())
                    {
                        self.begin_autopilot_cadence(&id, &root);
                        self.status =
                            format!("{name}: {goal_half} — now set how often it checks in");
                        return;
                    }
                    format!("{}; {goal_half}", self.turn_autopilot_on(&id))
                }
            };
        }
        self.refresh();
        self.finish_board_action();
    }

    /// `^X^E` in the inline goal field: hand off to the SAME external-editor path the brief-edit
    /// drain runs, seeded with the buffer.
    ///
    /// Inline for the edit itself, `$EDITOR` for anything bigger. The overlay closes first, because
    /// `run()` restores the terminal into whatever mode is current when the editor returns.
    pub(crate) fn escalate_goal_edit(&mut self) {
        let UiMode::EditingGoal {
            id,
            host,
            brief,
            input,
            current,
            then_autopilot,
        } = &self.mode
        else {
            return;
        };
        // The BUFFER is the seed, whatever is in it: it opened on what is on disk, so handing the
        // editor anything else would discard edits made on the way to pressing the chord. (It used to
        // fall back to `current`, because a multi-line brief opened the field empty and escalating an
        // empty buffer would have replaced the mandate with a blank one. There is no empty-by-default
        // state left to compensate for.)
        let goal = input.text();
        // A FAR ROW'S EDIT RETURNS TO THE FIELD rather than to a file: `brief` names nothing on
        // this machine, and the field's own submit is what delegates.
        let target = match host {
            Some(host) => BriefEditTarget::RemoteSession {
                id: id.clone(),
                host: host.clone(),
                current: current.clone(),
                then_autopilot: *then_autopilot,
            },
            None => BriefEditTarget::Session {
                id: id.clone(),
                brief: brief.clone(),
                then_autopilot: *then_autopilot,
            },
        };
        self.mode = if self.return_to_board_after_action {
            UiMode::Board
        } else {
            UiMode::Normal
        };
        self.pending_brief_edit = Some(BriefEdit { goal, target });
    }

    /// The status line for an applied goal edit, shared by BOTH halves (`g` via
    /// `run()`'s brief-edit drain, `G` via [`App::submit_goal_edit`]) so the two cannot
    /// report the same file write differently.
    ///
    /// SHORT and front-loaded, because `keybar_line` reserves at most a third of the bar
    /// and truncates the TAIL. The "next nudge" half matters: nothing happens at the
    /// moment of the write — `JobScheduler::nudge` re-reads the brief on its heartbeat —
    /// and a parked session stays parked, which is why the blocked suffix is here at all
    /// (a goal edit is not an answer).
    pub(crate) fn goal_edit_status(&self, id: &str, outcome: Result<GoalEdit>) -> String {
        // LOCAL BY CONSTRUCTION: a far row's goal reports through `submit_remote_goal`.
        let name = self.shown_name(None, id);
        match outcome {
            Ok(GoalEdit::Written { .. }) => {
                let mut s = format!("{name} goal updated — the agent sees it at its next check-in");
                if self
                    .selected_view()
                    .is_some_and(|v| v.host.is_none() && v.id == id && !v.stops.is_empty())
                {
                    s.push_str(" (still blocked — press s to answer)");
                }
                s
            }
            Ok(GoalEdit::Unchanged) => format!("{name} goal unchanged — nothing written"),
            Err(e) => format!("{name} goal write failed: {e}"),
        }
    }

    /// Resolve the selected row to `(id, directive path, directive on disk)` — the directive
    /// twin of [`App::selected_brief`], and the ONE place `i` (and its `^E`/`^X`) decide WHICH
    /// `directive.md` they touch, so a selection change or registry rewrite while the overlay
    /// is up can never re-target them.
    ///
    /// Returns `None` after an explanatory status (never a bare return) on the dead ends —
    /// nothing selected, or a selected row whose registry entry is gone (so there is no path to
    /// write). A missing/unreadable `directive.md` is NOT a refusal: the field opens empty (no
    /// directive yet) and a save creates it. `what` names the pressed key's job.
    pub(crate) fn selected_directive(&mut self, what: &str) -> Option<(String, PathBuf, String)> {
        // Same gate, same reason as `selected_brief`: the lookup below is by id ALONE against THIS
        // machine's registry, so a remote row either misses (the misleading "gone from the list")
        // or HITS A LOCAL NAMESAKE and edits its `directive.md`. A third helper with the same shape
        // — `selected_brief`, this, and `begin_model_pick` — is why four keys were affected.
        // A NOUN, not `what`: `what` is a sentence fragment for the "(nothing is selected)" and
        // "gone from the list" messages ("g edits a session's goal"), and `refusal` puts its
        // argument straight in front of "belongs to <host>" — which read "g edits a session's
        // goal belongs to devbox" on the real fleet.
        if self.refuse_if_remote("the directive") {
            return None;
        }
        let Some(id) = self.selected_view().map(|v| v.id.clone()) else {
            self.status = format!("{what} (nothing is selected)");
            return None;
        };
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(entry) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list — no directive to edit");
            self.refresh();
            return None;
        };
        // Per-session directive for an AgentLoop session (root directive for others) — the
        // same `entry_state_paths` subtree the decider reads fresh at each consult.
        let directive = entry_state_paths(entry).directive();
        let current = std::fs::read_to_string(&directive).unwrap_or_default();
        Some((id, directive, current))
    }

    /// `i` on a Normal-mode row: open the INLINE directive field for that session.
    ///
    /// AUTOPILOT-ONLY, the same gate `g` and `c` follow and for the same reason: `directive.md`
    /// is read by exactly one thing — the decider consult, which runs only when pmd drives the
    /// row (`daemon::pmd_drives_row`). On Standard the human at the keyboard IS the decider, so
    /// this field would edit a file nothing consults. Refuses and names the key that makes it
    /// matter, exactly as `g` does.
    ///
    /// A [`Composer`] like the goal field, SEEDED with `directive.md` as it stands — multi-line and
    /// all. An empty save still keeps the previous directive; `^X^R` is the deliberate clear.
    pub(crate) fn begin_directive_edit(&mut self) {
        let undriven = self
            .selected_view()
            .filter(|v| !agent_manager::daemon::pmd_drives_row(v.mode, v.tier))
            .map(|v| (v.host.clone(), v.id.clone()));
        if let Some((host, id)) = undriven {
            let name = self.shown_name(host.as_deref(), &id);
            self.status =
                format!("{name}: the directive limits autopilot's decider — press m to turn it on");
            return;
        }
        // A REMOTE ROW IS EDITED HERE AND WRITTEN THERE, as `g` is: seeded from `--steering`, saved
        // through `--directive`. A failed read opens the field empty, and an empty save keeps it.
        if let Some((id, host)) = self.remote_goal_target() {
            let key = (Some(host.clone()), id.clone());
            let current = self
                .fetch_remote_steering(&key)
                .map(|s| s.directive.trim().to_string())
                .unwrap_or_default();
            self.mode = UiMode::EditingDirective {
                id,
                host: Some(host),
                // Never read or written on this path; the far host resolves its own.
                directive: PathBuf::new(),
                input: Composer::seeded(current, composer::DIRECTIVE),
            };
            return;
        }
        let Some((id, directive, current)) =
            self.selected_directive("i sets a session's directive")
        else {
            return;
        };
        let input = Composer::seeded(current.trim().to_string(), composer::DIRECTIVE);
        // `current` is not kept beside the buffer: it seeded it, and a second copy of the same text
        // could only drift from the one on screen. "Did this change anything?" is `apply_directive_edit`'s
        // question, answered against the file itself.
        self.mode = UiMode::EditingDirective {
            id,
            host: None,
            directive,
            input,
        };
    }

    /// Enter in the inline directive field: apply the typed directive to `directive.md` and close.
    ///
    /// Routes through [`apply_directive_edit`] — the SAME (and only) atomic `directive.md` write
    /// path the `^E` editor half uses. An empty/whitespace-only save KEEPS the previous directive
    /// (the anti-wipe guard the goal field shares): clearing the text is NOT rescinding, because
    /// rescind is the deliberate `^X` action. So an empty save here says "kept" and points at `^X`.
    pub(crate) fn submit_directive_edit(&mut self) {
        let UiMode::EditingDirective {
            id,
            host,
            directive,
            input,
        } = &self.mode
        else {
            return;
        };
        let (id, host, directive, typed) = (
            id.clone(),
            host.clone(),
            directive.clone(),
            input.text().trim().to_string(),
        );
        if let Some(host) = host {
            // THE FIELD CLOSES ONLY IF SOMETHING WENT. A refusal is immediate — another write to
            // this session is still out — and closing first threw away text the human had typed
            // with nothing on the wire to show for it. Found by `pmtui-codex`, which submitted a
            // second directive while the first was held and watched the words disappear.
            if self.submit_remote_directive(&id, &host, &typed) {
                self.mode = UiMode::Normal;
            }
            return;
        }
        self.mode = UiMode::Normal;
        self.status = if typed.is_empty() {
            let name = self.shown_name(None, &id);
            format!("{name} directive kept (empty save changes nothing — press ^X to rescind)")
        } else {
            let outcome = apply_directive_edit(&directive, &typed);
            self.directive_edit_status(&id, outcome)
        };
        self.refresh();
    }

    /// `^X^E` in the inline directive field: hand off to the external editor, seeded with the buffer.
    /// Mirrors [`App::escalate_goal_edit`]; the overlay closes first, because `run()` restores
    /// the terminal into whatever mode is current when the editor returns.
    pub(crate) fn escalate_directive_edit(&mut self) {
        let UiMode::EditingDirective {
            id,
            host,
            directive,
            input,
        } = &self.mode
        else {
            return;
        };
        // The buffer is the seed — see [`App::escalate_goal_edit`].
        let seed = input.text();
        let (id, host, directive) = (id.clone(), host.clone(), directive.clone());
        self.mode = UiMode::Normal;
        self.pending_directive_edit = Some(DirectiveEditReq {
            id,
            host,
            directive,
            current: seed,
        });
    }

    /// `^X^R` in the inline directive field: RESCIND the standing directive — the deliberate,
    /// explicit clear (never an empty save). Removes `directive.md` via [`rescind_directive`] so
    /// the decider's next consult sees no directive, closes the field, and says which happened.
    pub(crate) fn rescind_directive_from_field(&mut self) {
        let UiMode::EditingDirective {
            id,
            host,
            directive,
            ..
        } = &self.mode
        else {
            return;
        };
        let (id, host, directive) = (id.clone(), host.clone(), directive.clone());
        self.mode = UiMode::Normal;
        if let Some(host) = host {
            let key = (Some(host.clone()), id.clone());
            // DISPATCHED, so the receipt is the far host's own words arriving through the
            // drain. Saying "rescinded" here would report a write that has not run yet.
            self.dispatch_for_id(&key, &["--rescind-directive"]);
            return;
        }
        let name = self.shown_name(None, &id);
        self.status = match rescind_directive(&directive) {
            Ok(true) => format!("{name} directive rescinded — the decider no longer sees it"),
            Ok(false) => format!("{name} had no directive — nothing to rescind"),
            Err(e) => format!("{name} directive rescind failed: {e}"),
        };
        self.refresh();
    }

    /// Save a directive that belongs to another machine through `--directive`. An empty save sends
    /// nothing and keeps it, as locally; `--directive` refuses empty text for `--goal`'s reason.
    ///
    /// Answers whether the FIELD MAY CLOSE: `false` means nothing was sent and the text is still
    /// the human's only copy.
    pub(crate) fn submit_remote_directive(&mut self, id: &str, host: &str, typed: &str) -> bool {
        let name = self.shown_name(Some(host), id);
        if typed.is_empty() {
            self.status = format!(
                "{name} directive kept on {host} (empty save changes nothing — press ^X to rescind)"
            );
            return true;
        }
        let key = (Some(host.to_string()), id.to_string());
        // DISPATCHED. A refusal and a receipt both arrive as the status this leaves behind, so
        // there is nothing to decorate here.
        self.dispatch_for_id(&key, &["--directive", typed]) != Delegation::Refused
    }

    /// The status line for an applied directive edit, shared by BOTH halves (`i` inline via
    /// [`App::submit_directive_edit`], and `^E` via `run()`'s directive-edit drain) so the two
    /// cannot report the same file write differently. SHORT and front-loaded, because the keybar
    /// reserves at most a third of the bar and truncates the TAIL.
    pub(crate) fn directive_edit_status(&self, id: &str, outcome: Result<DirectiveEdit>) -> String {
        // LOCAL BY CONSTRUCTION: `i` refuses a remote row before the field opens.
        let name = self.shown_name(None, id);
        match outcome {
            Ok(DirectiveEdit::Written { .. }) => {
                format!("{name} directive set — the decider applies it at its next consult")
            }
            Ok(DirectiveEdit::Unchanged) => format!("{name} directive unchanged — nothing written"),
            Err(e) => format!("{name} directive write failed: {e}"),
        }
    }
}
