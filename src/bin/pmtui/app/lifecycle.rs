//! Starting, stopping and ending a session: `p` pauses it, Enter on a paused row
//! resumes it, `r` restarts its agent, `d` closes it. One module because they share
//! one rule — `registry.enabled` is what actually stops pmd, so its write ordering
//! against the tmux kill is what keeps a "paused" row from coming back to life.

use crate::*;

impl App {
    /// `p` — PAUSE: clear `registry.enabled` (what actually stops pmd) and kill the agent.
    ///
    /// Also writes `config.autonomy = Standard`, so a resumed session does not restart its own
    /// driving — `m` is the only key that does. Neither switch alone is enough; see
    /// docs/decisions.md, "`p` writes both switches".
    pub(crate) fn pause_session(&mut self) {
        // A REMOTE row is paused by the host that owns it, through its own `pmtui session`.
        if self.delegate_if_remote(&["--pause"]).is_remote() {
            return;
        }
        let Some(v) = self.selected_view() else {
            self.status = "p pauses a session (nothing is selected)".into();
            return;
        };
        let id = v.id.clone();
        // DECIDE from a plain read, then APPLY under the write lease — same split as
        // `resume_session`, and for the same reason: the refusals below bail without writing.
        // `unwrap_or_default` + `reg.save` was a lost update, and on a corrupt registry it blanked
        // every row and persisted that.
        let reg = match Registry::load(&self.registry_path) {
            Ok(reg) => reg,
            Err(e) => {
                self.status = format!("{id}: could not read the list ({e:#})");
                return;
            }
        };
        let Some(e) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list");
            self.refresh();
            return;
        };
        if !e.enabled {
            if !self.refuse_unstartable(e) {
                self.status = format!("{id} is already paused — Enter resumes it");
            }
            return;
        }
        let (root, session) = (e.root.clone(), session_name(&e.id, &e.root));
        // ONE IMPLEMENTATION, shared with `pmtui session --pause`. Both switches and the pane, in
        // that order — see `session_ops::pause`. The guards above and the status below stay here,
        // because they are this surface's; the three writes are not.
        let paused =
            crate::session_ops::pause(&self.registry_path, &root, &id, &session, &*self.agent_tmux);
        // The row IS paused (the registry write landed) whatever else failed, so each of these says
        // what did and did not happen rather than implying nothing changed. Autopilot is named
        // first when it is the part that went wrong: it is the half that would come back by itself.
        self.status = match paused {
            Err(why) => format!("{id}: could not pause ({})", why.message()),
            Ok(p) => match (p.dial, p.pane) {
                (Ok(()), Ok(())) => {
                    format!("{id} paused — autopilot off, agent stopped; Enter resumes")
                }
                (Ok(()), Err(err)) => format!("{id} paused, but its pane may still be up ({err})"),
                (Err(e), _) => {
                    format!("{id} paused, but autopilot could not be turned off ({e}) — m it off")
                }
            },
        };
        self.refresh();
    }

    /// Flip one row's `registry.enabled`, leaving every other row untouched.
    ///
    /// Read-modify-write on the whole file because that is the registry's only shape; a missing row
    /// is an error rather than a silent no-op, since both callers are reporting an outcome to the
    /// human and "done" over a row that is gone is the wrong answer.
    pub(crate) fn set_row_enabled(&self, id: &str, enabled: bool) -> Result<(), String> {
        // Through `Registry::update` (corrupt-safe): an unreadable registry now reports honestly
        // instead of reading as empty and claiming the row is "gone". Row-not-found is still an
        // error, checked after so a valid registry is never left half-updated.
        let mut found = false;
        Registry::update(&self.registry_path, |reg| {
            if let Some(e) = reg.projects.iter_mut().find(|p| p.id == id) {
                e.enabled = enabled;
                found = true;
            }
        })
        .map_err(|e| e.to_string())?;
        if found {
            Ok(())
        } else {
            Err(format!("{id} is gone from the list"))
        }
    }

    /// Enter on a paused row — bring the session back, for the human to drive.
    ///
    /// Re-enabling is the whole of it. Nothing here restores a tier, and since `pause_session` turns
    /// autopilot off, in practice this always lands on Standard: the session is back, attachable and
    /// unchanged, and NOTHING is driving it until `m`. That is the user's design — *"only when i
    /// press m again, then it start again"* — so the status names `m` rather than leaving the human
    /// to wonder why a resumed session is sitting still.
    ///
    /// The tier is still READ rather than assumed, because `enabled:false` is reachable without `p`
    /// (`d`'s confirm path, an out-of-band registry edit), and resuming one of those must honour
    /// whatever dial it actually carries. `ensure_daemon` runs only if that read says Autopilot:
    /// starting a daemon "for" a Standard row would drive every OTHER enabled project while doing
    /// nothing here.
    pub(crate) fn resume_session(&mut self, id: &str, root: &Path) {
        // DECIDE from a plain read, then APPLY under the write lease. The refusals below need the
        // row's fields and must be able to bail without writing, which `Registry::update`'s
        // closure cannot do — so the decision reads, and only the one-field mutation runs locked.
        // (The previous shape mutated the loaded copy and saved it: a lost update, and
        // `unwrap_or_default` turned a corrupt registry into an empty one it then persisted.)
        let reg = match Registry::load(&self.registry_path) {
            Ok(reg) => reg,
            Err(e) => {
                self.status = format!("{id}: could not read the list ({e:#})");
                return;
            }
        };
        let Some(e) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list");
            self.refresh();
            return;
        };
        if self.refuse_unstartable(e) {
            return;
        }
        let (engine, mode, worker_model) = (
            e.engine.unwrap_or(Engine::Claude),
            e.mode,
            e.worker_model.clone(),
        );
        if let Err(err) = Registry::update(&self.registry_path, |reg| {
            if let Some(e) = reg.projects.iter_mut().find(|p| p.id == id) {
                e.enabled = true;
            }
        }) {
            self.status = format!("{id}: could not resume ({err})");
            return;
        }
        // Read the tier back from the per-session config — the dial as it stood when the session was
        // paused, which pause deliberately did not touch.
        let tier = state::read_json::<Config>(&ProjectPaths::for_session(root, id).config())
            .map(|c| c.autonomy)
            .unwrap_or(Tier::Standard);
        // AND START IT. `pause_session` KILLS the agent (*"Pause can stop the current session or
        // autopilot, then kill claude/codex so it is not running"*), so re-enabling the row on its own
        // left a session with nothing running in it — and on Standard nothing ever would. User: *"enter
        // after press p to pause … it should start the session and render it immediately"*.
        self.status = if tier == Tier::Autopilot {
            format!("{id} resumed on Autopilot; {}", self.ensure_daemon())
        } else {
            let started = self
                .start_after_lifecycle_key(id, root, engine, mode, worker_model.as_deref())
                .unwrap_or_default();
            format!("{id} resumed{started} — you drive it; m starts autopilot")
        };
        self.restart_daemon_watch();
        self.refresh();
    }

    /// `r` — offer to restart the selected row's agent.
    ///
    /// Always a CONFIRM: a restart throws away whatever turn the agent is mid-way
    /// through, and `r` sits one key from `d`.
    pub(crate) fn begin_restart(&mut self) {
        // NOT refused for a remote row any more: the confirmation is local, and `restart_agent`
        // delegates to `pmtui session --restart` on the host that owns the row — which runs the
        // same `session_ops::restart` this dashboard runs for a local one.
        let Some(target) = self.confirm_target() else {
            self.status = "r restarts a session's agent (nothing is selected)".into();
            return;
        };
        let (host, id, session) = match target {
            crate::app::remote_ops::ConfirmTarget::Gone(id) => {
                self.status = format!("{id} is gone from the list");
                self.refresh();
                return;
            }
            crate::app::remote_ops::ConfirmTarget::Local { id, session } => (None, id, session),
            crate::app::remote_ops::ConfirmTarget::Remote { host, id, session } => {
                (Some(host), id, session)
            }
        };
        self.mode = UiMode::Confirming {
            host,
            session,
            id,
            what: Confirmable::Restart,
        };
    }

    /// Restart the selected project terminal without changing its tier.
    ///
    /// THE ACTION IS `session_ops::restart`, shared with `pmtui session --restart` so a remote row
    /// is restarted by exactly this logic running on the host that owns it. What stays here is
    /// what only a dashboard can do: cycle pmd for a driven row — it may START one, which a CLI
    /// acting on somebody else's machine may not — plus the status line and the refresh.
    ///
    /// For an Autopilot row pmd is stopped first so it cannot nudge or relaunch during teardown,
    /// then started again before the core runs, which is also how this satisfies the core's
    /// "nothing would bring it back" refusal.
    pub(crate) fn restart_agent(&mut self, key: &RowKey) {
        self.mode = UiMode::Normal;
        // A REMOTE ROW IS RESTARTED BY ITS OWN HOST, which has the driver, the pmd and the
        // conversation. Above the local registry read below, because a remote row is not in it.
        let id = key.1.as_str();
        if self.delegate_for_id(key, &["--restart"]).is_remote() {
            self.refresh();
            return;
        }
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(entry) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list — nothing restarted");
            self.refresh();
            return;
        };
        let (root, mode) = (entry.root.clone(), entry.mode);
        let session = session_name(&entry.id, &entry.root);
        let tier = state::read_json::<Config>(&ProjectPaths::for_session(&root, id).config())
            .map(|c| c.autonomy)
            .unwrap_or(Tier::Standard);
        let cycle_daemon = agent_manager::daemon::pmd_drives_row(mode, Some(tier));

        // ---- the half only a dashboard has: pmd ----------------------------------------
        self.restart_daemon_watch();
        let daemon_before = cycle_daemon.then(|| self.daemon_live());
        let stopped = cycle_daemon && self.stop_daemon();
        if cycle_daemon && !stopped && daemon_before != Some(DaemonLive::Down) {
            let daemon = self.ensure_daemon();
            self.restart_daemon_watch();
            self.status = format!("{id}: could not stop pmd; agent left unchanged; {daemon}");
            self.refresh();
            return;
        }
        // BACK UP BEFORE THE CORE RUNS, because a driven row's relaunch is pmd's: the core refuses
        // outright when nothing would read its wake request.
        let daemon = cycle_daemon.then(|| self.ensure_daemon());
        let pmd_ready = daemon.as_ref().is_none_or(|d| d.is_up());

        let outcome = crate::session_ops::restart(crate::session_ops::RestartRequest {
            reg_path: &self.registry_path,
            root: &root,
            id,
            session: &session,
            driver: &*self.agent_tmux,
            pmtui_bin: self.pmtui_bin.as_deref().unwrap_or(Path::new("pmtui")),
            claude_home: self.claude_home.as_deref(),
            pmd_ready,
        });
        // Without this the cached sample would report the daemon we just cycled for up to
        // `DAEMON_PROBE_TTL`, so the header would lie about it for a few seconds.
        self.restart_daemon_watch();
        self.status = match outcome {
            Err(refusal) => refusal.message().to_string(),
            Ok(restarted) => {
                let started = match &restarted.started {
                    // pmd's launch. `stop_daemon` reports whether a daemon was actually there to
                    // stop — the difference between "restarted" and "started for the first time".
                    None if stopped => " — pmd stopped, pane ended, pmd restarting it".to_string(),
                    None => " — agent stopped (pmd was not running), pmd restarting it".to_string(),
                    Some(crate::app::StandardStart::Running) => {
                        self.initial_message_retries.remove(id);
                        " and started it (Enter attaches)".to_string()
                    }
                    Some(crate::app::StandardStart::RunningWithWarning(why)) => {
                        self.initial_message_retries.remove(id);
                        format!(" and started it, but {why}")
                    }
                    Some(crate::app::StandardStart::NotStarted(why)) => {
                        format!(" but could not start it: {why}")
                    }
                };
                let daemon = match &daemon {
                    Some(d) => format!("; {d}"),
                    None => String::new(),
                };
                match restarted.outcome() {
                    Ok(_) => format!("{id} restarted{started}{daemon}"),
                    Err(why) => format!("{id}: {}{daemon}", why.message()),
                }
            }
        };
        self.refresh();
    }

    /// `d` on the selected project. Closing an agent-loop row IS the only "done"
    /// (design: the human closes/deletes). Closing a running agent is significant, so
    /// it first asks for confirmation so a running agent isn't fat-fingered away.
    pub(crate) fn begin_delete(&mut self) {
        // NOT refused for a remote row: `d` confirms locally — the human deciding is the whole
        // point — and `remove_project` delegates the removal to the host that owns the session.
        // Same silent dead end `request_attach` and `cycle_tier` had: `d` on an empty
        // list must say why nothing happened.
        let Some(target) = self.confirm_target() else {
            self.status = "d closes a session (nothing is selected)".into();
            return;
        };
        let (host, id, session) = match target {
            // The status was here already; the `refresh()` was not, which left the
            // stale row on screen for `d` to refuse again forever. Every other handler
            // that finds a row gone (`cycle_tier`, `request_attach`, `selected_brief`,
            // `remove_project`) drops it — this one now agrees.
            crate::app::remote_ops::ConfirmTarget::Gone(id) => {
                self.status = format!("{id} is gone from the list");
                self.refresh();
                return;
            }
            crate::app::remote_ops::ConfirmTarget::Local { id, session } => (None, id, session),
            crate::app::remote_ops::ConfirmTarget::Remote { host, id, session } => {
                (Some(host), id, session)
            }
        };
        // Route the unified project terminal through a confirm gate so a running
        // agent is not removed by an accidental keypress.
        self.mode = UiMode::Confirming {
            host,
            id,
            session,
            what: Confirmable::Remove,
        };
    }

    /// `a` — gate applying a finished job's commit behind a confirmation.
    ///
    /// Refuses out loud rather than silently: a chat row has no commit, a job that ran outside a
    /// repository has none either, and one that committed nothing has nothing to bring over. Each of
    /// those is a different sentence, because "nothing happened" is the one answer a key must never give.
    pub(crate) fn begin_apply(&mut self) {
        let Some(v) = self.selected_view() else {
            self.status = "a applies a finished job's commit (nothing is selected)".into();
            return;
        };
        if !v.job {
            self.status = format!("{} is not a job; a applies a job's commit", v.id);
            return;
        }
        let (id, commit, branch) = (v.id.clone(), v.job_commit.clone(), v.job_branch.clone());
        let Some(commit) = commit else {
            self.status = match branch {
                Some(branch) => format!("{id} committed nothing on {branch}"),
                None => format!("{id} has no worktree of its own, so there is nothing to apply"),
            };
            return;
        };
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(entry) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list");
            self.refresh();
            return;
        };
        self.status = format!(
            "apply {} (up to {}) onto this checkout?",
            branch.unwrap_or_default(),
            &commit[..commit.len().min(8)],
        );
        self.mode = UiMode::Confirming {
            // `a` is local by construction: `remote_view` pins `job: false`, and this path needs a
            // job row that committed in its own worktree.
            host: None,
            id,
            session: session_name(&entry.id, &entry.root),
            what: Confirmable::Apply,
        };
    }

    /// Cherry-pick one job's whole branch onto its project's own checkout.
    ///
    /// The row is KEPT either way. A successful apply still leaves a job for a human to look at and clear
    /// with `d`, because they may want the log, and a conflict leaves the checkout exactly as it was with
    /// the conflict named — this is the human's working tree, so nothing here resolves anything for them.
    pub(crate) fn apply_job_commit(&mut self, id: &str) {
        self.mode = UiMode::Normal;
        let reg = Registry::load(&self.registry_path).unwrap_or_default();
        let Some(row) = reg.projects.iter().find(|p| p.id == id) else {
            self.status = format!("{id} is gone from the list");
            self.refresh();
            return;
        };
        // The worktree is kept, not just its `JobWork`: `base` is the other end of the range
        // `integrate` applies, and picking only the tip left earlier commits behind while the
        // message below named the whole branch's file count.
        let Some(worktree) = job_worktree(row) else {
            self.status = format!("{id} has no worktree of its own, so there is nothing to apply");
            return;
        };
        let work = agent_manager::worktree::collect(&worktree);
        let Some(commit) = work.commit.as_deref() else {
            self.status = format!("{id} committed nothing on {}", work.branch);
            return;
        };
        let short = &commit[..commit.len().min(8)];
        self.status = match agent_manager::worktree::integrate(&row.root, &worktree.base, commit) {
            agent_manager::worktree::Integration::Applied(head) => {
                format!(
                    "applied {} \u{2014} this checkout is now {} ({} files)",
                    work.branch,
                    &head[..head.len().min(8)],
                    work.touched.len()
                )
            }
            agent_manager::worktree::Integration::Conflicted(why) => format!(
                "{short} conflicts with this checkout, which is unchanged \u{2014} {}",
                why.lines().next().unwrap_or_default().trim()
            ),
            agent_manager::worktree::Integration::Refused(why) => {
                format!(
                    "{short} was not applied \u{2014} {}",
                    why.lines().next().unwrap_or_default().trim()
                )
            }
        };
        self.record_status();
        self.refresh();
    }

    /// Kill the tmux session (best-effort — it may already be dead), drop the registry entry,
    /// and delete that session's own state. The project's source files are never touched, and
    /// neither is any sibling session's state: `.project-state/` itself goes only when nothing
    /// is left in it (see [`App::tidy_empty_state_dirs`]).
    pub(crate) fn remove_project(&mut self, key: &RowKey, session: &str) {
        // THE ACTION ITSELF LIVES IN `session_ops`, shared with `pmtui session --remove` so a
        // remote row is closed by exactly this logic running on the host that owns it. What stays
        // here is the dashboard's own half: the drafts, the status line, the mode and the refresh.
        //
        // A REMOTE row is closed by its own host, through `pmtui session --remove --yes`. The
        // confirmation already happened locally, which is what `--yes` is asserting on its behalf.
        let id = key.1.as_str();
        match self.delegate_for_id(key, &["--remove", "--yes"]) {
            // THE DRAFT GOES ONLY WITH THE SESSION. A refusal wrote nothing on either machine, so
            // clearing it there deleted prose the human typed for a session that still exists —
            // and said so under a status line reporting that nothing happened.
            // NOT `initial_message_retries`: it is keyed by bare id and holds only LOCAL launches
            // (written by the create form, consumed by `Enter`), so clearing it here made closing
            // the REMOTE row forget the local namesake's un-submitted first Message.
            crate::app::Delegation::Sent => {
                self.message_drafts.remove(key);
                self.mode = UiMode::Normal;
                self.refresh();
                return;
            }
            crate::app::Delegation::Refused => {
                self.mode = UiMode::Normal;
                self.refresh();
                return;
            }
            crate::app::Delegation::Local => {}
        }
        match crate::session_ops::remove(&self.registry_path, id, session, self.agent_tmux.as_ref())
        {
            Ok(done) => {
                for warning in &done.warnings {
                    self.log_line(&format!("spawn: {warning}"));
                }
                self.message_drafts.remove(key);
                self.initial_message_retries.remove(id);
                self.status = if done.state_kept {
                    format!("removed {id} — its state is kept (uncommitted work)")
                } else {
                    format!("removed {id}")
                };
            }
            Err(why) => {
                // A row already gone is not a failure to report as one: the human asked for it to
                // be absent and it is. `refresh` below drops the stale row from the screen.
                self.message_drafts.remove(key);
                self.initial_message_retries.remove(id);
                self.status = why.message().to_string();
            }
        }
        self.mode = UiMode::Normal;
        self.refresh();
    }
}
