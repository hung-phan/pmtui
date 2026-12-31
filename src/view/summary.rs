//! The one READABLE projection of a session, for everything outside the dashboard's own frame.
//! `ProjectView` is the TUI's working set (34 fields, handles to detached work); serializing it
//! would make the internal model a public contract.
//!
//! ONE TYPE, ONE CONSTRUCTOR ([`SessionSummary::of`]): `message --list` built its own `Peer` by
//! hand and took `display_name` RAW while the dashboard normalized it — one field, two answers.
//!
//! `working` comes from the agent's own turn-end signal FILE, not a screen scrape, and is forced
//! `None` on a Standard row. The dashboard REFINES it with a pane observation (`merge_activity`),
//! which needs a live driver and two ticks — so from a one-shot read `None` means NOT KNOWN,
//! never idle. A caller that reads `null` as idle reports a working agent as finished.

use serde::{Deserialize, Serialize};

use crate::clock::Epoch;
use crate::registry::{Engine, Mode, ProjectEntry};
use crate::state::Tier;
use crate::view::ProjectView;

/// What one session looks like from outside the dashboard process.
///
/// Field order is the order a reader wants it: who it is, what it is, how it is, and whether
/// anyone is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    /// THE ADDRESS. Unique by construction, and what every command takes.
    pub id: String,
    /// The label a human gave it, NORMALIZED the way the dashboard shows it — a name it rejects
    /// is absent here rather than passed through raw.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The project directory. Already public through `message --list`, so not newly exposed.
    pub root: String,
    /// `claude`, `codex`, or `default` when the row names none.
    pub engine: String,
    /// A one-shot headless child that reports a result and exits. Nothing reads a message to one.
    pub job: bool,
    /// The session whose agent asked for this row, when one did.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawned_by: Option<String>,
    /// A spawn request staged this row and its broker has not launched it yet. Omitted when false,
    /// and absent from an older host, which reads as not staged — what it was before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub staged: bool,
    /// THE ROW INSTANCE, published so a dashboard can capture it when a confirmation opens and hand
    /// it back as `--expect-instance`. Absent from a host that predates the field, and from a row
    /// no migration has stamped — in both cases the guarded verb refuses rather than guessing.
    /// → `docs/decisions.md`, "a guarded verb compares a row instance, not a row address".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,

    /// Whether anything drives it: `false` is paused.
    pub enabled: bool,
    /// The autonomy dial, absent when no per-session config has been written yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tier: Option<Tier>,
    pub mode: Mode,

    /// The glanceable posture, as the dashboard words it: `needs you`, `working`, `monitoring`,
    /// `running`, `stuck`, `done`, `fresh`.
    pub state: String,
    /// Whether a human decision is open. The ONE field a coordinator should branch on.
    pub needs_you: bool,
    /// The dashboard's short hint for what happens next. Prose for a human, never a contract.
    ///
    /// `default` IS LOAD-BEARING, not tidiness: `skip_serializing_if` omits this field whenever
    /// the hint is empty, and without a default the document THIS TYPE PRINTS cannot be read
    /// back — one session with no hint made the whole listing unparseable. Every other skipped
    /// field here is an `Option`, which serde already treats as optional on the way in; a
    /// `String` is not, so it is the one that needed saying. Found by the first consumer to
    /// deserialize a real `message --list --json`, against a fleet of ten sessions.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub next_action: String,
    /// How long the OLDEST open decision has been waiting. Absent when nothing is waiting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waiting_s: Option<i64>,
    /// THE OPEN DECISIONS THEMSELVES — the question and the options, so a reader can show what is
    /// being asked rather than only that something is. `needs_you` says a human is wanted; this
    /// says what for. Empty when nothing is waiting, and empty on a row nothing would deliver an
    /// answer for (the projection's own rule, unchanged here).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stops: Vec<crate::state::Stop>,

    /// Mid-turn, per the agent's own turn-end signal file. `null` is NOT KNOWN — see the module
    /// doc. Never read it as idle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub working: Option<bool>,
    /// Whether a live pane confirmed `working`. False from a one-shot read, which has no driver
    /// and no cross-tick state to confirm idle with.
    pub working_confirmed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_activity: Option<Epoch>,
    /// The human heartbeat in seconds, as the row's state line shows it. `None` where the ledger
    /// names none; a reader takes that as the harness default, never as "no nudges".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cadence_s: Option<u64>,

    /// Its agent's pane is up, so a message could land.
    ///
    /// ONLY AS GOOD AS THE SOCKET. `message_cli::run_list` takes it from `$TMUX` or `DEFAULT_SOCKET`, so
    /// a reader with no pane of its own — every `ssh host -- pmtui message --list` — gets `false`
    /// for every row, including a running one. A remote dashboard asks its own `capture-pane`
    /// instead (`remote::fleet::pane_gone`). Measured: a session visibly rendering its transcript
    /// was reported `live: false` over ssh.
    pub live: bool,
    /// A human is in that pane, so nothing else may type into it.
    ///
    /// SAME LIMIT AS [`SessionSummary::live`], which it is computed from: an ssh reader gets
    /// `false` for every row, so a remote row never shows the attach chip even when somebody IS
    /// attached there. That is an OMISSION rather than a false claim, which is why it is recorded
    /// here instead of fixed: the far host's own gate still refuses a send or a fork into an
    /// attached pane, so no action is taken on the wrong answer.
    pub attached: bool,
}

impl SessionSummary {
    /// Project one row. `confirmed` says whether `view.agent_working` carries a pane confirmation
    /// on top of the hook's file — true only from the dashboard's own refresh.
    ///
    /// Takes the registry entry as well as the view because identity lives on the row and
    /// `read_agent_loop` does not fill it: a caller outside the dashboard has both.
    pub fn of(entry: &ProjectEntry, view: &ProjectView, now: Epoch, confirmed: bool) -> Self {
        Self {
            id: entry.id.clone(),
            instance_id: entry.instance_id.clone(),
            // The DRIFT FIX. `message --list` took this raw; the dashboard normalizes it.
            name: crate::registry::normalize_display_name(
                entry.display_name.as_deref().unwrap_or_default(),
            )
            .ok()
            .flatten(),
            root: entry.root.to_string_lossy().into_owned(),
            engine: entry.engine.map_or("default", Engine::label).to_string(),
            job: entry.is_job(),
            spawned_by: entry.spawned_by.clone(),
            staged: entry.is_staged_spawn(),
            enabled: entry.enabled,
            tier: view.tier,
            mode: entry.mode,
            state: view.posture.label().to_string(),
            needs_you: view.posture.needs_attention(),
            next_action: view.next_action.clone(),
            // Clamped at zero: a clock that moved backwards must not report a negative wait.
            waiting_s: view
                .oldest_stop_since
                .map(|since| (now - since).max(0))
                .filter(|_| view.posture.needs_attention()),
            stops: view.stops.clone(),
            working: view.agent_working,
            working_confirmed: confirmed && view.agent_working.is_some(),
            last_activity: view.last_activity,
            cadence_s: view.cadence_s,
            live: view.session_live,
            attached: view.human_attached,
        }
    }
}
