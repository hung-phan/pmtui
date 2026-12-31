//! Branching one engine conversation into a new session, without a dashboard.
//!
//! The dashboard's `f` and `pmtui session --fork` both run this, which is what stops a remote
//! fork from being a second implementation of the most delicate action in the product: it reads a
//! LIVE pane under the source's input lock, launches a child that copies the history, and waits
//! for that child to report an identity of its own before it will publish the row.
//!
//! Every refusal here is the WORDING the dashboard already showed, so a status line and a JSON
//! `detail` cannot drift. Each carries whether asking again could help, because that split is the
//! CLI's exit-code contract (3 vs 1) and must not be re-derived from prose.

use agent_manager::clock::{Clock, SystemClock};
use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::state::{self, Config, ProjectPaths};
use agent_manager::tmux::{self, Driver};
use agent_manager::view::ProjectView;
use agent_manager::{chat_lock, job, job_engine, lease};
use std::path::{Path, PathBuf};

use crate::app::forking::{
    FORK_IDENTITY_ATTEMPTS, FORK_IDENTITY_POLL, FORK_IDLE_RECHECK, SourceTerminal, StagedFork,
    cleanup_unstaged_fork, prepare_fork_child, read_optional_text,
};
use crate::display::intent_title;
use crate::seed::{reserve_unique_id, sanitize_id};

/// What a fork needs that is not about the row: the four values an `App` has as fields and a CLI
/// builds from `--registry` and `--socket`.
pub(crate) struct ForkDeps<'a> {
    /// INJECTABLE, because this both reads a live pane and starts a process.
    pub(crate) driver: &'a dyn Driver,
    pub(crate) registry: &'a Path,
    /// What the child's managed pane calls to reach this fleet again.
    pub(crate) pmtui_bin: Option<PathBuf>,
    /// Where claude keeps its conversations, for the "has this one ever run" probe.
    pub(crate) claude_home: Option<&'a Path>,
}

/// Why a fork did not happen. The `retryable` flag is the contract; the message is for humans.
pub(crate) struct ForkRefusal {
    pub(crate) message: String,
    /// Asking again under the same arguments could succeed: a contended lock, an attached human,
    /// a source still mid-turn.
    pub(crate) retryable: bool,
}

impl ForkRefusal {
    fn terminal(message: String) -> Self {
        Self {
            message,
            retryable: false,
        }
    }
    fn again(message: String) -> Self {
        Self {
            message,
            retryable: true,
        }
    }
}

/// The published child.
pub(crate) struct Forked {
    pub(crate) child_id: String,
    pub(crate) source_id: String,
}

/// Branch `source_id`'s engine conversation into a new, ordinary Standard session.
///
/// The source is read under its input lock and is NEVER mutated. A failure after the child's row
/// is staged removes exactly what this created, so a fork that could not publish a working child
/// never leaves a row that looks like a paused session.
pub(crate) fn fork(deps: &ForkDeps<'_>, source_id: &str) -> Result<Forked, ForkRefusal> {
    let registry = Registry::load(deps.registry).map_err(|error| {
        ForkRefusal::terminal(format!(
            "could not read the session list ({error}) - not creating a fork"
        ))
    })?;
    let source = registry
        .projects
        .iter()
        .find(|entry| entry.id == source_id)
        .cloned()
        .ok_or_else(|| {
            ForkRefusal::terminal(format!("{source_id} is gone from the session list"))
        })?;
    // The same rule every start path applies: a row still mid-spawn has no conversation yet.
    if let Some(why) = crate::app::start_refusal(&source) {
        return Err(ForkRefusal::terminal(why));
    }
    let source_paths = ProjectPaths::for_session(&source.root, &source.id);
    let ledger = job::load(&source_paths).map_err(|error| {
        ForkRefusal::terminal(format!("{}: runtime state unreadable ({error})", source.id))
    })?;
    let ledger_id = ledger
        .as_ref()
        .and_then(|state| state.conversation_id.as_deref());
    let saved = match (ledger_id, source.conversation_id.as_deref()) {
        (Some(ledger), Some(reg)) if ledger != reg => {
            return Err(ForkRefusal::terminal(format!(
                "{}: ledger conversation {ledger} disagrees with registry {reg}",
                source.id
            )));
        }
        (Some(id), _) | (None, Some(id)) => Some(id.to_string()),
        (None, None) => None,
    };
    let engine = match (ledger.as_ref().map(|state| state.engine), source.engine) {
        (Some(ledger), Some(reg)) if ledger != reg => {
            return Err(ForkRefusal::terminal(format!(
                "{}: ledger engine {ledger:?} disagrees with registry {reg:?}",
                source.id
            )));
        }
        (Some(engine), _) | (None, Some(engine)) => engine,
        (None, None) => Engine::Claude,
    };
    // A Claude id is minted before the first turn, and Claude writes no transcript until that turn
    // runs. `--resume` of such an id opens an empty session, so a confidently absent transcript is
    // a session nobody has messaged yet.
    if engine == Engine::Claude
        && saved.as_deref().is_none_or(|id| {
            job_engine::claude_conversation_exists(deps.claude_home, &source.root, engine, id)
                == Some(false)
        })
    {
        return Err(ForkRefusal::terminal(unstarted_fork(&source.id)));
    }

    let _source_input = match lease::try_acquire(&source_paths.input_lock()) {
        Ok(Some(l)) => l,
        Ok(None) => {
            return Err(ForkRefusal::again(format!(
                "{} is receiving input; try the fork again",
                source.id
            )));
        }
        Err(error) => {
            return Err(ForkRefusal::terminal(format!(
                "{}: could not lock its input ({error})",
                source.id
            )));
        }
    };
    let terminal = source_terminal(deps, &source, &source_paths, engine)?;
    let source_conversation = source_conversation(deps, &source, engine, terminal, saved)?;

    let config = state::read_json::<Config>(&source_paths.config()).map_err(|error| {
        ForkRefusal::terminal(format!("{}: settings unreadable ({error})", source.id))
    })?;
    let brief = read_optional_text(&source_paths.brief())
        .map_err(|error| {
            ForkRefusal::terminal(format!("{}: goal unreadable ({error})", source.id))
        })?
        .unwrap_or_default();
    let directive = read_optional_text(&source_paths.directive()).map_err(|error| {
        ForkRefusal::terminal(format!("{}: directive unreadable ({error})", source.id))
    })?;

    let base = sanitize_id(&format!("{}-fork", source.id));
    let child_id = reserve_unique_id(&registry, &source.root, &base).map_err(|error| {
        ForkRefusal::terminal(format!("could not reserve a fork session: {error}"))
    })?;
    let child_paths = ProjectPaths::for_session(&source.root, &child_id);
    let child = ProjectEntry {
        instance_id: Some(agent_manager::registry::mint_instance_id()),
        id: child_id.clone(),
        display_name: None,
        root: source.root.clone(),
        enabled: false,
        mode: Mode::AgentLoop,
        engine: Some(engine),
        worker_model: source.worker_model.clone(),
        initial_prompt: None,
        task_title: source
            .task_title
            .clone()
            .or_else(|| intent_title(&brief))
            .or_else(|| source.initial_prompt.as_deref().and_then(intent_title)),
        forked_from: Some(source.id.clone()),
        // Lineage survives the fork: a fork of a child stays under the same parent.
        spawned_by: source.spawned_by.clone(),
        launch: None,
        conversation_id: None,
        cadence_s: None,
    };
    if let Err(error) = Registry::try_update(deps.registry, |reg| reg.projects.push(child.clone()))
    {
        // A CONTENDED LEASE IS ASK-AGAIN. Nothing was written and nothing launched, so the whole
        // fork can simply be asked for again.
        let retryable = error.is_retryable();
        let cleanup = cleanup_unstaged_fork(&child_paths);
        let message = match cleanup {
            Ok(()) => format!("could not stage {child_id} in the session list: {error}"),
            Err(cleanup) => format!(
                "could not stage {child_id} in the session list ({error}) or remove its reservation ({cleanup})"
            ),
        };
        return Err(if retryable {
            ForkRefusal::again(message)
        } else {
            ForkRefusal::terminal(message)
        });
    }
    let fork = StagedFork {
        child_id: child_id.clone(),
        root: source.root.clone(),
        session: tmux::session_name(&child_id, &source.root),
        paths: child_paths,
    };
    let child_lease = match prepare_fork_child(&fork, engine, config, &brief, directive) {
        Ok(lease) => lease,
        Err(error) => return Err(abandon(deps, &fork, false, format!("{error:#}"))),
    };

    let identity_file = fork.paths.daemon_dir().join("fork-conversation-id");
    let argv = agent_manager::worker::build_fork_command(
        engine,
        &source_conversation,
        agent_manager::worker::turn_hook_enabled().then_some(&fork.paths.turn_signal()),
        (engine == Engine::Claude).then_some(identity_file.as_path()),
        source.worker_model.as_deref(),
    );
    let env = tmux::ManagedEnv {
        session_id: fork.child_id.clone(),
        state_dir: fork.paths.state_dir(),
        pmtui_bin: deps.pmtui_bin.clone(),
        registry: Some(deps.registry.to_path_buf()),
    };
    let launched = deps
        .driver
        .launch_interactive(&fork.session, &fork.root, &argv, &env);
    drop(child_lease);
    if let Err(error) = launched {
        return Err(abandon(
            deps,
            &fork,
            true,
            format!("could not start {child_id}: {error}"),
        ));
    }

    let conversation_id = match wait_for_identity(
        deps,
        engine,
        &fork.session,
        &fork.root,
        &identity_file,
        &source_conversation,
    ) {
        Ok(id) => id,
        Err(error) => {
            let reason = format!("{child_id}: could not capture its conversation ({error:#})");
            return Err(abandon(deps, &fork, true, reason));
        }
    };
    if let Err(error) = promote(deps, &fork, &source.root, &conversation_id) {
        // CONTENTION MUST NOT DISCARD A WORKING CHILD. By here the child has launched, read the
        // source history and reported an identity of its own; `abandon` would terminate it and
        // delete its row because another writer held the registry lease for a moment. Its row
        // stays staged — which the dashboard already shows as an incomplete fork — and the human
        // is told to ask again.
        if error.retryable {
            return Err(ForkRefusal::again(format!(
                "{child_id} is running but its row could not be published ({}); ask again, or delete it with d",
                error.message
            )));
        }
        return Err(abandon(
            deps,
            &fork,
            true,
            format!("could not save {child_id} ({})", error.message),
        ));
    }
    Ok(Forked {
        child_id,
        source_id: source.id,
    })
}

/// Publish the staged child: its own conversation id, and enabled. Refuses an identity another
/// session already owns, which would mean two rows driving one conversation.
fn promote(
    deps: &ForkDeps<'_>,
    fork: &StagedFork,
    root: &Path,
    conversation_id: &str,
) -> Result<(), ForkRefusal> {
    let registry = Registry::load(deps.registry)
        .map_err(|e| ForkRefusal::terminal(format!("could not read the session list ({e:#})")))?;
    if registry.projects.iter().any(|entry| {
        entry.id != fork.child_id
            && entry
                .conversation_id
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(conversation_id))
    }) {
        return Err(ForkRefusal::terminal(
            "conversation identity already belongs to another session".into(),
        ));
    }
    let mut found = false;
    Registry::try_update(deps.registry, |registry| {
        if let Some(child) = registry
            .projects
            .iter_mut()
            .find(|entry| entry.id == fork.child_id && entry.root == root)
        {
            child.conversation_id = Some(conversation_id.to_string());
            child.enabled = true;
            found = true;
        }
    })
    .map_err(|e| {
        if e.is_retryable() {
            ForkRefusal::again(e.to_string())
        } else {
            ForkRefusal::terminal(e.to_string())
        }
    })?;
    if !found {
        return Err(ForkRefusal::terminal("staged row disappeared".into()));
    }
    Ok(())
}

/// The refusal for a source with no conversation a fork could branch.
pub(crate) fn unstarted_fork(id: &str) -> String {
    format!("{id} has no conversation to fork - send its first message first")
}

/// Inspect the source terminal under its input lock. A live source must be unattached and stably
/// idle.
fn source_terminal(
    deps: &ForkDeps<'_>,
    source: &ProjectEntry,
    paths: &ProjectPaths,
    engine: Engine,
) -> Result<SourceTerminal, ForkRefusal> {
    let session = tmux::session_name(&source.id, &source.root);
    let alive = deps.driver.is_alive(&session).map_err(|error| {
        ForkRefusal::terminal(format!(
            "{}: could not inspect its terminal ({error})",
            source.id
        ))
    })?;
    if !alive {
        return Ok(SourceTerminal::Absent);
    }
    match deps.driver.pane_dead(&session) {
        Ok(true) => return Ok(SourceTerminal::Absent),
        Ok(false) => {}
        Err(error) => {
            return Err(ForkRefusal::terminal(format!(
                "{}: could not inspect its terminal ({error})",
                source.id
            )));
        }
    }
    if chat_lock::is_active(paths, SystemClock.now())
        || deps.driver.has_clients(&session).unwrap_or(true)
    {
        return Err(ForkRefusal::again(format!(
            "{}: a human is attached; fork after detaching",
            source.id
        )));
    }
    stays_idle(deps, source, paths, engine, &session)?;
    Ok(SourceTerminal::Idle)
}

/// A live source is idle only when two captures one recheck apart are both Idle with the same
/// transcript, and no hook-reported turn is still outstanding. One Idle frame is not proof: Claude
/// can draw its bare prompt while a response is still streaming.
fn stays_idle(
    deps: &ForkDeps<'_>,
    source: &ProjectEntry,
    paths: &ProjectPaths,
    engine: Engine,
    session: &str,
) -> Result<(), ForkRefusal> {
    let first = idle_fingerprint(deps, source, session)?;
    std::thread::sleep(FORK_IDLE_RECHECK);
    let second = idle_fingerprint(deps, source, session)?;
    let hook_working =
        ProjectView::read_agent_loop(&source.id, paths, source.enabled, SystemClock.now())
            .agent_working;
    if first != second
        || crate::app::refresh::confirmed_idle_activity(Some(engine), hook_working) != Some(false)
    {
        return Err(ForkRefusal::again(still_working(&source.id)));
    }
    Ok(())
}

fn still_working(id: &str) -> String {
    format!("{id}: still working; fork once it is idle")
}

/// The transcript fingerprint of one Idle capture of the source.
fn idle_fingerprint(
    deps: &ForkDeps<'_>,
    source: &ProjectEntry,
    session: &str,
) -> Result<u64, ForkRefusal> {
    match deps.driver.capture_tail_styled(session, 40) {
        Ok(styled) if tmux::classify_pane_styled(&styled) == tmux::PaneActivity::Idle => {
            Ok(tmux::idle_fingerprint(&tmux::unstyled(&styled)))
        }
        Ok(_) => Err(ForkRefusal::again(still_working(&source.id))),
        Err(error) => Err(ForkRefusal::terminal(format!(
            "{}: could not read its terminal ({error})",
            source.id
        ))),
    }
}

/// Name the conversation the fork branches.
///
/// A live Codex source is identified from its exact process, which is the only record a Standard
/// Codex session has. A saved id that disagrees with the live conversation refuses, as restart
/// does, rather than branching a thread the human has left.
fn source_conversation(
    deps: &ForkDeps<'_>,
    source: &ProjectEntry,
    engine: Engine,
    terminal: SourceTerminal,
    saved: Option<String>,
) -> Result<String, ForkRefusal> {
    if engine == Engine::Codex && matches!(terminal, SourceTerminal::Idle) {
        let session = tmux::session_name(&source.id, &source.root);
        match deps.driver.codex_session_id(&session, &source.root) {
            Ok(Some(live)) => {
                if let Some(saved) = saved.as_deref()
                    && !saved.eq_ignore_ascii_case(&live)
                {
                    return Err(ForkRefusal::terminal(format!(
                        "{}: live Codex conversation {live} does not match saved id {saved}",
                        source.id
                    )));
                }
                return Ok(live);
            }
            Ok(None) => {}
            Err(error) => {
                return Err(ForkRefusal::terminal(format!(
                    "{}: could not identify the live Codex conversation ({error})",
                    source.id
                )));
            }
        }
    }
    saved.ok_or_else(|| ForkRefusal::terminal(unstarted_fork(&source.id)))
}

/// Poll, within a bounded number of attempts, until the child engine reports its own conversation.
///
/// The caller keeps the source input lock for the whole wait. The child's identity is the earliest
/// evidence that the engine has finished reading the source history, so input that reached the
/// source before then could land in the snapshot.
fn wait_for_identity(
    deps: &ForkDeps<'_>,
    engine: Engine,
    session: &str,
    root: &Path,
    identity_file: &Path,
    source_id: &str,
) -> anyhow::Result<String> {
    use anyhow::Context;

    let mut last_error = None;
    for _ in 0..FORK_IDENTITY_ATTEMPTS {
        let probe = match engine {
            Engine::Claude => deps.driver.claude_session_id(session, identity_file),
            Engine::Codex => deps.driver.codex_session_id(session, root),
        };
        match probe {
            // Codex holds the source rollout open while it copies the history, so seeing it is a
            // startup state. Claude's hook reports once, so its answer is final.
            Ok(Some(id)) if id.eq_ignore_ascii_case(source_id) => {
                if engine == Engine::Claude {
                    anyhow::bail!("engine returned the source conversation id");
                }
                last_error = Some(anyhow::anyhow!(
                    "engine still reports the source conversation id"
                ));
            }
            Ok(Some(id)) => return Ok(id),
            Ok(None) => {}
            Err(error) => last_error = Some(error),
        }
        if !terminal_running(deps, session)
            .context("inspect fork terminal while waiting for identity")?
        {
            anyhow::bail!("fork terminal exited before reporting its conversation id");
        }
        std::thread::sleep(FORK_IDENTITY_POLL);
    }
    match last_error {
        Some(error) => Err(error.context("identity probe did not settle")),
        None => anyhow::bail!("identity probe timed out"),
    }
}

/// Whether the child's process is still running. Under `remain-on-exit` a crashed child leaves its
/// session behind with a dead pane, which is an exit, not a slow start.
pub(crate) fn terminal_running(deps: &ForkDeps<'_>, session: &str) -> anyhow::Result<bool> {
    Ok(deps.driver.is_alive(session)? && !deps.driver.pane_dead(session)?)
}

/// Undo a fork that could not publish a working child. The source is never touched.
fn abandon(deps: &ForkDeps<'_>, fork: &StagedFork, launched: bool, reason: String) -> ForkRefusal {
    ForkRefusal::terminal(match discard(deps, fork, launched) {
        Ok(()) => format!("{reason}; fork discarded"),
        Err(kept) => format!("{reason}; {kept}"),
    })
}

/// Stop the child terminal, then remove the staged row and the state directory this fork reserved.
/// A terminal that cannot be stopped keeps its row, because removing the row would hide a live
/// process; the kept row stays disabled and refuses to start.
fn discard(deps: &ForkDeps<'_>, fork: &StagedFork, launched: bool) -> Result<(), String> {
    if launched {
        // AN `Ok` IS NOT PROOF THE TERMINAL STOPPED. This function's own contract — a terminal that
        // cannot be stopped keeps its row, because removing the row would hide a live process — is
        // broken by `Killed::Unconfirmed`, where nothing answered at that address and the child may
        // still be running. Acting on it deletes the row AND the reserved state directory, so the
        // live process is hidden exactly as the contract forbids.
        // → `docs/decisions.md`, "a discard that proved nothing keeps the row".
        match deps.driver.terminate(&fork.session) {
            Err(error) => {
                return Err(format!(
                    "could not stop its terminal ({error}); disabled row kept - delete it with d"
                ));
            }
            Ok(outcome) if !outcome.kill_is_settled() => {
                return Err(
                    "nothing proved its terminal stopped; disabled row kept - delete it \
                            with d"
                        .to_string(),
                );
            }
            Ok(_) => {}
        }
    }
    discard_staged_row(deps.registry, &fork.child_id, &fork.root, |entry| {
        entry.conversation_id.is_none()
    })
}

/// Remove the disabled row `id` under `root` that a fork or a spawn request staged, then the exact
/// state directory it reserved. `still_staged` revalidates the row inside the registry write: a
/// row it no longer accepts is kept, and so is its directory, because the row has become something
/// this caller did not stage.
pub(crate) fn discard_staged_row(
    registry: &Path,
    id: &str,
    root: &Path,
    still_staged: impl Fn(&ProjectEntry) -> bool,
) -> Result<(), String> {
    let mut kept = false;
    Registry::try_update(registry, |reg| {
        reg.projects.retain(|entry| {
            let ours = entry.id == id && entry.root == root;
            let discard = ours && still_staged(entry);
            kept |= ours && !discard;
            !discard
        });
    })
    .map_err(|error| format!("could not remove its disabled row ({error}) - delete it with d"))?;
    if kept {
        return Err("its row changed after it was staged, so it was kept".into());
    }
    cleanup_unstaged_fork(&ProjectPaths::for_session(root, id))
        .map_err(|error| format!("could not remove its reserved state ({error:#})"))
}
