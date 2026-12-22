//! `pmtui spawn --status`: every child this session asked for, in one call.
//!
//! A parent cannot know how long its child will take, so any `--wait` it picks is a guess. This is the
//! answer to that: dispatch, do your own work, and when you next come up for air ask what became of all
//! of them. No ids to carry between turns and no clock to tune — and still no bound imposed on a child,
//! because the bound stays the parent's (`--cancel`) rather than the dashboard's.
//!
//! READ-ONLY and sandbox-safe, exactly like the rest of the command: it reads its OWN session's
//! `spawn-requests/` directory through the same hardened reader, and never touches the registry, tmux,
//! or the user's home.

use agent_manager::clock::Epoch;
use agent_manager::registry::LaunchKind;
use agent_manager::spawn::{self, ReceiptState, ReceiptWork};
use serde::Serialize;

/// One child, as its parent's receipt describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ChildStatus {
    pub request_id: String,
    /// The child's session id, absent only for a request answered before a row existed.
    pub id: Option<String>,
    pub title: Option<String>,
    /// The receipt's state, verbatim — `ready` means the job is RUNNING — or `unreadable`.
    pub state: StatusState,
    /// What the child reported, why it ended without reporting, or why its receipt cannot be read.
    pub summary: Option<String>,
    /// A one-shot job or a session, from the receipt — which outlives both the request file and a
    /// job's row. A parent reads it to know that `ready` means "still running" for a job and "no
    /// result is coming" for a session.
    /// `null` exactly on an `unreadable` entry: the receipt is the only thing that knows a child's
    /// kind, and that entry exists because it cannot be read. A parent that follows the skill stops
    /// on `unreadable` and never reads this.
    pub kind: Option<LaunchKind>,
    /// What the child produced: the branch, the commit, and what it changed there. `null` for a
    /// session, for a project that is not a repository, until the run ends, and for a `cancelled`
    /// receipt (which is job-terminal, so the harvest never fills it in afterwards). The dashboard
    /// OBSERVED this from git; the child does not assert it.
    ///
    /// NOT the receipt's own [`ReceiptWork`], which carries `skip_serializing_if` on four of its
    /// five fields: embedding it verbatim omitted `touched` on exactly the clean case, against this
    /// document's contract that a parent's parse never branches on shape. See [`StatusWork`].
    pub work: Option<StatusWork>,
    pub updated_at: Epoch,
}

/// The state a LISTING reports: a receipt's own state, or the one thing a receipt can never say
/// about itself — that this build cannot interpret it.
///
/// NOT a `ReceiptState` variant. That enum is deserialized FROM a receipt file, so every value in
/// it becomes a value a file may carry; `unclaimed` measured that harm already. This one is
/// write-only, and nothing parses a listing back into a receipt.
/// → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StatusState {
    Receipt(ReceiptState),
    /// A receipt is THERE and this build could not interpret it. Not a lifecycle state and never
    /// terminal: the child may be running, finished or waiting, and this entry says only that its
    /// own receipt cannot answer.
    Unreadable,
}

/// A plain string, the same shape a `ReceiptState` serializes to, so a parent's parse of the
/// `state` field does not branch on which arm produced it.
impl serde::Serialize for StatusState {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            StatusState::Receipt(state) => state.serialize(serializer),
            StatusState::Unreadable => serializer.serialize_str("unreadable"),
        }
    }
}

/// How many of a child's touched paths the LISTING carries. The receipt's own `TOUCHED_MAX` is 256
/// and `fit_receipt` bounds ONE receipt as a file; this listing is up to `MAX_RECEIPTS_LISTED`
/// (256) of them in one document a coordinator reads on EVERY wake, so the receipt's bound is not
/// this document's bound. 256 × 256 paths would be megabytes of an agent's context.
///
/// A COUNT, NOT BYTES, which `src/spawn/files.rs` measured insufficient for this very field — there
/// is still no per-entry clamp, so a pathological path length is still unbounded here. It cuts the
/// realistic case (~40-byte paths) by 16×, and the document's dominant term is untouched anyway:
/// 256 × `SUMMARY_MAX` is about 1 MiB of summaries either way. This bounds an ADDITION to the
/// document, not the document.
/// → `docs/decisions.md`, "the child listing carries what the child produced".
const STATUS_TOUCHED_MAX: usize = 16;

/// A child's work, as the LISTING reports it: every field always present, and `touched` bounded for
/// this document rather than for one receipt file.
///
/// `touched_total` is the REAL count whatever the cut, so a reader can always tell a three-file job
/// from a three-thousand-file one — the "keep the answer, name what went" shape `JobResult::clamped`
/// uses. Read the whole list from the dispatch form, which prints one receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct StatusWork {
    pub branch: String,
    pub commit: Option<String>,
    pub touched: Vec<String>,
    pub touched_total: usize,
    pub uncommitted: bool,
}

impl From<ReceiptWork> for StatusWork {
    fn from(work: ReceiptWork) -> Self {
        // The receipt's own `touched_total` is set only when `write_receipt` had to cut, so the
        // real total is that value when present and the list's own length otherwise.
        // `max`, because the skill reads "a total above the list length" as "the list was cut": a
        // receipt whose `touched_total` is below its own list would make that rule lie.
        let total = work
            .touched_total
            .unwrap_or(work.touched.len())
            .max(work.touched.len());
        let mut touched = work.touched;
        touched.truncate(STATUS_TOUCHED_MAX);
        Self {
            branch: work.branch,
            commit: work.commit,
            touched,
            touched_total: total,
            uncommitted: work.uncommitted,
        }
    }
}

/// Every receipt in the calling session's requests directory, oldest first.
///
/// Oldest first because a parent reads this like a log: the newest line is the thing that just changed.
pub(crate) fn run_status(env: &dyn Fn(&str) -> Option<String>) -> Result<Vec<ChildStatus>, String> {
    let (session, state_dir) = crate::spawn_cli::session_env(env)?;
    let dir = spawn::requests_dir(&state_dir);
    // THE REQUESTS NOTHING HAS TAKEN, FIRST, so the receipt cap cannot starve them. Only a pmtui
    // dashboard claims a request, so on a host whose dashboard is closed one sits here with no
    // receipt beside it, and a receipt-only listing answered `children: []` while two of them
    // waited — measured, and the reason this arm exists.
    //
    // FIRST because receipts are TOMBSTONES THAT ARE NEVER REMOVED and `list_receipt_ids` caps at
    // `MAX_RECEIPTS_LISTED` by lexicographic id, which for UUIDs is an arbitrary ancient subset. A
    // review measured the obvious order: taking receipts first and giving the rest of the budget to
    // requests meant that past 256 receipts a waiting request NEVER appeared again — the same
    // silence with noise on top, on exactly the long-lived projects most likely to leave one
    // unclaimed. An unclaimed request is news; a tombstone is history. If 256 requests are
    // unclaimed, that is the only thing this listing has to say.
    //
    // A request this session did not write is NOT one of its children, so the owner check is the
    // same `load_request_entry` the broker uses.
    // → `docs/decisions.md`, "an unclaimed request is reported, not omitted".
    let mut children: Vec<ChildStatus> = spawn::list_requests(&dir)
        .into_iter()
        .filter_map(|listed| match listed {
            spawn::Listed::Request(id) => Some(id),
            spawn::Listed::Skipped { .. } => None,
        })
        // A RECEIPT THAT EXISTS BUT CANNOT BE READ IS STILL A RECEIPT. Testing the parsed set
        // instead reported an oversized, truncated or EACCES receipt as `unclaimed` — a positive
        // claim that nothing picked the request up, which the skill turns into "tell the human no
        // dashboard is running", beside a child that may well be running. Measured by a review.
        // `symlink_metadata`, NOT `exists`: `exists` FOLLOWS the link and answers false for a
        // dangling one, while `list_receipt_ids` lists by file NAME and lists it anyway — so one
        // dangling `<id>.receipt.json` produced TWO entries for one request, an `unreadable` one and
        // an `unclaimed` one that positively claims nothing picked the request up. The same lstat
        // the request side already uses (`request_file_present`, `publish_request`).
        .filter(|id| spawn::receipt_path(&dir, id).symlink_metadata().is_err())
        .filter_map(|id| {
            let req = spawn::load_request_entry(&dir, &id, &session).ok()?;
            Some(ChildStatus {
                request_id: req.request_id.clone(),
                // NO SESSION, NO TITLE FROM A ROW, NO SUMMARY: nothing has run. The title is the
                // one the PARENT asked for, which is all there is to show.
                id: None,
                title: req.args.title.clone(),
                state: StatusState::Receipt(ReceiptState::Unclaimed),
                summary: None,
                kind: Some(req.args.kind),
                work: None,
                // The request's own stamp, so an unclaimed entry sorts by when it was ASKED FOR.
                // It is the only time this request has.
                updated_at: req.created_at,
            })
        })
        .take(spawn::MAX_RECEIPTS_LISTED)
        .collect();
    let room = spawn::MAX_RECEIPTS_LISTED.saturating_sub(children.len());
    children.extend(
        spawn::list_receipt_ids(&dir)
            .into_iter()
            .filter_map(|id| {
                // A PRESENT RECEIPT FILE ALWAYS YIELDS EXACTLY ONE ENTRY, because the dedup filter
                // above has already taken the request out of the unclaimed arm on the strength of
                // that file. `read_receipt(…).ok().flatten()?` dropped the entry instead, so a
                // receipt this build cannot parse made the child VANISH from the one command whose
                // whole job is to say what became of each child.
                // → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
                let receipt = match spawn::read_receipt_disposition(&dir, &id) {
                    // Removed between the listing and this read. Nothing speaks for the id now, and
                    // a later `--status` finds it in the unclaimed arm.
                    spawn::ReceiptRead::Missing => return None,
                    spawn::ReceiptRead::Understood(receipt) => *receipt,
                    spawn::ReceiptRead::Illegal { detail }
                    | spawn::ReceiptRead::Unsupported { detail }
                    | spawn::ReceiptRead::Unreadable { detail } => {
                        return Some(unreadable_entry(&dir, &id, &detail));
                    }
                };
                Some(ChildStatus {
                    request_id: receipt.request_id,
                    id: receipt.session.as_ref().map(|s| s.id.clone()),
                    title: receipt.session.as_ref().and_then(|s| s.title.clone()),
                    state: StatusState::Receipt(receipt.state),
                    // The result's summary when the child reported one, else the error that explains why it
                    // did not. ONE field, because a parent reads one line per child.
                    summary: receipt
                        .result
                        .as_ref()
                        .map(|found| found.summary.clone())
                        .or_else(|| receipt.error.as_ref().map(|e| e.message.clone())),
                    kind: Some(receipt.kind),
                    work: receipt.work.map(StatusWork::from),
                    updated_at: receipt.updated_at,
                })
            })
            .take(room),
    );
    children.sort_by(|a, b| {
        a.updated_at
            .cmp(&b.updated_at)
            .then_with(|| a.request_id.cmp(&b.request_id))
    });
    Ok(children)
}

/// The entry a receipt that could not be interpreted still owes its parent.
///
/// `updated_at` is the FILE's modification time rather than the document's `updated_at`: the file is
/// there and its own field is not legible, and the two mean the same thing — when this receipt last
/// changed. `0` only when even `stat` fails, which keeps the entry in the listing rather than
/// dropping it over a timestamp.
///
/// The summary is the disposition's own `detail`, which QUOTES the raw `state` spelling when the
/// file had one — the word the newer writer used is the one thing a parent can usefully relay.
fn unreadable_entry(dir: &std::path::Path, id: &str, detail: &str) -> ChildStatus {
    let updated_at = std::fs::symlink_metadata(spawn::receipt_path(dir, id))
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs() as Epoch);
    ChildStatus {
        request_id: id.to_string(),
        id: None,
        title: None,
        state: StatusState::Unreadable,
        summary: Some(detail.to_string()),
        kind: None,
        work: None,
        updated_at,
    }
}

/// The word a parent acts on. `ready` is deliberately NOT called "ready": for a job it means the run is
/// still going, and treating a launch as an answer is the whole mistake this listing exists to prevent.
pub(crate) fn status_word(state: StatusState) -> &'static str {
    let state = match state {
        StatusState::Receipt(state) => state,
        // NOT a guess at the lifecycle. A parent must stop here, and the skill tells it to.
        StatusState::Unreadable => return "receipt cannot be read",
    };
    match state {
        // NOT "starting": nothing has taken this request, which is the whole point of listing it.
        ReceiptState::Unclaimed => "not picked up yet",
        ReceiptState::Claimed | ReceiptState::Staged | ReceiptState::Launching => "starting",
        ReceiptState::Ready => "running",
        ReceiptState::Done => "done",
        ReceiptState::NeedsHuman => "needs a human",
        ReceiptState::Failed => "failed",
        ReceiptState::EndedWithoutResult => "ended without a result",
        ReceiptState::Cancelled => "cancelled",
        ReceiptState::NeedsAttention => "needs attention",
        ReceiptState::OutcomeUnknown => "outcome unknown",
    }
}

/// One line per child: `<state> <id> "<title>" on <branch> — <summary>`, newest last. Says so plainly when there are
/// none, rather than printing nothing and leaving a parent to wonder whether the command worked.
/// The document a FAILED listing prints under `--json`, on stdout, alongside its exit 1.
///
/// `docs/SPEC.md` requires that a command which prints JSON prints it on a nonzero exit too, and
/// tells an agent to read the document rather than the code. A bare stderr line is not a document:
/// an agent that asked for JSON and parsed stdout got an empty string and no reason.
///
/// [`run_status`] has exactly one error source — [`crate::spawn_cli::session_env`] — so the code is
/// always `not_in_a_session`, and it is the real [`spawn::ErrorCode`] rather than a literal, so the
/// wire name cannot drift from the one every other spawn document uses.
pub(crate) fn render_status_error_json(message: &str) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "schema_version": spawn::SCHEMA_VERSION,
        "state": "failed",
        "exit_code": 1,
        "error": spawn::SpawnError {
            code: spawn::ErrorCode::NotInASession,
            message: message.to_string(),
        },
    }))
    .unwrap_or_default()
}

pub(crate) fn render_status_plain(children: &[ChildStatus]) -> String {
    if children.is_empty() {
        return "no children: this session has not spawned any".to_string();
    }
    children
        .iter()
        .map(|child| {
            let id = child.id.as_deref().unwrap_or(&child.request_id);
            let title = child
                .title
                .as_deref()
                .map(|t| format!(" {t:?}"))
                .unwrap_or_default();
            let summary = child
                .summary
                .as_deref()
                .map(|s| format!(" \u{2014} {}", s.lines().next().unwrap_or("").trim()))
                .unwrap_or_default();
            // The branch before the summary, because a summary is a sentence and this is an
            // address. GATED ON THE COMMIT, not on `work`: the harvest sets `work` whenever the job
            // had a worktree at all (`job_worktree(row).map(…)`), so an uncommitted-only child has a
            // branch that holds nothing, and naming it here asserted an address for work that is
            // not there. `work.uncommitted` reports that case to a `--json` reader; this line does
            // not carry it, so a dirty-only child reads here like one that produced nothing.
            let branch = child
                .work
                .as_ref()
                .filter(|w| w.commit.is_some())
                .map(|w| format!(" on {}", w.branch))
                .unwrap_or_default();
            format!("{} {id}{title}{branch}{summary}", status_word(child.state))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Serialize)]
struct StatusEnvelope<'a> {
    schema_version: u32,
    children: &'a [ChildStatus],
}

/// `{"schema_version", "children":[…]}` — an ARRAY even for one child, so a parent's parse never has to
/// branch on how many it has.
pub(crate) fn render_status_json(children: &[ChildStatus]) -> String {
    serde_json::to_string_pretty(&StatusEnvelope {
        schema_version: spawn::SCHEMA_VERSION,
        children,
    })
    .unwrap_or_default()
}
