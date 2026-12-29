//! Hardened file I/O for spawn requests and receipts.
//!
//! The requests directory lives in a session's state directory, which that session's agent
//! can write, so every read here treats the directory as hostile: it never follows a final
//! symlink, never blocks opening a FIFO, and never reads more than [`MAX_REQUEST_BYTES`].
//!
//! A request is published once and never overwritten: it is staged in a private temp file in
//! the same directory and hard-linked to its final name, and the link fails rather than
//! replace a file that already has that name. Receipts are replaced atomically.

use std::fs::{self, File, Metadata};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context as _, Result, anyhow, ensure};
use rustix::fs::{Mode, OFlags};

use super::result::clamp;
use super::{
    MAX_RECEIPTS_LISTED, MAX_REQUEST_BYTES, REQUESTS_DIR, ReceiptState, SCHEMA_VERSION,
    SpawnReceipt, SpawnRequest,
};
use crate::state;

const REQUEST_SUFFIX: &str = ".request.json";
const RECEIPT_SUFFIX: &str = ".receipt.json";
/// A cancel marker: `<request-id>.cancel`. Deliberately not `.json` — it has no content to read.
const CANCEL_SUFFIX: &str = ".cancel";

/// Makes every temp name unique within this process, so two threads publishing the same id
/// never share a temp file.
static TEMP_NONCE: AtomicU64 = AtomicU64::new(0);

/// `state_dir/spawn-requests`.
pub fn requests_dir(state_dir: &Path) -> PathBuf {
    state_dir.join(REQUESTS_DIR)
}

/// `dir/<id>.request.json`.
pub fn request_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}{REQUEST_SUFFIX}"))
}

/// `dir/<id>.receipt.json`.
pub fn receipt_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}{RECEIPT_SUFFIX}"))
}

/// `^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`: a canonical lowercase
/// UUID, the only request id that may become a file name.
pub fn is_valid_request_id(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
        })
}

/// The result of [`publish_request`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Publish {
    /// This call created the request file.
    Published,
    /// A request with this id was already published; it is returned unchanged so the caller
    /// can tell an identical replay from a conflict.
    AlreadyPresent(Box<SpawnRequest>),
}

/// If the directory already holds a request with this id, read and return it as AlreadyPresent
/// before writing anything. Otherwise create_dir_all(dir) + chmod 0700; write
/// `<dir>/.<id>.<pid>.<nonce>.tmp` (0600); hard_link to request_path; remove temp; on EEXIST (a
/// racing publisher) read and parse the existing file and return AlreadyPresent.
///
/// The existing request is looked for first so that a directory which cannot take a temp file,
/// such as one on a full disk, still reports it rather than hide it behind a write error.
pub fn publish_request(dir: &Path, req: &SpawnRequest) -> Result<Publish> {
    ensure_valid_id(&req.request_id)?;
    let mut bytes = serde_json::to_vec_pretty(req).context("serialize the spawn request")?;
    bytes.push(b'\n');
    let final_path = request_path(dir, &req.request_id);
    if fs::symlink_metadata(dir).is_ok() {
        ensure_real_dir(dir)?;
        if fs::symlink_metadata(&final_path).is_ok() {
            return already_present(&final_path);
        }
    }
    fs::create_dir_all(dir).context(format!("create {}", dir.display()))?;
    ensure_real_dir(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
        .context(format!("restrict {} to 0700", dir.display()))?;

    let nonce = TEMP_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(
        ".{}.{}.{nonce}.tmp",
        req.request_id,
        std::process::id()
    ));
    let linked = stage_temp(&tmp, &bytes).and_then(|()| fs::hard_link(&tmp, &final_path));
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => {
            sync_dir(dir);
            Ok(Publish::Published)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => already_present(&final_path),
        Err(error) => Err(anyhow!("publish {}: {error}", final_path.display())),
    }
}

/// The request already published at `final_path`, as [`Publish::AlreadyPresent`].
fn already_present(final_path: &Path) -> Result<Publish> {
    let existing =
        load_request(final_path).context(format!("read the existing {}", final_path.display()))?;
    Ok(Publish::AlreadyPresent(Box::new(existing)))
}

/// One `*.request.json` found by [`scan_requests`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanEntry {
    Valid(Box<SpawnRequest>),
    /// A valid UUID name with bad content; the broker answers it with `invalid_request`.
    Invalid {
        request_id: String,
        reason: String,
    },
    /// A name with no trustworthy id to answer (or an unreadable directory); log only.
    Skipped {
        name: String,
        reason: String,
    },
}

/// Every `*.request.json` in dir, sorted by name: each validly named one loaded with
/// [`load_request_entry`], any other name `Skipped`. Temp files and receipts are ignored.
///
/// An absent directory has no requests. A directory that is a symlink, not a directory, or
/// cannot be listed yields one `Skipped` entry named after it.
pub fn scan_requests(dir: &Path, owner_session: &str) -> Vec<ScanEntry> {
    list_requests(dir)
        .into_iter()
        .map(|listed| match listed {
            Listed::Request(id) => match load_request_entry(dir, &id, owner_session) {
                Ok(req) => ScanEntry::Valid(req),
                Err(reason) => ScanEntry::Invalid {
                    request_id: id,
                    reason,
                },
            },
            Listed::Skipped { name, reason } => ScanEntry::Skipped { name, reason },
        })
        .collect()
}

/// One `*.request.json` name found by [`list_requests`], which opens nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listed {
    /// A validly named request, by id; [`load_request_entry`] opens it.
    Request(String),
    /// A name with no trustworthy id to answer (or an unreadable directory); log only.
    Skipped { name: String, reason: String },
}

/// Every `*.request.json` in dir, sorted by name, found by listing the directory alone: no
/// entry is opened. Discovery lists every directory on each refresh, so a request it has already
/// settled costs it nothing more.
///
/// An absent directory has no requests. A directory that is a symlink, not a directory, or
/// cannot be listed yields one `Skipped` entry named after it.
pub fn list_requests(dir: &Path) -> Vec<Listed> {
    let listing = match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => fs::read_dir(dir),
        Ok(_) => return vec![skipped_dir(dir, "the requests dir is not a real directory")],
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => Err(error),
    };
    let entries = match listing {
        Ok(entries) => entries,
        Err(error) => {
            return vec![skipped_dir(
                dir,
                &format!("the requests dir cannot be listed: {error}"),
            )];
        }
    };
    let mut found: Vec<(String, Listed)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            classify_name(&name).map(|listed| (name, listed))
        })
        .collect();
    found.sort_by(|(left, _), (right, _)| left.cmp(right));
    found.into_iter().map(|(_, listed)| listed).collect()
}

/// Open and check the request `id` in `dir`: a regular file (checked with `symlink_metadata`, so
/// a symlink is never followed) of at most [`MAX_REQUEST_BYTES`], valid JSON for this schema,
/// whose `request_id` is its file stem and whose `parent_session` is `owner_session`. Anything
/// else is the reason it is invalid.
pub fn load_request_entry(
    dir: &Path,
    id: &str,
    owner_session: &str,
) -> std::result::Result<Box<SpawnRequest>, String> {
    let req = load_named_request(dir, id)?;
    if req.parent_session != owner_session {
        return Err(format!(
            "parent_session {:?} is not {owner_session:?}, the session that owns this directory",
            req.parent_session
        ));
    }
    Ok(req)
}

/// [`load_request_entry`] for a directory NO session owns, the scheduler's. Its `parent_session`
/// is the schedule entry's id, not a session: the broker takes a request's parent from the
/// directory's owner and checks this id against the human's schedule file.
pub fn load_unowned_request(
    dir: &Path,
    id: &str,
) -> std::result::Result<Box<SpawnRequest>, String> {
    load_named_request(dir, id)
}

fn load_named_request(dir: &Path, id: &str) -> std::result::Result<Box<SpawnRequest>, String> {
    match load_request(&request_path(dir, id)) {
        Err(error) => Err(format!("{error:#}")),
        Ok(req) if req.request_id != id => Err(format!(
            "request_id {:?} does not match the file name",
            req.request_id
        )),
        Ok(req) => Ok(Box::new(req)),
    }
}

/// WHAT A READER COULD MAKE OF A RECEIPT FILE, as distinct from the job's lifecycle.
///
/// A receipt crosses VERSIONS: a child's dashboard writes it and a parent's CLI reads it, and the
/// two can be different builds. `ReceiptState`, `ErrorCode` and `NextActionKind` are closed serde
/// enums, so a value a reader has never heard of fails to deserialize THE WHOLE FILE — and every
/// caller that collapsed that into "there is no receipt" then treated the request as fresh. Two of
/// them LAUNCH. This module's own writer-bound comment below says the same thing about an oversized
/// receipt, and fixed it by bounding the writer; this is the reader's half.
///
/// ONLY `Missing` IS ABSENCE. Everything else means a file is there, so the request id is spoken
/// for, and a reader that cannot interpret it must not act as though nothing had happened.
/// → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceiptRead {
    /// No file at all. The only absence there is.
    Missing,
    /// Parsed, and every value in it is one this build knows.
    Understood(Box<SpawnReceipt>),
    /// A value this build KNOWS, and knows no receipt may carry. Read as absence on purpose, which
    /// is the behaviour `docs/decisions.md`'s "an unclaimed request is reported, not omitted"
    /// measured and chose: a forged `unclaimed` would otherwise burn a request id for ever.
    /// Distinct from [`ReceiptRead::Unsupported`] because this build understands what it says.
    Illegal { detail: String },
    /// A value this build has NEVER HEARD OF — a state, an error code or a next action from a newer
    /// writer. `detail` QUOTES the raw spelling rather than throwing it away, which is why the
    /// catch-all is here and not a `#[serde(other)]` variant inside `ReceiptState`.
    ///
    /// Separate from [`ReceiptRead::Unreadable`] because the repair differs: this one is answered by
    /// a newer pmtui, that one by restoring the file.
    Unsupported { detail: String },
    /// Present, and this build could not read or parse it at all: malformed bytes, an I/O fault, a
    /// file over the cap, or a receipt naming a different request.
    Unreadable { detail: String },
}

impl ReceiptRead {
    /// The receipt when every value in it was understood, and nothing otherwise.
    pub fn understood(&self) -> Option<&SpawnReceipt> {
        match self {
            ReceiptRead::Understood(receipt) => Some(receipt),
            _ => None,
        }
    }

    /// WHY A READER IS HOLDING, for a person to act on, and `None` when it is not.
    ///
    /// `Missing` and `Understood` are not holds, and neither is `Illegal`: that one reads as
    /// absence BY A MEASURED DECISION, because a forged `unclaimed` would otherwise burn a request
    /// id for ever. Returning a reason for it would silently reverse that.
    /// → `docs/decisions.md`, "an unclaimed request is reported, not omitted".
    pub fn hold_reason(&self) -> Option<&str> {
        match self {
            ReceiptRead::Unsupported { detail } | ReceiptRead::Unreadable { detail } => {
                Some(detail)
            }
            _ => None,
        }
    }
}

/// [`ReceiptRead`] for `id`: the one reader that distinguishes absence from "cannot interpret".
pub fn read_receipt_disposition(dir: &Path, id: &str) -> ReceiptRead {
    match read_receipt(dir, id) {
        Ok(Some(receipt)) => ReceiptRead::Understood(Box::new(receipt)),
        Ok(None) => ReceiptRead::Missing,
        // A READ THAT COULD NOT EVEN LOOK IS NOT A RECEIPT. `read_receipt` answers `Err` both for a
        // file it could not use and for a DIRECTORY it could not open, and the second says nothing
        // about this id — measured: an unreadable `spawn-requests/` reported `receipt_unreadable`
        // ("retrying will not help") where the honest answer is `request_unwritable` ("try later").
        // `symlink_metadata` rather than `exists`, so a dangling symlink at the path still counts as
        // something occupying the id. Safe as `Missing` because nothing can launch through a
        // directory that cannot be opened: the broker cannot read the REQUEST either, and the
        // caller's own next write fails on the same fault, with its own code.
        Err(_) if fs::symlink_metadata(receipt_path(dir, id)).is_err() => ReceiptRead::Missing,
        // CLAMPED AT THE SOURCE, so every reader of a detail is bounded by one rule. A serde
        // "unknown variant" error QUOTES the offending value, which comes from the file and is
        // bounded only by `read_capped` — and `spawn --status` carries up to `MAX_RECEIPTS_LISTED`
        // of these details in one document an agent reads on every wake.
        Err(error) => classify_unreadable(
            dir,
            id,
            &clamp(&format!("{error:#}"), DISPOSITION_DETAIL_MAX),
        ),
    }
}

/// How much of a disposition's diagnostic detail survives. A sentence for a person to act on, not a
/// dump: 256 entries × this is still a few tens of KiB in a listing, where `DETAIL_MAX` (16 KiB)
/// would be megabytes.
const DISPOSITION_DETAIL_MAX: usize = 240;

/// Which KIND of unreadable this is, by looking at the bytes as generic JSON.
///
/// A second parse rather than a cleverer first one, because the first parse must keep refusing
/// everything it refuses today — the `unclaimed` guard and the request-id check are load-bearing and
/// each has its own measured decision.
fn classify_unreadable(dir: &Path, id: &str, detail: &str) -> ReceiptRead {
    let Ok(file) = open_no_follow(&receipt_path(dir, id)) else {
        return ReceiptRead::Unreadable {
            detail: detail.to_string(),
        };
    };
    let Ok(bytes) = read_capped(file) else {
        return ReceiptRead::Unreadable {
            detail: detail.to_string(),
        };
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return ReceiptRead::Unreadable {
            detail: detail.to_string(),
        };
    };
    let raw_state = value
        .get("state")
        .and_then(serde_json::Value::as_str)
        // Bounded for the same reason the detail is: it comes straight out of the file.
        .map(|state| clamp(state, DISPOSITION_DETAIL_MAX));
    // IN `read_receipt`'S OWN ORDER, and that order matters: it checks the request id FIRST and
    // `unclaimed` second. Testing `unclaimed` first classified a receipt that is BOTH foreign and
    // `unclaimed` as `Illegal` — read as absence, so the broker claimed, launched and overwrote a
    // file belonging to another request. The detail gave it away by naming the id check.
    //
    // A receipt for ANOTHER request, sitting at this id's path, says nothing about this request, and
    // its presence still speaks for the id.
    if value
        .get("request_id")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|named| named != id)
    {
        return ReceiptRead::Unreadable {
            detail: detail.to_string(),
        };
    }
    // ILLEGAL, NOT UNKNOWN: this build knows exactly what `unclaimed` means and that no receipt may
    // carry it. → `docs/decisions.md`, "an unclaimed request is reported, not omitted".
    if raw_state.as_deref() == Some("unclaimed") {
        return ReceiptRead::Illegal {
            detail: detail.to_string(),
        };
    }
    // Well-formed JSON a newer writer wrote: either the `state` itself is a word this build has
    // never heard of, or the state is known and something nested is from the future — an error
    // code, a next action, a field shape. ONE variant for both, because the consequence is the same
    // and `raw_state` already tells a reader which it was.
    //
    // THE STATE NAME REPLACES SERDE'S MESSAGE, rather than being prefixed to it. Measured by running
    // the real binary: serde's "unknown variant" error enumerates every state this build knows, so
    // the clamp cut the line mid-word and a parent's one line per child was 380 characters of which
    // the only actionable fact was the first twenty. Nothing in the list is something an agent can
    // act on. Where there is no `raw_state` the error is the only information there is, so it stays.
    //
    // ONLY WHEN THE STATE IS THE THING THIS BUILD DOES NOT KNOW. Replacing the message whenever
    // `state` was a string asserted a wrong cause for every OTHER future value: a receipt with an
    // unknown nested `error.code` reported `its state "failed" is not one this build knows`, and
    // `failed` is a state this build knows perfectly well. The spec requires that an unknown nested
    // code not obscure a known final state. Where the state IS the unknown, serde's message is a
    // list of every state this build knows and the spelling is the only fact in it; everywhere else
    // serde names the offending field and value, which is the only fact there is.
    // `from_value`, NOT `from_str` ON A RE-QUOTED STRING. `raw_state` is already DECODED, so putting
    // quotes back around it let serde decode it a SECOND time: a file carrying `"do\\u006ee"` decodes
    // once to the literal nine characters `do\u006ee`, which is no variant — and re-quoting rebuilt
    // an escape that decodes to `done`, so an unknown state was called known and got serde's whole
    // variant list back as its message. Found by a third review.
    let known_state = raw_state.as_deref().is_some_and(|state| {
        serde_json::from_value::<ReceiptState>(serde_json::Value::String(state.to_string())).is_ok()
    });
    ReceiptRead::Unsupported {
        detail: match &raw_state {
            Some(raw) if !known_state => format!("its state {raw:?} is not one this build knows"),
            _ => detail.to_string(),
        },
    }
}

/// The receipt for `id`, or `None` when there is none yet. Read with the same no-follow,
/// non-blocking, size-capped reader as requests, and refused when it names another request.
///
/// PREFER [`read_receipt_disposition`] anywhere the answer decides whether to launch, answer or
/// delete: this signature cannot tell "there is none" from "I cannot read the one that is there".
pub fn read_receipt(dir: &Path, id: &str) -> Result<Option<SpawnReceipt>> {
    ensure_valid_id(id)?;
    let path = receipt_path(dir, id);
    let file = match open_no_follow(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(anyhow!("open {}: {error}", path.display())),
    };
    let bytes = read_capped(file).context(format!("read {}", path.display()))?;
    let receipt: SpawnReceipt =
        serde_json::from_slice(&bytes).context(format!("parse {}", path.display()))?;
    ensure!(
        receipt.request_id == id,
        "{} names request {}",
        path.display(),
        receipt.request_id
    );
    // NO RECEIPT CARRIES `unclaimed`. It is `spawn --status`'s word for a request with no receipt
    // at all, and putting it in `ReceiptState` made it DESERIALIZABLE here, which a review measured
    // as a way to burn a request id: `proves_staged` reads any state that is not `claimed` as proof
    // a row was already staged, so a receipt saying "nothing picked this up" made the broker refuse
    // the request permanently. Refused as unreadable, which is what this file was before the state
    // existed, so the broker claims and launches exactly as it did then.
    // → `docs/decisions.md`, "an unclaimed request is reported, not omitted".
    ensure!(
        receipt.state != ReceiptState::Unclaimed,
        "{} carries state \"unclaimed\", which no receipt may hold",
        path.display()
    );
    Ok(Some(receipt))
}

/// Replace `<dir>/<request_id>.receipt.json` atomically (`state::write_json_atomic`). The
/// directory must already exist and must not be a symlink.
/// A WRITER AND ITS READER MUST AGREE ABOUT ONE BOUND. `read_receipt` refuses anything over
/// `MAX_REQUEST_BYTES`, and `ReceiptWork::touched` was the receipt's one unbounded field — every
/// other worker-authored string goes through `JobResult::clamped`. A job that commits enough files
/// therefore wrote a receipt its own reader rejects, and at the time an unreadable receipt read as
/// NO receipt: `settle_without_row` found `previous = None`, `claim && previous.is_none()` held,
/// and the broker dispatched the same Message as a NEW child. That is exactly the tombstone
/// guarantee this module states — "a cleaned-up request can never be answered with a second child" —
/// broken by its own size cap. Found by a repo-wide review.
/// → `docs/decisions.md`, "a receipt is bounded by its reader".
///
/// THE READER'S HALF LANDED SINCE: `read_receipt_disposition` answers `Unreadable` for a file over
/// the cap and every reader holds on it, so the re-dispatch above is closed from the other side too.
/// This bound stays load-bearing all the same — a hold is a stall a person has to notice, and
/// writing a receipt its own reader accepts is what makes the stall unnecessary.
/// → `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent one".
pub fn write_receipt(dir: &Path, receipt: &SpawnReceipt) -> Result<()> {
    ensure_valid_id(&receipt.request_id)?;
    ensure_real_dir(dir)?;
    let receipt = fit_receipt(receipt);
    state::write_json_atomic(&receipt_path(dir, &receipt.request_id), &receipt)
}

/// The most paths a receipt carries, BEFORE the byte check in [`fit_receipt`], which is the bound
/// that matters. This one keeps the ordinary path to a single serialization.
pub const TOUCHED_MAX: usize = 256;

/// `receipt`, with `work.touched` shed until the SERIALIZED document fits what `read_receipt` will
/// accept, and the real count recorded beside it.
///
/// BYTES, NOT ENTRIES: a cap on the count alone was measured insufficient, because `touched` is raw
/// `git diff --name-only` output with no per-entry clamp. It serializes the way `write_json_atomic`
/// does (`to_vec_pretty` plus a newline), because a cap checked against a different encoding is not
/// a cap, and sheds by halving rather than one entry at a time.
/// → `docs/decisions.md`, "a receipt is bounded by its reader".
pub fn fit_receipt(receipt: &SpawnReceipt) -> SpawnReceipt {
    let mut out = receipt.clone();
    let total = out.work.as_ref().map_or(0, |w| w.touched.len());
    // `touched_total` IS WRITTEN BEFORE THE MEASUREMENT, never after it: the field is skipped when
    // `None`, so measuring without it under-counts the document by its own ~26 bytes and a receipt
    // in that window is written over the reader's cap. Caught by review, after this very function
    // was rewritten to bound bytes.
    if let Some(work) = out.work.as_mut().filter(|_| total > TOUCHED_MAX) {
        work.touched.truncate(TOUCHED_MAX);
        work.touched_total = Some(total);
    }
    if written_len(&out) <= MAX_REQUEST_BYTES {
        return out;
    }
    // Still over: shed by halving. `keep` is what provably fits; `probe` is the next thing to try.
    let mut keep = 0usize;
    let mut probe = total.min(TOUCHED_MAX);
    while probe > keep {
        let mid = keep + (probe - keep).div_ceil(2);
        let mut candidate = receipt.clone();
        if let Some(work) = candidate.work.as_mut() {
            work.touched.truncate(mid);
            work.touched_total = Some(total);
        }
        if written_len(&candidate) <= MAX_REQUEST_BYTES {
            keep = mid;
        } else {
            probe = mid - 1;
        }
    }
    if let Some(work) = out.work.as_mut() {
        work.touched.truncate(keep);
        if keep < total {
            work.touched_total = Some(total);
        }
    }
    out
}

/// How many bytes `write_json_atomic` would write for `receipt`. `u64::MAX` for one serde cannot
/// encode, which `write_json_atomic` then refuses anyway.
fn written_len(receipt: &SpawnReceipt) -> u64 {
    serde_json::to_vec_pretty(receipt).map_or(u64::MAX, |v| v.len() as u64 + 1)
}

/// Remove the request file only (NotFound is Ok). Its receipt is kept for good as a small
/// tombstone: a replay of the request id finds the final answer, and its `args_hash`, even after
/// the request is gone, so a cleaned-up request can never be answered with a second child.
pub fn remove_request(dir: &Path, id: &str) -> Result<()> {
    ensure_valid_id(id)?;
    remove_if_present(&request_path(dir, id))
}

/// Every request id in `dir` that has a RECEIPT, in id order so the same directory always lists the
/// same way — the caller re-orders them by what it reads inside each one.
///
/// Names only: this opens no file, so the hardened [`read_receipt`] stays the one path that parses one.
/// A name that is not `<valid request id>.receipt.json` is ignored, as is a directory that is missing or
/// is not a real directory.
///
/// IT SORTS BEFORE IT CAPS, AND NOTHING CAPS THE SCAN. The cap used to be a `.take` on the
/// `read_dir` ITERATOR, which made the doc above false past [`MAX_RECEIPTS_LISTED`]: the surviving
/// set was whatever the directory yielded first, in an order no caller controls, so
/// `spawn --status` could omit a child that had just finished and keep omitting it. Receipts are
/// TOMBSTONES and are never removed, so a long-lived project reaches that cap.
///
/// A scan cap was the first cut of the fix and it was WRONG TWICE: it moved the same
/// non-determinism out by one multiple instead of removing it, and it bounded only VALID receipt
/// names, so the "pathological directory" of junk it claimed to protect against was still read in
/// full. This opens no file, so walking the directory costs what `read_dir` costs either way.
/// Found by review, twice.
pub fn list_receipt_ids(dir: &Path) -> Vec<String> {
    let entries = match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() => match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(_) => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let mut ids: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let id = name.strip_suffix(RECEIPT_SUFFIX)?;
            is_valid_request_id(id).then(|| id.to_string())
        })
        .collect();
    ids.sort_unstable();
    ids.truncate(MAX_RECEIPTS_LISTED);
    ids
}

/// `dir/<id>.cancel`.
pub fn cancel_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}{CANCEL_SUFFIX}"))
}

/// Ask the dashboard to stop the job answering request `id`.
///
/// A MARKER, NOT A MESSAGE: the file's presence is the whole signal, so there is nothing in it for
/// the dashboard to parse or trust, and asking twice is the same as asking once (`Ok(false)` the
/// second time). It is created with the same no-clobber link as a request, in the directory the
/// agent already writes, so a sandboxed child needs no new permission to cancel.
pub fn publish_cancel(dir: &Path, id: &str) -> Result<bool> {
    ensure_valid_id(id)?;
    let final_path = cancel_path(dir, id);
    if fs::symlink_metadata(dir).is_ok() {
        ensure_real_dir(dir)?;
        if fs::symlink_metadata(&final_path).is_ok() {
            return Ok(false);
        }
    }
    fs::create_dir_all(dir).context(format!("create {}", dir.display()))?;
    ensure_real_dir(dir)?;
    let nonce = TEMP_NONCE.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{id}.cancel.{}.{nonce}.tmp", std::process::id()));
    let linked = stage_temp(&tmp, b"").and_then(|()| fs::hard_link(&tmp, &final_path));
    let _ = fs::remove_file(&tmp);
    match linked {
        Ok(()) => {
            sync_dir(dir);
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(anyhow!("publish {}: {error}", final_path.display())),
    }
}

/// Whether a cancel was asked for request `id`. A marker that is not a regular file is ignored
/// rather than obeyed: everything else here treats the directory as hostile, and a dangling symlink
/// must not stop a job.
pub fn cancel_requested(dir: &Path, id: &str) -> bool {
    is_valid_request_id(id)
        && fs::symlink_metadata(cancel_path(dir, id)).is_ok_and(|meta| meta.is_file())
}

/// Remove the cancel marker (NotFound is Ok), once its job has been stopped.
pub fn remove_cancel(dir: &Path, id: &str) -> Result<()> {
    ensure_valid_id(id)?;
    remove_if_present(&cancel_path(dir, id))
}

fn ensure_valid_id(id: &str) -> Result<()> {
    ensure!(
        is_valid_request_id(id),
        "{id:?} is not a valid spawn request id (a lowercase UUID)"
    );
    Ok(())
}

fn ensure_real_dir(dir: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(dir).context(format!("inspect {}", dir.display()))?;
    ensure!(meta.is_dir(), "{} is not a real directory", dir.display());
    Ok(())
}

/// Create `path` as a new private (0600) file. A leftover at that exact name can only come
/// from a dead process that had this pid, so it is unlinked (a symlink is never followed) and
/// the file is created again.
pub(super) fn create_temp(path: &Path) -> io::Result<File> {
    match open_new(path) {
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            fs::remove_file(path)?;
            open_new(path)
        }
        opened => opened,
    }
}

fn open_new(path: &Path) -> io::Result<File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

fn stage_temp(tmp: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = create_temp(tmp)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Make the new directory entry durable. Best-effort, as in `state::write_atomic`.
fn sync_dir(dir: &Path) {
    if let Ok(handle) = File::open(dir) {
        let _ = handle.sync_all();
    }
}

fn skipped_dir(dir: &Path, reason: &str) -> Listed {
    Listed::Skipped {
        name: dir.display().to_string(),
        reason: reason.to_string(),
    }
}

/// `None` for a file that is not a request at all (a receipt, a temp file, anything else).
fn classify_name(name: &str) -> Option<Listed> {
    let stem = name.strip_suffix(REQUEST_SUFFIX)?;
    Some(if is_valid_request_id(stem) {
        Listed::Request(stem.to_string())
    } else {
        Listed::Skipped {
            name: name.to_string(),
            reason: format!("the file name is not a lowercase UUID followed by {REQUEST_SUFFIX}"),
        }
    })
}

/// Parse one request file: a regular file (checked with `symlink_metadata`, then again on the
/// open descriptor), within the size cap, valid JSON, and this schema version.
fn load_request(path: &Path) -> Result<SpawnRequest> {
    check_regular(&fs::symlink_metadata(path).context("cannot inspect the request file")?)?;
    let file = open_no_follow(path).context("cannot open the request file")?;
    let bytes = read_capped(file)?;
    let req: SpawnRequest =
        serde_json::from_slice(&bytes).context("the request is not valid JSON for this schema")?;
    ensure!(
        req.schema_version == SCHEMA_VERSION,
        "unsupported schema_version {} (expected {SCHEMA_VERSION})",
        req.schema_version
    );
    Ok(req)
}

/// Open read-only without following a final symlink, and without blocking on a FIFO.
fn open_no_follow(path: &Path) -> io::Result<File> {
    let fd = rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    Ok(fd.into())
}

/// Read an opened file that must still be regular and within the cap. The read itself is
/// bounded too, so a file that grows after the check is still refused.
fn read_capped(file: File) -> Result<Vec<u8>> {
    check_regular(&file.metadata()?)?;
    let mut bytes = Vec::new();
    file.take(MAX_REQUEST_BYTES + 1).read_to_end(&mut bytes)?;
    check_len(bytes.len() as u64)?;
    Ok(bytes)
}

fn check_regular(meta: &Metadata) -> Result<()> {
    let kind = meta.file_type();
    ensure!(!kind.is_symlink(), "the file is a symlink");
    ensure!(kind.is_file(), "the file is not a regular file");
    check_len(meta.len())
}

fn check_len(len: u64) -> Result<()> {
    ensure!(
        len <= MAX_REQUEST_BYTES,
        "the file is larger than {MAX_REQUEST_BYTES} bytes"
    );
    Ok(())
}

fn remove_if_present(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(anyhow!("remove {}: {error}", path.display()))
        }
        _ => Ok(()),
    }
}
