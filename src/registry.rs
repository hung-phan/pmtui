//! The set of projects the daemon manages, persisted as a registry JSON file.
//! Per-project autonomy lives in each project's own `config.json`, not here.

use std::path::{Path, PathBuf};

use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::state;

fn default_true() -> bool {
    true
}

pub const DISPLAY_NAME_MAX_CHARS: usize = 64;

pub fn normalize_display_name(raw: &str) -> std::result::Result<Option<String>, &'static str> {
    if raw.chars().any(char::is_control) {
        return Err("name cannot contain control characters");
    }
    let name = raw.trim();
    if name.is_empty() {
        return Ok(None);
    }
    if name.chars().count() > DISPLAY_NAME_MAX_CHARS {
        return Err("name must be 64 characters or fewer");
    }
    Ok(Some(name.to_string()))
}

/// How a project is driven. One run mode: an agent-loop session where `pmd` re-invokes a
/// RESUMABLE agent on a per-session heartbeat. Several may share one folder (state is
/// per-session, see [`crate::state::ProjectPaths::for_session`]).
///
/// A single-variant enum rather than a dropped field, so the on-disk `"mode"` key and its two
/// TIERS keep a stable home. The retired `"auto"`/`"interactive"` values are DESERIALIZE aliases
/// as a fail-SAFE: hard-erroring would make `Registry::load(..).unwrap_or_default()` blank the
/// project list and let the next `save` make that permanent. Serialization writes `"agent_loop"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    #[serde(alias = "auto", alias = "interactive")]
    AgentLoop,
}

/// The interactive CLI an interactive session runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    Claude,
    Codex,
}

impl Engine {
    /// Every engine, in a STABLE order — the one source the create-form toggle, the decider
    /// picker overlay, and the picker cursor all index into, so they cannot disagree about
    /// which engines exist or in what order.
    pub const ALL: [Engine; 2] = [Engine::Claude, Engine::Codex];

    /// The binary name to launch.
    pub fn bin(self) -> &'static str {
        match self {
            Engine::Claude => "claude",
            Engine::Codex => "codex",
        }
    }
    pub fn label(self) -> &'static str {
        self.bin()
    }
}

/// How far the spawn broker got with a row's one launch. Persisted before each side effect, so
/// a dashboard that dies mid-spawn leaves enough for its successor to finish without ever
/// sending the Message twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchState {
    /// Staged; the launch has not been tried.
    Pending,
    /// The launch was tried and its result is not yet known, or can never be proven.
    Attempted,
    /// A new terminal started with the child's argv.
    Started,
    /// Proven that tmux never ran the argv, so nothing read the Message.
    FailedBeforeStart,
}

/// The broker's final result for a spawned row; `None` on the record while unfinished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpawnOutcome {
    Ready,
    NeedsAttention,
    OutcomeUnknown,
}

/// What kind of agent a spawn launched into a row.
///
/// `Job` is a one-shot headless run that reports a result and EXITS, so the broker retires its row
/// when the process is gone. `Chat` is the interactive child v1 created, which no machine retires.
/// Deserialization defaults to `Chat`, so a row written before this field existed keeps its meaning.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchKind {
    #[default]
    Chat,
    Job,
}

/// The launch a spawn request staged for its row. `args_hash` is fixed at staging, so later
/// renames or model changes never break replay matching on `(request_id, args_hash)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchRecord {
    pub request_id: String,
    pub args_hash: String,
    pub state: LaunchState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<SpawnOutcome>,
    /// Chat or job — see [`LaunchKind`]. Defaulted, never absent in a row this build writes.
    #[serde(default)]
    pub kind: LaunchKind,
    /// The branch a JOB's own git worktree was created on, and the commit it started from.
    ///
    /// Both absent for a chat child and for a project that is not a git repository, where a job runs in
    /// the project directory as before. The worktree's PATH is not stored because it is derived from the
    /// child's state directory — one place decides that layout.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_commit: Option<String>,
    /// The branch checked out in the project when the worktree was made: where the job is told to
    /// land, kept so a relaunch does not take whatever is checked out by then. `None` on a detached
    /// HEAD, which gets no landing step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_target: Option<String>,
    /// THE PRIVATE TMUX SERVER THIS ATTEMPT RUNS ON — the launch ENDPOINT, written atomically with
    /// the `Attempted` transition by the broker that actually launches.
    ///
    /// A tmux server outlives the dashboard that started it, and the spawn-broker lease is HANDED
    /// OVER when its holder exits, so the next holder would otherwise probe its own socket about a
    /// child running on the previous one. `has-session` there exits non-zero rather than erroring,
    /// so a live child read as dead: measured on two real handovers, one of which answered
    /// `ended_without_result` for a child that was still running and kept that answer.
    ///
    /// HERE RATHER THAN ONLY ON THE RECEIPT, because `launch_child` commits this transition to the
    /// registry FIRST, writes the receipt best-effort SECOND and launches THIRD, and `precheck`
    /// rebuilds a missing receipt from the row — so a dashboard dying in that gap leaves a row whose
    /// endpoint would be recorded nowhere. The receipt's copy is migration evidence.
    ///
    /// `None` on a row written before this field, and on a `Pending` reservation that never
    /// launched: `Pending` names no endpoint, because the broker that launches chooses it.
    /// → `docs/superpowers/specs/2026-12-21-broker-host-port.md`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub socket: Option<String>,
    /// WHICH SERVER PROCESS answered the `new-session` that started this launch — `<pid>:<start_time>`,
    /// reported by that invocation itself and written with the `Started` transition.
    ///
    /// The socket above is an ADDRESS, and the server behind an address can change: `pmtui-codex`
    /// moved a live private socket away, started a new server at its former path, and that
    /// replacement truthfully reported the child absent while the original still held that pane with
    /// a viewer attached. Both servers answer honestly about themselves, so only an incarnation
    /// distinguishes them.
    ///
    /// `None` IS UNVERIFIABLE, NOT A MISMATCH, and must never compare equal: a row written before
    /// this field, a tmux that did not report the format, and the window between the `Attempted`
    /// write (which records the socket, before the launch) and this one all leave it absent. A row
    /// in that window is NOT repaired by adopting whoever now holds the socket — that is the very
    /// case this field exists to catch, wearing a migration costume.
    /// → `docs/decisions.md`, "a socket path is an address, not a server process".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
}

/// One managed project.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectEntry {
    /// Stable id (also sanitized into tmux session names).
    pub id: String,
    /// Optional human-readable label. The stable id remains the runtime key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Absolute path to the project root (contains `.project-state/`).
    pub root: PathBuf,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// The run mode. Exactly one variant ([`Mode::AgentLoop`]); a missing field defaults
    /// to it, so every current and legacy `agent_loop` entry loads.
    #[serde(default)]
    pub mode: Mode,
    /// Which CLI the session launches.
    #[serde(default)]
    pub engine: Option<Engine>,
    /// The MODEL the WORKER REPL launches with, launch-ready (claude: stable alias or
    /// provider-specific id; codex: slug).
    /// `None` (default) passes no `--model`/`-m`, so the CLI uses its own default. A launch
    /// parameter beside `engine`; `pmtui` is the only writer, applied on the next (re)launch.
    #[serde(default)]
    pub worker_model: Option<String>,
    /// Optional Standard-session Message submitted only by the fresh create path.
    /// Retained as launch provenance; resume and restart never replay it.
    #[serde(default)]
    pub initial_prompt: Option<String>,
    /// Human-owned title displayed by the Task view. The linked managed
    /// session remains the task's execution record.
    #[serde(default)]
    pub task_title: Option<String>,
    /// Managed-session lineage. A fork is still a normal session; this points to
    /// the source row so board and detail views can explain the relationship.
    #[serde(default)]
    pub forked_from: Option<String>,
    /// Spawn lineage: the session whose agent asked for this one. It names ONE STEP UP, not the
    /// root, so the chain is the shape of the work. A fork copies it from its source, so a fork
    /// of a child is that child's sibling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spawned_by: Option<String>,
    /// The spawn broker's record of the one launch it owes this row. Only the broker writes
    /// it; interactive New and fork leave it `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<LaunchRecord>,
    /// Agent-loop sessions: the pinned (claude) or captured (codex) conversation
    /// id to resume each wake. `None` until the first wake mints/captures it.
    #[serde(default)]
    pub conversation_id: Option<String>,
    /// Agent-loop sessions: per-session heartbeat cadence in seconds. `None` ⇒ the
    /// harness default. Two sessions in one folder may set different cadences.
    #[serde(default)]
    pub cadence_s: Option<u64>,
    /// THIS ROW INSTANCE, as opposed to this address. Minted by the write that REGISTERS the row —
    /// ordinary create, fork, and broker staging — and carried unchanged by rename, restart and
    /// every tier change, because none of those makes a different session.
    ///
    /// It exists because the derivable fields cannot tell two instances apart.
    /// [`crate::tmux::session_name`] is a pure function of `(id, root)`, so a row recreated at the
    /// same id and root gets the IDENTICAL terminal name, and ordinary create leaves
    /// `conversation_id` `None` — measured: `create -> remove -> create` in one folder yields two
    /// rows agreeing on `(id, root, session, conversation_id)` exactly.
    ///
    /// AN EQUALITY PRECONDITION, NOT A CREDENTIAL. It answers "is the row in front of me the one
    /// that confirmation was opened against", which is a question about staleness and not about
    /// forgery; nothing here resists someone who can write this file, and nothing needs to. A row
    /// whose field a person deleted makes old confirmations FAIL CLOSED, which is the safe
    /// direction.
    ///
    /// `Option` because a registry written before the field existed has none, and a writer that
    /// predates it DROPS it on save. It is filled by an explicit migration, never by a read.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
}

/// A fresh row-instance token.
///
/// A UUID, so two machines and two processes cannot collide: the registering write holds the lease,
/// but a fork on one host and a create on another are two leases, and an id encoding time or a
/// counter would eventually agree across them. The value is OPAQUE — nothing parses it, and the
/// only operation on it is equality.
pub fn mint_instance_id() -> String {
    crate::job_engine::mint_uuid_v4()
}

impl ProjectEntry {
    /// A JOB row: a one-shot headless child that reports a result and exits.
    ///
    /// Nothing a human or the daemon starts applies to one. It has no conversation to resume (claude
    /// runs it with a pinned id but the run is over; codex never had a caller-chosen one), no agent
    /// waiting for a Message, and no autonomy dial — the broker retires it when its process is gone.
    pub fn is_job(&self) -> bool {
        self.launch
            .as_ref()
            .is_some_and(|launch| launch.kind == LaunchKind::Job)
    }

    /// Disabled and still mid-spawn: `launch.state` is `Pending`, `Attempted` or
    /// `FailedBeforeStart`. Every start path refuses such a row until the broker finishes it.
    pub fn is_staged_spawn(&self) -> bool {
        !self.enabled
            && self.launch.as_ref().is_some_and(|launch| {
                matches!(
                    launch.state,
                    LaunchState::Pending | LaunchState::Attempted | LaunchState::FailedBeforeStart
                )
            })
    }
}

/// The daemon's registry file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Registry {
    #[serde(default)]
    pub projects: Vec<ProjectEntry>,
}

/// How long a registry write waits for a competing writer before giving up.
///
/// Generous because non-blocking flock with a fixed delay is UNFAIR — roughly one waiter is
/// admitted per round, so N contending writers need N rounds. Reaching 2s means a wedged holder.
pub(crate) const WRITE_LOCK_TRIES: u32 = 100;
pub(crate) const WRITE_LOCK_DELAY: std::time::Duration = std::time::Duration::from_millis(20);

/// Why a registry write did not happen. The VARIANT is the contract; the message is for humans.
/// A corrupt file is deliberately NOT overwritten.
#[derive(Debug)]
pub enum UpdateError {
    /// Another process held the write lease for the whole budget. NOTHING was written, and the
    /// same call can simply be made again — this is the retryable family.
    Contended {
        path: std::path::PathBuf,
        waited_ms: u128,
    },
    /// The FILE could not be read or written: corrupt JSON, a permissions fault, a full disk.
    /// Retrying does not fix it, and a corrupt file was deliberately NOT overwritten. Shared with
    /// `state::try_append_answer`, so "the file" is the registry or a session's answers inbox.
    Unreadable(anyhow::Error),
}

impl UpdateError {
    /// Whether asking again under the same arguments could succeed.
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Contended { .. })
    }
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Contended { path, waited_ms } => write!(
                f,
                "another process is writing {} (held for over {waited_ms}ms) — nothing was changed",
                path.display()
            ),
            Self::Unreadable(e) => write!(f, "{e:#}"),
        }
    }
}

impl std::error::Error for UpdateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Contended { .. } => None,
            Self::Unreadable(e) => e.source(),
        }
    }
}

impl Registry {
    /// Load from `path`, or an empty registry when the file is absent.
    pub fn load(path: &Path) -> Result<Registry> {
        state::read_json_or(path, Registry::default())
    }

    /// Persist atomically, THROUGH an alias rather than over it.
    ///
    /// `write_json_atomic` renames a temporary file into place, and a rename REPLACES a symlink
    /// with a regular file. So saving through an alias used to split one fleet into two registries
    /// that then diverged in silence — measured by the Mac session on a 0.5.7 build, and on the
    /// build that first resolved the derived paths: the alias kept `enabled: false` and its target
    /// still said `true`. Resolving here writes the target, and the alias stays an alias.
    /// → `docs/decisions.md`, "a derived path is only as unique as the spelling it came from".
    pub fn save(&self, path: &Path) -> Result<()> {
        state::write_json_atomic(&crate::lease::canonical_registry(path), self)
    }

    /// Read-MODIFY-write under the registry write lease, refusing to clobber a CORRUPT file.
    ///
    /// An ABSENT file defaults (a first write is legitimate); a PRESENT-but-unparseable one
    /// returns `Err` WITHOUT saving. `load(path)?` running before `f` and before `save` is what
    /// makes "silently replace every project with an empty list" impossible by construction, so
    /// no mutation path may bypass this one.
    ///
    /// The lease is held across load → `f` → save and dropped here, so it is microseconds long
    /// and cannot deadlock with the dashboard singleton. [`lease`](Self::lease) extends that hold
    /// over a caller's own file work on purpose. It serialises writers; the atomic
    /// replace in [`save`](Self::save) stops a TORN file and does nothing about a LOST UPDATE:
    /// two writers load the same bytes and the second save discards the first's change with no
    /// error anywhere.
    ///
    /// THE TWO WAYS THE LOCK CAN FAIL ARE NOT THE SAME. Proceeding is the data-loss path;
    /// refusing merely fails an action the human can see and repeat.
    ///
    ///   * CONTENDED (`Ok(None)`) — the lock works and somebody holds it. Refuse.
    ///   * UNLOCKABLE (`Err`) — the lock file cannot even be created (read-only mount, exotic
    ///     filesystem). Proceed unlocked: a dashboard that cannot pause a session there is worse
    ///     than one unserialised write.
    pub fn update(path: &Path, f: impl FnOnce(&mut Registry)) -> Result<()> {
        Self::try_update(path, f).map_err(anyhow::Error::from)
    }

    /// [`update`](Self::update) with the failure kept as a TYPE.
    ///
    /// A caller mapping an outcome to an exit code must branch on the VARIANT, never the message:
    /// contention is retryable (the 3 family), an unreadable registry never is (the 1 family).
    pub fn try_update(
        path: &Path,
        f: impl FnOnce(&mut Registry),
    ) -> std::result::Result<(), UpdateError> {
        Self::lease(path)?.update(f)
    }

    /// The same lease, TAKEN AND HELD, for a caller whose file work must be atomic with its write:
    /// a cleanup that deletes the files a row names must not have a session re-created at that id
    /// underneath it. → `docs/decisions.md`, "the files a row names are deleted under its lease".
    pub fn lease(path: &Path) -> std::result::Result<WriteLease<'_>, UpdateError> {
        // The target's spelling, like the save itself: an alias and its target must serialise
        // against each other, not take a lock each.
        let lock = crate::lease::write_lock_path(&crate::lease::canonical_registry(path));
        let held = match crate::lease::acquire_with_retry(&lock, WRITE_LOCK_TRIES, WRITE_LOCK_DELAY)
        {
            Ok(Some(lease)) => Some(lease),
            Ok(None) => {
                return Err(UpdateError::Contended {
                    path: path.to_path_buf(),
                    waited_ms: u128::from(WRITE_LOCK_TRIES) * WRITE_LOCK_DELAY.as_millis(),
                });
            }
            Err(_) => None,
        };
        Ok(WriteLease { path, _lease: held })
    }

    /// The enabled projects the daemon should drive.
    pub fn enabled(&self) -> impl Iterator<Item = &ProjectEntry> {
        self.projects.iter().filter(|p| p.enabled)
    }
}

/// The registry write lease, held across work the closure form cannot contain.
///
/// ONE LOCK, AND THIS MODULE IS THE ONLY THING THAT TAKES IT, so a leased scope adds no lock to
/// order against. A nested [`Registry::try_update`] inside one cannot hang either: `flock` is per
/// open file description and the probe never blocks, so it reports `Contended` after its budget.
#[derive(Debug)]
pub struct WriteLease<'a> {
    path: &'a Path,
    /// `None` when the lock file could not even be created — see [`Registry::lease`].
    _lease: Option<crate::lease::ProjectLease>,
}

impl WriteLease<'_> {
    /// WHETHER THIS LEASE ACTUALLY HOLDS ITS LOCK. `false` means the lock file could not be
    /// created, and [`Registry::lease`] handed back an unlocked lease ON PURPOSE: an ordinary
    /// mutation proceeds, because a dashboard that cannot pause a session on a read-only mount is
    /// worse than one unserialised write.
    /// → `docs/decisions.md`, "Every registry mutation takes a write lease".
    ///
    /// THAT TRADE IS FOR A MUTATION, NOT FOR A DELETION. A caller whose leased scope DELETES files
    /// — a resume marker, a worktree, a state subtree — asks this and refuses, because the row it
    /// re-reads cannot protect files a concurrent writer is re-creating underneath it. The retain
    /// closure in `session_ops::drop_row` is the belt for the ROW alone; nothing guards the files.
    pub fn is_locked(&self) -> bool {
        self._lease.is_some()
    }

    /// Stamp a row-instance token onto every row that has none, under THIS lease.
    ///
    /// Returns how many rows were stamped. Zero does NOT write: a migration that rewrites the file
    /// on every dashboard start would touch the mtime of a file other processes watch, for nothing.
    ///
    /// NEVER FROM A READ. Deserialize, `--list` and the guard evaluation all leave a missing token
    /// missing, because minting during a read is pmtui writing to a row nobody asked it to change —
    /// and because a mint at guard time would hand the confirmation exactly the token it is meant to
    /// be comparing against.
    ///
    /// IT REFUSES AN UNHELD LEASE. `Registry::lease` yields a lease with no lock when the lock file
    /// itself could not be used, and a read-modify-write under that can lose a concurrent writer's
    /// row. Losing a row is worse than refusing to stamp one, and the refusal is not retryable
    /// because a broken lock path does not fix itself.
    ///
    /// RERUNNABLE BY DESIGN, and that is not only about crashes: a writer that predates the field
    /// DROPS it on save, so a machine can go from stamped back to unstamped. A later run mints a
    /// NEW token for such a row, which correctly refuses any confirmation captured before it.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    pub fn migrate_instance_ids(self) -> std::result::Result<usize, UpdateError> {
        if !self.is_locked() {
            return Err(UpdateError::Unreadable(anyhow::anyhow!(
                "could not lock {} — refusing to stamp row identities without the write lease",
                self.path.display()
            )));
        }
        let missing = Registry::load(self.path)
            .map_err(UpdateError::Unreadable)?
            .projects
            .iter()
            .filter(|p| p.instance_id.is_none())
            .count();
        if missing == 0 {
            return Ok(0);
        }
        let mut stamped = 0;
        self.update(|reg| {
            for row in &mut reg.projects {
                if row.instance_id.is_none() {
                    row.instance_id = Some(mint_instance_id());
                    stamped += 1;
                }
            }
        })?;
        Ok(stamped)
    }

    /// The read-MODIFY-write under the lease already held — the ONE load → `f` → save every
    /// mutation goes through. Consumes the lease, so the hold ends with the save.
    pub fn update(self, f: impl FnOnce(&mut Registry)) -> std::result::Result<(), UpdateError> {
        let mut reg = Registry::load(self.path).map_err(UpdateError::Unreadable)?;
        f(&mut reg);
        reg.save(self.path).map_err(UpdateError::Unreadable)
    }
}

#[cfg(test)]
mod tests;
