//! The spawn protocol: an agent inside a managed session publishes one request file into its own
//! state directory, which every sandbox can write; the dashboard is the only process that turns a
//! request into a registry row, and answers in a receipt beside it. pmd publishes one too, for a
//! session's due schedule.
//!
//! `request` is the agent-owned schema plus the normalized argument hash that makes a replay
//! recognizable, `receipt` the dashboard-owned answer, `result` the job report the HARNESS writes,
//! `files` the hardened I/O both sides go through. Every item is re-exported here.

mod files;
mod prompt;
mod receipt;
mod request;
mod result;

#[cfg(test)]
mod tests;

/// The `schema_version` of every REQUEST this build writes and accepts. Unchanged by the job work: a
/// request's fields are the same ones v1 published, so an older reader still accepts a new request.
pub const SCHEMA_VERSION: u32 = 1;

/// The `schema_version` of every RECEIPT this build writes.
///
/// The receipt schema a dashboard writes. v1 answered a request; v2 added a job's `result` and its job
/// states; v3 added the `work` block a job's own git worktree produces. A reader tolerates a newer minor
/// shape because every added field is defaulted, so an older receipt still loads.
pub const RECEIPT_SCHEMA_VERSION: u32 = 3;
/// The directory, inside a session's state directory, that holds its requests and receipts.
pub const REQUESTS_DIR: &str = "spawn-requests";
/// The largest request (or receipt) file the dashboard reads.
pub const MAX_REQUEST_BYTES: u64 = 64 * 1024;
/// The most children that may be LIVE at once across the whole dashboard, counting those already
/// on their way. GLOBAL rather than per-parent: depth is unbounded, so a per-parent budget renewed
/// at each level bounds nothing. Over the ceiling a request is left UNCLAIMED rather than refused —
/// it stays durable, the caller reads `queued`, and it is claimed when a child exits.
pub const MAX_LIVE_CHILDREN: usize = 16;

/// The most unfinished requests the dashboard processes per parent directory at once.
pub const MAX_UNFINISHED_PER_PARENT: usize = 16;
/// The most receipts one `pmtui spawn --status` lists. Nothing caps how many children a parent asks
/// for, so this bounds one listing rather than the fan-out; it is slack for a long-lived session's
/// tombstones rather than a limit anyone should reach.
pub const MAX_RECEIPTS_LISTED: usize = 256;

/// The most unsettled request entries the dashboard opens per parent directory in one refresh; a
/// settled request (its receipt already final) is skipped without opening anything.
pub const MAX_OPENED_PER_PARENT: usize = 64;
/// The longest `task_title` a spawned child may carry, in characters.
pub const TITLE_MAX_CHARS: usize = 120;
/// How long a request file is kept after its receipt became final. The receipt itself is kept
/// for good, as a tombstone.
pub const RETENTION_SECS: i64 = 7 * 24 * 3600;

/// What a request or receipt WITHOUT a `kind` field asked for: a job.
///
/// The serde default for BOTH files, and deliberately not [`LaunchKind`]'s own `Default` (`Chat`),
/// which is right for a ROW — v1 staged only interactive children, so a row written then was one.
/// A FILE without the field was written by a build whose only form was the job, so reading it as
/// `Chat` would claim an agent asked for a session it never asked for. One function, because the
/// two readers must not disagree.
pub fn default_kind() -> crate::registry::LaunchKind {
    crate::registry::LaunchKind::Job
}

pub use files::{
    Listed, Publish, ReceiptRead, ScanEntry, cancel_path, cancel_requested, is_valid_request_id,
    list_receipt_ids, list_requests, load_request_entry, publish_cancel, publish_request,
    read_receipt, read_receipt_disposition, receipt_path, remove_cancel, remove_request,
    request_path, requests_dir, scan_requests, write_receipt,
};
pub use prompt::{Landing, job_prompt};
pub use receipt::{
    ErrorCode, NextAction, NextActionKind, ReceiptSession, ReceiptState, ReceiptWork, SpawnError,
    SpawnReceipt,
};
pub use request::{SpawnArgs, SpawnRequest};
pub use result::{
    DETAIL_MAX, JobOutcome, JobResult, SUMMARY_MAX, TRUNCATION_MARKER, codex_thread_id,
    read_job_result, result_schema_json,
};
