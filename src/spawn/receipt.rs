//! The dashboard-owned receipt: how far a request got, and what the agent should do next.
//! A receipt never carries the Message.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::clock::Epoch;
use crate::registry::{Engine, LaunchState};

/// Where a request stands. The first three states are in progress; the rest are final.
///
/// The LAUNCH outcomes (`Ready`, `NeedsAttention`, `Failed`, `OutcomeUnknown`) are v1's and keep
/// their meaning, except that `Ready` now reads as "launched and running" — for a job row it is no
/// longer where the story ends. The JOB outcomes below it are what the broker records when a job
/// child's process is gone.
///
/// `Unclaimed` IS THE ONE STATE NO RECEIPT EVER CARRIES. It is what `spawn --status` reports for a
/// request file with no receipt beside it, because the alternative was silence: on a host whose
/// dashboard is closed nothing takes the broker lease, requests sit staged, and the listing
/// answered `children: []` while they did. It lives in this enum rather than in a second document
/// key so that a parent still branches on ONE `state` vocabulary.
/// → `docs/decisions.md`, "an unclaimed request is reported, not omitted".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptState {
    /// No receipt exists yet: nothing has picked this request up. Never written to a receipt file.
    Unclaimed,
    Claimed,
    Staged,
    Launching,
    Ready,
    NeedsAttention,
    Failed,
    OutcomeUnknown,
    /// The job finished its task. Its row is retired.
    Done,
    /// The job stopped because it needs a person. Its row is kept for one.
    NeedsHuman,
    /// The job's process is gone and left no usable report: it crashed or was killed.
    EndedWithoutResult,
    /// The job was stopped deliberately, by its parent or by a human.
    Cancelled,
}

impl ReceiptState {
    /// Every variant, in declaration order, so a test can iterate the whole enum.
    ///
    /// HERE rather than in the test that reads it. A hand-kept copy beside the assertions drifts
    /// from the enum silently — the `ErrorCode::ALL` below exists because its copy did, and
    /// `job_failed` went untested for exactly as long as the skill told agents to branch on it.
    /// Next to the definition, a new variant and this list are one screen apart.
    pub const ALL: [ReceiptState; 12] = [
        Self::Unclaimed,
        Self::Claimed,
        Self::Staged,
        Self::Launching,
        Self::Ready,
        Self::NeedsAttention,
        Self::Failed,
        Self::OutcomeUnknown,
        Self::Done,
        Self::NeedsHuman,
        Self::EndedWithoutResult,
        Self::Cancelled,
    ];

    /// True for every launch outcome and every job outcome — everything a parent may stop polling on.
    pub fn is_final(self) -> bool {
        matches!(
            self,
            ReceiptState::Ready
                | ReceiptState::NeedsAttention
                | ReceiptState::Failed
                | ReceiptState::OutcomeUnknown
                | ReceiptState::Done
                | ReceiptState::NeedsHuman
                | ReceiptState::EndedWithoutResult
                | ReceiptState::Cancelled
        )
    }

    /// True once a JOB's own work has ended, whatever became of it. `Ready` is excluded: for a job it
    /// means the run is still going, which is why the broker keeps watching a settled `Ready` row.
    pub fn is_job_terminal(self) -> bool {
        matches!(
            self,
            ReceiptState::Done
                | ReceiptState::NeedsHuman
                | ReceiptState::EndedWithoutResult
                | ReceiptState::Cancelled
                | ReceiptState::Failed
        )
    }
}

/// Why a spawn did not produce a ready child. The first four are raised by the command, the
/// rest by the dashboard.
///
/// A CODE NOTHING CAN CONSTRUCT IS WORSE THAN NONE, because the skill tells an agent to branch on
/// these by name: `NestedSpawnRefused` left with the depth rule and `ChildLimitReached` with the
/// per-parent cap, rather than staying here as something an agent would wait for forever.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    NotInASession,
    InvalidArgument,
    RequestConflict,
    RequestUnwritable,
    ParentNotFound,
    DirNotFound,
    /// The directory exists but is neither inside the parent's root nor another session's root.
    DirNotAllowed,
    MessageTooLong,
    InvalidRequest,
    RegistryUnreadable,
    LaunchFailed,
    ReadinessUnknown,
    /// A job child ran and reported that its task failed. Raised so a `failed` receipt ALWAYS carries
    /// an `error.code` — v1's contract is "act on `error.code`", and a job failure must not be the one
    /// `failed` that has none. The result's summary is the message, and `result` carries the rest.
    JobFailed,
    /// A receipt is THERE for this request and this build could not interpret it, so the command
    /// refuses rather than answering as though nothing had been recorded. Retrying does not help —
    /// the receipt has to become readable, by an upgrade or by restoring it.
    /// → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
    ReceiptUnreadable,
}

impl ErrorCode {
    /// Every variant, in declaration order. The wire-name test iterates this and asserts its own
    /// pair list is the same length, so a new code cannot ship with an untested name — which is
    /// what happened to [`Self::JobFailed`], the one code the spawn skill tells an agent to branch
    /// on by name.
    pub const ALL: [ErrorCode; 14] = [
        Self::NotInASession,
        Self::InvalidArgument,
        Self::RequestConflict,
        Self::RequestUnwritable,
        Self::ParentNotFound,
        Self::DirNotFound,
        Self::DirNotAllowed,
        Self::MessageTooLong,
        Self::InvalidRequest,
        Self::RegistryUnreadable,
        Self::LaunchFailed,
        Self::ReadinessUnknown,
        Self::JobFailed,
        Self::ReceiptUnreadable,
    ];
}

/// A machine-readable code with a human-readable explanation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnError {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NextActionKind {
    Wait,
    Attach,
}

/// What to run next, as an exact argv (executable and target included).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextAction {
    pub kind: NextActionKind,
    pub argv: Vec<String>,
}

/// The child session a receipt reports on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptSession {
    pub id: String,
    pub title: Option<String>,
    pub display_name: Option<String>,
    pub root: PathBuf,
    pub agent: Engine,
    pub model: Option<String>,
    pub spawned_by: String,
    pub tmux_session: String,
    /// THE PRIVATE TMUX SERVER THE CHILD RUNS ON, so a later reader probes the right one.
    ///
    /// `tmux_session` alone is not enough: the broker lease is keyed on the registry, and a tmux
    /// server OUTLIVES the dashboard that started it, so the next dashboard to take the lease asks
    /// its OWN socket about a child still running on the previous one. `has-session` there exits
    /// non-zero rather than erroring, so a running child read as dead and its row was retired or
    /// answered `cancelled`.
    /// → `docs/decisions.md`, "a receipt records the socket its child runs on".
    ///
    /// EMPTY for a receipt an older build wrote, which the reader treats as "this socket" — the
    /// behaviour before the field existed.
    #[serde(default)]
    pub socket: String,
    /// WHICH SERVER PROCESS answered the launch, `<pid>:<start_time>`, for the reader that has no
    /// row left to ask. The socket above is an ADDRESS, and the process behind an address can
    /// change — a receipt is the ONLY record an orphan sweep has, so without this it finalizes a
    /// FINAL answer on a stranger's word. Empty when unknown, which is unverifiable and never
    /// compares equal. → `docs/decisions.md`, "a socket path is an address, not a server process".
    #[serde(default)]
    pub server: String,
    pub state_dir: PathBuf,
}

/// The dashboard's answer to one request, replaced atomically as the request advances.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnReceipt {
    pub schema_version: u32,
    pub request_id: String,
    pub state: ReceiptState,
    pub claimed_by: Option<String>,
    pub session: Option<ReceiptSession>,
    pub launch_state: Option<LaunchState>,
    pub error: Option<SpawnError>,
    pub next_action: Option<NextAction>,
    /// [`SpawnArgs::args_hash`](super::SpawnArgs::args_hash) of the arguments this request id was
    /// answered for; `None` for a request whose content could not be read, and for a receipt
    /// written before the field existed. Receipts outlive their requests, so the command compares
    /// it on a replay: another hash under the same id is a conflict even after cleanup.
    #[serde(default)]
    pub args_hash: Option<String>,
    /// WHICH FORM THIS REQUEST ASKED FOR. The receipt is the only record that outlives both the
    /// request file and (for a job) the row, so this is where a later command learns whether the id
    /// named a one-shot job or a session: `--cancel` refuses a session, because closing a session is
    /// the human's `d`, and without the kind that refusal would work until the request file was
    /// cleaned up and then silently stop working. Absent means `Job`; see [`super::default_kind`].
    #[serde(default = "super::default_kind")]
    pub kind: crate::registry::LaunchKind,
    /// What a job child reported when it ended, absent until then and absent for a chat child.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<super::JobResult>,
    /// WHERE THE WORK IS, for a job that ran in its own git worktree. Absent for a chat child, for a
    /// project that is not a repository, and until the run ends. A parent reads this to say what its
    /// child produced; nothing here is integrated without a human.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<ReceiptWork>,
    pub updated_at: Epoch,
}

/// The branch a job committed on, and what it changed there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptWork {
    /// The branch the child owned. It outlives the worktree directory and the row.
    pub branch: String,
    /// The commit it produced, absent when it committed nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Paths its commits changed, so a parent can say what moved without reading a diff.
    ///
    /// BOUNDED AT WRITE TIME IN BYTES, because this is the receipt's only unbounded field and its
    /// READER refuses anything over `MAX_REQUEST_BYTES`. `TOUCHED_MAX` caps the count first, but
    /// the bound that matters is the serialized document's size: a count cap alone was measured
    /// insufficient. See `fit_receipt`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touched: Vec<String>,
    /// How many paths there really were, when [`Self::touched`] was cut to fit.
    ///
    /// Absent when nothing was cut, so an untruncated receipt is byte-identical to before. The
    /// "keep the answer, name what went" shape `JobResult::clamped` and `checkpoint.json` use —
    /// a parent must be able to tell a three-file job from a three-thousand-file one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touched_total: Option<usize>,
    /// It left changes it never committed. They exist only in its worktree, which is therefore kept.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncommitted: bool,
}
