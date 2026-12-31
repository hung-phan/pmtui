//! WHAT A JOB LEAVES BEHIND: noticing its process is gone, reading what it reported, answering its
//! parent, and cancelling one that was asked to stop.
//!
//! Split out of `spawning.rs` along with the launch pipeline. A JOB'S END IS A FACT — the process is
//! gone — never an inference about idleness, and this is the half that acts on it. Two rules shape
//! everything here and are easier to see in one file: a job is ANSWERED ONCE, and ONE HARVEST RUNS
//! AT A TIME (five children finishing together re-entered this four levels deep through
//! `remove_project` -> `refresh`, and each outer level then overwrote the correct answer with
//! `ended_without_result`).
//!
//! Every method stays an inherent method of `App` at the same visibility, so nothing that calls one
//! changed.

use agent_manager::registry::{LaunchKind, LaunchRecord, LaunchState, SpawnOutcome};
use agent_manager::spawn::{self, ErrorCode, ReceiptState, SpawnError, SpawnReceipt};
use agent_manager::worktree;

use super::spawning::{
    Attested, CANCEL_GRACE_MS, CancelStep, Endpoint, answer_retires_the_row, attest, job_result_of,
    job_state_word, job_worktree, receipt_proves_this_child, receipt_session,
};
use crate::*;

/// THE ROW'S RECORDED SERVER, with an EMPTY string treated as absent.
///
/// The receipt reader already does this, and two readers of one field disagreeing about what empty
/// means is how a hand-edited or third-party `state.json` gets a different verdict from each. It
/// fails closed either way — `parse_server_identity` can never return an empty identity, so an empty
/// expectation could only ever mismatch — but "fails closed by luck" is not a rule. Found by an
/// independent review. → `docs/decisions.md`, "a socket path is an address, not a server process".
fn recorded_server(row: &ProjectEntry) -> Option<String> {
    row.launch
        .as_ref()
        .and_then(|launch| launch.server.clone())
        .filter(|id| !id.is_empty())
}

/// THE SERVER A SCHEDULED JOB'S TERMINAL IS ON, as the ROW ITSELF attests it — `None` for every
/// other row, which the agent server answers for.
///
/// Free, and the ONE definition of the row class, because three surfaces ask it now: `d`, Enter and
/// the refresh that decides whether the row is live. A second copy of the guard is how one of them
/// comes to ask the wrong server.
///
/// THE ROW'S OWN RECORD, never a re-derivation: `launch.socket` is committed with the attempt, and a
/// scheduled row staged before this existed still names the agent server, where the socket equals
/// this dashboard's and nothing changes for it.
pub(crate) fn scheduled_job_socket(row: &ProjectEntry) -> Option<&str> {
    let launch = row.launch.as_ref()?;
    // A SCHEDULED TASK IS THE JOB WITH NO PARENT (`stage` records `spawned_by` only for an
    // agent's child), which is also why nothing else shares its server.
    if row.spawned_by.is_some() || launch.kind != LaunchKind::Job {
        return None;
    }
    launch.socket.as_deref()
}

impl App {
    /// RETIRE EVERY FINISHED JOB, from the registry `refresh` just loaded and after the request
    /// scan: a row outlives its receipt going final (`Ready` while the work runs).
    ///
    /// Completion is a FACT, never an inference: the tmux session is gone. What it achieved is read
    /// from `job.log`, codex's `-o` file and the exit code in `job.done`.
    ///
    /// `done` retires the row; every other outcome KEEPS it, inert, so nothing sweeps away an
    /// outcome nobody has seen.
    pub(crate) fn retire_finished_jobs(&mut self, reg: &Registry) {
        // ONE SWEEP AT A TIME. `remove_project` ends in `refresh`, which calls this again: five
        // children finishing together re-entered this four levels deep, and each outer level then
        // carried on down its own stale candidate list, re-harvesting rows whose state directory the
        // inner level had already purged. The second harvest of a `done` child finds no `job.done`
        // and no payload, so it overwrote the parent's correct answer with `ended_without_result` —
        // three of five children, every time, reproduced by
        // `five_children_dispatched_at_once_each_get_their_own_answer`.
        if self.spawn.harvesting {
            return;
        }
        self.spawn.harvesting = true;
        let candidates: Vec<(ProjectEntry, String)> = reg
            .projects
            .iter()
            .filter(|row| {
                row.launch
                    .as_ref()
                    .is_some_and(|launch| launch.kind == LaunchKind::Job)
            })
            // READINESS OWNS THE ROW UNTIL IT FINISHES. A row is swept only once its launch recorded
            // an outcome: before that the request scan is still deciding whether the child came up at
            // all, and two passes answering the same request would race (caught by
            // `a_child_whose_second_observation_never_comes_is_unknown…`, which this sweep was
            // finishing as `ended_without_result` before readiness could call it unknown).
            //
            // `outcome_unknown` IS SWEPT TOO, because for a JOB it is not a verdict about the work:
            // readiness wants two live observations, and a job that did its task — or died on a bad
            // argument — in under that window never shows them. Found by running a real `claude -p`
            // job, which exited in milliseconds and left a row nobody would ever finish, with its
            // reason sitting unread in `job.log`. A `needs_attention` launch is still left alone: that
            // one asked for a person.
            .filter(|row| {
                row.launch.as_ref().is_some_and(|launch| {
                    launch.state == LaunchState::Started
                        && matches!(
                            launch.outcome,
                            Some(SpawnOutcome::Ready | SpawnOutcome::OutcomeUnknown)
                        )
                })
            })
            // NOT FILTERED ON `enabled`. A hold on an unreadable receipt DISABLES the row (so it
            // stops reading as running), and a row this sweep skipped could never be released once
            // its receipt became readable. Pinned by
            // `restoring_a_readable_receipt_lets_the_same_dashboard_finish_the_held_job`.
            .map(|row| (row.clone(), session_name(&row.id, &row.root)))
            .collect();
        for (row, session) in candidates {
            // A CANCEL OUTRANKS EVERYTHING ELSE here, including the result the job may be about to
            // write: someone asked for this to stop, so the answer is `cancelled` rather than whatever
            // a half-finished run left behind.
            if self.cancel_asked(&row) {
                self.stop_cancelled_job(reg, &row, &session);
                continue;
            }
            // WHERE THIS CHILD IS, resolved BEFORE anything is asked or written. Asking our own
            // server first and the recorded one only afterwards reads "alive on ANY server" as the
            // criterion, and a tmux session is named from the row's id and root alone — so an
            // unrelated session of the same name on THIS server masked a finished child on its own,
            // for as long as the namesake lived. Measured by `pmtui-codex` over two real servers.
            // → `docs/superpowers/specs/2026-12-21-broker-host-port.md`.
            let endpoint = self.launch_endpoint(reg, &row);
            let Some(socket) = endpoint.socket() else {
                // NOT REACHABLE, NOT DEAD. A row whose endpoint no record names is one this build
                // cannot place; retiring it would answer its parent from a server we guessed.
                let name = self.shown_name(None, &row.id);
                self.note_once(
                    format!("endpoint-unknown:{}", row.id),
                    format!(
                        "spawn: no record says which tmux server {name} was launched on, so \
                         neither this dashboard nor `d` can tell whether it is still running"
                    ),
                );
                continue;
            };
            let foreign = self.foreign_driver(socket);
            let probe = foreign.as_deref().unwrap_or(self.agent_tmux.as_ref());
            // STILL RUNNING, or a human is watching it: either way, not now. A live terminal is the
            // job working; an attached human is someone reading it, and killing a pane out from under
            // them is the one thing retirement must never do.
            //
            // WHAT A SERVER SAYS, AND WHAT THE JOB ITSELF LEFT BEHIND, are two different kinds of
            // evidence, and for a JOB the second is the stronger one. A tmux server exits with its
            // last pane, so an ORDINARY completed job leaves no server to answer — making silence
            // alone a reason to defer would strand the common case for ever, which `pmtui-codex`
            // measured against a real handover: six seconds after a clean exit the parent receipt
            // still said `ready` while the job's own done-signal held 0 next to its log.
            //
            // So: a server's `Gone` retires the row, and so does silence WITH launch-bound proof of
            // completion. Silence with no such proof defers, because then neither the endpoint nor
            // the outcome is known. Retirement kills no terminal, so neither path can destroy a pane.
            // → `docs/decisions.md`, "a server that did not answer has not said no".
            let recorded = recorded_server(&row);
            let verdict = probe
                .observe_server(&session)
                .map(|answer| attest(recorded.as_deref(), &answer))
                .unwrap_or(Attested::NobodyAnswered);
            drop(foreign);
            if verdict == Attested::StillRunning {
                continue;
            }
            // ONE CLASSIFICATION FOR THE WHOLE DECISION. This used to ask twice: `liveness` decided
            // whether the wrapper's exit was required, and the identity decided only whether to
            // prune. So a REPLACEMENT server's absence skipped the completion requirement and wrote
            // a FINAL answer — `pmtui-codex` held a child before it emitted anything, moved its
            // socket, and watched `ended_without_result` published while the original pane and its
            // viewer were still alive. A stable mismatch needs no race between two calls; it only
            // needs two questions. → `docs/decisions.md`, "a socket path is an address, not a server
            // process".
            if !verdict.may_finalize_alone() && !self.job_wrapper_finished(&row) {
                let name = self.shown_name(None, &row.id);
                self.note_once(
                    format!("endpoint-silent:{}", row.id),
                    format!(
                        "spawn: nothing has confirmed that {name}'s terminal is gone, and its \
                         wrapper recorded no exit, so whether it finished cannot be established \
                         from here"
                    ),
                );
                continue;
            }
            // AND NOTHING ASKED ABOUT ATTACHMENT. On the only two paths that reach here the
            // question has no answer worth having: a `Gone` session cannot HAVE a client, and
            // nothing that failed to answer `liveness` will answer `list-clients` either. A
            // `has_clients(…).unwrap_or(false)` sat here and read a failed list as "nobody is
            // attached" — `pmtui-codex` retired a job out from under a REAL attached client by
            // making the recorded socket pathname unreachable while the client stayed. Flipping it
            // to `unwrap_or(true)`, which is what every other caller does, strands the ordinary
            // completion instead: a server that exited with its last pane cannot answer either.
            // What separates the two is not a second probe. It is WHAT MAY BE DONE with the answer.
            // → `docs/decisions.md`, "publishing an outcome and pruning its files are two
            // authorities".
            //
            // AND "WHICH SERVER SAID SO" IS PART OF THE ANSWER. A socket path is an address, so a
            // NEW server at a relocated socket's former path reports this child absent perfectly
            // truthfully while the original still holds its pane — measured by `pmtui-codex`, which
            // deleted a live job's checkout that way with a viewer attached. The row records the
            // server its launch ran on; only that server's absence is this launch's absence.
            // → `docs/decisions.md`, "a socket path is an address, not a server process".
            if !verdict.may_prune() {
                self.note_server_doubt(&row, &verdict, "its row and checkout were kept");
            }
            self.finish_job_row(&row, &endpoint, verdict.may_prune());
        }
        self.spawn.harvesting = false;
    }

    /// ANSWER A `ready` JOB RECEIPT WHOSE ROW IS GONE, once, as `ended_without_result`.
    ///
    /// The harvest above iterates ROWS, so a row removed before it ran (a human's `d`, a dashboard
    /// that died first) leaves a receipt saying "still running" for ever, in the ask-again family.
    /// The receipt is kept: it is the durable answer. It is answered only when nothing can still
    /// be running it — no row, no in-flight broker job, unchanged for [`ORPHAN_GRACE_SECS`], and its
    /// recorded tmux session is not alive here and has no client. `is_alive` failing counts as
    /// alive. → `docs/decisions.md`, "a ready receipt whose row is gone is answered".
    pub(crate) fn answer_orphan_receipts(&mut self, reg: &Registry) {
        let now_ms = (self.spawn.now_ms)();
        if self
            .spawn
            .orphans_swept_ms
            .is_some_and(|at| now_ms.saturating_sub(at) < super::spawning::ORPHAN_SWEEP_EVERY_MS)
        {
            return;
        }
        self.spawn.orphans_swept_ms = Some(now_ms);
        let now = SystemClock.now();
        for (owner, dir) in self.request_dirs(reg) {
            for id in spawn::list_receipt_ids(&dir) {
                let Ok(Some(receipt)) = spawn::read_receipt(&dir, &id) else {
                    continue;
                };
                if receipt.kind != LaunchKind::Job || receipt.state != ReceiptState::Ready {
                    continue;
                }
                let Some(session) = receipt.session.as_ref() else {
                    continue;
                };
                // THE RECEIPT NAMES ITS OWN SERVER, so ask that one — and `ended_without_result`
                // is FINAL, so a receipt that names NO server is one this sweep must leave alone.
                // Reading an empty socket as "this one" made the oldest receipts, the only ones
                // that carry no socket, the easiest to finalize from a server that never ran them.
                // A rowless receipt has no `LaunchRecord` to fall back to: the receipt is the only
                // record there is, and when it says nothing, nobody knows.
                // → `docs/decisions.md`, "an endpoint nothing names is not an endpoint known to be
                // empty".
                let endpoint = Endpoint::from_recorded(&session.socket);
                let Some(socket) = endpoint.socket() else {
                    self.note_once(
                        format!("orphan-endpoint-unknown:{id}"),
                        format!(
                            "spawn: {}'s row is gone and its receipt names no tmux server, so what \
                             it did cannot be established from here",
                            session.id
                        ),
                    );
                    continue;
                };
                let foreign = self.foreign_driver(socket);
                let probe = foreign.as_deref().unwrap_or(self.agent_tmux.as_ref());
                // ONLY A SERVER'S OWN "NO" FINALIZES THIS. `ended_without_result` is final, so
                // `Unasked` — nothing answered on that socket — must not reach it: the server may
                // have exited with the child, or this process may not be able to reach the socket
                // at all, and the two are indistinguishable from here.
                // → `docs/decisions.md`, "a server that did not answer has not said no".
                // THE CHEAP GUARDS FIRST, and they are also the ones that make the note below
                // TRUE: probing ahead of them spent a tmux call per receipt per sweep and could
                // log "whose row is gone" about a row that is plainly still listed. Caught by
                // `pmtui-codex` reading the reordered code.
                if reg.projects.iter().any(|row| row.id == session.id)
                    || self.has_job(&owner, &id)
                    || claimed_by_another_live_process(receipt.claimed_by.as_deref())
                    || now.saturating_sub(receipt.updated_at) < super::spawning::ORPHAN_GRACE_SECS
                {
                    continue;
                }
                // AND THE RECEIPT'S OWN SERVER, not merely its address. A rowless receipt is the
                // only record there is, so a stranger at that address would otherwise write the
                // FINAL `ended_without_result` for a child still running on the original — the same
                // substitution the harvest above now refuses, in the one reader that has no row to
                // fall back on. `pmtui-codex` named this reader specifically.
                // → `docs/decisions.md`, "a socket path is an address, not a server process".
                let expected = (!session.server.is_empty()).then_some(session.server.as_str());
                let verdict = probe
                    .observe_server(&session.tmux_session)
                    .map(|answer| attest(expected, &answer))
                    .unwrap_or(Attested::NobodyAnswered);
                if !verdict.may_finalize_alone()
                    || probe.has_clients(&session.tmux_session).unwrap_or(true)
                {
                    if verdict == Attested::NobodyAnswered {
                        self.note_once(
                            format!("orphan-unanswered:{id}"),
                            format!(
                                "spawn: no tmux server answered about {}, whose row is gone, so \
                                 what it did cannot be established from here",
                                session.id
                            ),
                        );
                    } else if verdict == Attested::StillRunning {
                        // ALIVE ON ITS OWN SERVER, which is not a doubt at all. The first version of
                        // this said "the server answering at its address is not the one it ran on"
                        // for every verdict that could not finalize — including this one, where
                        // nothing was substituted and the child is demonstrably running, and
                        // including `Unverifiable`, which is the COMMON case because every receipt
                        // written before this field carries no identity. A permanent false line, by
                        // `note_once`'s key, to a person looking at a row the machine refused to
                        // clean up. Found by an independent review.
                        self.note_once(
                            format!("orphan-running:{id}"),
                            format!(
                                "spawn: {}'s row is gone but its terminal is still running on the \
                                 server it was launched on, so nothing is answered for it yet",
                                session.id
                            ),
                        );
                    } else if !verdict.may_finalize_alone() {
                        // AND THE REST GET THE SAME SPLIT THE HARVEST GIVES THEM, which is what
                        // `docs/decisions.md` promises and what this reader was not doing.
                        let detail = match &verdict {
                            Attested::AnotherServer { answered } => format!(
                                "the server answering at its address is {answered}, not the one it \
                                 ran on"
                            ),
                            Attested::Unverifiable { reason } => {
                                format!("its terminal could not be verified \u{2014} {reason}")
                            }
                            _ => "its terminal could not be verified".to_string(),
                        };
                        self.note_once(
                            format!("orphan-unattested:{id}"),
                            format!(
                                "spawn: {}'s row is gone and {detail}, so what it did cannot be \
                                 established from here",
                                session.id
                            ),
                        );
                    }
                    continue;
                }
                // `ended_without_result`, the harvest's own answer for a terminal gone with no
                // result: FINAL, so the dispatch form's re-ask ends. `outcome_unknown` is not an
                // answer there (`spawn_cli::answered`), and nothing would ever replace it here.
                let answered = SpawnReceipt {
                    state: ReceiptState::EndedWithoutResult,
                    error: Some(SpawnError {
                        code: ErrorCode::JobFailed,
                        message: format!(
                            "{}'s row is gone and its terminal is not running, so what it did \
                             cannot be known; its branch, if it had one, is kept",
                            session.id
                        ),
                    }),
                    updated_at: now,
                    ..receipt
                };
                if let Err(error) = spawn::write_receipt(&dir, &answered) {
                    self.log_line(&format!(
                        "spawn: could not answer {id}, whose row is gone ({error:#})"
                    ));
                }
            }
        }
    }

    /// Whether this job's parent (or anyone else with its requests directory) asked it to stop.
    fn cancel_asked(&self, row: &ProjectEntry) -> bool {
        let Some(launch) = row.launch.as_ref() else {
            return false;
        };
        self.parent_requests_dir(row)
            .is_some_and(|dir| spawn::cancel_requested(&dir, &launch.request_id))
    }

    /// Stop a job a cancel was asked for: SIGTERM, a KILL once its grace window is up, then the
    /// `cancelled` receipt and retirement.
    ///
    /// POLITE FIRST, NEVER BLOCKING, AND NOT ON THE NEXT FRAME. The dashboard must not sleep waiting for
    /// a process to die, so the steps are spread over frames — but frames are milliseconds apart, and a
    /// kill that lands that fast gives the run no chance to flush what it had. There is no handshake for
    /// "stop and emit your final payload" in either engine, so the only thing that can be granted is
    /// TIME: [`CANCEL_GRACE_MS`] after the signal, and only then the kill. A job that was already gone
    /// skips both, and a job that exits inside the window is harvested with whatever it reported.
    fn stop_cancelled_job(&mut self, reg: &Registry, row: &ProjectEntry, session: &str) {
        // THE SIGNAL AND THE KILL GO TO THE SERVER THE CHILD IS ON. Our own answers `Ok(false)`
        // for a terminal another dashboard launched, so judging the child here skipped both and
        // wrote `cancelled` anyway — and a job is answered ONCE, so the result that job went on to
        // write was discarded. A cancel is also the one thing that must not be left pending: an
        // earlier shape of this returned early for a foreign child, and `pmtui-codex` measured the
        // cancel sitting undelivered past its whole grace window.
        // → `docs/superpowers/specs/2026-12-21-broker-host-port.md`.
        let endpoint = self.launch_endpoint(reg, row);
        let Some(socket) = endpoint.socket() else {
            let name = self.shown_name(None, &row.id);
            self.note_once(
                format!("cancel-endpoint-unknown:{}", row.id),
                format!(
                    "spawn: no record says which tmux server {name} runs on, so this dashboard \
                     cannot stop it; its cancel stays pending"
                ),
            );
            return;
        };
        let now = (self.spawn.now_ms)();
        let wrapper_finished = self.job_wrapper_finished(row);
        let recorded = recorded_server(row);
        // KEYED BY THE LAUNCH, not by the session name: the name comes from the row's id and root
        // alone, so every server has one, and two children of the same name would have shared a
        // grace window. The request id names this launch and nothing else.
        let clock_key = match row.launch.as_ref() {
            Some(launch) => format!("{}\u{1f}{session}", launch.request_id),
            None => session.to_string(),
        };
        let asked = self.spawn.asked_to_stop.get(&clock_key).copied();
        // THE PROBE AND THE ACTION IN ONE BORROW, decided before anything is written: the steps
        // below need `&mut self`, which cannot coexist with a driver borrowed from it.
        // WHICH SERVER ANSWERS DECIDES WHETHER THIS CANCEL MAY ACT AT ALL. A raw `Running` from a
        // REPLACEMENT server authorized a TERM and then a KILL against a NAMESAKE — the tmux name
        // comes from the row's id and root alone, so every server can hold one — and a raw `Gone`
        // from a stranger became `AlreadyGone` with the prune licensed, on a mismatch already known.
        // Measured by `pmtui-codex` against a replacement that had been stable for seconds, so no
        // race between calls is needed. On a wrong or unknown answer this publishes a documented
        // wrapper outcome and nothing else, and with no completion it leaves the request PENDING.
        // → `docs/decisions.md`, "a socket path is an address, not a server process".
        let verdict = {
            let foreign = self.foreign_driver(socket);
            let probe = foreign.as_deref().unwrap_or(self.agent_tmux.as_ref());
            probe
                .observe_server(session)
                .map(|answer| attest(recorded.as_deref(), &answer))
                .unwrap_or(Attested::NobodyAnswered)
        };
        if !matches!(verdict, Attested::ThisLaunchIsGone | Attested::StillRunning) {
            // THE CANCEL'S CONSEQUENCE IS NOT THE HARVEST'S. Nothing was signalled and nothing was
            // killed, and with no wrapper exit the parent's request stays `ready` — a person told
            // only that files were kept would not know the cancel had not been delivered. Found by
            // an independent review, which traced a recovery-promoted row with no identity: every
            // verdict there is `Unverifiable`, so a parent's `--cancel` logged one line about a
            // checkout and then deferred for ever.
            let kept = if wrapper_finished {
                "nothing was signalled or killed, and its files were kept"
            } else {
                "nothing was signalled or killed, and its cancel is still pending"
            };
            self.note_server_doubt(row, &verdict, kept);
        }
        // THE ONE OBSERVATION DECIDES, AND NOTHING ASKS AGAIN. A second, identity-BLIND `liveness`
        // call sat here and could overturn the verdict in either direction: a matching
        // `StillRunning`, then the socket changing, then a stranger's `Gone` read as `AlreadyGone`
        // and the prune licensed — or a matching `Gone` followed by a stranger's `Running` sending a
        // TERM to that stranger. `pmtui-codex` separated this from the probe-then-kill race, which
        // dropping the redundant probe did not close: that one is closed by the BOUND mutations
        // below, which carry this verdict's identity into the kill and the signal themselves.
        //
        // `Err` AND SILENCE MEAN THE SAME THING, as the harvest's `unwrap_or(Unasked)` does: a tmux
        // that cannot be run told us nothing, exactly like a server that was not there. A wrapper
        // exit is what lets either finish a cancel that lost its race, rather than stalling for ever.
        // → `docs/decisions.md`, "a socket path is an address, not a server process".
        let acted = match &verdict {
            Attested::ThisLaunchIsGone => CancelStep::AlreadyGone,
            Attested::StillRunning => {
                let foreign = self.foreign_driver(socket);
                let probe = foreign.as_deref().unwrap_or(self.agent_tmux.as_ref());
                match asked {
                    Some(at) if now.saturating_sub(at) < CANCEL_GRACE_MS => CancelStep::Waiting,
                    // A KILL IS ONLY `Killed` WHEN SOMETHING WAS PROVED. `Unconfirmed` means nothing
                    // answered at that address, so publishing `cancelled` and retiring the row would
                    // be the reproduced defect on the cancel path instead of the removal path.
                    // Treated as a failure, which keeps the marker and retries on a later frame.
                    // → `docs/decisions.md`, "a kill nobody answered is not a kill".
                    // BOUND TO THE SERVER THIS VERDICT CAME FROM. `StillRunning` is only reachable
                    // with a recorded identity — `attest(None, _)` is `Unverifiable` — so the kill
                    // and the signal both bind, and a server replaced since the observation answers
                    // the mismatch marker instead of being killed. The `None` arms keep the unbound
                    // calls so a driver with nothing to compare still behaves as it did.
                    // → `docs/decisions.md`, "a kill reaches the server the probe cleared".
                    Some(_) => match probe.terminate_bound(session, recorded.as_deref()) {
                        // MATCHED ON THE VARIANT, not on the predicate, so a NEW `Killed` variant
                        // is a compile error here rather than silently defaulting to publishing
                        // `cancelled` and pruning. An independent attack on this classification
                        // found the catch-all arm defaulting the unsafe way while `remove`'s
                        // `!kill_is_settled` shape defaulted safe — two sites disagreeing on where
                        // an unknown answer falls is how one of them eventually gets it wrong.
                        Ok(
                            agent_manager::tmux::Killed::Confirmed
                            | agent_manager::tmux::Killed::AlreadyGone,
                        ) => CancelStep::Killed,
                        Ok(agent_manager::tmux::Killed::Unconfirmed { detail }) => {
                            CancelStep::Failed("kill", detail)
                        }
                        Err(error) => CancelStep::Failed("kill", format!("{error:#}")),
                    },
                    None => match probe.request_stop_bound(session, recorded.as_deref()) {
                        Ok(()) => CancelStep::Signalled,
                        Err(error) => CancelStep::Failed("signal", format!("{error:#}")),
                    },
                }
            }
            // A STRANGER, A NAMELESS SERVER, A LEGACY ROW OR SILENCE. The job's own record is
            // independent of whoever holds that address, so a wrapper exit still answers the parent
            // — through the SAME tail as every other arm below, which is the point: an earlier
            // version of this branch cleared the cancel marker BEFORE writing the receipt, and
            // `pmtui-codex` measured the intent lost when that write failed. Reintroducing, in a new
            // branch, the exact regression already fixed in the old one is what duplicating the tail
            // cost.
            //
            // THE ORDERING RULE IS ABOUT PUBLISHING `cancelled`, precisely: the answer goes down
            // before the marker is cleared THERE, because the marker is the only record that a
            // cancel was wanted. The result-wins arm clears first on purpose — the job's own result
            // is durable evidence that outlives the failure, and the ordinary harvest republishes it
            // — and `pmtui-codex` corrected a broader claim of mine after testing that arm.
            // → `docs/decisions.md`, "retirement proves an exit, removal ends one".
            _ if wrapper_finished => CancelStep::FinishedUnseen,
            _ => CancelStep::Waiting,
        };
        match acted {
            CancelStep::Waiting => return,
            CancelStep::Failed(what, why) => {
                self.log_line(&format!("spawn: could not {what} {} ({why})", row.id));
                // A SIGNAL THAT DID NOT GO still records the attempt, so the next frame reaches the
                // kill rather than signalling forever; a kill that did not go is retried.
                if what == "signal" {
                    self.spawn.asked_to_stop.insert(clock_key, now);
                }
                return;
            }
            CancelStep::Signalled => {
                self.spawn.asked_to_stop.insert(clock_key.clone(), now);
                let name = self.shown_name(None, &row.id);
                self.status = format!("cancelling {name} \u{2014} asked it to stop");
                self.record_status();
                return;
            }
            CancelStep::Killed | CancelStep::AlreadyGone | CancelStep::FinishedUnseen => {}
        }
        // THE KILL, OR A SERVER'S WORD, IS WHAT LICENSES THE PRUNE. `FinishedUnseen` knows the
        // outcome and nothing about the endpoint, so it answers the parent and keeps the files.
        let attested = !matches!(acted, CancelStep::FinishedUnseen);
        self.spawn.asked_to_stop.remove(&clock_key);
        // THE CANCEL LOST THE RACE. The job had already reported before anyone asked it to stop, so its
        // own outcome stands: reporting `cancelled` here would throw away work that was delivered.
        if job_result_of(row).is_some() {
            self.clear_cancel_marker(row);
            // THE ENDPOINT THIS FUNCTION ALREADY RESOLVED, not a third reading of it. A kill does
            // not move where the child RAN, so re-reading could only disagree with the value the
            // cancel was decided on. → `pmtui-codex`, on the cancel path's triple lookup.
            self.finish_job_row(row, &endpoint, attested);
            return;
        }
        // THE ANSWER BEFORE THE MARKER. Clearing the marker first and then failing to write the
        // receipt left the cancel neither recorded nor pending, so nothing would ever ask again —
        // and the kill had already happened. → `docs/decisions.md`, "retirement proves an exit".
        if !self.write_cancel_receipt(row, &format!("{} was cancelled by its parent", row.id)) {
            return;
        }
        self.clear_cancel_marker(row);
        // UNCOMMITTED WORK OUTRANKS RETIREMENT HERE TOO. A killed run is the likeliest of all to have left
        // work it never committed, and that work exists nowhere but its worktree — which retiring the row
        // is what removes. The `done` path has always kept the row for this; the cancel path dropped it,
        // leaving the only copy with nothing on screen pointing at it.
        // Read before `remove_project`, which takes the row and its label with it.
        let name = self.shown_name(None, &row.id);
        if self.job_left_uncommitted_work(row) {
            self.disable_row(&row.id);
            self.status = format!("{name} \u{b7} cancelled, with uncommitted work in its worktree");
            self.record_status();
            return;
        }
        // RETIRED, NOT REMOVED: the kill above already happened at the attested endpoint, and
        // the answer is already written. Asking `remove` to do it again would aim a second kill at
        // a NAME — on whichever server this dashboard happens to be — and then refuse, leaving a
        // finished row enabled for ever. → `docs/decisions.md`, "retirement proves an exit".
        // AND THE STATUS REPORTS WHAT HAPPENED. Saying "retired" after a cleanup that failed is
        // how a row came to sit enabled under a line claiming it was gone.
        let Some(launch) = row.launch.as_ref() else {
            return;
        };
        if !attested {
            self.disable_row(&row.id);
            self.status = format!(
                "{name} \u{b7} cancelled \u{2014} its files are kept until its terminal is confirmed gone"
            );
            self.record_status();
            return;
        }
        self.status = if self.retire_row(row, launch) {
            format!("retired {name} \u{b7} cancelled")
        } else {
            format!("{name} \u{b7} cancelled \u{2014} its row could not be cleared yet")
        };
        self.record_status();
    }

    /// SAY WHICH DOUBT IT WAS. The three negative verdicts share one cleanup decision and nothing
    /// else, so a person reading a kept row learns whether nobody answered, whether the answer came
    /// from a different server, or whether no identity could be compared at all.
    /// → `docs/decisions.md`, "a socket path is an address, not a server process".
    fn note_server_doubt(&mut self, row: &ProjectEntry, verdict: &Attested, kept: &str) {
        let name = self.shown_name(None, &row.id);
        let (key, detail) = match verdict {
            Attested::ThisLaunchIsGone | Attested::StillRunning => return,
            // `NoServerThere` joins the silences here: the harvest keeps the row either way, and a
            // dead server is not a DOUBT about which terminal is whose.
            Attested::NobodyAnswered | Attested::NoServerThere => return,
            // `pmtui-codex`'s own wording, because it wrote it after watching an operator — itself
            // — act on the previous version and delete a live job's checkout.
            Attested::AnotherServer { answered } => (
                format!("server-substituted:{answered}"),
                format!(
                    "this socket now belongs to a different tmux server ({answered}), not the one \
                     {name}'s launch ran on, so the original terminal may still be open"
                ),
            ),
            Attested::Unverifiable { reason } => (
                "server-unverifiable".to_string(),
                format!(
                    "{name}'s terminal could not be verified \u{2014} {reason}, so its terminal \
                     may still be open"
                ),
            ),
        };
        // THE KEY CARRIES THE CALLER AND THE ANSWER. One key per row silenced whichever message
        // came second — a row the harvest had already doubted produced NO line when a cancel later
        // hit the same doubt — and omitting the answering identity meant a SECOND, different
        // stranger was never reported. Found by an independent review.
        self.note_once(
            format!("{key}:{}:{kept}", row.id),
            format!("spawn: {detail} \u{2014} {kept}"),
        );
    }

    /// THE WRAPPER'S OWN EXIT SIGNAL, and nothing else: proof that the foreground job finished,
    /// written by `wrapper_script` after it waits for the command and tee pipeline, published with a
    /// final `mv`. It does not depend on a tmux server still being there to ask, which is what lets
    /// an ordinary completion survive the server exiting with its last pane.
    ///
    /// A STREAMED RESULT IS NOT THIS. An earlier version accepted `job_result_of` as equivalent, and
    /// `pmtui-codex` measured what that costs: an inert Claude that emitted a valid result and
    /// deliberately KEPT RUNNING, with its endpoint made unreachable, was answered `Done`, had its
    /// row removed and its CHECKOUT DELETED while its pane was still alive. "Retirement kills no
    /// terminal" does not make deleting a live process's working directory safe.
    ///
    /// PUBLISHED, not PARSED. The wrapper's last line is `mv`, and it runs that line even when the
    /// exit code itself was lost: `echo $? >{done}.code` failing (a full or read-only state dir)
    /// leaves `code` empty and publishes an EMPTY signal deliberately. So an empty file means the
    /// wrapper reached its end and could not say with what — which is an exit. Reading it as "not
    /// finished" deferred that row on every frame for ever, with its parent's receipt stuck at
    /// `ready` and the orphan sweep unable to reach it because the row is still listed. Found by a
    /// review subagent, from `wrapper_script`'s own comment.
    ///
    /// Hence the four-state reader `observe` already uses: `Absent` alone is "not finished".
    /// `finish_job_row` handles a missing exit code on its own.
    ///
    /// SOUND ONLY WHERE IT IS CALLED. `observe` needs a liveness check beside the same file because
    /// it runs while a session may still be live, and there `Pending` means "not yet". The harvest
    /// reaches this guard only on the `Gone` and `Unasked` branches — `Running` has already
    /// returned — so the session being live is not among the cases left. Lifted anywhere else, this
    /// rule is false. Raised by a review subagent, scoping its own finding.
    ///
    /// PER-LAUNCH because `spawn_step` removes the signal before it starts the wrapper — the same
    /// file, and the same guarantee, the `Gone` path already reads the exit code from.
    /// → `docs/decisions.md`, "only the wrapper's exit is a completion, and both paths read the
    /// same one".
    fn job_wrapper_finished(&self, row: &ProjectEntry) -> bool {
        matches!(
            agent_manager::tmux::read_done_signal(&entry_state_paths(row).job_done_signal()),
            Ok(agent_manager::tmux::DoneSignal::Code(_)
                | agent_manager::tmux::DoneSignal::Pending
                | agent_manager::tmux::DoneSignal::Corrupt)
        )
    }

    /// Drop a finished job's row and its own state, WITHOUT killing any terminal.
    ///
    /// Reached only after the sweep proved at the authoritative endpoint that the child exited, and
    /// after its answer was written. The dashboard's own half of a removal — the drafts and the
    /// per-row retry — is cleared here the way `remove_project` clears it, because the row this
    /// names is gone either way.
    fn retire_row(&mut self, row: &ProjectEntry, launch: &LaunchRecord) -> bool {
        let done = crate::session_ops::retire(&self.registry_path, &row.id, &launch.request_id);
        self.spawn.dirty = true;
        match done {
            Ok(done) if done.row_kept => {
                for warning in &done.warnings {
                    self.note_once(
                        format!("retire-kept:{}:{warning}", row.id),
                        format!("spawn: {warning}"),
                    );
                }
                false
            }
            Ok(done) => {
                for warning in &done.warnings {
                    self.log_line(&format!("spawn: {warning}"));
                }
                // THE UI STATE GOES WITH THE ROW, and only with it: clearing a draft for a row that
                // is still listed would delete prose a person typed for a session that still exists.
                self.message_drafts.remove(&(None, row.id.clone()));
                self.initial_message_retries.remove(&row.id);
                true
            }
            Err(why) => {
                self.note_once(
                    format!("retire-failed:{}", row.id),
                    format!("spawn: {}", why.message()),
                );
                false
            }
        }
    }

    /// Drop a job's cancel marker once it has been acted on, so the request directory does not keep a
    /// stale instruction for an id that is finished.
    fn clear_cancel_marker(&mut self, row: &ProjectEntry) {
        if let Some(launch) = row.launch.as_ref()
            && let Some(dir) = self.parent_requests_dir(row)
            && let Err(error) = spawn::remove_cancel(&dir, &launch.request_id)
        {
            self.log_line(&format!(
                "spawn: could not clear {}'s cancel marker ({error:#})",
                row.id
            ));
        }
    }

    /// Whether this job's worktree holds changes it never committed — the one thing about a job that
    /// exists nowhere but that directory, and so the one thing no cleanup may remove.
    fn job_left_uncommitted_work(&self, row: &ProjectEntry) -> bool {
        job_worktree(row).is_some_and(|wt| worktree::collect(&wt).dirty)
    }

    /// The DURABLE answer this job already has, when it has one, which a later pass must not
    /// replace. A receipt that is merely `ready` (launched and running) is not an answer. A parent
    /// that left the session list has no answer to read, which is not the same as an answer that
    /// says nothing.
    ///
    /// `Err(reason)` IS NOT "NO ANSWER". A receipt this build cannot interpret is still the parent's
    /// answer, and reading it as absence let `finish_job_row` write a fresh receipt OVER it and then
    /// retire the row — deleting the only copy of the work. This is the guard that authorizes that
    /// cleanup, so it is the one place the distinction has to be made.
    /// → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
    fn job_terminal_answer(
        &self,
        dir: Option<&Path>,
        row: &ProjectEntry,
        launch: &LaunchRecord,
    ) -> Result<Option<ReceiptState>, String> {
        let Some(dir) = dir else {
            return Ok(None);
        };
        let disposition = spawn::read_receipt_disposition(dir, &launch.request_id);
        if let Some(reason) = disposition.hold_reason() {
            return Err(reason.to_string());
        }
        let Some(receipt) = disposition.understood() else {
            return Ok(None);
        };
        // ABOUT THIS CHILD, by the same identity rule the endpoint resolver uses. This answer
        // authorizes destructive cleanup, and a request id is reused, so a receipt that merely
        // sits at the path is not proof that THIS row's work is the work that finished.
        if !receipt_proves_this_child(receipt, row, launch) {
            return Ok(None);
        }
        Ok(receipt.state.is_job_terminal().then_some(receipt.state))
    }

    /// Finish the cleanup of a row whose answer is already written. Reports nothing on success: the
    /// pass that wrote the answer already said what happened.
    fn resume_retirement(&mut self, row: &ProjectEntry, launch: &LaunchRecord) {
        let name = self.shown_name(None, &row.id);
        if self.retire_row(row, launch) {
            self.note_once(
                format!("retire-resumed:{}", row.id),
                format!("spawn: finished clearing {name}, which was answered earlier"),
            );
        }
    }

    /// Record one finished job's outcome in its parent's receipt, then retire or keep its row.
    ///
    /// A JOB IS ANSWERED ONCE. The answer lives in the job's own state directory, which retirement
    /// deletes, so a second pass over the same row can only read an empty directory and report
    /// `ended_without_result` over an outcome that was already correct. Whatever route brought the row
    /// here twice, the recorded answer wins.
    fn finish_job_row(&mut self, row: &ProjectEntry, endpoint: &Endpoint, attested: bool) {
        let Some(launch) = row.launch.as_ref() else {
            return;
        };
        // ONE LOOKUP, BEFORE ANYTHING IS DECIDED: it answers both "was this answered already" and
        // "who is waiting", so a fault that clears between two reads cannot split them.
        let parent = match self.parent_to_answer(row) {
            Ok(parent) => parent,
            // UNKNOWN, so keep the row, the log and the worktree, and try again next frame. NOT
            // disabled: unlike a held receipt, this is expected to clear.
            Err(why) => {
                self.note_once(
                    format!("parent-unreadable:{}", row.id),
                    format!(
                        "spawn: {}, so {}'s result is kept until it can be",
                        why.message(),
                        row.id
                    ),
                );
                return;
            }
        };
        // A PARENTLESS LAUNCH WITH NO DESTINATION IS LOST, NOT FINISHED. `find_requests_dir` names
        // the scheduler's directory only on POSITIVE evidence — the receipt or the request for this
        // id — so neither present means this row cannot find where its answer goes. Retiring on
        // that reads the absence as "nobody is waiting": true for a parent session that genuinely
        // left the list, false here, because a scheduled task's human is waiting.
        //
        // AND THE ABSENCE IS NEVER NORMAL. `SpawnBroker::retire` removes only the expired REQUEST;
        // the receipt stays for good as its tombstone (`app/spawning.rs`). So a missing receipt is
        // never "it aged out" — it is a store that moved, was recreated, or is an empty mount.
        //
        // ONLY REACHABLE AFTER READINESS FINISHES, which is why this took two attempts to pin.
        // Before then `SpawnJob.dir` is still live and `record_outcome` rewrites the receipt at
        // that pathname, so a store replaced early RECEIVES the answer and nothing is lost. Once
        // the Done phase leaves `spawn.jobs` (`spawn_phases.rs`), the destination is re-derived
        // from the row and the files alone — and then neither exists. `pmtui-codex` reproduced
        // both timings twice each, and the discriminator is `launch.outcome`: `None` loses nothing,
        // `Ready` loses the row, its log and its checkout.
        // → `docs/decisions.md`, "a parentless job with no destination is kept, not retired".
        if parent.is_none() && row.spawned_by.is_none() {
            let name = self.shown_name(None, &row.id);
            self.note_once(
                format!("destination-missing:{}", row.id),
                format!(
                    "spawn: {name} cannot find where its result goes, so its row, its log and its \
                     checkout are kept until it can"
                ),
            );
            return;
        }
        let answered = match self.job_terminal_answer(parent.as_deref(), row, launch) {
            Ok(answered) => answered,
            // THE SAME "UNKNOWN, SO KEEP EVERYTHING" ARM the unreadable session list takes below.
            // Writing a fresh answer here would replace a receipt this build could not read, and
            // retiring the row would then delete the worktree, the log and the result with it.
            Err(reason) => {
                let name = self.shown_name(None, &row.id);
                self.note_once(
                    format!("answer-unreadable:{}", row.id),
                    format!(
                        "spawn: {name}'s parent already holds a receipt this build cannot read, so \
                         its row, its log and its worktree are kept \u{2014} {reason}"
                    ),
                );
                // DISABLED AND SAID ON SCREEN, like `kept-unattested` below and NOT like
                // `answer-write-failed`. The split between those two is duration, not shape: a
                // failed write is retried next frame, while a hold lasts until a person upgrades
                // pmtui or restores the file. A `note_once` line never repeats, so a held job that
                // stayed enabled read on screen as a running one for ever. Found by a third review.
                self.disable_row(&row.id);
                // SHORT ENOUGH TO SURVIVE 80 COLUMNS, and phrased so the keeping reads as
                // conditional: measured by laying the line out at 80, where the longer wording was
                // cut at "cannot be re" and lost the only words that said what was wrong. Same
                // shape as `kept-unattested` below, which sits in this position for the same
                // reason. → `docs/decisions.md`, "the kept row, seen in a real dashboard".
                self.status = format!(
                    "{name} \u{b7} finished, its files kept until its receipt can be read \
                     \u{2014} {reason}"
                );
                self.record_status();
                return;
            }
        };
        if let Some(answered) = answered {
            // ANSWERED ALREADY, AND ITS ROW IS STILL HERE: a previous pass wrote the durable answer
            // and then failed to finish the cleanup — a contended registry lease is enough. The
            // answer is never rewritten, but the cleanup is idempotent and MUST be resumable, or
            // the row stays enabled for ever under a status line that said it was retired.
            // Measured by `pmtui-codex`, by holding the write lease across a completion.
            // → `docs/decisions.md`, "retirement proves an exit, removal ends one".
            if answer_retires_the_row(answered) && attested && !self.job_left_uncommitted_work(row)
            {
                self.resume_retirement(row, launch);
            }
            return;
        }
        let paths = entry_state_paths(row);
        let engine = row.engine.unwrap_or(Engine::Claude);
        let exit_code = std::fs::read_to_string(paths.job_done_signal())
            .ok()
            .and_then(|text| text.trim().parse::<i32>().ok());
        let result = job_result_of(row);

        let (state, error) = match result.as_ref().map(|found| found.outcome) {
            Some(spawn::JobOutcome::Done) => (ReceiptState::Done, None),
            Some(spawn::JobOutcome::NeedsHuman) => (ReceiptState::NeedsHuman, None),
            // A job failure still carries an `error.code`: v1's contract is "act on `error.code`", and
            // this must not be the one `failed` that has none.
            Some(spawn::JobOutcome::Failed) => (
                ReceiptState::Failed,
                Some(SpawnError {
                    code: ErrorCode::JobFailed,
                    message: result
                        .as_ref()
                        .map(|found| found.summary.clone())
                        .unwrap_or_else(|| "the job reported a failure".into()),
                }),
            ),
            None => (
                ReceiptState::EndedWithoutResult,
                Some(SpawnError {
                    code: ErrorCode::JobFailed,
                    message: match exit_code {
                        // 127 is the shell's "not found": the agent executable was not on PATH, which
                        // is worth naming rather than reporting as a mystery.
                        Some(127) => format!(
                            "the job's agent ({}) is not on PATH, so nothing ran",
                            engine.bin()
                        ),
                        Some(code) => {
                            format!("the job exited {code} without reporting a result")
                        }
                        None => "the job's terminal is gone and it left no result".into(),
                    },
                }),
            ),
        };

        // WHERE THE WORK IS. Read before anything is retired, because retirement removes the directory it
        // is read from. A commit survives that; uncommitted changes do not, which is why `uncommitted`
        // travels with it — the parent should be able to say "it left work behind" without guessing.
        let work = job_worktree(row).map(|wt| {
            let found = worktree::collect(&wt);
            spawn::ReceiptWork {
                branch: found.branch,
                commit: found.commit,
                touched: found.touched,
                // Filled by `write_receipt` when the list has to be cut to fit the reader's cap.
                touched_total: None,
                uncommitted: found.dirty,
            }
        });
        let receipt = SpawnReceipt {
            schema_version: spawn::RECEIPT_SCHEMA_VERSION,
            request_id: launch.request_id.clone(),
            state,
            claimed_by: Some(format!("pid:{}", std::process::id())),
            session: Some(receipt_session(row, endpoint)),
            launch_state: Some(LaunchState::Started),
            error,
            next_action: None,
            // The row's own launch record, which is where the staged kind lives.
            kind: launch.kind,
            args_hash: Some(launch.args_hash.clone()),
            result,
            work: work.clone(),
            updated_at: SystemClock.now(),
        };
        // The receipt goes where every other one for this request went: the PARENT's requests
        // directory. A parent that has since left the session list has nowhere to be answered, and the
        // row is retired regardless — the work is over either way.
        //
        // BUT A FAILED WRITE STOPS EVERYTHING BELOW. The row, its `job.log` and its worktree are the
        // ONLY copies of what this job did, and retiring deletes all three — so a write that failed
        // while a parent was waiting used to lose the result outright, with the receipt left reading
        // `ready` for ever. Measured by `pmtui-codex`, by making the parent's directory unwritable
        // for the length of one job. Keeping the row is what makes the next frame try again.
        if let Some(dir) = parent
            && let Err(error) = spawn::write_receipt(&dir, &receipt)
        {
            self.note_once(
                format!("answer-write-failed:{}", row.id),
                format!(
                    "spawn: could not record {}'s result ({error:#}) \u{2014} its row and its log \
                     are kept, and the answer is retried",
                    row.id
                ),
            );
            return;
        }

        let summary = receipt
            .result
            .as_ref()
            .map(|found| found.summary.clone())
            .or_else(|| receipt.error.as_ref().map(|e| e.message.clone()))
            .unwrap_or_default();
        let headline = summary.lines().next().unwrap_or("").trim().to_string();
        // Read before `remove_project`, which takes the row and its label with it.
        let name = self.shown_name(None, &row.id);
        if state == ReceiptState::Done {
            // UNCOMMITTED WORK OUTRANKS RETIREMENT. Everything else about a job is in the receipt above,
            // but changes the child never committed exist only in its worktree — and retiring the row
            // deletes that. A `done` job that ignored its one instruction keeps its row instead, so the
            // work is still there for a person.
            if work.as_ref().is_some_and(|found| found.uncommitted) {
                // (The same question `job_left_uncommitted_work` answers, from the work already read.)
                self.disable_row(&row.id);
                self.status = format!(
                    "{name} \u{b7} done, with uncommitted work in its worktree \u{2014} {headline}"
                );
                self.record_status();
                return;
            }
            // THE ANSWER IS PUBLISHED; THE PRUNE WAITS FOR A SERVER. Without an attested endpoint
            // nobody can say whether a person is attached to that pane, and deleting a checkout out
            // from under one is what `docs/SPEC.md` forbids outright. The row is kept and the
            // receipt stands, so the frame that finally gets a `Gone` resumes the cleanup through
            // `job_terminal_answer` above — the same resume a contended lease already relies on.
            if !attested {
                // AND SAY IT WHERE IT LASTS. The status line is the next keystroke's to overwrite,
                // but this row stays until a server answers or a person clears it — so a note goes
                // in the log too, which is where someone coming back to a `finished` row that will
                // not go away looks. Seen in a real dashboard: at 110 columns the status is cut
                // mid-sentence, and nothing else on screen says why the row is still there.
                //
                // AND IT MUST NOT SEND THEM ROUND THE SAFEGUARD. This said "press d to clear
                // it", and `pmtui-codex` followed that instruction on exactly the row this change
                // retains: `session --remove --yes` returned 0, the row and the working checkout
                // disappeared, and the original pane stayed alive — because removal compares socket
                // NAMES and ignores a failed terminate. The instruction predates this work, but
                // offering it right after identifying a different answering server is new, so the
                // offer goes. A verb that forgets a row while keeping its artifacts is a separate
                // change; until it exists the honest thing is to say what is true and stop.
                //
                // "NOT CONFIRMED", NOT "NOBODY ANSWERED": silence is one of several doubts, and
                // `note_server_doubt` has already named whichever it was — claiming silence here
                // contradicted the line directly above it. Seen in a real dashboard.
                self.note_once(
                    format!("kept-unattested:{}", row.id),
                    format!(
                        "spawn: {name} reported completion, and no tmux server has confirmed its \
                         terminal is gone \u{2014} the original terminal may still be open, so its \
                         row and working copy are kept"
                    ),
                );
                self.disable_row(&row.id);
                // THE REASON BEFORE THE HEADLINE, as the uncommitted-work line above does. A summary
                // is as long as the job made it, so a reason in a trailing parenthesis is the first
                // thing a narrow pane sheds — and it is the only part telling a person why a row
                // they expected to vanish is still there.
                self.status = format!(
                    "{name} \u{b7} done, its files kept until its terminal is confirmed gone \
                     \u{2014} {headline}"
                );
                self.record_status();
                return;
            }
            let retired = self.retire_row(row, launch);
            self.status = match work.as_ref().and_then(|found| found.commit.as_deref()) {
                Some(commit) if retired => format!(
                    "retired {name} \u{b7} done \u{2014} {headline} (commit {} on {})",
                    &commit[..commit.len().min(8)],
                    work.as_ref()
                        .map(|found| found.branch.as_str())
                        .unwrap_or("")
                ),
                _ if retired => format!("retired {name} \u{b7} done \u{2014} {headline}"),
                // The answer is written and durable; only the cleanup is outstanding, and the next
                // frame resumes it from the receipt.
                _ => format!(
                    "{name} \u{b7} done \u{2014} {headline} (its row could not be cleared yet)"
                ),
            };
            self.record_status();
            return;
        }
        // KEPT, and inert: its process is gone, so the row exists to be seen and cleared with `d`. A
        // codex row also learns its thread id here — codex has no caller-chosen conversation id, so the
        // only record of which conversation this run created is the one it announced in its own stream.
        // Without this the conversation of a job that failed, or asked for a person, dies with the row.
        self.pin_codex_thread(row);
        self.disable_row(&row.id);
        self.status = format!(
            "{name} \u{b7} {} \u{2014} {headline}",
            job_state_word(state)
        );
        self.record_status();
    }

    /// Record the thread id a codex run announced, when its row does not already name a conversation.
    ///
    /// A no-op for claude (its id is minted before the launch and pinned then), for a row that already
    /// has one, and for a run whose stream never said. Failing to write it is not worth failing a
    /// harvest over: the outcome is already recorded, and this only decides whether a human can pick the
    /// conversation up.
    fn pin_codex_thread(&mut self, row: &ProjectEntry) {
        if row.engine != Some(Engine::Codex) || row.conversation_id.is_some() {
            return;
        }
        let log = std::fs::read_to_string(entry_state_paths(row).job_log()).unwrap_or_default();
        let Some(thread) = spawn::codex_thread_id(&log) else {
            return;
        };
        // THROUGH THE LEASE, like every other registry mutation: the hand-rolled
        // load -> mutate -> save this replaced could discard a concurrent leased writer's row.
        // Found by a repo-wide review.
        let _ = Registry::try_update(&self.registry_path, |reg| {
            if let Some(entry) = reg.projects.iter_mut().find(|p| p.id == row.id) {
                entry.conversation_id = Some(thread);
            }
        });
    }

    /// Write a spawned child's `cancelled` receipt, `reason` naming who stopped it. Shared by the
    /// human's `d` and the parent's cancel marker. ANY spawned child, job or session — see
    /// docs/decisions.md, "`d` writes the cancel receipt for a session too".
    /// `true` when the parent now has this answer, or has no way to be told at all.
    fn write_cancel_receipt(&mut self, row: &ProjectEntry, reason: &str) -> bool {
        // DELEGATED, so `d`, the parent's cancel marker and `pmtui session --remove` all leave
        // the SAME record. The body moved to `session_ops` when the removal core was extracted;
        // a copy here would be two receipts that could disagree about one child.
        let Ok(reg) = Registry::load(&self.registry_path) else {
            return false;
        };
        // THE REGISTRY JUST LOADED, not a second one. This used to go through a wrapper that
        // reloaded the session list, so it asked the same question twice from two reads that can
        // disagree — and this one is
        // writing a receipt that records WHERE the child ran. Redundant reads that can disagree are
        // the defect class behind "a receipt nobody could read names no server" and "a failed lookup
        // must not erase the endpoint it could not read"; raised here by `pmtui-codex`, which noted
        // the cancel path resolves an endpoint once and then looks it up twice more.
        match crate::session_ops::write_cancel_receipt(
            &self.registry_path,
            &reg,
            row,
            reason,
            self.launch_endpoint(&reg, row).socket().unwrap_or_default(),
        ) {
            Ok(()) => true,
            Err(why) if why.is_empty() => true,
            Err(why) => {
                self.note_once(
                    format!("cancel-write-failed:{}", row.id),
                    format!("spawn: {why}"),
                );
                false
            }
        }
    }

    /// A driver for `socket` when it is some OTHER tmux server; `None` means `agent_tmux` answers.
    ///
    /// An empty socket is one an older build wrote, and means this one. Building a driver is free
    /// (it holds a socket name), but asking the wrong server is not: `is_alive` on a server that
    /// does not host the session exits non-zero, which parses as a calm `Ok(false)`.
    pub(crate) fn foreign_driver(
        &self,
        socket: &str,
    ) -> Option<Box<dyn agent_manager::tmux::Driver>> {
        (!socket.is_empty() && socket != self.socket).then(|| (self.driver_for_socket)(socket))
    }

    /// A driver for the server a SCHEDULED job's terminal is on — the one pmtui owns for jobs
    /// ([`agent_manager::scheduler::job_socket`]) — or `None` for every other row, which
    /// `agent_tmux` answers for.
    ///
    /// What the HUMAN-FACING verbs ask, because the broker's own paths already resolve a driver from
    /// the endpoint: without it `d` reads the socket mismatch as "another pmtui owns that server"
    /// and refuses, and Enter reads a live pane as absent and offers to start a second agent in the
    /// job's checkout.
    ///
    /// The row class is [`scheduled_job_socket`]'s; a row staged before this existed names the
    /// agent server, where [`Self::foreign_driver`] answers `None` and nothing changes for it.
    /// → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and the done signal
    /// is not evidence".
    pub(crate) fn scheduled_job_server(
        &self,
        row: &ProjectEntry,
    ) -> Option<Box<dyn agent_manager::tmux::Driver>> {
        self.foreign_driver(scheduled_job_socket(row)?)
    }

    /// WHERE THIS ROW'S CHILD RUNS. THE ONE PROVENANCE RULE: every reader and every writer asks
    /// this, so a receipt cannot name one server while a probe asks another.
    ///
    /// From `Attempted` onward the ROW'S OWN record wins, because `launch_child` commits it in the
    /// same registry write as the transition — before the receipt, which is best-effort, and before
    /// the launch. A receipt answers only when the row has no endpoint, and only when it attests a
    /// LAUNCH about THIS child: a `Staged`/`Claimed` receipt names the broker that staged the row,
    /// not where a child went. Anything else is `Unknown`, which is NOT proof of death and must
    /// never be replaced by this dashboard's own socket — doing that is what wrote
    /// `ended_without_result` naming B over a child still working on A.
    /// → `docs/superpowers/specs/2026-12-21-broker-host-port.md`, "Which endpoint wins".
    pub(crate) fn launch_endpoint(&self, reg: &Registry, row: &ProjectEntry) -> Endpoint {
        super::spawning::endpoint_of(
            row,
            crate::session_ops::parent_requests_dir(&self.registry_path, reg, row),
        )
    }

    /// [`Self::launch_endpoint`] with the receipt read's own FAILURE preserved, for a caller that
    /// would WRITE on the answer.
    ///
    /// `Unknown` serializes as an EMPTY SOCKET (`receipt_session`), and `write_receipt` replaces the
    /// file — so a caller that writes a receipt on a failed lookup erases the only record of where a
    /// legacy child runs. `pmtui-codex` traced exactly that through spawn recovery. A writer holds
    /// instead. → `docs/decisions.md`, "a failed lookup must not erase the endpoint it could not
    /// read".
    pub(crate) fn try_launch_endpoint(
        &self,
        reg: &Registry,
        row: &ProjectEntry,
    ) -> anyhow::Result<Endpoint> {
        match crate::session_ops::find_requests_dir(&self.registry_path, reg, row) {
            Ok(dir) => super::spawning::try_endpoint_of(row, dir),
            // The row's own record needs no directory; only the receipt fallback does.
            Err(why) => match super::spawning::try_endpoint_of(row, None)? {
                at @ Endpoint::At(_) => Ok(at),
                Endpoint::Unknown => Err(anyhow::anyhow!("{}", why.message())),
            },
        }
    }

    /// The `spawn-requests/` directory of `row`'s parent, or `None` when that parent is no longer in
    /// the session list — OR when the list could not be read. Only a caller that cannot act on the
    /// difference may use this; anything that would delete something asks [`Self::parent_to_answer`].
    fn parent_requests_dir(&self, row: &ProjectEntry) -> Option<PathBuf> {
        self.parent_to_answer(row).unwrap_or_default()
    }

    /// Where this row's parent is answered. `Err` means THE QUESTION COULD NOT BE ASKED — an
    /// unreadable session list or scheduler directory — which is not `Ok(None)`, "there is no
    /// parent to answer". Collapsing the two let a retirement delete the only copy of a result on
    /// the grounds that nobody was waiting for it, when nobody had been looked up.
    /// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
    fn parent_to_answer(
        &self,
        row: &ProjectEntry,
    ) -> Result<Option<PathBuf>, crate::session_ops::Refusal> {
        // DELEGATED to `session_ops`, which the removal core also uses, so the dashboard and
        // `pmtui session --remove` resolve a parent's request directory the same way.
        let reg = Registry::load(&self.registry_path).map_err(|_| {
            crate::session_ops::Refusal::Retryable("the session list could not be read".into())
        })?;
        crate::session_ops::find_requests_dir(&self.registry_path, &reg, row)
    }

    /// Mark a finished job's row paused, so nothing tries to drive what is already over. Best effort:
    /// the outcome is already in the receipt, which is the durable record.
    fn disable_row(&mut self, id: &str) {
        // THROUGH THE LEASE, for the same reason as every other mutation. Still best effort: the
        // outcome is already in the receipt, which is the durable record.
        let _ = Registry::try_update(&self.registry_path, |reg| {
            if let Some(entry) = reg.projects.iter_mut().find(|p| p.id == id) {
                entry.enabled = false;
            }
        });
    }
}

#[cfg(test)]
#[path = "../tests/spawn_harvest_guards.rs"]
mod guard_tests;

/// Whether `claimed_by` (`pid:<n>`) names a LIVE process other than this one: another dashboard,
/// over another registry that shares this parent's root, may be running the job on its own socket,
/// where this dashboard's probe would call it dead. A reused pid only makes this more cautious.
/// `kill -0` rather than a `libc` dependency, and it runs only for a receipt every other guard
/// already passed.
fn claimed_by_another_live_process(claimed_by: Option<&str>) -> bool {
    let Some(pid) = claimed_by
        .and_then(|c| c.strip_prefix("pid:"))
        .and_then(|n| n.parse::<u32>().ok())
    else {
        return false;
    };
    pid != std::process::id()
        && std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success())
}
