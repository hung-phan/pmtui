use crate::*;

pub(crate) const FORK_IDENTITY_ATTEMPTS: usize = 150;

#[cfg(not(test))]
pub(crate) const FORK_IDENTITY_POLL: Duration = Duration::from_millis(100);

#[cfg(test)]
pub(crate) const FORK_IDENTITY_POLL: Duration = Duration::ZERO;

/// Gap between the two source captures that must agree before a live source counts as idle:
/// one dashboard tick, the spacing the row's own idle gate compares across.
#[cfg(not(test))]
pub(crate) const FORK_IDLE_RECHECK: Duration = Duration::from_millis(500);

#[cfg(test)]
pub(crate) const FORK_IDLE_RECHECK: Duration = Duration::ZERO;

/// The source terminal as observed under the source input lock.
pub(crate) enum SourceTerminal {
    /// No live process, so only the saved identity can name the conversation.
    Absent,
    /// Live, unattached, and stably idle at its prompt.
    Idle,
}

/// What one fork created once its row was staged. A failed fork removes exactly this.
pub(crate) struct StagedFork {
    pub(crate) child_id: String,
    pub(crate) root: PathBuf,
    pub(crate) session: String,
    pub(crate) paths: ProjectPaths,
}

/// Why `fork_selected` refuses this row before touching any file, or `None` when it may try. The
/// Board derives its `f` chip from this, so the lane never offers a fork the handler always refuses.
pub(crate) fn fork_refusal(view: &ProjectView) -> Option<String> {
    // A staged spawn has not launched: its spawn request owns the row's first start.
    if view.spawn_staged {
        return Some(staged_refusal(&view.id));
    }
    // A failed fork's leftover has no conversation of its own; a live terminal under it is the
    // unverified child, so branching it would copy a conversation nobody confirmed.
    // A job, local or far, has no conversation to branch.
    if view.job {
        return Some(job_refusal(&view.id));
    }
    if view.incomplete_fork {
        return Some(format!(
            "{} is an incomplete fork with no conversation - delete it with d",
            view.id
        ));
    }
    if view.human_attached {
        return Some(format!(
            "{}: a human is attached; fork after detaching",
            view.id
        ));
    }
    // BUSY MEANS THE HOST SAID SO, for a remote row. Its liveness flag cannot cross ssh, and its
    // turn-end signal is `None` for every Standard row and every non-Monitoring run — so a gate
    // reading "not known idle" refused `f` on nearly every remote row with a message no human
    // action clears. Measured on a real fleet: a PAUSED remote row answered "still working; fork
    // once it is idle". A remote source that is not positively working is handed to its host,
    // which runs the real two-capture idle check under its own `input.lock`.
    let busy = match view.host {
        Some(_) => view.agent_working == Some(true),
        None => view.session_live && view.agent_working != Some(false),
    };
    if busy {
        return Some(format!("{}: still working; fork once it is idle", view.id));
    }
    None
}

impl App {
    /// `f`: queue a fork of the selected session for the next frame, which draws the "forking"
    /// status before [`App::run_pending_fork`] blocks the dashboard on the child's identity. A
    /// refusal the row alone decides is reported now instead.
    pub(crate) fn request_fork(&mut self, return_to_board: bool) {
        let Some(view) = self.selected_view() else {
            self.status = "no session selected".into();
            return;
        };
        // THE VIEW-LEVEL REFUSAL FIRST, for either machine: it is computed from the listing, so a
        // remote source that is attached or mid-turn is refused here rather than after a round
        // trip. A remote fork is then performed BY ITS HOST — it reads that machine's pane under
        // that machine's input lock, and `fork_core` is the same code there.
        if let Some(refusal) = fork_refusal(view) {
            self.status = crate::app::naming::lead_with_name(&refusal, &view.id, view.label());
            return;
        }
        if view.host.is_some() {
            // DISPATCHED. The gate matters here too: a fork is NOT idempotent — `fork_core`
            // reserves a fresh id per call, so a second one makes a second session.
            let key = (view.host.clone(), view.id.clone());
            self.dispatch_for_id(&key, &["--fork"]);
            self.refresh();
            return;
        }
        let key = (view.host.clone(), view.id.clone());
        self.status = format!(
            "forking {} - the dashboard waits until the child reports its conversation",
            key.1
        );
        self.pending_fork = Some((key, return_to_board));
    }

    /// Run the fork [`App::request_fork`] queued, if any, and say whether one ran.
    pub(crate) fn run_pending_fork(&mut self) -> bool {
        let Some((key, return_to_board)) = self.pending_fork.take() else {
            return false;
        };
        self.fork_for_row(&key);
        if return_to_board {
            self.mode = UiMode::Board;
            self.board_detail_open = false;
        }
        true
    }

    /// Branch the selected engine conversation into a new, ordinary Standard session.
    ///
    /// THE ACTION IS `fork_core::fork`, shared with `pmtui session --fork` so a remote row is
    /// forked by exactly this logic running on the host that owns it. What stays here is the
    /// dashboard's own half: the early view-level refusal, the status line, the refresh and moving
    /// the selection onto the child.
    /// Fork whatever is selected. TEST-ONLY: production always forks the row `request_fork`
    /// QUEUED, because the selection can move between those two frames — see
    /// [`App::fork_for_row`]. Kept so a fixture can say "fork this row" in one line; a production
    /// caller here would be the bug.
    #[cfg(test)]
    pub(crate) fn fork_selected(&mut self) {
        let Some(key) = self
            .selected_view()
            .map(|view| (view.host.clone(), view.id.clone()))
        else {
            self.mode = UiMode::Normal;
            self.status = "no session selected".into();
            return;
        };
        self.fork_for_row(&key);
    }

    /// Fork THE ROW THE KEY NAMES, which is the only honest source: `request_fork` queued it a
    /// frame earlier, and a `refresh` since can clamp the selection onto the local namesake —
    /// forking that one writes a row, a worktree and a branch on THIS machine. There is
    /// `fork_selected` is a test-only shim; a production caller reading the selection is the bug.
    pub(crate) fn fork_for_row(&mut self, key: &RowKey) {
        self.mode = UiMode::Normal;
        let Some(source_view) = self
            .projects
            .iter()
            .find(|view| view.host == key.0 && view.id == key.1)
            .cloned()
        else {
            self.status = match &key.0 {
                Some(host) => format!("{} is gone from {host}'s list", key.1),
                None => "no session selected".into(),
            };
            return;
        };
        if let Some(refusal) = fork_refusal(&source_view) {
            self.status = refusal;
            return;
        }
        // THE GATE IS ON THE ACTION, not only on the key that queued it. `request_fork` runs one
        // frame earlier, and a refresh between the two frames can move the selection — onto a
        // LOCAL row with the same id, in the one case that matters (the same project checked out
        // on a laptop and a devbox), which would fork the wrong machine's conversation.
        if source_view.host.is_some() {
            // DISPATCHED, like `request_fork`'s arm: the same verb must not freeze the dashboard on
            // one entry point and not the other, and one gate per far session covers both.
            self.dispatch_for_id(
                &(source_view.host.clone(), source_view.id.clone()),
                &["--fork"],
            );
            self.refresh();
            return;
        }
        let deps = crate::fork_core::ForkDeps {
            driver: &*self.agent_tmux,
            registry: &self.registry_path,
            pmtui_bin: self.pmtui_bin.clone(),
            claude_home: self.claude_home.as_deref(),
        };
        match crate::fork_core::fork(&deps, &source_view.id) {
            Ok(forked) => {
                self.refresh();
                // Local by construction (a fork of a local source), said in the lookup rather
                // than left to local rows sorting first. See `app/create.rs`.
                if let Some(index) = self
                    .projects
                    .iter()
                    .position(|view| view.host.is_none() && view.id == forked.child_id)
                {
                    self.select_project_index(index);
                }
                self.status = format!(
                    "forked {} -> {}; Standard, ready for Enter or Message",
                    forked.source_id, forked.child_id
                );
            }
            Err(refusal) => {
                self.status = refusal.message;
                self.refresh();
            }
        }
    }

    /// [`crate::fork_core::discard_staged_row`], with this dashboard's registry. The spawn broker
    /// discards its own staged rows through the same function.
    pub(crate) fn discard_staged_row(
        &self,
        id: &str,
        root: &Path,
        still_staged: impl Fn(&ProjectEntry) -> bool,
    ) -> Result<(), String> {
        crate::fork_core::discard_staged_row(&self.registry_path, id, root, still_staged)
    }

    /// Refuse to start a row that may not start by any route (see [`start_refusal`]), recording
    /// why in the status. `true` means the caller must stop.
    pub(crate) fn refuse_unstartable(&mut self, entry: &ProjectEntry) -> bool {
        match start_refusal(entry) {
            Some(refusal) => {
                // `entry` is from THIS registry, so the row is local.
                let name = self.shown_name(None, &entry.id);
                self.status = crate::app::naming::lead_with_name(&refusal, &entry.id, &name);
                true
            }
            None => false,
        }
    }
}

/// Why a row may not start by resume, restart, Autopilot, Message or fork, or `None` for an
/// ordinary row. Three rows qualify:
/// - a staged spawn ([`ProjectEntry::is_staged_spawn`]): the dashboard's spawn broker owns its
///   one launch, and any other start could send its Message a second time;
/// - a JOB ([`ProjectEntry::is_job`]): there is no conversation to resume, nobody to Message, and no
///   dial to turn — it does its one task and exits, and the broker retires it;
/// - an incomplete fork ([`incomplete_fork_refusal`]).
pub(crate) fn start_refusal(entry: &ProjectEntry) -> Option<String> {
    if entry.is_staged_spawn() {
        return Some(staged_refusal(&entry.id));
    }
    if entry.is_job() {
        return Some(job_refusal(&entry.id));
    }
    incomplete_fork_refusal(entry)
}

/// What a job row says to every key that assumes an agent is waiting in it.
pub(crate) fn job_refusal(id: &str) -> String {
    format!("{id} is a job \u{2014} it reports its result and exits")
}

fn staged_refusal(id: &str) -> String {
    format!("{id} is still being created by a spawn request")
}

/// Whether [`start_refusal`] refuses the row this view shows: `refresh` records its two arms as
/// [`ProjectView::spawn_staged`] and [`ProjectView::incomplete_fork`]. The keybar and Task board
/// read this, so neither offers a start, pause or fork the handler would refuse.
pub(crate) fn start_refused(view: &ProjectView) -> bool {
    view.spawn_staged || view.incomplete_fork
}

/// Why a row a failed fork left behind may not start, or `None` for any other row: lineage
/// recorded, no conversation ever captured. Starting it by resume, restart or Autopilot would
/// open a blank conversation under a "fork from" label. The dashboard marks
/// [`ProjectView::incomplete_fork`] from this alone, so a staged spawn never reads as a fork.
pub(crate) fn incomplete_fork_refusal(entry: &ProjectEntry) -> Option<String> {
    let parent = entry.forked_from.as_deref()?;
    let captured = entry.conversation_id.is_some()
        || job::load(&entry_state_paths(entry))
            .ok()
            .flatten()
            .is_some_and(|ledger| ledger.conversation_id.is_some());
    (!captured).then(|| {
        format!(
            "{} is an incomplete fork of {parent} with no conversation - delete it with d",
            entry.id
        )
    })
}

/// Seed the staged child's human-owned files and claim its driver lock for the launch.
pub(crate) fn prepare_fork_child(
    fork: &StagedFork,
    engine: Engine,
    config: Config,
    brief: &str,
    directive: Option<String>,
) -> Result<ProjectLease> {
    let child = &fork.child_id;
    seed_agent_loop(
        &fork.paths,
        Tier::Standard,
        engine,
        config.decider_engine,
        config.decider_model,
        brief,
        None,
        SystemClock.now(),
    )
    .context(format!("could not seed {child}"))?;
    if let Some(directive) = directive {
        state::write_text_atomic(&fork.paths.directive(), &directive)
            .context(format!("could not copy the directive into {child}"))?;
    }
    lease::try_acquire(&fork.paths.daemon_dir().join("driver.lock"))
        .context(format!("{child}: could not claim the fork"))?
        .context(format!("{child}: another process claimed the fork"))
}

pub(crate) fn read_optional_text(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn cleanup_unstaged_fork(paths: &ProjectPaths) -> Result<()> {
    match std::fs::remove_dir_all(paths.state_dir()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).with_context(|| format!("remove {}", paths.state_dir().display())),
    }
}
