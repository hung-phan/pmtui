//! Creating ONE new session row: validate, reserve its id, seed its files, register it.
//!
//! Shared by the dashboard's `n` and `pmtui session --create`, which is how a dashboard creates a
//! session on ANOTHER host: one pmtui owns a registry, so the owning host's pmtui does the write.
//! A second copy would let a far create lay a session out differently from a local one.
//! Starting the agent stays with the caller — the dashboard may start a pmd, a CLI on somebody
//! else's machine may not.

use std::path::{Path, PathBuf};

use agent_manager::clock::{Clock, SystemClock};
use agent_manager::registry::{Engine, Mode, ProjectEntry, Registry};
use agent_manager::state::Tier;
use agent_manager::tmux;
use serde::{Deserialize, Serialize};

use crate::app::{NewSession, fresh_launch_bytes, reserve_new_session};
use crate::session_ops::Refusal;

/// What a new session is. The wire form of `pmtui session --create`, so it is versioned by
/// `deny_unknown_fields`: an older far pmtui refuses a field it cannot honour rather than
/// dropping it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateSpec {
    /// An EXISTING directory on the host that creates the row; resolved there.
    pub(crate) dir: PathBuf,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) name: String,
    pub(crate) tier: Tier,
    pub(crate) engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) worker_model: Option<String>,
    pub(crate) decider_engine: Engine,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) decider_model: Option<String>,
    /// The goal on Autopilot (`brief.md`); the initial Message on Standard.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) goal: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cadence_s: Option<u64>,
    /// Created from the Task board: the goal's first line becomes the row's task title.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) task_mode: bool,
}

/// A row [`create`] registered. Everything the caller needs to start it and to say so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Created {
    pub(crate) id: String,
    /// The name the screen will draw: the display name, else the id.
    pub(crate) name: String,
    pub(crate) dir: PathBuf,
    /// The Message the fresh Standard launch carries, if any.
    pub(crate) initial_prompt: Option<String>,
}

impl CreateSpec {
    /// The Message a Standard create hands its fresh launch, or `None`.
    pub(crate) fn initial_message(&self) -> Option<&str> {
        let message = self.goal.trim();
        (self.tier == Tier::Standard && !message.is_empty()).then_some(message)
    }
}

/// Refusals that need nothing but the spec: checked before any directory is touched, so the form
/// can stay open on them.
pub(crate) fn precheck(spec: &CreateSpec) -> Result<(), String> {
    if spec.goal.trim().is_empty() && spec.tier == Tier::Autopilot {
        return Err("autopilot needs a goal to steer by (Standard doesn't)".into());
    }
    agent_manager::registry::normalize_display_name(&spec.name).map_err(String::from)?;
    Ok(())
}

/// Register the session `spec` describes in `registry_path`, in the resolved `dir`.
///
/// `dir` must already exist and be canonical — the caller resolves it, because only the dashboard
/// may offer to create a missing folder (a far CLI has nobody to ask).
pub(crate) fn create(
    registry_path: &Path,
    spec: &CreateSpec,
    dir: &Path,
) -> Result<Created, Refusal> {
    precheck(spec).map_err(Refusal::Terminal)?;
    // Corrupt-safe: an ABSENT registry is a first session; an unreadable one must not be replaced
    // by a list holding only this row.
    let reg = Registry::load(registry_path).map_err(|e| {
        Refusal::Terminal(format!(
            "could not read the session list ({e}) — not overwriting it"
        ))
    })?;
    if let Some(message) = spec.initial_message() {
        let bytes = fresh_launch_bytes(
            &reg,
            dir,
            spec.engine,
            spec.worker_model.as_deref(),
            message,
        );
        if bytes > tmux::LAUNCH_COMMAND_MAX_BYTES {
            let over = bytes - tmux::LAUNCH_COMMAND_MAX_BYTES;
            return Err(Refusal::Terminal(format!(
                "initial message too long — shorten it by {over} {} (its launch command is {bytes} bytes after shell quoting; tmux accepts {})",
                if over == 1 { "byte" } else { "bytes" },
                tmux::LAUNCH_COMMAND_MAX_BYTES
            )));
        }
    }
    // `precheck` above already refused a name this rejects.
    let display_name = agent_manager::registry::normalize_display_name(&spec.name).unwrap_or(None);
    let initial_prompt = spec.initial_message().map(str::to_string);
    let brief = if spec.tier == Tier::Autopilot {
        spec.goal.trim()
    } else {
        ""
    };
    // UNSET on Standard: the form does not ask, and a number nobody chose should not look chosen.
    let cadence_s = (spec.tier == Tier::Autopilot)
        .then_some(spec.cadence_s)
        .flatten();
    let id = reserve_new_session(
        &reg,
        dir,
        NewSession {
            tier: spec.tier,
            engine: spec.engine,
            decider_engine: spec.decider_engine,
            decider_model: spec.decider_model.clone(),
            brief,
            cadence_s,
        },
        SystemClock.now(),
    )
    .map_err(|e| Refusal::Terminal(format!("could not set up the session: {e}")))?;
    let name = display_name.clone().unwrap_or_else(|| id.clone());
    let entry = ProjectEntry {
        instance_id: Some(agent_manager::registry::mint_instance_id()),
        id: id.clone(),
        display_name,
        root: dir.to_path_buf(),
        enabled: true,
        mode: Mode::AgentLoop,
        engine: Some(spec.engine),
        worker_model: spec.worker_model.clone(),
        initial_prompt: initial_prompt.clone(),
        task_title: spec
            .task_mode
            .then(|| crate::display::intent_title(&spec.goal))
            .flatten(),
        forked_from: None,
        spawned_by: None,
        launch: None,
        conversation_id: None,
        cadence_s,
    };
    let refused = register(registry_path, entry).err();
    if let Some(refused) = refused {
        // NOTHING LEFT BEHIND: the seeded state dir has no row, and exit 3 promises nothing was
        // written. The purge guard refuses anything that is not a session subtree.
        let _ = agent_manager::state::purge_session_state(
            &agent_manager::state::ProjectPaths::for_session(dir, &id),
        );
        return Err(refused);
    }
    Ok(Created {
        id,
        name,
        dir: dir.to_path_buf(),
        initial_prompt,
    })
}

/// Push `entry` under the write lease, unless its id is TAKEN by then: it was chosen from a read
/// taken WITHOUT the lease, and another pmtui (a far `--create`, this host's own `n`) can have
/// pushed the same id since. Contention and a taken id are both the retryable family.
pub(crate) fn register(registry_path: &Path, entry: ProjectEntry) -> Result<(), Refusal> {
    let id = entry.id.clone();
    let mut taken = false;
    let written = Registry::try_update(registry_path, |r| {
        taken = r.projects.iter().any(|p| p.id == entry.id);
        if !taken {
            r.projects.push(entry);
        }
    });
    match written {
        Ok(()) if taken => Err(Refusal::Retryable(format!(
            "another session took the id {id} at the same moment — try again"
        ))),
        Ok(()) => Ok(()),
        Err(e) if e.is_retryable() => Err(Refusal::Retryable(format!(
            "could not save the session list: {e}"
        ))),
        Err(e) => Err(Refusal::Terminal(format!(
            "could not save the session list: {e}"
        ))),
    }
}
