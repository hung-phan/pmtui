//! Re-reading the world each idle tick, and where the cursor sits in it. The two
//! belong together: a refresh RE-SORTS, so it has to follow the selected session by
//! id rather than by index, and the armed auto-open is drained off the same tick.

use crate::*;

/// How many lines of the live pane to capture when classifying a managed row's activity —
/// matches the daemon drive loop's capture depth (`src/job_engine/drive.rs`).
/// How many rows a busy/idle classification reads. Shared with `message --list`, which asks the
/// same question of a pane on its own machine, so the two cannot answer from different evidence.
pub(crate) const ACTIVITY_CAPTURE_LINES: usize = 40;
/// Consecutive byte-stable Idle observations required before a managed row flips to idle (`○`) —
/// mirrors the daemon's `IDLE_CONFIRMATIONS_REQUIRED`. Two ~500ms ticks of a STABLE transcript.
const ACTIVITY_IDLE_CONFIRMATIONS: u32 = 2;

/// One step of the working-vs-idle CONFIRMATION GATE: given the PREVIOUS `(fingerprint, count)` for
/// a row and the CURRENT idle fingerprint, return the new pair. A stable fingerprint bumps the
/// count; a changed one — a streaming transcript growing between captures — RESETS it to 1, so a
/// mid-stream pane never reaches the confirmation threshold and never falsely reads idle. Pure, so
/// the streaming-vs-stable logic is unit-tested without tmux.
fn idle_gate_step(prev: Option<(u64, u32)>, fp: u64) -> (u64, u32) {
    match prev {
        Some((f, c)) if f == fp => (fp, c.saturating_add(1)),
        _ => (fp, 1),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivityObservation {
    Missing,
    Unreadable,
    Busy,
    IdleUnconfirmed,
    IdleConfirmed,
}

fn merge_activity(
    engine: Option<Engine>,
    hook_working: Option<bool>,
    observation: ActivityObservation,
) -> Option<bool> {
    match observation {
        ActivityObservation::Missing => Some(false),
        ActivityObservation::Unreadable
        | ActivityObservation::Busy
        | ActivityObservation::IdleUnconfirmed => Some(true),
        // Claude can leave its bare prompt visible through a silent tool call, so its
        // hook-backed in-flight signal remains authoritative. Codex paints an explicit busy
        // banner while a turn runs; after two byte-stable idle-composer captures, an unchanged
        // optional notify byte is stale rather than stronger evidence of work.
        ActivityObservation::IdleConfirmed
            if hook_working == Some(true) && engine != Some(Engine::Codex) =>
        {
            Some(true)
        }
        ActivityObservation::IdleConfirmed => Some(false),
    }
}

/// [`merge_activity`] for a caller that ran its own two-capture idle confirmation, so the fork's
/// source recheck weighs the turn hook exactly as the dashboard row does.
pub(crate) fn confirmed_idle_activity(
    engine: Option<Engine>,
    hook_working: Option<bool>,
) -> Option<bool> {
    merge_activity(engine, hook_working, ActivityObservation::IdleConfirmed)
}

impl App {
    /// Everything the dashboard does AFTER one frame's input: the idle-tick refresh, the armed
    /// first-chat, and the status log.
    ///
    /// `handled_key` SUPPRESSES the refresh: it shells `tmux has-session` per project, so doing it
    /// per keystroke is a subprocess storm. State-changing actions refresh themselves.
    pub(crate) fn after_input(&mut self, handled_key: bool) {
        // EVERY FRAME, INCLUDING ONE THAT HANDLED A KEY, unlike the refresh below: a dispatched
        // delegated write answers on its own thread's schedule, and the human is typing while it is
        // out. Collecting it only on idle frames would hold a finished answer behind the next
        // keystroke. It touches one mutex and no subprocess, so it is not the storm the refresh is.
        self.drain_sent_writes();
        self.drain_sent_messages();
        if !handled_key
            && self.dashboard_owner_nonce.as_deref().is_some_and(|nonce| {
                takeover::requested_for(&self.registry_path, &self.socket, nonce)
            })
        {
            self.status = "another pmtui was confirmed; handing over the dashboard".into();
            self.should_quit = true;
            return;
        }
        // Skip the refresh entirely in the wake-follow view — it does not show the project list, and
        // `render_wake_view` re-reads the log itself each frame, so following is unaffected.
        if !handled_key && !matches!(self.mode, UiMode::WakeView { .. }) {
            self.refresh();
            // Auto-open an armed first-chat ONLY on an idle tick and ONLY in Normal mode — never as a
            // side effect of an action refresh (tier/answer/create) and never while a modal
            // (Answering/Creating/Confirming) is up. `drain_armed_first_chat` re-reads the ledger
            // itself, so it does not depend on the `refresh()` above having just run.
            if matches!(self.mode, UiMode::Normal) {
                self.drain_armed_first_chat();
            }
        }
        // FEED THE STATUS LOG, from ONE place: after every path above has had its chance to set
        // `status` — a key, an attach/chat return, a send, a refresh. One call site rather than one
        // per writer, because ~50 sites assign `status` directly and any of them could be the one
        // that forgets. `record_status` is idempotent (it drops empties and collapses a repeat of the
        // newest entry), so running it every frame — including idle ticks where nothing happened —
        // costs nothing and cannot double-log.
        self.record_status();
    }

    pub(crate) fn refresh(&mut self) {
        // WHICH SESSION is selected, not which INDEX. A refresh re-sorts, so anything that moves a
        // row would otherwise leave the cursor on whatever slid up into its place and a reflex
        // second keypress would act on a DIFFERENT session. Seen live, one keystroke after the
        // urgency sections landed, when pausing a row changed its section.
        //
        // THE HAZARD IS WORSE UNDER THE ACTIVITY SORT, not better: a row's section no longer
        // changes when it is paused, but `last_activity` moves it to the top of its machine every
        // time its agent writes state — which is every poll, between a human's keystrokes.
        // HOST AND id, not id alone. Two hosts can hold a session with the same id (an id is
        // unique within one registry, and a remote row brings its own registry's), so following
        // the id alone could land the cursor on a different machine's session after a re-sort.
        let keep = self.selected_view().map(|v| (v.host.clone(), v.id.clone()));
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        if self.is_spawn_broker() {
            self.discover_spawn_requests(&reg);
            // AFTER the request scan: a job's receipt goes final at `ready` (launched and running),
            // so the scan has already settled it while the work is still going. This is the pass that
            // notices the work ended and writes what became of it.
            self.retire_finished_jobs(&reg);
            // AFTER the harvest, which answers every job that still HAS a row.
            self.answer_orphan_receipts(&reg);
        }
        let driver = TmuxDriver::with_socket(&self.socket);
        // Borrowed out of `self` for the row closure, which holds no borrow of `self` by design.
        let self_socket = self.socket.as_str();
        let driver_for_socket = &self.driver_for_socket;
        let now = SystemClock.now();
        // The working-vs-idle gate carries state across ticks. TAKE it out (leaving self.idle_gate
        // empty) so the row-building closure can read `prev_gate` and fill a fresh `new_gate` with
        // no borrow of `self`; the fresh map is written back after, which auto-evicts any id not
        // seen this tick.
        let prev_gate = std::mem::take(&mut self.idle_gate);
        let mut new_gate: std::collections::HashMap<String, (u64, u32)> =
            std::collections::HashMap::new();
        // WHEN EACH TERMINAL LAST MOVED, asked ONCE for the whole server rather than per row.
        //
        // THE LEDGER ALONE WAS NOT AN ANSWER. `read_agent_loop` takes `last_activity` from the
        // ledger's `updated_at`, which only pmd writes, so a session pmd has never driven had NO
        // age and the column read `—` beside a terminal that moved seconds ago. Measured on a real
        // fleet: six rows, two of them enabled with live tmux sessions.
        // → `docs/decisions.md`, "a row's age comes from the pane, and the ledger is the fallback".
        let pane_activity = self.agent_tmux.session_activity();
        let mut views: Vec<ProjectView> = reg
            .projects
            .iter()
            .map(|p| {
                // An AgentLoop session's truth is its per-session ledger
                // (`sessions/<id>/`), read via `entry_state_paths`.
                let mut v =
                    ProjectView::read_agent_loop(&p.id, &entry_state_paths(p), p.enabled, now);
                let paths = entry_state_paths(p);
                v.display_name = p
                    .display_name
                    .as_deref()
                    .and_then(|name| agent_manager::registry::normalize_display_name(name).ok())
                    .flatten();
                v.work_summary = session_work_summary(p, &paths);
                // THE PANE FIRST, THE LEDGER SECOND. A terminal's own activity is what a person
                // means by "last active"; the ledger is pmd's heartbeat, which says nothing about a
                // row pmd does not drive. The ledger still answers for a row whose server is gone,
                // which is the only reason it stays.
                if let Some(seen) =
                    pane_activity.get(&agent_manager::tmux::session_name(&p.id, &p.root))
                {
                    v.last_activity = Some(v.last_activity.map_or(*seen, |led| led.max(*seen)));
                }
                v.project_name = p
                    .root
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned());
                v.forked_from = p.forked_from.clone();
                // A staged spawn is waiting on its broker, never an incomplete fork, whatever
                // lineage a hand-edited row carries (`start_refusal` names it the same way).
                v.spawn_staged = p.is_staged_spawn();
                v.job = p.is_job();
                // WHAT THERE IS TO APPLY, read from the job's own worktree. `committed_tip`, NOT
                // `collect`: `collect` also runs a `git diff` and a whole-tree `git status` for a
                // `dirty` flag thrown away two lines later — three git processes per job row,
                // twice a second, for as long as the row existed. The branch needs no git at all.
                if v.job {
                    let worktree = super::job_worktree(p);
                    v.job_commit = worktree
                        .as_ref()
                        .and_then(agent_manager::worktree::committed_tip);
                    v.job_branch = worktree.map(|worktree| worktree.branch);
                }
                v.incomplete_fork =
                    !v.spawn_staged && super::forking::incomplete_fork_refusal(p).is_some();
                v.spawned_by = p.spawned_by.clone();
                // The parent's display label as its own row shows it, or the raw id once that
                // row is gone.
                v.spawned_by_label = p.spawned_by.as_deref().map(|parent| {
                    reg.projects
                        .iter()
                        .find(|row| row.id == parent)
                        .and_then(|row| row.display_name.as_deref())
                        .and_then(|name| {
                            agent_manager::registry::normalize_display_name(name)
                                .ok()
                                .flatten()
                        })
                        .unwrap_or_else(|| parent.to_string())
                });
                v.mode = p.mode;
                v.engine = p.engine;
                {
                    let session = session_name(&p.id, &p.root);
                    // THE ROW'S OWN SERVER ANSWERS FOR IT. A scheduled job's terminal is on the
                    // server pmtui owns for jobs (`scheduler::job_socket`), so asking the agent
                    // server about it gets a calm "no such session" — and the row rendered
                    // `offline` under a header counting it idle while its work ran. Measured on a
                    // laptop against a job in `sleep 300`, 37 seconds of it.
                    let own_server = super::spawn_harvest::scheduled_job_socket(p)
                        .filter(|socket| !socket.is_empty() && *socket != self_socket)
                        .map(driver_for_socket);
                    let driver: &dyn agent_manager::tmux::Driver =
                        own_server.as_deref().unwrap_or(&driver);
                    let session_exists = driver.is_alive(&session).unwrap_or(false);
                    let alive = session_exists && !driver.pane_dead(&session).unwrap_or(false);
                    let attach_intent = chat_lock::is_active(&paths, SystemClock.now());
                    v.human_attached =
                        attach_intent || (alive && driver.has_clients(&session).unwrap_or(true));
                    let live_pane = alive.then_some(session);
                    v.session_live = live_pane.is_some();
                    v.decider_live = v.advice_inflight.as_ref().is_some_and(|inflight| {
                        let supervisor =
                            tmux::supervisor_session_name(&p.id, &p.root, inflight.seq);
                        driver.is_alive(&supervisor).unwrap_or(false)
                            && !driver.pane_dead(&supervisor).unwrap_or(true)
                    });
                    // WORKING vs IDLE — the ● vs ○ split. The hook is authoritative UPWARD (an
                    // outstanding turn is never softened by an Idle frame: claude draws its bare
                    // prompt mid-stream) and a live Busy pane overrides a stale completed-turn
                    // baseline, because the same terminal can start a turn pmd never nudged. An
                    // Idle pane is trusted only after two byte-stable captures, and a capture
                    // error on a live pane stays working.
                    let hook_working = v.agent_working;
                    v.agent_working = match &live_pane {
                        None => {
                            merge_activity(v.engine, hook_working, ActivityObservation::Missing)
                        }
                        Some(pane) => match driver
                            .capture_tail_styled(pane, ACTIVITY_CAPTURE_LINES)
                            .map(|styled| {
                                (tmux::classify_pane_styled(&styled), tmux::unstyled(&styled))
                            }) {
                            Err(_) => merge_activity(
                                v.engine,
                                hook_working,
                                ActivityObservation::Unreadable,
                            ),
                            Ok((tmux::PaneActivity::Busy, _)) => {
                                merge_activity(v.engine, hook_working, ActivityObservation::Busy)
                            }
                            Ok((tmux::PaneActivity::Idle, cap)) => {
                                let (fp, count) = idle_gate_step(
                                    prev_gate.get(&p.id).copied(),
                                    tmux::idle_fingerprint(&cap),
                                );
                                new_gate.insert(p.id.clone(), (fp, count));
                                merge_activity(
                                    v.engine,
                                    hook_working,
                                    if count < ACTIVITY_IDLE_CONFIRMATIONS {
                                        ActivityObservation::IdleUnconfirmed
                                    } else {
                                        ActivityObservation::IdleConfirmed
                                    },
                                )
                            }
                        },
                    };
                    if live_work_outranks_the_record(&v) {
                        v.posture = Posture::Working;
                        v.next_action = "working".to_string();
                    }
                    // `read_agent_loop` may treat an accepted Monitoring report as a completed
                    // turn when Codex missed its notify hook. A live Busy pane is newer evidence:
                    // the worker may still be finishing the yield or a human may have started a
                    // later turn. Keep the top-line action aligned with that live activity instead
                    // of showing a countdown beside a working glyph.
                    if agent_manager::daemon::pmd_drives_row(v.mode, v.tier)
                        && v.posture == Posture::Monitoring
                    {
                        if v.agent_working == Some(true) {
                            v.next_action = "working".to_string();
                        } else if hook_working == Some(true)
                            && v.agent_working == Some(false)
                            && let Ok(Some(ledger)) = job::load(&paths)
                        {
                            // The file-derived view was built before the live Codex composer
                            // corrected a stale hook. Recompute the hint from the same ledger
                            // with the reconciled activity so `next: working` cannot survive
                            // beside an idle glyph.
                            v.apply_agent_working(&ledger, now, Some(false));
                        }
                    }
                }
                v
            })
            .collect();
        // OTHER HOSTS' SESSIONS, appended BEFORE the sort so one `row_order` pass places every
        // row: a remote row lands in its own machine's section, and the attention and activity
        // keys apply inside it by the same rule as a local one. A host the poll cannot currently
        // reach keeps the rows it last saw (they go stale, they do not vanish — a row that
        // disappeared on a dropped connection would read as a session that ended).
        //
        // This reads only the LAST ANSWER a poll thread left behind, never ssh: one handshake is
        // longer than the whole frame.
        for host in self.remote.hosts() {
            let snapshot = self.remote.snapshot(&host.ssh);
            // WHAT THAT HOST'S OWN TMUX LISTED, resolved ONCE for the whole host rather than per
            // row, because the decision below is about the set as a whole.
            let names: Vec<String> = snapshot
                .sessions
                .iter()
                .map(|s| agent_manager::tmux::session_name(&s.id, std::path::Path::new(&s.root)))
                .collect();
            let panes = self.remote.panes(&host.ssh).filter(|panes| {
                // A SET THAT MATCHES NOTHING IS NOT AN ANSWER. Ten sessions do not die at once; a
                // set that names none of them means the question went somewhere else — a `socket`
                // mistyped in `pmtui.json` that happens to have a live server of its own, or a
                // `tmux` on that host that printed something else entirely. Either way the only
                // thing this set can do is call every row offline, so it is discarded. The cost of
                // the rule is one real case: the LAST live session on a host dying is read as not
                // known until another appears. That is the safe direction.
                names.is_empty() || names.iter().any(|name| panes.contains(name))
            });
            views.extend(snapshot.sessions.iter().zip(&names).map(|(s, name)| {
                let mut v = agent_manager::remote::view::remote_view_in(
                    host.display(),
                    s,
                    &snapshot.sessions,
                );
                // THE LISTING IS NOT THE AUTHORITY ON LIVENESS. Its `live` needs the far side's
                // socket, and `run_list` can only guess that (`$TMUX` is unset over ssh, so it
                // falls back to `DEFAULT_SOCKET`) — reading the flag once told a working session
                // it was offline, and a host whose pmd owns another socket still reports `false`.
                //
                // A STALE SNAPSHOT CANNOT CLAIM WORK EITHER. A failed poll KEEPS the previous
                // sessions by design, and this arm rebuilds a view from them every tick, so a host
                // that fell unreachable mid-turn kept its loud glyph for the whole outage —
                // qualified only by the `stale` chip, which a narrow terminal truncates first.
                // `None` is the honest answer: NOT KNOWN, not idle and not dead. `session_live`
                // stays on the safe side below, so this does not call the row offline.
                if snapshot.is_stale(std::time::Instant::now()) {
                    v.agent_working = None;
                }
                //
                // NOT KNOWN MEANS PRESENT (`unwrap_or(true)`): a host whose tmux could not be
                // asked must not have its whole fleet declared dead. `session_live` is a bool, so
                // this is where the third state is spent — deliberately on the safe side.
                v.session_live = panes.as_ref().is_none_or(|panes| panes.contains(name));
                v
            }));
        }
        views.sort_by(row_order);
        // THEN THE TREE, within each MACHINE's section only: a parent is followed by its own
        // children, which is the order both the list and `j`/`k` read.
        arrange_lineage(&mut views);
        self.projects = views;
        // The freshly rebuilt working-vs-idle gate replaces the taken one; entries for rows not
        // seen this tick were never re-inserted, so a closed session's gate state is dropped.
        self.idle_gate = new_gate;
        // Follow the id if it is still here; otherwise fall back to clamping the old index, which
        // keeps the cursor near where the removed row was rather than jumping to the top. A missing
        // old id means the selected SESSION changed even if its numeric index did not.
        // ONLY ON A BARE LIST: an open prompt reads the selection (`submit_answer` does), so a jump
        // under it would answer or draw another row. The wait goes on until the prompt closes.
        let bare = matches!(self.mode, UiMode::Normal | UiMode::Board | UiMode::Schedule);
        let listed = self
            .select_when_listed
            .as_ref()
            .filter(|_| bare)
            .and_then(|(host, id)| {
                self.projects
                    .iter()
                    .position(|view| view.id == *id && view.host == *host)
            });
        if listed.is_some() {
            self.select_when_listed = None;
        }
        let next = listed
            .or_else(|| {
                keep.as_ref().and_then(|(host, id)| {
                    self.projects
                        .iter()
                        .position(|view| view.id == *id && view.host == *host)
                })
            })
            .unwrap_or_else(|| self.selected.min(self.projects.len().saturating_sub(1)));
        let changed = keep
            != self
                .projects
                .get(next)
                .map(|view| (view.host.clone(), view.id.clone()));
        self.selected = next;
        if changed {
            self.reset_selection_context();
        }
        // LAST, on the rows the next frame will draw: tell the human about a session that
        // newly needs them. Edge-triggered, so a second `refresh` in the same tick is silent.
        // A broker has no UI; a dashboard beside it already notifies.
        if !self.brokers_without_ui {
            self.notify_newly_needy();
        }
        // AND AFTER THAT, a cross-host reply that is waiting. It types into a pane, so it belongs
        // on a tick rather than a frame — and it must come after the rows are current, because it
        // asks the same pane gate `s` does and that gate reads this frame's view of the session.
        // NO ssh HAPPENS HERE: the poll thread collected, and an ack is queued back to it.
        self.deliver_remote_replies(agent_manager::clock::SystemClock.now());
    }

    /// Drain an armed auto-open ([`App::pending_first_chat`]): re-read the armed
    /// session's ledger and route it through [`armed_route`] — **attach-or-stay-armed on
    /// Autopilot, attach-or-chat on Standard**. A live `pmloop-` always attaches (either
    /// tier). On Standard only, a cleanly chattable ledger (a conversation id AND a parked
    /// `Monitoring`/`Idle` run — never `Running`, never `Blocked`) with NO live loop queues
    /// the resume `chat()` and disarms. If it parked `Blocked`, disarm and point the human
    /// at `a` (do NOT yank them into a REPL on a parked-blocked session — a codex
    /// capture-failure `Capability` stop routes here too). Anything else stays armed,
    /// spending one tick of a BOUNDED arm ([`App::armed_drains_left`]). A no-op when not
    /// armed.
    pub(crate) fn drain_armed_first_chat(&mut self) {
        let Some(id) = self.pending_first_chat.clone() else {
            return;
        };
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(e) = reg.projects.iter().find(|p| p.id == id) else {
            // The row was removed out from under us — drop the arm.
            self.disarm();
            return;
        };
        let session_paths = entry_state_paths(e);
        let engine = e.engine.unwrap_or(Engine::Claude);
        // The per-session worker model, from the SAME entry `engine` comes from, so an armed
        // pmd-down chat launch carries the set model as `--model`/`-m`.
        let worker_model = e.worker_model.clone();
        // The AUTONOMY DIAL, read through the SAME path `cycle_tier` WRITES
        // (`entry_state_paths(entry).config()`), so the drain obeys the tier the human set
        // and the `JobScheduler` reads. Missing/unreadable ⇒ Standard: that is what
        // `seed_agent_loop` writes by default, and it is the conservative choice (keep
        // today's behaviour rather than promise a hands-off drive we cannot confirm).
        let tier = state::read_json::<Config>(&session_paths.config())
            .map(|c| c.autonomy)
            .unwrap_or(Tier::Standard);
        let Some(ledger) = job::load(&session_paths).ok().flatten() else {
            self.tick_armed_bound(&id);
            return; // no ledger yet — stay armed
        };
        // The ledger's id is the daemon's authority; fall back to the registry seed
        // (harmless — an armed session was never pmtui-seeded, so this is the daemon's
        // adopted/minted id landing in the ledger).
        let captured = read_captured_conversation_id(&session_paths);
        let effective = effective_id(
            ledger.conversation_id.as_deref(),
            e.conversation_id.as_deref(),
            captured.as_deref(),
        );
        let decision = armed_open_decision(effective.as_deref(), &ledger.run);
        // PRIMARY (Slice 1 C1): the arm fired BECAUSE pmd was driving this session, so by
        // now the daemon has usually launched its persistent `pmloop-` claude on this very
        // conversation. Resuming the same cid in a second `pmchat-` REPL would fork the
        // transcript, so probe the loop session the SAME way `request_attach` does and
        // ATTACH it instead of chatting. Gated by `armed_probes_loop` so this shells out to
        // tmux only when the answer can change the route.
        let loop_session = session_name(&id, &e.root);
        let loop_alive = armed_probes_loop(tier, &decision)
            && TmuxDriver::with_socket(&self.socket)
                .is_alive(&loop_session)
                .unwrap_or(false);
        match armed_route(tier, decision, loop_alive) {
            ArmedRoute::AttachLoop => {
                self.disarm();
                let name = self.shown_name(None, &id);
                self.status = format!("attached {name} — Ctrl+q to detach (it keeps running)");
                self.pending_attach_loop = Some((id.clone(), loop_session));
            }
            // STANDARD ONLY (see `armed_route`): no live `pmloop-` owns this conversation
            // (pmd-down fallback), so the resume `chat()` is safe. `chat()` itself also
            // backstops the collision.
            ArmedRoute::Chat(cid) => {
                self.disarm();
                self.status = format!("{} is ready — opening its chat", self.shown_name(None, &id));
                // Compute the chat tmux session name while `id`/`e.root` are still
                // borrowable (before `id` moves into `label`).
                let session = session_name(&id, &e.root);
                let turn_signal = session_paths.turn_signal();
                let env = self.managed_env(&id, &e.root);
                self.pending_chat = Some(ChatReq {
                    argv: build_chat(engine, &cid, worker_model.as_deref(), &turn_signal),
                    session_paths,
                    // The REPL's cwd is the PROJECT ROOT (`e.root`), never the
                    // per-session state dir in `session_paths`.
                    root: e.root.clone(),
                    label: id,
                    socket: self.socket.clone(),
                    session,
                    env,
                });
            }
            ArmedRoute::Blocked => {
                self.disarm();
                let name = self.shown_name(None, &id);
                self.status =
                    format!("{name} has a question — press s to answer it before chatting");
            }
            ArmedRoute::Stay => self.tick_armed_bound(&id), // still waiting — keep the arm
        }
    }

    /// Clear an armed auto-open AND its bound together, so the two can never desync
    /// (a leftover `armed_drains_left` would bound the NEXT arm from the wrong tick).
    pub(crate) fn disarm(&mut self) {
        self.pending_first_chat = None;
        self.armed_drains_left = None;
    }

    /// One "still waiting" drain tick of an armed auto-open. Two give-up paths, in this order:
    ///
    /// 1. **pmd observed DOWN**, for BOTH engines, bounded or not. `DaemonEnsure::Started` is
    ///    optimistic (nothing confirms the child took the singleton flock), so a pmd that dies
    ///    during boot would otherwise leave an unbounded codex arm waiting for ever. Liveness
    ///    rather than a timeout, because it cannot false-trigger on a merely slow wake.
    /// 2. the per-engine drain bound ([`App::armed_drains_left`]).
    pub(crate) fn tick_armed_bound(&mut self, id: &str) {
        // Same CACHED sample the status bar renders (one probe path, so the screen and
        // this decision can never disagree), and the streak advances at most once per
        // `DAEMON_PROBE_TTL` — see `armed_wait_decision` for why one sample is not enough.
        let live = self.daemon_live();
        if armed_wait_decision(live, self.daemon_down_streak.get()) == ArmedWait::DisarmDaemonDown {
            self.disarm();
            // SHORT and front-loaded: `keybar_line` reserves at most a third of the bar
            // for a status and truncates the TAIL, so the verdict has to come first.
            let name = self.shown_name(None, id);
            self.status = format!("pmd is not running — nothing will drive {name}; Enter retries");
            return;
        }
        let Some(left) = self.armed_drains_left else {
            return; // unbounded (Standard's lease-keyed arm, or codex) — wait forever
        };
        match left.saturating_sub(1) {
            0 => {
                self.disarm();
                let name = self.shown_name(None, id);
                self.status =
                    format!("{name}: autopilot could not start the agent — press Enter to retry");
            }
            n => self.armed_drains_left = Some(n),
        }
    }

    fn reset_selection_context(&mut self) {
        self.disarm();
        self.detail_scroll = 0;
        self.detail_max.set(0);
        *self.preview_capture.borrow_mut() = None;
    }

    pub(crate) fn select_project_index(&mut self, next: usize) {
        // The human chose: a far row still waiting for its poll no longer gets the cursor.
        self.select_when_listed = None;
        if self.projects.is_empty() {
            return;
        }
        let next = next.min(self.projects.len() - 1);
        // `(host, id)`, NOT the id: a click or a quick-switch can now move between two machines'
        // rows of the SAME name, and comparing ids alone called that "unchanged" — so
        // `reset_selection_context` did not run and the previous row's scroll offset, its `detail_max`
        // and an auto-open armed on it all carried onto the other machine's row. `refresh` has
        // always compared the pair; this did not. See `docs/decisions.md`.
        let key = |view: &ProjectView| (view.host.clone(), view.id.clone());
        let changed = self.selected_view().map(key) != self.projects.get(next).map(key);
        self.selected = next;
        if changed {
            self.reset_selection_context();
        }
    }

    pub(crate) fn selected_view(&self) -> Option<&ProjectView> {
        self.projects.get(self.selected)
    }

    /// The stop the OPEN answer overlay belongs to: the one `begin_answer` captured, re-found in
    /// the CURRENT selection so a shorter option list cannot outlive its cursor.
    ///
    /// `render_answer`, the option cursor in `keys.rs` and `submit_answer` ALL read this one
    /// lookup, because the alternative was measured: the renderer drew `stops.first()` while the
    /// other two targeted the captured id, so a tick that retired the captured stop put a SIBLING's
    /// question over the old draft and the reply typed against it was refused and thrown away. Any
    /// new reader goes through here too. → `docs/decisions.md`.
    ///
    /// The `None` arm is unreachable in production — every path into `UiMode::Answering` sets the
    /// id — and exists only for the test sites that build the mode by hand. → [`App`]'s field.
    pub(crate) fn answering_stop(&self) -> Option<&state::Stop> {
        let view = self.selected_view()?;
        match self.answering_stop_id.as_deref() {
            Some(id) => view.stops.iter().find(|stop| stop.id == id),
            None => view.stops.first(),
        }
    }

    pub(crate) fn move_sel(&mut self, delta: isize) {
        if self.projects.is_empty() {
            return;
        }
        // Any explicit navigation cancels a pending auto-open, even at a list boundary: the human
        // took control of focus and must not be pulled into a session by an older arm.
        self.disarm();
        let n = self.projects.len() as isize;
        let next = (self.selected as isize + delta).clamp(0, n - 1) as usize;
        self.select_project_index(next);
    }
}

pub(crate) fn session_work_summary(entry: &ProjectEntry, paths: &ProjectPaths) -> Option<String> {
    entry
        .task_title
        .clone()
        .or_else(|| {
            std::fs::read_to_string(paths.brief())
                .ok()
                .as_deref()
                .and_then(intent_title)
        })
        .or_else(|| entry.initial_prompt.as_deref().and_then(intent_title))
}

/// Whether a visibly working pane OUTRANKS this row's recorded posture.
///
/// A FROZEN LEDGER DOES NOT OUTRANK A WORKING AGENT. On a row pmd does not drive, nothing advances
/// the ledger or the needs-you marker, so a question already settled in the terminal would keep
/// `needs you` on a row whose agent is plainly mid-turn, and a quiet ledger would keep `idle`
/// through a whole turn. The STOP ITSELF STAYS in `v.stops` — only the claim changes.
///
/// `docs/SPEC.md` requires this: "a working terminal therefore sets the state that the dashboard
/// shows".
///
/// EVERY OTHER POSTURE IS LEFT ALONE. `Running` and `Monitoring` exist only on a row pmd drives,
/// which the first test excludes, and `Working` is already the answer.
/// → `docs/decisions.md`, "the word follows the pane the glyph follows".
fn live_work_outranks_the_record(v: &ProjectView) -> bool {
    !agent_manager::daemon::pmd_drives_row(v.mode, v.tier)
        && (v.posture.needs_attention() || v.posture == Posture::Fresh)
        && dashboard_pane_is_working(v)
}

/// Whether THIS LAYER sees the pane as working, by the reading [`display::status_category`]'s own
/// undriven arms use — so the word and the glyph cannot disagree about one row.
///
/// `agent_working == None` IS WORKING HERE, and that is the whole subtlety. `refresh` runs a
/// multi-frame stability gate, so `None` means "live, and not yet CONFIRMED idle" — a turn must not
/// read idle while the gate waits for its frames. Demanding `Some(true)` is what drew `idle` beside
/// a CORRECT filled glyph on a working session, reported by the human on their own fleet.
///
/// NOT SHARED WITH THE SESSION LISTING, whose `None` means the OPPOSITE: it survived one short
/// recheck that found no movement. `pmtui-codex` measured a first attempt that shared one predicate
/// — a quiet Standard pane with an open Publish stop crossed as `working`, `needs_you: false`, and
/// the far board put it in Pending. One field, two producers, two meanings.
///
/// A FAR ROW IS ITS HOST'S TO SEE, so not-known is not working there: `refresh` blanks a stale
/// host's rows to `None` for exactly that reason.
fn dashboard_pane_is_working(v: &ProjectView) -> bool {
    if v.host.is_some() {
        v.agent_working == Some(true)
    } else {
        v.session_live && v.agent_working != Some(false)
    }
}

#[cfg(test)]
mod tests;
