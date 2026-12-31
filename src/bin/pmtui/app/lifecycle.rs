//! Starting, stopping and ending a session: `p` pauses it, Enter on a paused row
//! resumes it, `r` restarts its agent, `d` closes it. One module because they share
//! one rule — `registry.enabled` is what actually stops pmd, so its write ordering
//! against the tmux kill is what keeps a "paused" row from coming back to life.

use crate::*;

use crate::app::naming::lead_with_name;
use agent_manager::registry::LaunchKind;

impl App {
    /// `p` — PAUSE: clear `registry.enabled` (what actually stops pmd) and kill the agent.
    ///
    /// Also writes `config.autonomy = Standard`, so a resumed session does not restart its own
    /// driving — `m` is the only key that does. Neither switch alone is enough; see
    /// docs/decisions.md, "`p` writes both switches".
    pub(crate) fn pause_session(&mut self) {
        // A JOB IS NOT PAUSED, local or far: its host's `session --pause` refuses one, and a local
        // pause killed a running job and left it reading as finished. `d` cancels a job.
        if self.refuse_if_job() {
            return;
        }
        // WHY THERE IS NO LOCAL "already paused" SHORTCUT FOR A FAR ROW. One was added on
        // 2026-12-31 and REVERTED the same day: the view is a snapshot, so after a successful
        // resume it still reads `enabled: false` until the next poll, and `p` refused a pause the
        // human could then not perform at all. `session_ops::set_enabled` already answers
        // `Done::AlreadyThere` — a documented SUCCESS — so the far host is both authoritative and
        // never stale. One round trip is the price of a correct answer.
        // → `docs/decisions.md`, "already paused is not a far write", and its reversal.
        // A REMOTE row is paused by the host that owns it, through its own `pmtui session`.
        if self.dispatch_if_remote(&["--pause"]).is_remote() {
            return;
        }
        let Some(v) = self.selected_view() else {
            self.status = "p pauses a session (nothing is selected)".into();
            return;
        };
        let id = v.id.clone();
        let name = v.label().to_string();
        // DECIDE from a plain read, then APPLY under the write lease — same split as
        // `resume_session`, and for the same reason: the refusals below bail without writing.
        // `unwrap_or_default` + `reg.save` was a lost update, and on a corrupt registry it blanked
        // every row and persisted that.
        let reg = match Registry::load(&self.registry_path) {
            Ok(reg) => reg,
            Err(e) => {
                self.status = format!("{name}: could not read the list ({e:#})");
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
                self.status = format!("{name} is already paused — Enter resumes it");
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
            Err(why) => format!("{name}: could not pause ({})", why.message()),
            Ok(p) => match (p.dial, p.pane) {
                (Ok(()), Ok(())) => {
                    format!("{name} paused — autopilot off, agent stopped; Enter resumes")
                }
                (Ok(()), Err(err)) => {
                    format!("{name} paused, but its pane may still be up ({err})")
                }
                (Err(e), _) => {
                    format!("{name} paused, but autopilot could not be turned off ({e}) — m it off")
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

    /// `Enter` on a paused row: enable it AND start its agent.
    ///
    /// FOLDED ONTO `session_ops::resume`, the way `restart_agent` is folded onto
    /// `session_ops::restart`. Two implementations is how this drifted in the first place: the
    /// local path always started the agent and the delegated `--resume` was `set_enabled(true)`
    /// alone, so a paused REMOTE row came back enabled with a dead pane and only a walk to its
    /// host fixed it. What stays here is the dashboard's own half — it may START a pmd, because a
    /// human pressed a key on this machine, which a CLI on somebody else's may not.
    ///
    /// THE TIER IS READ BEFORE THE DAEMON IS TOUCHED. `enabled:false` is reachable without `p`
    /// (`d`'s confirm path, an out-of-band registry edit), and `ensure_daemon` is not a probe —
    /// it SPAWNS a detached pmd and takes the machine-global owner lease. Starting one "for" a
    /// Standard row would drive every OTHER enabled project while doing nothing here, and leave a
    /// daemon where the project deliberately has none. `restart_agent` obeys the same rule three
    /// lines away (`cycle_daemon.then(..)`); folding this function on dropped it, because the gate
    /// lived in the CALLER rather than in the helper. See `docs/decisions.md`.
    pub(crate) fn resume_session(&mut self, id: &str, root: &Path) {
        // The dial as it stands, from the session's own config — the same read `session_ops::resume`
        // makes, done here too because only the ANSWER to "may I start a pmd" belongs to the
        // dashboard.
        let driven = agent_manager::daemon::pmd_drives_row(
            Mode::AgentLoop,
            Some(
                state::read_json::<Config>(&ProjectPaths::for_session(root, id).config())
                    .map(|c| c.autonomy)
                    .unwrap_or(Tier::Standard),
            ),
        );
        let daemon = driven.then(|| self.ensure_daemon());
        // `is_up()`, NOT the lease: `spawn_daemon_from` returns `Started` the instant `spawn`
        // returns, before the child has flocked anything, so a lease read says "no pmd" about the
        // one this dashboard just launched — and the human was told to start the thing that had
        // just been started. `restart_agent` uses the same predicate.
        let pmd_ready = daemon.as_ref().is_none_or(|d| d.is_up());
        let outcome = crate::session_ops::resume(crate::session_ops::ResumeRequest {
            reg_path: &self.registry_path,
            root,
            id,
            driver: &*self.agent_tmux,
            pmtui_bin: self.pmtui_bin.as_deref().unwrap_or(Path::new("pmtui")),
            claude_home: self.claude_home.as_deref(),
            pmd_ready,
        });
        // THE WORDING IS THE DASHBOARD'S, phrased like `restart_agent`'s: a human needs to know
        // both that the row came back AND whether its agent is running, because those were two
        // different outcomes for the whole life of this bug. `session_ops` messages already name
        // the session, so there is no `{id}:` prefix to double it.
        self.status = self.resume_status(id, outcome, daemon.as_ref());
        self.restart_daemon_watch();
        self.refresh();
    }

    /// The status line a resume leaves, EXTRACTED so every arm is reachable by a test.
    ///
    /// Inline, three of these arms were dead to the whole suite — review proved it by replacing
    /// their bodies with `unreachable!()` and watching 1371 tests still pass. The warning arm also
    /// performs a side effect (clearing the un-submitted first Message), so "covered by a test of
    /// `Resumed::outcome`" was not the same claim. `standard_start_status` is extracted for the
    /// same reason. See `docs/decisions.md`.
    pub(crate) fn resume_status(
        &mut self,
        id: &str,
        outcome: Result<crate::session_ops::Resumed, crate::session_ops::Refusal>,
        daemon: Option<&crate::app::DaemonEnsure>,
    ) -> String {
        // `resume_session` is reached only for a LOCAL row; a remote one is delegated.
        let name = self.shown_name(None, id);
        match outcome {
            // A refusal from `start_refusal` is ALREADY a whole sentence naming the session
            // ("kid is still being created by a spawn request"); a lease or IO error is not. So
            // the prefix is added only when the message does not already name the row, rather
            // than printing "could not resume kid: kid is ...".
            Err(why) if why.message().starts_with(id) => lead_with_name(why.message(), id, &name),
            Err(why) => format!("could not resume {name}: {}", why.message()),
            Ok(resumed) => {
                let started = match &resumed.started {
                    // A LIVE AGENT, left alone — read from its own field rather than inferred
                    // from `started: None`, which means "pmd owns the launch".
                    None if resumed.already_running => {
                        " — its agent was already running".to_string()
                    }
                    None => match daemon {
                        Some(d) => format!(" on Autopilot; {d}"),
                        // Driven but no daemon fragment: `woken` carries the refusal below.
                        None => " on Autopilot".to_string(),
                    },
                    Some(crate::app::StandardStart::Running) => {
                        self.initial_message_retries.remove(id);
                        " and started it (Enter attaches) — you drive it; m starts autopilot"
                            .to_string()
                    }
                    Some(crate::app::StandardStart::RunningWithWarning(why)) => {
                        self.initial_message_retries.remove(id);
                        format!(" and started it, but {why}")
                    }
                    Some(crate::app::StandardStart::NotStarted(why)) => {
                        format!(" but could not start it: {why}")
                    }
                };
                match resumed.woken {
                    Err(why) => lead_with_name(&why, id, &name),
                    Ok(()) => format!("{name} resumed{started}"),
                }
            }
        }
    }

    /// `r` — offer to restart the selected row's agent.
    ///
    /// Always a CONFIRM: a restart throws away whatever turn the agent is mid-way
    /// through, and `r` sits one key from `d`.
    pub(crate) fn begin_restart(&mut self) {
        if self.refuse_if_job() {
            return;
        }
        // NOT refused for a remote row any more: the confirmation is local, and `restart_agent`
        // delegates to `pmtui session --restart` on the host that owns the row — which runs the
        // same `session_ops::restart` this dashboard runs for a local one.
        let Some(target) = self.confirm_target() else {
            self.status = "r restarts a session's agent (nothing is selected)".into();
            return;
        };
        let (host, id, session, instance) = match target {
            crate::app::remote_ops::ConfirmTarget::Gone(id) => {
                self.status = format!("{id} is gone from the list");
                self.refresh();
                return;
            }
            crate::app::remote_ops::ConfirmTarget::Local {
                id,
                session,
                instance,
            } => (None, id, session, instance),
            crate::app::remote_ops::ConfirmTarget::Remote {
                host,
                id,
                session,
                instance,
            } => (Some(host), id, session, instance),
        };
        self.mode = UiMode::Confirming {
            host,
            session,
            id,
            instance,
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
        // `--start-pmd` ONLY FOR A ROW PMD DRIVES: its relaunch is pmd's, and the far side refuses
        // before ending the pane when none runs. A Standard restart needs none.
        let driven = self.projects.iter().any(|v| {
            v.host == key.0
                && v.id == key.1
                && v.enabled
                && agent_manager::daemon::pmd_drives_row(v.mode, v.tier)
        });
        let verb: &[&str] = if driven {
            &["--restart", "--start-pmd"]
        } else {
            &["--restart"]
        };
        // DISPATCHED: a restart's answer only reports, and the per-session gate is what stops a
        // SECOND restart while one is out — which matters here more than for a reporting verb,
        // because a repeated `--restart` can stop the REPLACEMENT the first one started.
        // → `docs/decisions.md`, "an inline verb must not overtake a dispatched one".
        // `is_remote()` IS TRUE FOR A REFUSAL TOO, which is the whole reason it exists: a refused
        // remote row must not fall through to the local path, where `r` would find this registry's
        // namesake and restart THAT. A separate `Refused` arm here was dead code — a mutation proved
        // it — and the guarantee is pinned by
        // `a_refused_remote_restart_does_not_restart_a_local_namesake`.
        if self.dispatch_for_id(key, verb).is_remote() {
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
        let name = self.shown_name(None, id);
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
            self.status = format!("{name}: could not stop pmd; agent left unchanged; {daemon}");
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
            Err(refusal) => lead_with_name(refusal.message(), id, &name),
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
                    Ok(_) => format!("{name} restarted{started}{daemon}"),
                    Err(why) => format!("{name}: {}{daemon}", why.message()),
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
        let (host, id, session, instance) = match target {
            // The status was here already; the `refresh()` was not, which left the
            // stale row on screen for `d` to refuse again forever. Every other handler
            // that finds a row gone (`cycle_tier`, `request_attach`, `selected_brief`,
            // `remove_project`) drops it — this one now agrees.
            crate::app::remote_ops::ConfirmTarget::Gone(id) => {
                self.status = format!("{id} is gone from the list");
                self.refresh();
                return;
            }
            crate::app::remote_ops::ConfirmTarget::Local {
                id,
                session,
                instance,
            } => (None, id, session, instance),
            crate::app::remote_ops::ConfirmTarget::Remote {
                host,
                id,
                session,
                instance,
            } => (Some(host), id, session, instance),
        };
        // Route the unified project terminal through a confirm gate so a running
        // agent is not removed by an accidental keypress.
        self.mode = UiMode::Confirming {
            host,
            id,
            session,
            instance,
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
            self.status = format!("{} is not a job; a applies a job's commit", v.label());
            return;
        }
        if let Some(why) = super::remote_ops::refusal(v, "applying a job's commit") {
            self.status = why;
            return;
        }
        let (id, commit, branch) = (v.id.clone(), v.job_commit.clone(), v.job_branch.clone());
        let name = v.label().to_string();
        let Some(commit) = commit else {
            self.status = match branch {
                Some(branch) => format!("{name} committed nothing on {branch}"),
                None => format!("{name} has no worktree of its own, so there is nothing to apply"),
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
            // `a` ENDS NOTHING. It cherry-picks a finished job's commit onto this checkout, so a
            // row replaced under the confirmation changes which commit is offered, not whether
            // something live is destroyed — and the guarded verbs are the ones that destroy.
            instance: None,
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
        // `a` is local by construction (see `begin_apply`).
        let name = self.shown_name(None, id);
        let Some(worktree) = job_worktree(row) else {
            self.status =
                format!("{name} has no worktree of its own, so there is nothing to apply");
            return;
        };
        let work = agent_manager::worktree::collect(&worktree);
        let Some(commit) = work.commit.as_deref() else {
            self.status = format!("{name} committed nothing on {}", work.branch);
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
    /// Stamp an instance token onto every local row that has none, once, at startup.
    ///
    /// SILENT WHEN THERE IS NOTHING TO DO, and silent when it succeeds: a person who has never
    /// heard of row identity should not be told their registry was migrated. Only a FAILURE
    /// reaches the status line, and it is not fatal — the guarded verbs name what is missing when
    /// one of them is reached, so a dashboard that could not stamp is still a usable dashboard.
    ///
    /// THIS MACHINE'S REGISTRY ONLY. One pmtui owns one registry, and a far host stamps its own
    /// when its own dashboard starts, or through the same operation run headless there.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    pub(crate) fn stamp_row_identities(&mut self) {
        let stamped = Registry::lease(&self.registry_path)
            .map_err(|e| e.to_string())
            .and_then(|lease| lease.migrate_instance_ids().map_err(|e| e.to_string()));
        match stamped {
            Ok(0) => {}
            Ok(n) => self.log_line(&format!("registry: gave {n} row(s) an instance id")),
            Err(why) => {
                self.status = format!("could not give this registry's rows an instance id: {why}");
            }
        }
    }

    pub(crate) fn remove_project(&mut self, key: &RowKey, session: &str, instance: Option<&str>) {
        // THE ACTION ITSELF LIVES IN `session_ops`, shared with `pmtui session --remove` so a
        // remote row is closed by exactly this logic running on the host that owns it. What stays
        // here is the dashboard's own half: the drafts, the status line, the mode and the refresh.
        //
        // A REMOTE row is closed by its own host, through `pmtui session --remove --yes`. The
        // confirmation already happened locally, which is what `--yes` is asserting on its behalf.
        let id = key.1.as_str();
        // THE CONFIRMATION'S OWN TOKEN, OR A REFUSAL — never a dispatch without one. This sits
        // ABOVE the remote arm because it is a statement about what the human confirmed, which is
        // true on either machine; every machine-specific gate still sits below.
        //
        // The case `session_ops` cannot see: a confirmation that captured NOTHING. Down there a
        // caller with nothing to compare passes `None`, which is indistinguishable from asking for
        // no guard at all, so only this side can tell the difference.
        //
        // A REMOTE ROW DOES NOT GET TO ASK THE SNAPSHOT. For a LOCAL row
        // `row_carries_an_instance` reads the registry, which is current and authoritative, so an
        // unstamped local row still closes — that is what keeps the startup stamp a convenience
        // rather than a flag day (`removing_a_row_that_carries_no_instance_still_works`). For a FAR
        // row it reads the board's SNAPSHOT, which is a cache: "this row carries no token" is also
        // what it says about a row whose replacement it has not polled yet.
        // `pmtui-codex` drove the consequence against a real target registry on 2026-12-31 — a
        // fresh tokenized `alpha` owning the address, the captured token absent, and the
        // REPLACEMENT removed with `remaining=0`. `remote_instance_id`'s doc already stated the
        // rule this now keeps: `None` is a real answer and never a reason to proceed unguarded.
        // → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
        if instance.is_none() && (key.0.is_some() || self.row_carries_an_instance(key)) {
            self.status = format!(
                "{} was opened without an instance id, so nothing was removed — reopen the \
                 confirmation to review the session now at that name",
                self.sentence_name(key.0.as_deref(), id)
            );
            self.mode = UiMode::Normal;
            self.refresh();
            return;
        }
        let mut argv: Vec<&str> = vec!["--remove", "--yes"];
        if let Some(token) = instance {
            argv.extend_from_slice(&["--expect-instance", token]);
        }
        match self.dispatch_removal(key, &argv) {
            // A DISPATCHED REMOVAL HAS NOT HAPPENED, so the draft stays here. `WriteSlot::
            // clear_draft_on_success` carries the decision to the drain, which retires the draft
            // only on the far host's own `applied: true`. A refusal, a contended lease or a lost
            // ssh all leave the session alive, and the prose a human typed for it with them.
            // → `docs/decisions.md`, "a dispatched removal retires its draft in the drain, not at
            // the call".
            crate::app::Delegation::Dispatched | crate::app::Delegation::Refused => {
                self.mode = UiMode::Normal;
                self.refresh();
                return;
            }
            crate::app::Delegation::Local => {}
        }
        let name = self.shown_name(None, id);
        // AN EARLY-OUT, NOT THE GATE. `session_ops::remove` holds the lease across the removal and
        // fails closed on its OWN read, so this read may be stale or unreadable without opening a
        // hole: the worst it can do is let a job reach `remove`, which then takes the lease or
        // refuses. What it buys is this row's name in the refusal and, above all, the human's
        // un-sent draft, which the `Err` arm below would clear for a removal that changed nothing.
        // It also takes the broker role, so a dashboard that removes a job keeps brokering.
        let found = Registry::load(&self.registry_path)
            .ok()
            .and_then(|reg| reg.projects.into_iter().find(|row| row.id == id));
        let is_job = found.as_ref().is_some_and(|row| {
            row.launch
                .as_ref()
                .is_some_and(|launch| launch.kind == LaunchKind::Job)
        });
        if is_job && !self.take_broker_role() {
            self.status = format!(
                "could not remove {name}: this pmtui does not hold the spawn-broker lock, so the \
                 one that does (`pmtui broker` or another dashboard) may be finishing it \u{2014} \
                 stop that one, then remove again"
            );
            self.mode = UiMode::Normal;
            return;
        }
        // ON THE ROW'S OWN SERVER. A scheduled job runs on the one pmtui owns for jobs, and
        // `reach_for_removal` refuses a socket that is not the asking driver's — a rule about a
        // server ANOTHER pmtui owns, which this is not. Every guard below it still applies: the
        // kill is still bound to the identity the row recorded.
        // → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and the done
        // signal is not evidence".
        let own_server = found
            .as_ref()
            .and_then(|row| self.scheduled_job_server(row));
        // NO VOUCH FROM A KEYPRESS. `--launched-on` asserts which tmux server a row with no record
        // of one ran on, and `d` is a confirmation that the human wants the row gone, not a claim
        // about where its child is. That row's refusal names the command that can say so.
        match crate::session_ops::remove(
            &self.registry_path,
            id,
            session,
            own_server.as_deref().unwrap_or(self.agent_tmux.as_ref()),
            None,
            instance,
            // WHETHER THE LEASE IS ACTUALLY HELD, not whether the read above called this a job: a
            // dashboard that already brokers holds it for every row, and asking `remove` to take
            // it again would make this process refuse itself.
            if self.is_spawn_broker() {
                crate::session_ops::Broker::Held
            } else {
                crate::session_ops::Broker::Take
            },
        ) {
            Ok(done) => {
                for warning in &done.warnings {
                    self.log_line(&format!("spawn: {warning}"));
                }
                self.message_drafts.remove(key);
                self.initial_message_retries.remove(id);
                self.status = if done.state_kept {
                    format!("removed {name} — its state is kept (uncommitted work)")
                } else {
                    format!("removed {name}")
                };
            }
            Err(why) => {
                // A row already gone is not a failure to report as one: the human asked for it to
                // be absent and it is. `refresh` below drops the stale row from the screen.
                //
                // EXCEPT WHEN THE REFUSAL IS ABOUT IDENTITY. Then the session the draft was typed
                // for still exists — it is this REMOVAL that did not happen — and a missing or
                // mismatched token is no authority to throw away prose a human wrote. The far path
                // already keeps it: a non-zero far exit returns `Refused`, whose arm above clears
                // nothing.
                // → `docs/decisions.md`, "a guarded verb compares a row instance, not a row
                // address".
                if !why.is_stale() {
                    self.message_drafts.remove(key);
                    self.initial_message_retries.remove(id);
                }
                self.status = lead_with_name(why.message(), id, &name);
            }
        }
        self.mode = UiMode::Normal;
        self.refresh();
    }
}
