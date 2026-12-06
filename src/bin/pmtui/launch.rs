//! Starting the interactive agent of a row NOTHING WILL DRIVE, without a dashboard.
//!
//! The dashboard's `n`, `Enter` and `r` all reach this, and so does `pmtui session --restart` on
//! another host — which is the reason it is a free function rather than an `App` method. A remote
//! row's writes belong to its host, so the far machine runs the SAME launch under its own leases;
//! two copies of this logic would mean a remote restart that mints a conversation id where the
//! local one resumes.
//!
//! Everything it needs is in [`UndrivenLaunch`]: four values an `App` has as fields and a CLI
//! builds from `--registry` and `--socket`.

use crate::*;

/// What a launch needs that is not about the row itself.
pub(crate) struct UndrivenLaunch<'a> {
    /// INJECTABLE on purpose: this is where a process is started, and a unit test must be able to
    /// observe that without a real tmux server.
    pub(crate) driver: &'a dyn Driver,
    /// The environment the managed pane carries, including `PMTUI_REGISTRY` — which must name the
    /// list this launcher owns, or the agent resolves peers in another fleet.
    pub(crate) env: tmux::ManagedEnv,
    /// Where claude keeps its conversations, for the ghost-id probe. `None` is its default.
    pub(crate) claude_home: Option<&'a Path>,
    /// The registry a minted conversation id is recorded in.
    pub(crate) registry: &'a Path,
}

/// Start the interactive session of a row NOTHING WILL DRIVE, on `existing`'s conversation when
/// there is one and a freshly minted id when there is not.
///
/// One function because `--session-id` CREATES and `--resume` CONTINUES: minting on a restart
/// abandons the human's conversation, and resuming on a create fails on an id no engine knows.
pub(crate) fn start_undriven(
    deps: &UndrivenLaunch<'_>,
    id: &str,
    root: &Path,
    engine: Engine,
    existing: Option<String>,
    model: Option<&str>,
    initial_prompt: Option<&str>,
) -> StandardStart {
    let paths = ProjectPaths::for_session(root, id);
    // The SAME fork fence Enter uses: mint only while holding the per-session `driver.lock`,
    // so pmtui and pmd can never mint two ids for one session.
    let lease = match lease::try_acquire(&paths.daemon_dir().join("driver.lock")) {
        Ok(Some(l)) => l,
        Ok(None) => {
            return StandardStart::NotStarted("pmd is already starting this session".into());
        }
        Err(e) => {
            return StandardStart::NotStarted(format!("could not claim the session: {e}"));
        }
    };
    let session = session_name(id, root);
    crate::session::install_spawn_skill(root, engine, &deps.env);
    if engine == Engine::Codex && existing.is_none() {
        let argv = with_initial_prompt(
            crate::session::build_codex_fresh_chat(model, &paths.turn_signal()),
            initial_prompt,
        );
        let launched = deps
            .driver
            .launch_interactive(&session, root, &argv, &deps.env);
        drop(lease);
        return match launched {
            Ok(_) => StandardStart::Running,
            Err(e) => StandardStart::NotStarted(e.to_string()),
        };
    }
    let minted = existing.is_none();
    let cid = existing.unwrap_or_else(job_engine::mint_uuid_v4);
    // RESUME only a conversation claude can actually load. A recorded id whose transcript
    // is GONE (`Some(false)`) is a GHOST: `--resume <ghost>` opens claude into a dead/empty
    // session, so pressing Enter to resume a paused Standard row that pointed at one did
    // nothing. Mirror the daemon's seed-probe and CREATE that id with `--session-id`
    // instead — re-establishing the registry cid as a real conversation. The probe is
    // advisory (`Some(true)`/`None` ⇒ resume), and returns `None` for codex, so codex
    // (which is never created here) always resumes and never reaches the create arm.
    let resume = !minted
        && job_engine::claude_conversation_exists(deps.claude_home, root, engine, &cid)
            != Some(false);
    let turn_signal = paths.turn_signal();
    let argv = if resume {
        crate::session::build_chat(engine, &cid, model, &turn_signal)
    } else {
        crate::session::build_chat_create(engine, &cid, model, &turn_signal)
    };
    let argv = with_initial_prompt(argv, initial_prompt);
    let launched = deps
        .driver
        .launch_interactive(&session, root, &argv, &deps.env);
    drop(lease);
    if let Err(e) = launched {
        return StandardStart::NotStarted(format!("{e}"));
    }
    // A live process now exists, so recording its id is safe. If THIS fails the agent is still
    // running and reachable by Enter; pmd would mint its own id only after this one dies, so a
    // lost seed orphans a conversation rather than forking a live one.
    // Only a MINTED id needs recording — a resumed OR create-from-ghost id came from the
    // registry/ledger already, and rewriting it would be a no-op write on the hot path of
    // every restart.
    if minted && let Err(e) = seed_conversation_id(deps.registry, id, &cid) {
        return StandardStart::RunningWithWarning(format!("conversation id unrecorded: {e}"));
    }
    StandardStart::Running
}

/// Record `cid` as the row's conversation, so a later restart resumes it.
///
/// Through `Registry::update`: it holds the write lease, so the re-read this promises actually
/// excludes a concurrent writer instead of merely being later than one. `unwrap_or_default` +
/// `save` was the hand-rolled shape — a lost update, and on a corrupt registry it blanked every
/// row and then made that permanent.
pub(crate) fn seed_conversation_id(registry: &Path, id: &str, cid: &str) -> Result<()> {
    let mut found = false;
    Registry::update(registry, |reg| {
        if let Some(p) = reg.projects.iter_mut().find(|p| p.id == id) {
            p.conversation_id = Some(cid.to_string());
            found = true;
        }
    })?;
    if !found {
        anyhow::bail!("{id} is gone from the list");
    }
    Ok(())
}

/// The conversation a row should resume, under the ONE rule `Enter`, the refresh and a restart all
/// use: the LEDGER first (the daemon's authority), then the registry seed, then the id the ENGINE
/// itself reported.
///
/// That third source is what makes `p` then Enter keep a codex conversation: codex has no
/// caller-chosen id, so neither of the first two is ever set on a standard codex row unless pmd
/// happened to tick it — and [`start_undriven`] reads `None` as "open a FRESH chat", silently
/// abandoning the conversation the human was just in.
pub(crate) fn effective_conversation_id(
    registry: &Path,
    id: &str,
    paths: &ProjectPaths,
) -> Option<String> {
    let ledger_cid = job::load(paths)
        .ok()
        .flatten()
        .and_then(|l| l.conversation_id);
    let registry_cid = Registry::load(registry).ok().and_then(|r| {
        r.projects
            .iter()
            .find(|p| p.id == id)?
            .conversation_id
            .clone()
    });
    let captured_cid = crate::decide::read_captured_conversation_id(paths);
    crate::decide::effective_id(
        ledger_cid.as_deref(),
        registry_cid.as_deref(),
        captured_cid.as_deref(),
    )
}
