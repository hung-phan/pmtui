//! The dashboard spawn broker: it turns a request an agent published in its own session's
//! `spawn-requests/` directory into one Standard child session, and answers with a receipt
//! beside the request.
//!
//! Only one dashboard per registry is the broker: the one holding its dashboard singleton and the
//! registry's spawn-broker lease ([`App::take_broker_role`]); any other stays idle.
//!
//! Discovery runs inside `refresh` ([`App::discover_spawn_requests`]): it lists every row's
//! requests, skips the settled ones unopened, answers malformed ones, removes expired request
//! files, and queues the rest. Processing is a non-blocking state machine: `finish_frame` calls
//! [`App::step_spawns`] every frame, and each call moves every queued request by at most one
//! [`SpawnPhase`]. Nothing here sleeps or polls; readiness is observed across frames against
//! [`SpawnBroker::now_ms`].
//!
//! The rules that keep a Message from being sent twice, and where each is enforced:
//! - only the lease holder brokers ([`App::take_broker_role`]), and the stage re-checks for a row
//!   naming the request inside the write that appends one ([`App::stage`]);
//! - a receipt past `claimed` proves a row was staged, so a request whose row is gone is never
//!   claimed again ([`App::settle_without_row`]);
//! - a `claimed` receipt is written before any side effect ([`App::claim`]);
//! - `launch.state = attempted` is persisted before the launch, and nothing ever launches from
//!   `attempted` ([`App::launch_child`], [`App::recover_row`]);
//! - `failed_before_start` is persisted before its revalidated removal ([`App::discard_unstarted`]);
//! - a row whose `launch.outcome` is final short-circuits to its receipt ([`App::precheck`]); an
//!   unfinished one resumes from its launch state ([`App::recover_row`]);
//! - the registry is written only by these methods, on the dashboard's event-loop thread, and
//!   every write revalidates the row it changes ([`App::update_child`]).
//!
//! The broker writes the registry, the child's `config.json`/`control.json`/`brief.md` (through
//! New's seed), and receipts (only through [`spawn::write_receipt`]). It never writes a request,
//! `state.json`, `needs-you.json`, `checkpoint.json`, `answers.json` or `directive.md`.

use std::collections::{HashMap, HashSet};

use agent_manager::registry::{LaunchKind, LaunchRecord, LaunchState};
use agent_manager::spawn::{
    self, ErrorCode, Listed, ReceiptSession, ReceiptState, SpawnArgs, SpawnError, SpawnReceipt,
    SpawnRequest,
};
use agent_manager::{scheduler, worktree};

use super::create::fresh_launch_bytes;
use crate::*;

/// How long a started child has to show a live, dialog-free terminal.
pub(super) const READINESS_WINDOW_MS: u128 = 3_000;
/// The least spacing between the two live observations that prove readiness.
pub(crate) const READINESS_GAP_MS: u128 = 100;
/// How long after its first live observation a child still has for the second one, however late
/// that first one came: a frame that stalled past the window must not turn a live child unknown.
pub(super) const READINESS_AFTER_FIRST_MS: u128 = 1_000;
/// Pane lines captured to look for a dialog, the depth the dashboard's activity capture uses.
pub(super) const READINESS_CAPTURE_LINES: usize = 40;

/// How long a cancelled job is given between the signal and the kill.
///
/// Neither engine has a "stop and emit your final payload" handshake, so TIME is the only thing a cancel
/// can grant: five seconds is long enough for a run to flush what it has written and short enough that a
/// human who pressed `d` sees the row go. The kill is unconditional once it is up.
pub(crate) const CANCEL_GRACE_MS: u128 = 5_000;

/// How long a job whose receipt cannot be read keeps its place in the queue.
///
/// A held job still counts against [`spawn::MAX_LIVE_CHILDREN`], which is right for a SHORT hold:
/// the phase is untouched, so the seat is a reservation the release will use. It is wrong for a long
/// one — a hold ends only when a person upgrades pmtui or restores the receipt, and sixteen held
/// jobs stopped spawning for every project on the host with nothing to release them.
/// → `docs/decisions.md`, "a held seat goes back to the admission gate".
pub(crate) const HELD_SEAT_GRACE_MS: u128 = 60_000;

/// How often the orphan-receipt sweep reads every receipt.
pub(crate) const ORPHAN_SWEEP_EVERY_MS: u128 = 30_000;

/// How long a `ready` job receipt must have gone unchanged before the sweep may answer it: past
/// any window in which its row is being written or its pane is starting.
pub(crate) const ORPHAN_GRACE_SECS: i64 = 300;

pub(crate) struct SpawnBroker {
    /// The requests in flight, in the order each frame advances them: resumed ones first.
    pub(crate) jobs: Vec<SpawnJob>,
    /// Whether the first [`App::step_spawns`] has run its startup discovery.
    pub(crate) recovered: bool,
    /// Monotonic milliseconds, the only clock readiness reads. A test replaces it.
    pub(crate) now_ms: Box<dyn Fn() -> u128>,
    /// The broker changed the registry this frame, so the rows on screen are stale.
    pub(super) dirty: bool,
    /// Malformed entries already noted in the log, so each is reported once.
    noted: HashSet<String>,
    /// Requests whose receipt discovery found final, by `(requests dir, request id)`, with the
    /// time it became final. Each refresh skips them without opening anything, and removes a
    /// listed request file once its receipt is past retention.
    settled: HashMap<(PathBuf, String), Epoch>,
    /// This dashboard's hold on the registry's spawn-broker lease
    /// ([`lease::spawn_broker_lock_path`]). Taken on the first frame it is free, then held for the
    /// dashboard's life; the broker is idle without it.
    lease: Option<lease::ProjectLease>,
    /// Job terminals already sent SIGTERM for a cancel, each with the monotonic millisecond the ask
    /// went out. A frame that finds one still alive past [`CANCEL_GRACE_MS`] kills it, which is how
    /// "polite first, then a kill" happens without the dashboard ever sleeping on a process.
    pub(crate) asked_to_stop: HashMap<String, u128>,
    /// A harvest is running. Retiring a row ends in [`App::refresh`], which calls the harvest again,
    /// so without this ONE sweep of five finished children re-enters itself four levels deep, each
    /// level holding a snapshot that still lists rows the deeper ones already retired and purged.
    pub(crate) harvesting: bool,
    /// Monotonic millisecond of the last orphan-receipt sweep ([`App::answer_orphan_receipts`]),
    /// which reads every receipt and so runs at most every [`ORPHAN_SWEEP_EVERY_MS`].
    pub(crate) orphans_swept_ms: Option<u128>,
    /// How many held requests the status line last ANNOUNCED. A hold does not self-resolve, so
    /// writing its line every frame overwrote every other status the dashboard produced, every
    /// 500ms, until a person intervened — a draft-kept notice or a send confirmation never survived
    /// one idle tick. Announced on CHANGE instead.
    pub(crate) held_reported: usize,
}

impl Default for SpawnBroker {
    fn default() -> Self {
        let origin = std::time::Instant::now();
        Self {
            jobs: Vec::new(),
            recovered: false,
            now_ms: Box::new(move || origin.elapsed().as_millis()),
            dirty: false,
            noted: HashSet::new(),
            settled: HashMap::new(),
            lease: None,
            asked_to_stop: HashMap::new(),
            harvesting: false,
            orphans_swept_ms: None,
            held_reported: 0,
        }
    }
}

/// One request in flight.
pub(crate) struct SpawnJob {
    /// The session whose requests directory holds the request: the would-be parent. EMPTY for a
    /// scheduled task, which has none; its row records `spawned_by: None`.
    pub(crate) parent: String,
    /// That session's `spawn-requests/` directory, where the receipt goes; `None` for an orphan
    /// whose parent is no longer in the session list, which has nowhere to answer.
    pub(crate) dir: Option<PathBuf>,
    pub(crate) request: SpawnRequest,
    /// [`SpawnArgs::args_hash`] of the request, the half of its identity a row records.
    pub(crate) hash: String,
    pub(crate) phase: SpawnPhase,
    /// A staged row that no request file backs any more ([`App::adopt_orphaned_rows`]). It is
    /// finished from its row alone and never launched.
    pub(crate) orphan: bool,
    /// Monotonic millisecond the current hold began, cleared the moment its receipt reads again.
    /// Past [`HELD_SEAT_GRACE_MS`] the job leaves the queue so its seat is not held for ever.
    held_since_ms: Option<u128>,
}

/// The row a request staged: its stable id and its project root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SpawnChild {
    pub(crate) id: String,
    pub(crate) root: PathBuf,
    /// WHERE ITS TERMINAL IS, resolved once when the phase is built, because readiness and
    /// recovery read a terminal frames later with no row in hand. `Unknown` is carried as itself:
    /// a probe may not fall back to this dashboard's own socket and call the answer absence.
    pub(crate) endpoint: Endpoint,
}

/// Where a request is. [`App::step_spawns`] moves it by at most one phase per frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SpawnPhase {
    /// Queued by discovery; next: the pre-check against the registry, then the claim.
    Discovered,
    /// Its `claimed` receipt is written; next: validate and stage.
    Claimed,
    /// Its row is in the registry; next: launch it from `pending`, or resume whatever launch
    /// state an earlier frame or dashboard left.
    Staged { child: SpawnChild },
    /// Its terminal started; next: observe it until it is ready, needs a human, or the window
    /// closes.
    Readiness {
        child: SpawnChild,
        first_ok_ms: Option<u128>,
        deadline_ms: u128,
    },
    /// Nothing left to do; dropped at the end of the frame.
    Done,
}

/// WHETHER A SERVER'S "NOT HERE" MAY BE ACTED ON DESTRUCTIVELY.
///
/// A socket path is an ADDRESS. The absence it reports is only this launch's absence if the server
/// reporting it is the one the launch ran on, and two LIVE servers in one PID namespace cannot share
/// a pid — so a matching identity is what makes a `Gone` this launch's own.
///
/// THE THREE NEGATIVE CASES SHARE ONE CLEANUP DECISION and nothing else. A row from before the field
/// existed, a tmux that did not report the format, and a server that answered under a DIFFERENT
/// identity all mean "do not delete", and each deserves to be said differently — so they are separate
/// variants rather than one `false`. None of them compares EQUAL: in particular a missing expectation
/// must never match a missing observation. `pmtui-codex` specified exactly this split.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Attested {
    /// The server that answered is the one this launch ran on, and the session is not there. The
    /// ONLY verdict that may finalize an outcome without the wrapper's own proof, and the only one
    /// that may delete anything.
    ThisLaunchIsGone,
    /// The launch's own server answered and the session IS there: it is still running.
    StillRunning,
    /// A server answered under a different identity: it is NOT the launch's server, which says
    /// nothing about whether that server still holds the pane. Whether a session of that NAME sits
    /// on the stranger is irrelevant — a namesake is not this launch.
    AnotherServer { answered: String },
    /// A server answered but could not be identified, or the row records no identity to compare.
    Unverifiable { reason: &'static str },
    /// tmux answered that there is NO SERVER at that address. A pane cannot outlive its server, so
    /// this launch's terminal is gone — but the row's own server is not thereby identified, so this
    /// never stands in for `ThisLaunchIsGone`: it cannot tell a server that died from one that was
    /// never started, and `may_prune` stays false for it.
    /// → `docs/decisions.md`, "a dead server is an answer, not a silence".
    NoServerThere,
    /// Nothing answered at all, and nothing said why.
    NobodyAnswered,
}

impl Attested {
    /// The only verdict a destructive step may act on.
    pub(super) fn may_prune(&self) -> bool {
        matches!(self, Attested::ThisLaunchIsGone)
    }

    /// Whether this verdict alone may write a FINAL outcome.
    ///
    /// Only a matching absence may. `pmtui-codex` measured what the alternative costs: with the
    /// child held before it emitted anything, a replacement server's absence published
    /// `ended_without_result` — a final answer — while the original pane and its viewer were still
    /// alive. Everything else may publish only on the wrapper's independent completion.
    /// → `docs/decisions.md`, "a socket path is an address, not a server process".
    pub(super) fn may_finalize_alone(&self) -> bool {
        matches!(self, Attested::ThisLaunchIsGone)
    }
}

/// Compare what a server said with what the launch recorded. `expected` is the row's
/// `launch.server`; `answer` is one observation from [`agent_manager::tmux::Driver::observe_server`].
pub(crate) fn attest(
    expected: Option<&str>,
    answer: &agent_manager::tmux::ServerAnswer,
) -> Attested {
    use agent_manager::tmux::ServerAnswer;
    let ServerAnswer::Answered { identity, present } = answer else {
        return match answer {
            ServerAnswer::NoServer => Attested::NoServerThere,
            _ => Attested::NobodyAnswered,
        };
    };
    // IDENTITY FIRST, PRESENCE SECOND. A session of that name on a server that is NOT this launch's
    // is a NAMESAKE — the tmux name comes from the row's id and root alone, so every server can have
    // one — and a namesake must neither block a genuinely wrapper-proven outcome nor stand in for
    // this launch. Presence is only this launch's business when the server reporting it is.
    match (expected, identity.as_deref()) {
        (Some(want), Some(got)) if want == got => {
            if *present {
                Attested::StillRunning
            } else {
                Attested::ThisLaunchIsGone
            }
        }
        (Some(_), Some(got)) => Attested::AnotherServer {
            answered: got.to_string(),
        },
        (None, _) => Attested::Unverifiable {
            reason: "it was launched before server identity was recorded",
        },
        (Some(_), None) => Attested::Unverifiable {
            reason: "the server that answered did not say which it is",
        },
    }
}

/// What one frame of a cancel did, decided while a driver is borrowed and acted on after.
pub(super) enum CancelStep {
    /// Inside the grace window after the signal: nothing to do this frame.
    Waiting,
    /// The signal went; the grace window starts now.
    Signalled,
    /// The grace window is up and the kill went.
    Killed,
    /// Nothing was running to stop, and a SERVER said so.
    AlreadyGone,
    /// Nothing answered, but the job's wrapper recorded its exit: the outcome is known and the
    /// endpoint is not. Enough to publish the real answer, never enough to prune.
    /// → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
    FinishedUnseen,
    /// tmux could not be asked. Carries which step it was, for the log line.
    Failed(&'static str, String),
}

/// What one readiness observation saw.
pub(super) enum ChildTerminal {
    /// Alive, not dead, and no recognized dialog.
    Live,
    /// Absent or dead: not up (yet).
    NotLive,
    /// A trust, setup or permission dialog only a human may answer.
    Dialog,
}

/// WHERE A RECOVERED `attempted` CHILD'S TERMINAL IS — three-valued, because the one reader that
/// writes "its terminal is gone" must not write it from a negative boolean.
///
/// `is_alive` runs `has-session` and answers `Ok(false)` for an unreachable socket exactly as it does
/// for a session that ended, so a named socket nothing answered at reads as a confirmed absence.
/// → `docs/decisions.md`, "a named socket nobody answered is not an empty one".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ChildPlace {
    /// A server answered at that socket and holds the session, with a pane that is not dead.
    Running,
    /// A server answered at that socket and does not hold a live pane for the session.
    Gone,
    /// NOTHING ANSWERED, or no socket is recorded at all: no answer about absence either way.
    Unanswered,
}

/// A request that passed validation: the child it describes, defaults resolved from the parent.
pub(super) struct ChildPlan {
    pub(super) dir: PathBuf,
    pub(super) engine: Engine,
    pub(super) model: Option<String>,
    pub(super) title: String,
    pub(super) name: Option<String>,
    pub(super) message: String,
}

impl SpawnJob {
    fn new(parent: String, dir: PathBuf, request: SpawnRequest) -> Self {
        let hash = request.args.args_hash();
        Self {
            parent,
            dir: Some(dir),
            request,
            hash,
            phase: SpawnPhase::Discovered,
            orphan: false,
            held_since_ms: None,
        }
    }

    /// The job that finishes `row`, a staged row whose request file is gone: its identity comes
    /// from the row's launch record. Its request carries no arguments, and none are needed,
    /// because an orphan resumes at [`SpawnPhase::Staged`] and is never validated or launched.
    fn orphan(
        parent: String,
        dir: Option<PathBuf>,
        row: &ProjectEntry,
        launch: &LaunchRecord,
    ) -> Self {
        Self {
            request: SpawnRequest {
                schema_version: spawn::RECEIPT_SCHEMA_VERSION,
                request_id: launch.request_id.clone(),
                parent_session: parent.clone(),
                created_at: 0,
                // An orphan's row already carries the kind its launch was staged with, and these
                // args reach nothing: it resumes at `Staged` and is never validated or launched.
                args: SpawnArgs::default(),
            },
            parent,
            dir,
            hash: launch.args_hash.clone(),
            phase: SpawnPhase::Staged {
                child: SpawnChild::of(row, Endpoint::of_row(row)),
            },
            orphan: true,
            held_since_ms: None,
        }
    }

    pub(super) fn id(&self) -> &str {
        &self.request.request_id
    }

    /// Whether `entry` was staged by a request with this job's parent and request id, whatever
    /// its arguments were.
    pub(super) fn names(&self, entry: &ProjectEntry) -> bool {
        entry.spawned_by.as_deref().unwrap_or_default() == self.parent
            && entry
                .launch
                .as_ref()
                .is_some_and(|launch| launch.request_id == self.request.request_id)
    }

    /// Whether `entry` is exactly the row this job staged as `child`.
    pub(super) fn is_row(&self, entry: &ProjectEntry, child: &SpawnChild) -> bool {
        entry.id == child.id
            && entry.root == child.root
            && self.names(entry)
            && entry
                .launch
                .as_ref()
                .is_some_and(|launch| launch.args_hash == self.hash)
    }

    /// The row this job's request staged, with its launch record: any row naming the request
    /// (`child: None`), or exactly `child`.
    pub(super) fn find_row(
        &self,
        reg: &Registry,
        child: Option<&SpawnChild>,
    ) -> Option<(ProjectEntry, LaunchRecord)> {
        reg.projects.iter().find_map(|entry| {
            let launch = entry.launch.as_ref()?;
            let ours = match child {
                Some(child) => self.is_row(entry, child),
                None => self.names(entry),
            };
            ours.then(|| (entry.clone(), launch.clone()))
        })
    }

    /// A receipt in `state` naming no session yet.
    pub(super) fn receipt(&self, state: ReceiptState) -> SpawnReceipt {
        SpawnReceipt {
            schema_version: spawn::RECEIPT_SCHEMA_VERSION,
            request_id: self.request.request_id.clone(),
            state,
            claimed_by: Some(format!("pid:{}", std::process::id())),
            session: None,
            launch_state: None,
            error: None,
            next_action: None,
            // What was ASKED FOR, carried on every receipt this request gets, because the receipt
            // outlives the request file and a later `--cancel` reads the kind from it.
            kind: self.request.args.kind,
            args_hash: Some(self.hash.clone()),
            result: None,
            work: None,
            updated_at: SystemClock.now(),
        }
    }

    /// A receipt in `state` for the staged `row`.
    pub(super) fn row_receipt(
        &self,
        row: &ProjectEntry,
        state: ReceiptState,
        launch_state: LaunchState,
        // WHERE THE CHILD IS, resolved by the caller through the one provenance rule. A `SpawnJob`
        // cannot resolve it, and the receipt must carry it so a later reader probes the right server.
        endpoint: &Endpoint,
    ) -> SpawnReceipt {
        SpawnReceipt {
            session: Some(receipt_session(row, endpoint)),
            launch_state: Some(launch_state),
            ..self.receipt(state)
        }
    }
}

impl SpawnChild {
    pub(super) fn of(row: &ProjectEntry, endpoint: Endpoint) -> Self {
        Self {
            id: row.id.clone(),
            root: row.root.clone(),
            endpoint,
        }
    }

    pub(super) fn session(&self) -> String {
        session_name(&self.id, &self.root)
    }
}

impl App {
    /// Called from `refresh` with the registry it just loaded: list each row's requests and the
    /// scheduler's ([`scheduler::request_root`], whose owner is the empty parent), queue
    /// the new ones (at most [`spawn::MAX_UNFINISHED_PER_PARENT`] in flight per parent, requests
    /// with an unfinished receipt first), answer invalid entries with `invalid_request`, note
    /// entries with an untrustworthy name once in the log, and remove request files whose receipt
    /// has been final for longer than [`spawn::RETENTION_SECS`].
    ///
    /// A request whose receipt is final is settled: it is remembered and never opened again. Each
    /// other entry's receipt is read before its request is parsed, and at most
    /// [`spawn::MAX_OPENED_PER_PARENT`] such entries are opened per parent per refresh.
    pub(crate) fn discover_spawn_requests(&mut self, reg: &Registry) {
        let now = SystemClock.now();
        let mut resumed = Vec::new();
        let mut fresh = Vec::new();
        let mut budget = self.live_child_budget();
        let mut deferred = 0usize;
        let mut held = 0usize;
        for (owner, dir) in self.request_dirs(reg) {
            let mut owner_resumed = Vec::new();
            let mut owner_fresh = Vec::new();
            let mut opened = 0;
            for listed in spawn::list_requests(&dir) {
                let id = match listed {
                    Listed::Request(id) => id,
                    Listed::Skipped { name, reason } => {
                        self.note_once(
                            format!("{}/{name}", dir.display()),
                            format!(
                                "spawn: skipped {name} in {}'s requests: {reason}",
                                self.shown_name(None, &owner)
                            ),
                        );
                        continue;
                    }
                };
                if self.has_job(&owner, &id) {
                    continue;
                }
                if let Some(&final_at) = self.spawn.settled.get(&(dir.clone(), id.clone())) {
                    self.retire(&dir, &id, final_at, now);
                    continue;
                }
                if opened == spawn::MAX_OPENED_PER_PARENT {
                    self.note_once(
                        format!("{}#capped", dir.display()),
                        format!(
                            "spawn: {}'s requests hold more than {} unsettled entries; the rest \
                             wait for a later refresh",
                            self.shown_name(None, &owner),
                            spawn::MAX_OPENED_PER_PARENT
                        ),
                    );
                    break;
                }
                opened += 1;
                // AN UNREADABLE RECEIPT IS NOT AN ABSENT ONE. `Err` used to fall in with
                // `Ok(None)` here, so a receipt from a newer writer — or a truncated one — made the
                // request look FRESH and this queued it for launch, producing a second child for
                // work the first already did. The file is there, so the id is spoken for; this
                // dashboard holds and says why rather than acting on evidence it cannot read.
                // → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
                let disposition = spawn::read_receipt_disposition(&dir, &id);
                if let Some(reason) = disposition.hold_reason() {
                    self.note_once(
                        // A KEY PER SITE. All three hold sites shared one key, and `note_once`
                        // is insert-only, so whichever fired first silenced the other two — and the
                        // three wordings exist precisely to say which stage is holding.
                        format!("receipt-unreadable-discovery:{id}"),
                        format!(
                            "spawn: {id}'s receipt cannot be interpreted by this build, so nothing \
                             is launched or answered for it \u{2014} {reason}"
                        ),
                    );
                    held += 1;
                    continue;
                }
                let unfinished = match spawn::read_receipt(&dir, &id) {
                    Ok(Some(receipt)) if receipt.state.is_final() => {
                        self.spawn
                            .settled
                            .insert((dir.clone(), id.clone()), receipt.updated_at);
                        self.retire(&dir, &id, receipt.updated_at, now);
                        continue;
                    }
                    Ok(Some(_)) => true,
                    Ok(None) | Err(_) => false,
                };
                let loaded = if owner.is_empty() {
                    spawn::load_unowned_request(&dir, &id)
                } else {
                    spawn::load_request_entry(&dir, &id, &owner)
                };
                match loaded {
                    Ok(request) if unfinished => owner_resumed.push(*request),
                    Ok(request) => owner_fresh.push(*request),
                    Err(reason) => self.answer_invalid(reg, &owner, &dir, &id, &reason, now),
                }
            }
            let active = self
                .spawn
                .jobs
                .iter()
                .filter(|job| job.parent == owner)
                .count();
            // TWO LIMITS, DIFFERENT JOBS. The per-parent window paces how many of one parent's
            // requests are in flight; the global budget bounds how many children RUN. A request
            // left out here is not refused: it stays durable, the caller reads `queued`, and it is
            // claimed when a child exits.
            let room = spawn::MAX_UNFINISHED_PER_PARENT
                .saturating_sub(active)
                .min(budget);
            deferred += (owner_resumed.len() + owner_fresh.len()).saturating_sub(room);
            let queued = owner_resumed.len().min(room);
            resumed.extend(
                owner_resumed
                    .drain(..queued)
                    .map(|request| (owner.clone(), dir.clone(), request)),
            );
            let taken = owner_fresh.len().min(room - queued);
            fresh.extend(
                owner_fresh
                    .into_iter()
                    .take(taken)
                    .map(|request| (owner.clone(), dir.clone(), request)),
            );
            budget = budget.saturating_sub(queued + taken);
        }
        for (parent, dir, request) in resumed.into_iter().chain(fresh) {
            self.spawn.jobs.push(SpawnJob::new(parent, dir, request));
        }
        // SAY IT ON SCREEN. A human watching rows is one of the two guards left, and a request
        // waiting for a slot looks exactly like nothing happening.
        if deferred > 0 {
            self.status = format!(
                "{deferred} spawn request(s) waiting: {} children are already running",
                spawn::MAX_LIVE_CHILDREN
            );
        }
        // A HOLD OUTRANKS A SLOT WAIT ON THIS LINE, so it is written second. A request waiting for a
        // seat resolves itself when a child exits; a hold does not resolve until a person upgrades
        // pmtui or restores the receipt, and the `deferred` sentence above would blame "children are
        // already running" for a request that nothing is running. A held request takes neither a
        // queue slot nor the `deferred` count, so before this it appeared NOWHERE on screen — only
        // in a `note_once` line that never repeats.
        // → `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent one".
        // ON CHANGE, NOT EVERY FRAME, and the count is remembered so a hold announces itself once.
        // `record_status` de-dupes only against the LAST line it logged, so writing both strings in
        // one pass made each look new to the other and appended BOTH, every refresh — measured at 4
        // lines a second, which rolls the per-request `note_once` line (the only record of WHICH
        // receipt and WHY) out of all three log generations within hours. The change's own
        // diagnostic was destroying the diagnostic that was already there.
        //
        // NOT "by this build": `hold_reason` fires for `Unsupported` AND `Unreadable`, and only the
        // first is answered by a newer pmtui. Truncated bytes and a receipt naming another request
        // are not, so naming the repair here sent a person to upgrade for a fault an upgrade cannot
        // touch. The log line carries the discriminating reason; this one points at it.
        if held != self.spawn.held_reported {
            self.spawn.held_reported = held;
            if held > 0 {
                self.status =
                    format!("{held} spawn request(s) held: a receipt cannot be read — see the log");
            }
        }
        self.record_status();
    }

    /// Every `spawn-requests/` the broker reads, with the parent that owns it: one per row, then
    /// the scheduler's, which no row owns.
    pub(super) fn request_dirs(&self, reg: &Registry) -> Vec<(String, PathBuf)> {
        reg.projects
            .iter()
            .map(|row| {
                let dir = spawn::requests_dir(&entry_state_paths(row).state_dir());
                (row.id.clone(), dir)
            })
            .chain([(String::new(), self.scheduler_requests_dir())])
            .collect()
    }

    fn scheduler_requests_dir(&self) -> PathBuf {
        spawn::requests_dir(&scheduler::request_root(&self.registry_path))
    }

    /// How many more children may start: [`spawn::MAX_LIVE_CHILDREN`] less the ones already running
    /// and the ones already on their way.
    ///
    /// THE QUEUED ONES COUNT, or the ceiling bounds nothing: a burst of twenty requests is claimed
    /// in one pass, when none of them is live yet, and every one of them then launches. Liveness is
    /// read from the views of the previous frame, which is deliberate — this pass runs before they
    /// are rebuilt, a frame is milliseconds, and a fresh probe would double the tmux calls per
    /// refresh to sharpen a number that only has to be approximately right.
    fn live_child_budget(&self) -> usize {
        let live = self
            .projects
            .iter()
            // EXEMPT FROM `terminal_known_gone` ON PURPOSE: this counts what THIS dashboard's
            // broker launched, and a remote row's children belong to that host's broker and its
            // own ceiling. A remote row's `session_live` is always false, which keeps it out of
            // this budget — the answer we want, so the flag is not consulted for a judgement
            // about the row itself.
            .filter(|view| {
                view.host.is_none() && (view.spawned_by.is_some() || view.job) && view.session_live
            })
            .count();
        spawn::MAX_LIVE_CHILDREN.saturating_sub(live + self.spawn.jobs.len())
    }

    /// Advance every queued request by at most one phase. Never sleeps and never waits: a
    /// phase that must wait (a held driver lock, an unreadable session list, readiness) returns
    /// and is tried again next frame. The first call discovers what a dashboard that died or was
    /// replaced left unfinished, so it is resumed before anything published later.
    pub(crate) fn step_spawns(&mut self) {
        if !self.take_broker_role() {
            return;
        }
        if !self.spawn.recovered {
            self.spawn.recovered = true;
            if let Ok(reg) = Registry::load(&self.registry_path) {
                self.discover_spawn_requests(&reg);
                self.adopt_orphaned_rows(&reg);
            }
        }
        if self.spawn.jobs.is_empty() {
            return;
        }
        let mut jobs = std::mem::take(&mut self.spawn.jobs);
        for job in &mut jobs {
            // THE HOLD IS RE-READ ON THE FRAME THAT ACTS. Discovery runs ONCE, behind `recovered`,
            // and this loop advances a queue taken from memory — so a receipt that becomes
            // unreadable AFTER a job was queued and BEFORE it launched would otherwise be acted on
            // by a frame that never looked at the file. `pmtui-codex` named this gap from reading
            // this function, and its test caught my first implementation, which held only at
            // discovery. The phase is left EXACTLY as it was, so a reader that can interpret the
            // receipt later resumes from the same place.
            // → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
            if let Some(dir) = job.dir.as_deref() {
                let disposition = spawn::read_receipt_disposition(dir, job.id());
                if let Some(reason) = disposition.hold_reason() {
                    let id = job.id().to_string();
                    self.note_once(
                        format!("receipt-unreadable-frame:{id}"),
                        format!(
                            "spawn: {id}'s receipt cannot be interpreted by this build, so its job \
                             is left exactly as it stands \u{2014} {reason}"
                        ),
                    );
                    // AND THE SEAT GOES BACK TO THE ADMISSION GATE once the hold is no longer
                    // short. `live_child_budget` subtracts `jobs.len()`, so a job nothing releases
                    // holds one of sixteen slots for every project on the host. Leaving the queue
                    // is not abandonment and not an answer: the row, the request and the receipt
                    // are untouched, discovery lists the request again — reporting it in the held
                    // count — and re-queues it UNDER the ceiling once a reader can interpret it.
                    // → `docs/decisions.md`, "a held seat goes back to the admission gate".
                    let now = (self.spawn.now_ms)();
                    let since = *job.held_since_ms.get_or_insert(now);
                    if now.saturating_sub(since) >= HELD_SEAT_GRACE_MS {
                        job.phase = SpawnPhase::Done;
                        self.note_once(
                            format!("receipt-hold-released:{id}"),
                            format!(
                                "spawn: {id} has been held for over {}s, so it gives up its place \
                                 in the queue; nothing it staged is changed, and it is queued again \
                                 when its receipt can be read",
                                HELD_SEAT_GRACE_MS / 1_000
                            ),
                        );
                    }
                    continue;
                }
                // THE PHASE SURVIVED THE HOLD, so a hold that ends inside the grace resumes from it.
                job.held_since_ms = None;
            }
            let phase = std::mem::replace(&mut job.phase, SpawnPhase::Done);
            job.phase = self.advance(job, phase);
        }
        jobs.retain(|job| job.phase != SpawnPhase::Done);
        jobs.append(&mut self.spawn.jobs);
        self.spawn.jobs = jobs;
        if std::mem::take(&mut self.spawn.dirty) {
            self.refresh();
        }
    }

    /// At recovery, after the startup discovery: a staged row that no job resumed is stuck,
    /// because every start path refuses it, unless something finishes it from the row. That is
    /// a row whose request file is gone, whose parent left the session list (whose requests are
    /// never read again), or whose receipt is already final. Each gets an orphan job: `pending`
    /// and `failed_before_start` are discarded, since nothing launched them, and `attempted` is
    /// promoted when its terminal lives, or else enabled as `outcome_unknown`; none is launched.
    /// A `pending` row whose request is still waiting to be read is left for discovery.
    fn adopt_orphaned_rows(&mut self, reg: &Registry) {
        let staged = reg.projects.iter().filter(|row| row.is_staged_spawn());
        for (row, parent, launch) in staged.filter_map(|row| {
            let parent = match row.spawned_by.clone() {
                Some(parent) => parent,
                // Parentless is the broker's only when the scheduler holds its request.
                None => {
                    crate::session_ops::parent_requests_dir(&self.registry_path, reg, row)?;
                    String::new()
                }
            };
            let launch = row.launch.clone()?;
            Some((row, parent, launch))
        }) {
            if self.has_job(&parent, &launch.request_id) {
                continue;
            }
            let dir = self
                .request_dirs(reg)
                .into_iter()
                .find_map(|(owner, dir)| (owner == parent).then_some(dir));
            let awaits_discovery = dir.as_ref().is_some_and(|dir| {
                std::fs::symlink_metadata(spawn::request_path(dir, &launch.request_id)).is_ok()
                    && !self
                        .spawn
                        .settled
                        .contains_key(&(dir.clone(), launch.request_id.clone()))
            });
            if launch.state == LaunchState::Pending && awaits_discovery {
                continue;
            }
            self.spawn
                .jobs
                .push(SpawnJob::orphan(parent, dir, row, &launch));
        }
    }

    /// Whether this process is the spawn broker: it holds the registry's spawn-broker lease, as a
    /// `pmtui broker` or as a dashboard that also holds its singleton. Only then does `refresh`
    /// discover requests.
    pub(crate) fn is_spawn_broker(&self) -> bool {
        (self.dashboard_owner_nonce.is_some() || self.brokers_without_ui)
            && self.spawn.lease.is_some()
    }

    /// Become the spawn broker if this dashboard may: it must hold the dashboard singleton, which
    /// is per registry and socket, and the spawn-broker lease, which is per registry alone, so two
    /// dashboards on one session list never both turn a request into a child. The lease is tried
    /// on every frame until it is taken, then held for the dashboard's life. Until then the broker
    /// stays idle, and the status log says why once.
    pub(super) fn take_broker_role(&mut self) -> bool {
        if self.is_spawn_broker() {
            return true;
        }
        // A dashboard with no nonce FAILED its singleton probe; a headless broker never makes one.
        if self.dashboard_owner_nonce.is_none() && !self.brokers_without_ui {
            self.note_once(
                "broker-idle:singleton".into(),
                "spawn: this dashboard does not hold its single-instance lock, so it leaves spawn \
                 requests to another dashboard"
                    .into(),
            );
            return false;
        }
        let path = lease::spawn_broker_lock_path(&self.registry_path);
        match lease::try_acquire(&path) {
            Ok(Some(held)) => {
                self.spawn.lease = Some(held);
                // GOT IT, SO STOP ASKING. Leaving the request behind would tell the next drain to
                // hand over to a dashboard that is already the broker.
                self.stop_asking_for_the_broker_lease();
                true
            }
            Ok(None) => {
                self.note_once(
                    "broker-idle:held".into(),
                    "spawn: another pmtui (a dashboard or `pmtui broker`) is brokering spawn \
                     requests for this session list; this one leaves them to it"
                        .into(),
                );
                // A DASHBOARD SAYS SO RATHER THAN WAITING FOREVER. A `--drain` broker reads this
                // and leaves after its current frame, so `d` works while a scheduled job runs
                // instead of being refused for the length of the run.
                self.ask_for_the_broker_lease();
                false
            }
            Err(error) => {
                self.note_once(
                    "broker-idle:error".into(),
                    format!(
                        "spawn: could not open the spawn-broker lock {} ({error}); spawn requests \
                         wait until it opens",
                        path.display()
                    ),
                );
                false
            }
        }
    }

    pub(super) fn has_job(&self, parent: &str, request_id: &str) -> bool {
        self.spawn
            .jobs
            .iter()
            .any(|job| job.parent == parent && job.request.request_id == request_id)
    }

    /// Answer a validly named entry whose content is unusable, and whose receipt is not final,
    /// with `invalid_request`, unless a queued request owns the id or a row already names it: a
    /// child that exists is never reported as failed, which would invite a replacement.
    fn answer_invalid(
        &mut self,
        reg: &Registry,
        owner: &str,
        dir: &Path,
        request_id: &str,
        reason: &str,
        now: Epoch,
    ) {
        let claimed = reg.projects.iter().any(|entry| {
            entry.spawned_by.as_deref().unwrap_or_default() == owner
                && entry
                    .launch
                    .as_ref()
                    .is_some_and(|launch| launch.request_id == request_id)
        });
        if claimed || self.has_job(owner, request_id) {
            return;
        }
        let receipt = SpawnReceipt {
            schema_version: spawn::RECEIPT_SCHEMA_VERSION,
            request_id: request_id.to_string(),
            state: ReceiptState::Failed,
            claimed_by: Some(format!("pid:{}", std::process::id())),
            session: None,
            launch_state: None,
            error: Some(SpawnError {
                code: ErrorCode::InvalidRequest,
                message: reason.to_string(),
            }),
            next_action: None,
            // The request did not parse, so nothing asked for a session.
            kind: spawn::default_kind(),
            args_hash: None,
            result: None,
            work: None,
            updated_at: now,
        };
        if let Err(error) = spawn::write_receipt(dir, &receipt) {
            self.note_once(
                format!("{}/{request_id}", dir.display()),
                format!("spawn: could not answer invalid request {request_id} ({error:#})"),
            );
        }
    }

    /// Remove the request file whose receipt has been final for longer than
    /// [`spawn::RETENTION_SECS`]. The receipt stays for good as the request's tombstone, so a
    /// replay of the id finds its final answer and its `args_hash` even after a human deleted the
    /// child's row.
    fn retire(&mut self, dir: &Path, id: &str, final_at: Epoch, now: Epoch) {
        if now.saturating_sub(final_at) > spawn::RETENTION_SECS
            && let Err(error) = spawn::remove_request(dir, id)
        {
            self.note_once(
                format!("{}/{id}", dir.display()),
                format!("spawn: could not remove the expired request {id} ({error:#})"),
            );
        }
    }

    /// Append `line` to the status log once per `key`, without replacing the status a key
    /// handler may have just set.
    pub(super) fn note_once(&mut self, key: String, line: String) {
        if self.spawn.noted.insert(key) {
            self.log_line(&line);
        }
    }
}

/// Why a request cannot be staged: because it never can.
///
/// There was a second arm, `NotYet`, for a parent at a five-child cap. The cap is gone and so is
/// the arm: fan-out is bounded by [`spawn::MAX_UNFINISHED_PER_PARENT`] at discovery, which is a
/// higher ceiling and the one that was actually doing the job.
pub(super) enum PlanRefusal {
    /// Answer the parent with this error. Nothing will change by waiting.
    Refused(SpawnError),
}

impl From<SpawnError> for PlanRefusal {
    fn from(error: SpawnError) -> Self {
        PlanRefusal::Refused(error)
    }
}

/// Why schedule entry `id` does not authorise a `kind` in `folder`, if it does not. It reads the
/// human's file on each call, so staging and launch each see the file as it is then. Folders compare
/// canonically, and anything unreadable fails closed. Defence in depth, not a security boundary: a
/// job runs as the same user and can write that file too.
pub(super) fn schedule_refusal(
    registry: &Path,
    id: &str,
    folder: &Path,
    kind: LaunchKind,
) -> Option<String> {
    if kind != LaunchKind::Job {
        return Some("a scheduled task runs only as a job".into());
    }
    let path = scheduler::schedules_path(registry);
    let schedules = match state::read_json_opt::<scheduler::Schedules>(&path) {
        Ok(schedules) => schedules.unwrap_or_default(),
        // `{error:#}` RATHER THAN `{error}`: the outermost context here is only `parse <path>`, so a
        // plain `{error}` printed the path and threw serde's own reason away. Measured on a live
        // fleet: four consecutive firings failed with `the schedule list could not be read (parse
        // …/registry.json.schedules.json)` and NOTHING else, against a file that was valid JSON —
        // the real reason was a field the reading process was too old to know, and the receipt
        // could not say so. → `docs/decisions.md`, "a refusal that hides its reason is a refusal
        // nobody can act on".
        Err(error) => {
            return Some(format!(
                "the schedule list could not be read ({error:#}).{}",
                scheduler::stale_code_hint()
            ));
        }
    };
    let Some(entry) = schedules.entries.iter().find(|entry| entry.id == id) else {
        return Some(format!("schedule entry {id:?} is not in the schedule list"));
    };
    if !entry.enabled {
        return Some(format!("schedule entry {id:?} is disabled"));
    }
    let canonical = |path: &Path| std::fs::canonicalize(path).ok();
    if canonical(folder).is_none() || canonical(folder) != canonical(&entry.folder) {
        return Some(format!(
            "{} is not the folder of schedule entry {id:?}, which is {}",
            folder.display(),
            entry.folder.display()
        ));
    }
    None
}

/// Validate a request against the registry and resolve its defaults from the parent row.
///
/// `owner` is the session whose directory held the request, empty for the scheduler's. A scheduled
/// request is authorised by [`schedule_refusal`] alone.
pub(super) fn plan_child(
    reg: &Registry,
    owner: &str,
    request: &SpawnRequest,
    registry: &Path,
) -> Result<ChildPlan, PlanRefusal> {
    let args = request.args.normalized();
    // An empty parent is a scheduled task: there is no row to inherit from.
    let parent = match owner {
        "" => None,
        id => Some(
            reg.projects
                .iter()
                .find(|entry| entry.id == id)
                .ok_or_else(|| {
                    PlanRefusal::from(refusal(
                        ErrorCode::ParentNotFound,
                        format!("parent session {id} is not in the session list"),
                    ))
                })?,
        ),
    };
    // NO DEPTH RULE and no breadth cap; see docs/decisions.md, "No per-parent child cap".
    // A scheduled task's folder is its OWN confinement root, because it has no parent row to sit
    // inside. So the folder has to be authorised somewhere else, and the request cannot authorise
    // itself: without the check, one dropped file would start an agent in any directory on disk.
    let root = parent
        .map(|parent| parent.root.as_path())
        .or(args.dir.as_deref())
        .ok_or_else(|| {
            refusal(
                ErrorCode::InvalidArgument,
                "a scheduled task names no folder".into(),
            )
        })?;
    if parent.is_none()
        && let Some(reason) = schedule_refusal(registry, &request.parent_session, root, args.kind)
    {
        return Err(PlanRefusal::from(refusal(
            ErrorCode::InvalidArgument,
            format!("{reason}, so nothing was started"),
        )));
    }
    let dir = resolve_dir(args.dir.as_deref(), root, reg)?;
    let parent_engine = parent
        .and_then(|parent| parent.engine)
        .unwrap_or(Engine::Claude);
    let engine = args.agent.unwrap_or(parent_engine);
    let model = match args.model.clone() {
        Some(model) => Some(model),
        None if engine == parent_engine => parent.and_then(|parent| parent.worker_model.clone()),
        None => None,
    };
    let title = child_title(&args)?;
    let name = agent_manager::registry::normalize_display_name(args.name.as_deref().unwrap_or(""))
        .map_err(|error| refusal(ErrorCode::InvalidArgument, format!("name: {error}")))?;
    let bytes = fresh_launch_bytes(reg, &dir, engine, model.as_deref(), &args.message);
    if bytes > tmux::LAUNCH_COMMAND_MAX_BYTES {
        return Err(refusal(
            ErrorCode::MessageTooLong,
            format!(
                "the Message's launch command is {bytes} bytes after shell quoting; tmux accepts \
                 {} — shorten it by at least {} bytes",
                tmux::LAUNCH_COMMAND_MAX_BYTES,
                bytes - tmux::LAUNCH_COMMAND_MAX_BYTES
            ),
        )
        .into());
    }
    Ok(ChildPlan {
        dir,
        engine,
        model,
        title,
        name,
        message: args.message,
    })
}

/// The directory the child runs in: the request's (absolute and existing) or the parent's root,
/// canonicalized like New's. An agent names it, so it is confined after canonicalizing (a symlink
/// cannot lead out): it must lie inside the parent's canonical root, or be exactly the canonical
/// root of a session already in the list. Anything else is `dir_not_allowed`, so a request can
/// never make the dashboard write session state into an arbitrary folder such as `$HOME`.
pub(super) fn resolve_dir(
    requested: Option<&Path>,
    parent_root: &Path,
    reg: &Registry,
) -> Result<PathBuf, SpawnError> {
    let dir = requested.unwrap_or(parent_root);
    if !dir.is_absolute() {
        return Err(refusal(
            ErrorCode::InvalidArgument,
            format!("dir {} is not an absolute path", dir.display()),
        ));
    }
    let canonical = std::fs::canonicalize(dir)
        .ok()
        .filter(|dir| dir.is_dir())
        .ok_or_else(|| {
            refusal(
                ErrorCode::DirNotFound,
                format!("{} is not an existing directory", dir.display()),
            )
        })?;
    let canonical_root = |root: &Path| std::fs::canonicalize(root).ok();
    let inside_parent = canonical_root(parent_root).is_some_and(|root| canonical.starts_with(root));
    let a_session_root = reg
        .projects
        .iter()
        .any(|row| canonical_root(&row.root).as_deref() == Some(canonical.as_path()));
    if inside_parent || a_session_root {
        return Ok(canonical);
    }
    Err(refusal(
        ErrorCode::DirNotAllowed,
        format!(
            "{} is outside {}, and no session has it as its root",
            canonical.display(),
            parent_root.display()
        ),
    ))
}

/// The child's `task_title`: the request's title, or the Message's first line cut to
/// [`spawn::TITLE_MAX_CHARS`].
pub(super) fn child_title(args: &SpawnArgs) -> Result<String, SpawnError> {
    if args.message.is_empty() {
        return Err(refusal(
            ErrorCode::InvalidArgument,
            "the Message is empty".into(),
        ));
    }
    match args.title.as_deref() {
        Some(title)
            if title.chars().count() > spawn::TITLE_MAX_CHARS
                || title.chars().any(char::is_control) =>
        {
            Err(refusal(
                ErrorCode::InvalidArgument,
                format!(
                    "the title must be {} characters or fewer, with no control bytes",
                    spawn::TITLE_MAX_CHARS
                ),
            ))
        }
        Some(title) => Ok(title.to_string()),
        None => intent_title(&args.message)
            .map(|title| title.chars().take(spawn::TITLE_MAX_CHARS).collect())
            .ok_or_else(|| {
                refusal(
                    ErrorCode::InvalidArgument,
                    "the Message has no visible text".into(),
                )
            }),
    }
}

/// Write `receipt` into `job`'s requests directory through [`spawn::write_receipt`]. An orphan
/// whose parent left the session list has nowhere to answer, because nothing reads that session's
/// requests any more, so it writes nothing.
pub(super) fn write_job_receipt(job: &SpawnJob, receipt: &SpawnReceipt) -> Result<()> {
    match job.dir.as_deref() {
        Some(dir) => spawn::write_receipt(dir, receipt),
        None => Ok(()),
    }
}

/// Whether `receipt` proves its request already staged a row: its state is past `claimed`, or it
/// names a session or a launch state.
pub(super) fn proves_staged(receipt: &SpawnReceipt) -> bool {
    receipt.state != ReceiptState::Claimed
        || receipt.session.is_some()
        || receipt.launch_state.is_some()
}

pub(super) fn refusal(code: ErrorCode, message: String) -> SpawnError {
    SpawnError { code, message }
}

pub(super) fn launch_state(entry: &ProjectEntry) -> Option<LaunchState> {
    entry.launch.as_ref().map(|launch| launch.state)
}

pub(super) fn set_launch_state(entry: &mut ProjectEntry, state: LaunchState) {
    entry.launch = entry
        .launch
        .take()
        .map(|launch| LaunchRecord { state, ..launch });
}

/// Where a job's worktree lives: inside its own state directory, so a purge takes it with the row.
pub(super) fn worktree_path(paths: &ProjectPaths) -> PathBuf {
    paths.state_dir().join("worktree")
}

/// Rebuild a job's worktree handle from its row. `None` for a row whose launch never made one.
pub(crate) fn job_worktree(row: &ProjectEntry) -> Option<worktree::JobWorktree> {
    let launch = row.launch.as_ref()?;
    Some(worktree::JobWorktree {
        path: worktree_path(&entry_state_paths(row)),
        branch: launch.branch.clone()?,
        base: launch.base_commit.clone()?,
    })
}

/// What a job child REPORTED, read from what its harness left in the child's own state directory:
/// claude's `result` event in the tee'd `job.log`, or codex's `-o` file. `None` when it reported
/// nothing.
pub(super) fn job_result_of(row: &ProjectEntry) -> Option<spawn::JobResult> {
    let paths = entry_state_paths(row);
    let log = std::fs::read_to_string(paths.job_log()).unwrap_or_default();
    let last_message = std::fs::read_to_string(paths.job_last_message()).ok();
    spawn::read_job_result(
        row.engine.unwrap_or(Engine::Claude),
        &log,
        last_message.as_deref(),
    )
}

/// The one word a finished job's status line uses for its outcome.
pub(super) fn job_state_word(state: ReceiptState) -> &'static str {
    match state {
        ReceiptState::Done => "done",
        ReceiptState::NeedsHuman => "needs a human",
        ReceiptState::Failed => "failed",
        ReceiptState::Cancelled => "cancelled",
        ReceiptState::EndedWithoutResult => "ended without a result",
        // Not reachable from `finish_job_row`, which only writes the five above.
        _ => "finished",
    }
}

/// The child a receipt reports on, from its row, on `socket`. Never carries the Message.
///
/// THE SOCKET IS THE CALLER'S, because it is the server this dashboard launched the child on and
/// the only one that can answer about it later. → [`ReceiptSession::socket`].
/// Whether a child's process is still running, ON THE SERVER THE CALLER NAMES. Under
/// `remain-on-exit` a crashed child leaves its session behind with a dead pane, which is an exit
/// and not a slow start. The server matters because a dashboard that inherits a half-launched
/// child reads a terminal it did not start, and its own server answers `Ok(false)` for that one.
pub(super) fn terminal_running(
    probe: &dyn agent_manager::tmux::Driver,
    session: &str,
) -> anyhow::Result<bool> {
    Ok(probe.is_alive(session)? && !probe.pane_dead(session)?)
}

/// THE ONE PLACE AN `Unknown` ENDPOINT BECOMES AN EMPTY FIELD. An empty socket is what an older
/// build wrote and what a reader treats as "no answer here", which is honest; naming this
/// dashboard's own socket for a child it did not launch is not.
pub(crate) fn receipt_session(row: &ProjectEntry, endpoint: &Endpoint) -> ReceiptSession {
    ReceiptSession {
        id: row.id.clone(),
        title: row.task_title.clone(),
        display_name: row.display_name.clone(),
        root: row.root.clone(),
        agent: row.engine.unwrap_or(Engine::Claude),
        model: row.worker_model.clone(),
        spawned_by: row.spawned_by.clone().unwrap_or_default(),
        tmux_session: session_name(&row.id, &row.root),
        socket: endpoint.socket().unwrap_or_default().to_string(),
        // AND THE SERVER PROCESS, from the row, for a reader that will have no row. Empty until the
        // `Started` write records it, and empty for ever on a launch that never reported one — both
        // of which are unverifiable rather than a match.
        server: row
            .launch
            .as_ref()
            .and_then(|launch| launch.server.clone())
            .unwrap_or_default(),
        state_dir: entry_state_paths(row).state_dir(),
    }
}

/// The tmux executable a human runs to attach: the first executable `tmux` on `path`, or the
/// bare name when there is none.
pub(crate) fn tmux_program(path: Option<&std::ffi::OsStr>) -> String {
    use std::os::unix::fs::PermissionsExt;
    path.into_iter()
        .flat_map(std::env::split_paths)
        .map(|dir| dir.join("tmux"))
        .find(|candidate| {
            std::fs::metadata(candidate)
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
        .map(|program| program.display().to_string())
        .unwrap_or_else(|| "tmux".into())
}

/// WHERE A CHILD'S TERMINAL IS, as far as the records can attest it.
///
/// Not an `Option<String>`: "we do not know" and "it is on this socket" are different answers, and
/// collapsing them is how a live child came to be read as dead. A destructive operation — a signal,
/// a kill, a final receipt — may act on [`Endpoint::At`] and must not act on [`Endpoint::Unknown`].
/// → `docs/superpowers/specs/2026-12-21-broker-host-port.md`, "Which endpoint wins".
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Endpoint {
    /// Attested: the row's own `LaunchRecord`, or a receipt carrying launch evidence.
    At(String),
    /// NOT PROOF OF DEATH. A legacy row with no record, or records that disagree, or a receipt that
    /// only ever reached `Staged`/`Pending` — which names the STAGING broker, not a launch.
    Unknown,
}

impl Endpoint {
    /// WHAT THE ROW ALONE SAYS, which is the first and strongest clause of the provenance rule.
    /// The receipt fallback below it needs `App`, so a caller without one resolves this much and
    /// the next phase, which has one, resolves the rest.
    pub(crate) fn of_row(row: &ProjectEntry) -> Self {
        match row
            .launch
            .as_ref()
            .and_then(|launch| launch.socket.as_deref())
            .filter(|socket| !socket.is_empty())
        {
            Some(socket) => Self::At(socket.to_string()),
            None => Self::Unknown,
        }
    }

    /// A socket read back from a record — a receipt's session, a driver's own name. EMPTY MEANS
    /// NO ANSWER: an older build wrote no socket at all, and treating that silence as a named
    /// server is the mistake this type exists to make impossible.
    pub(crate) fn from_recorded(socket: &str) -> Self {
        if socket.is_empty() {
            Self::Unknown
        } else {
            Self::At(socket.to_string())
        }
    }

    /// The socket to probe, when there is one to probe.
    pub(crate) fn socket(&self) -> Option<&str> {
        match self {
            Self::At(socket) => Some(socket),
            Self::Unknown => None,
        }
    }
}

/// WHERE THIS ROW'S CHILD RUNS. THE ONE PROVENANCE RULE, and a free function so the dashboard, the
/// harvest and `session_ops` — which runs in `pmtui session --remove` with no `App` at all — cannot
/// drift apart. `requests_dir` is the PARENT's request directory, or `None` when there is no parent
/// to have left a receipt.
///
/// From `Attempted` onward the ROW'S OWN record wins, because `launch_child` commits it in the same
/// registry write as the transition — before the receipt, which is best-effort, and before the
/// launch. A receipt answers only when the row has no endpoint, and only when it attests a LAUNCH
/// about THIS child. Anything else is `Unknown`, which is NOT proof of anything and must never be
/// replaced by the asking process's own socket.
/// → `docs/decisions.md`, "an endpoint nothing names is not an endpoint known to be empty".
/// The endpoint from ONE read, with that read's own FAILURE preserved rather than erased.
///
/// `pmtui-codex` found the two-read version of this: a destructive caller asked "did the read fail?"
/// and then `endpoint_of` read the receipt AGAIN. A valid foreign receipt on read 1 and an I/O error
/// on read 2 answered "the read was fine" and then "nothing names a server" — which is exactly the
/// pair that admits a local vouch over a record naming somewhere else. One read answers one
/// question, so the pair cannot disagree.
/// → `docs/decisions.md`, "a receipt nobody could read names no server".
pub(crate) fn try_endpoint_of(
    row: &ProjectEntry,
    requests_dir: Option<PathBuf>,
) -> anyhow::Result<Endpoint> {
    let Some(launch) = row.launch.as_ref() else {
        return Ok(Endpoint::Unknown);
    };
    if let at @ Endpoint::At(_) = Endpoint::of_row(row) {
        return Ok(at);
    }
    let Some(dir) = requests_dir else {
        return Ok(Endpoint::Unknown);
    };
    let found = spawn::read_receipt(&dir, &launch.request_id)?
        .filter(|receipt| receipt_is_about(receipt, row, launch))
        .filter(receipt_attests_a_launch)
        .and_then(|receipt| receipt.session.map(|session| session.socket))
        .filter(|socket| !socket.is_empty());
    Ok(match found {
        Some(socket) => Endpoint::At(socket),
        None => Endpoint::Unknown,
    })
}

/// [`try_endpoint_of`] with an unreadable receipt read as `Unknown`.
///
/// For a reader that CANNOT ACT on the difference. `pmtui-codex` checked that claim across the
/// callers and found it false of one: the reloading wrapper it then had also fed spawn recovery,
/// which WRITES a receipt, and `Unknown` serializes here as an empty socket — erasing the only
/// record of where a legacy child runs. That wrapper is now deleted; every caller passes the
/// registry it already holds. A caller that would write or delete on the answer uses [`try_endpoint_of`] (or
/// `try_launch_endpoint`) and holds on the error.
/// → `docs/decisions.md`, "a failed lookup must not erase the endpoint it could not read".
pub(crate) fn endpoint_of(row: &ProjectEntry, requests_dir: Option<PathBuf>) -> Endpoint {
    try_endpoint_of(row, requests_dir).unwrap_or(Endpoint::Unknown)
}

/// Whether this receipt is ABOUT this row's child, and not merely filed under the same request id.
///
/// A request id is reused across attempts and a receipt is rewritten in place, so the id alone
/// cannot say that the socket inside belongs to THIS child. Everything checked here is something
/// the receipt already carries: the session names its child by id, root and tmux session, and the
/// args hash pins the arguments that created it. A field the receipt leaves unset is not evidence
/// against it — an older build wrote fewer of them — but a field that DISAGREES is.
pub(crate) fn receipt_is_about(
    receipt: &SpawnReceipt,
    row: &ProjectEntry,
    launch: &agent_manager::registry::LaunchRecord,
) -> bool {
    if receipt.request_id != launch.request_id {
        return false;
    }
    if receipt
        .args_hash
        .as_ref()
        .is_some_and(|hash| *hash != launch.args_hash)
    {
        return false;
    }
    let Some(session) = receipt.session.as_ref() else {
        // NOTHING TO CHECK AGAINST, and nothing to read a socket from either, so this answers
        // for the `None` arms of the endpoint lookup rather than deciding anything on its own.
        // It is NOT positive evidence — see [`receipt_proves_this_child`].
        return true;
    };
    session.id == row.id
        && session.root == row.root
        && session.tmux_session == session_name(&row.id, &row.root)
}

/// Whether a job's durable answer is one that RETIRES its row. The others — `failed`,
/// `ended_without_result`, `needs_human` and the rest — leave the row inert on screen, for a person
/// to read and clear. Read from the receipt so a resumed cleanup reaches the same verdict as the
/// pass that wrote it.
pub(crate) fn answer_retires_the_row(state: ReceiptState) -> bool {
    matches!(state, ReceiptState::Done | ReceiptState::Cancelled)
}

/// [`receipt_is_about`] as POSITIVE evidence, for a caller that is about to delete something.
///
/// The lenient form answers "nothing here contradicts this row", which is the right question for an
/// endpoint lookup: a receipt that carries no session simply has no socket to offer, and treating
/// that as a mismatch would answer `Unknown` where the lookup already answers `Unknown`. It is the
/// wrong question for authorizing cleanup, where silence must not read as agreement. Raised by
/// `pmtui-codex`, reading the code rather than running it.
pub(crate) fn receipt_proves_this_child(
    receipt: &SpawnReceipt,
    row: &ProjectEntry,
    launch: &agent_manager::registry::LaunchRecord,
) -> bool {
    receipt.session.is_some() && receipt_is_about(receipt, row, launch)
}

/// Whether this receipt attests a LAUNCH rather than a reservation. `Staged` and `Pending` name the
/// broker that staged the row; only an attempt onward names where a child actually went.
pub(crate) fn receipt_attests_a_launch(receipt: &SpawnReceipt) -> bool {
    !matches!(
        receipt.launch_state,
        None | Some(LaunchState::Pending) | Some(LaunchState::FailedBeforeStart)
    ) && !matches!(receipt.state, ReceiptState::Staged | ReceiptState::Claimed)
}
