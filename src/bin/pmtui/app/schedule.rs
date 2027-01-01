//! The `3 Scheduler` view's state: this machine's schedules file, every configured host's, and
//! the writes each machine performs for itself.
//!
//! THE HOST IS WHERE THE FILE LIVES. Every machine owns its own `<registry>.schedules.json` and
//! its own pmd fires its own entries, so this view READS a far host's tasks over ssh and
//! DELEGATES every far write to that host's own `pmtui schedule`.
//! → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the task".

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::*;
use agent_manager::remote::{RemoteHost, RemoteSchedules};
use agent_manager::scheduler::{self, ScheduleEntry, Schedules, schedules_path};

/// WHICH MACHINE, WHICH FILE, WHICH ENTRY — the only safe address for a scheduled task.
///
/// Two machines mint the same `sched-<nanos>`, so an id alone names whichever host was read first.
/// The machine part is the ssh TARGET and not the label, because nothing stops two configured
/// hosts sharing a label. The registry travels with it because every delegated write passes it as
/// `--registry`: that is what makes the write land in the file the person was reading, rather than
/// in whatever that host would resolve now.
/// → `docs/decisions.md`, "a scheduled task's host is its registry, not a field on the task"; the
/// same rule as `RowKey = (host, id)` in `docs/DESIGN.md`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Owner {
    /// `None` is this machine.
    pub(crate) ssh: Option<String>,
    /// The registry the entry was read from, as its own machine named it.
    pub(crate) registry: String,
    pub(crate) id: String,
}

/// What one host last said about its scheduled tasks.
///
/// The same shape, and the same rule, as `HostSnapshot`: ONLY an answer that listed may replace
/// the rows, so no failure can be read as "that host has no tasks".
#[derive(Clone, Debug, Default)]
pub(crate) struct FarSchedules {
    /// The last LISTING — the registry that host resolved, and its entries. `None` until one has
    /// landed.
    pub(crate) listed: Option<(String, Vec<ScheduleEntry>)>,
    /// That host's own UTC offset from the same listing, for the one case an entry cannot answer:
    /// a time with no `tz_offset_secs` of its own means that machine's zone, and only that machine
    /// can say what that is. `None` from a host that does not publish it.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    pub(crate) host_zone: Option<i64>,
    /// What each far task's LAST run came to, keyed by entry id. EMPTY rather than absent from a
    /// host that predates the field, which reads the same as a task that has never fired — both
    /// are "nothing to report", and the column draws them alike.
    pub(crate) last_runs: std::collections::BTreeMap<String, agent_manager::scheduler::LastRun>,
    /// Why the last attempt established nothing, in the words the view draws. `None` when the last
    /// attempt listed.
    pub(crate) trouble: Option<String>,
    /// An ask is out, so re-opening the tab starts no second thread for this host.
    pub(crate) asking: bool,
}

/// One row of the fleet-wide list: a task, and who owns it.
#[derive(Clone, Debug)]
pub(crate) struct ScheduleRow {
    pub(crate) owner: Owner,
    /// What the owning machine is called ON SCREEN. `None` is this one.
    pub(crate) host: Option<String>,
    pub(crate) entry: ScheduleEntry,
    /// THE ZONE THIS ROW'S TIME IS A TIME IN, resolved once when the row is built: the entry's own
    /// offset, else the owning machine's. `None` only for a bare time on a host that does not
    /// publish its zone — the tab then draws the time unconverted and marks it, rather than reading
    /// it as if it were this machine's.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    pub(crate) zone: Option<i64>,
    /// What this task's LAST run came to, where it has run. `None` is "nothing to report", which
    /// covers a task that never fired, a receipt cleaned up behind a retired job, and a far host
    /// too old to send one — the column draws all three alike.
    /// → `docs/decisions.md`, "a scheduled task's last run is read from the receipt it left".
    pub(crate) last_run: Option<agent_manager::scheduler::LastRun>,
}

/// The `n` / `e` form. It IS a [`CreateForm`], so the folder row is the create form's own directory
/// completer: `dir` is the folder, `name` holds the time and `goal` the task. The create form's
/// Host row says which machine a NEW task is for.
#[derive(Clone, Debug)]
pub(crate) struct ScheduleForm {
    /// The entry being edited, BY OWNER — captured when the form opened, so a save cannot be
    /// resolved against a selection that has moved since; `None` creates one.
    pub(crate) editing: Option<Owner>,
    /// WHAT THE FORM WAS OPENED WITH, so a save writes only the fields the human actually touched.
    ///
    /// Without it an edit wrote all three fields from a form that may be minutes old, so a second
    /// dashboard changing the time put the OLD task text back over the first one's change. Measured
    /// by `pmtui-codex` across two real `App` instances on one schedule file: "A saved a new task;
    /// B's time-only save restored the ORIGINAL task."
    /// → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no session".
    ///
    /// It is also what a DELEGATED edit sends as `--expect`, so the far host compares it under its
    /// own lease.
    pub(crate) opened_with: Option<ScheduleEntry>,
    /// The operation id a `--create` carries, minted when the form OPENED. A lost ssh reply
    /// followed by a retry would otherwise mint two schedules; the entry id is `sched-<op_id>`, so
    /// the retry finds its own first attempt.
    op_id: String,
    /// THE SUBMISSION THIS FORM IS WAITING ON, once it has dispatched one. A completion carrying a
    /// different tag is about an earlier form and must not close this one.
    pub(crate) sent: Option<u64>,
    /// THE THREE FIELDS AS THEY WERE SENT, so a late answer cannot close a form that has been typed
    /// into since.
    ///
    /// THE TAG ALONE IS NOT ENOUGH, which the message composer already knew and this form did not.
    /// A dispatch leaves the form OPEN and a person keeps typing into it; the answer then arrived,
    /// matched the tag, closed the form and discarded words that had never been sent.
    /// `pmtui-codex` measured it: the draft read "base first UNSENT", the field closed, and the disk
    /// held "base first".
    /// → `docs/decisions.md`, "a remote send leaves the render thread".
    sent_text: Option<(String, String, String, String, String)>,
    /// The engine the fired job runs on, or `None` for the `(default)` row.
    ///
    /// `None` IS A VALUE, not an unset field: a request with no engine takes the SPAWNING session's
    /// (`app/spawning.rs`, `args.agent.unwrap_or(parent_engine)`), so writing an engine here where
    /// the form was opened on `(default)` would pin a task that was meant to follow its parent.
    pub(crate) agent: Option<Engine>,
    pub(crate) form: CreateForm,
}

impl ScheduleForm {
    pub(crate) const FOLDER: usize = CreateForm::DIRECTORY;
    pub(crate) const WHEN: usize = CreateForm::NAME;
    pub(crate) const TASK: usize = CreateForm::GOAL;
    /// The Agent row, on the create form's Engine index — a different field of this form, drawn
    /// under Task, not the create form's Engine toggle: it steps `[(default)] ++ [claude, codex]`
    /// into [`ScheduleForm::agent`] and leaves `form.engine` alone.
    pub(crate) const AGENT: usize = CreateForm::ENGINE;
    /// The Model row, on the create form's Worker Model index — and it IS `form.worker_model`,
    /// stepped over `form.model_choices` by the create form's own handler. Under `(default)` the
    /// catalog is empty, because no engine is named to ask for one.
    pub(crate) const MODEL: usize = CreateForm::WORKER_MODEL;

    /// `row` is the entry being edited. `hosts` are the destinations a CREATE may pick between and
    /// `host` the one it starts on; an EDIT passes an empty `hosts` and the row's own machine,
    /// because a task cannot change machine — its fields are changed where it lives. `form.host`
    /// then names that machine for the title and suppresses this machine's folder completion,
    /// without offering a row that could move the task.
    fn new(row: Option<&ScheduleRow>, hosts: Vec<String>, host: Option<String>) -> Self {
        let mut form = CreateForm::new();
        form.field = Self::FOLDER;
        form.hosts = hosts;
        form.host = host;
        if let Some(row) = row {
            form.dir = Field::from(row.entry.folder.display().to_string());
            // THE RULE AS STORED, in the entry's own zone — the form cannot redraw it on the
            // viewer's clock, because a cron expression has no equivalent in another zone once its
            // day-of-week can shift. The list's NEXT column is what converts; this is the rule.
            form.name = Field::from(row.entry.cron.clone());
            form.goal = Field::from(row.entry.task.clone());
            form.worker_model.clone_from(&row.entry.model);
        }
        form.refresh_dir_completion();
        Self {
            agent: row.and_then(|r| r.entry.agent),
            editing: row.map(|r| r.owner.clone()),
            opened_with: row.map(|r| r.entry.clone()),
            op_id: format!(
                "{:x}",
                std::time::UNIX_EPOCH
                    .elapsed()
                    .unwrap_or_default()
                    .as_nanos()
            ),
            sent: None,
            sent_text: None,
            form,
        }
    }

    /// Every field as it stands, which is what a submission records and a completion checks. The
    /// two toggles are in it for the same reason the text is: a row flipped after the dispatch
    /// would otherwise be discarded by an answer about the values that were sent.
    fn typed(&self) -> (String, String, String, String, String) {
        (
            self.form.dir.trim().to_string(),
            self.form.name.trim().to_string(),
            self.form.goal.trim().to_string(),
            self.agent
                .map(|e| e.label().to_string())
                .unwrap_or_default(),
            self.form.worker_model.clone().unwrap_or_default(),
        )
    }

    /// Step the Agent over `[(default), claude, codex]`, wrapping. The model it could take is
    /// per-engine, so a flip drops the picked one — the create form's own rule for its Engine
    /// toggle; the App refills `form.model_choices` after the flip.
    pub(crate) fn cycle_agent(&mut self, forward: bool) {
        const RING: [Option<Engine>; 3] = [None, Some(Engine::Claude), Some(Engine::Codex)];
        let at = RING.iter().position(|e| *e == self.agent).unwrap_or(0);
        self.agent = RING[(at + if forward { 1 } else { RING.len() - 1 }) % RING.len()];
        self.form.worker_model = None;
    }

    /// Tab / Shift+Tab over the rows, in the order they are drawn. Host leads, because the folder
    /// and the time below it are interpreted on that machine.
    pub(crate) fn step_field(&mut self, forward: bool) {
        const ORDER: [usize; 6] = [
            CreateForm::HOST,
            ScheduleForm::FOLDER,
            ScheduleForm::WHEN,
            ScheduleForm::TASK,
            ScheduleForm::AGENT,
            ScheduleForm::MODEL,
        ];
        let order = &ORDER[usize::from(!self.form.shows_field(CreateForm::HOST))..];
        let at = order
            .iter()
            .position(|f| *f == self.form.field)
            .unwrap_or(0);
        self.form.field = order[(at + if forward { 1 } else { order.len() - 1 }) % order.len()];
    }

    /// The entry id a create would write, on whichever machine it is aimed at.
    fn created_id(&self) -> String {
        format!("sched-{}", self.op_id)
    }
}

/// What a far save sends, gathered so the call takes one argument instead of six.
struct FarSave<'a> {
    folder: &'a str,
    cron: &'a str,
    task: &'a str,
    op_id: &'a str,
    agent: Option<Engine>,
    model: Option<&'a str>,
}

/// Everything the Scheduler view holds between frames.
#[derive(Debug, Default)]
pub(crate) struct ScheduleView {
    /// THIS MACHINE's tasks, cached in time order so no frame reads the disk.
    // shortcut: reloaded on open and on every write here; poll it if a second writer ever appears.
    pub(crate) entries: Vec<ScheduleEntry>,
    /// Why THIS machine's file could not be read. Drawn beside the rows, never instead of them.
    pub(crate) error: Option<String>,
    /// `$HOME` with its links resolved, as a saved folder is, so the list can write `~`.
    pub(crate) home: Option<PathBuf>,
    /// The selected entry BY OWNER, so a reload cannot move the cursor onto a neighbour — and an
    /// id another machine happens to share cannot move it onto that machine's row.
    pub(crate) selected: Option<Owner>,
    pub(crate) form: Option<ScheduleForm>,
    /// The entry `d` is asking about, WITH THE VALUES THE PERSON SAW: a delegated delete sends
    /// them as `--expect`, so the far host refuses a stale removal under its own lease.
    pub(crate) confirm: Option<(Owner, ScheduleEntry)>,
    /// Each configured host's answer, by ssh target, shared with the ask threads.
    ///
    /// A MAP THE FRAME READS, exactly as `HostSnapshot` is: `fetch_schedules` blocks on ssh, so it
    /// runs on its own thread and leaves its answer here, and there is no collection step for a
    /// caller to forget.
    pub(crate) far: Arc<Mutex<BTreeMap<String, FarSchedules>>>,
    /// DELEGATED WRITES THIS DASHBOARD HAS DISPATCHED AND NOT YET HEARD BACK FROM, shared with the
    /// threads running them, so the keys stop waiting for ssh.
    ///
    /// Measured before this existed: with ssh stalled 40 s, `Esc` took effect 40.2 s after `Enter`,
    /// because the write ran inline on the render thread.
    /// → `docs/decisions.md`, "a delegated write runs off the render thread, under a key".
    /// The next submission's tag. Render-thread only, so a plain counter is enough.
    ///
    /// WHY A TAG AT ALL: the write outlives the form that started it. Without one, a reply arriving
    /// after the human opened a SECOND form would close that form and clear its draft, having
    /// answered about the first.
    next_tag: u64,
}

/// WHICH WRITE IS IN FLIGHT. Keyed per RESOURCE, not per host: an unbounded stall on one row would
/// otherwise block every write to every other row on that machine. `pmtui-codex` named this shape
/// when it refuted a per-host slot.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct WriteKey {
    /// The ssh TARGET, as [`Owner`] carries it — never the label, which two hosts can share.
    pub(crate) ssh: String,
    pub(crate) registry: String,
    /// WHAT IS BEING WRITTEN, so one registry serves every delegated verb and the drain can tell
    /// a schedule's answer from a session verb's. `"schedule"` and `"session"` so far; the verbs
    /// that BRANCH on their answer — remove, restart, fork, and the goal-then-tier pair — still run
    /// inline and each gets its kind as it moves.
    pub(crate) kind: &'static str,
    pub(crate) id: String,
}

/// One dispatched write. `done` is `None` while it is still out.
#[derive(Debug, Clone)]
pub(crate) struct WriteSlot {
    pub(crate) tag: u64,
    /// WHERE THE CURSOR LANDS if this write applied: the neighbour for a delete, the written row
    /// for a create or an edit. Chosen when the key was pressed, because the list the human was
    /// looking at is the one the choice belongs to — and applied only on success, so a refused
    /// write leaves the cursor where it was.
    pub(crate) select_on_success: Option<Owner>,
    /// THE ROW WHOSE DRAFT THIS WRITE WOULD RETIRE, applied only when the far host says it APPLIED.
    ///
    /// A DISPATCHED REMOVAL HAS NOT HAPPENED. Only `--remove` sets this: the draft is prose a human
    /// typed for a session, and a removal that was refused, contended or lost to ssh leaves that
    /// session alive — so clearing at dispatch would delete the prose under a status line reporting
    /// that nothing happened. Inline removal could decide at the call site because the answer was
    /// already in hand; a dispatched one cannot, so the decision travels here.
    /// → `docs/review-backlog.md`, the row for the verbs that branch on their answer.
    pub(crate) clear_draft_on_success: Option<(crate::app::RowKey, String)>,
    /// WHAT IS STILL OUT, for the quit-time report, when the key cannot say it.
    ///
    /// The generic line is `"{key.id} on {key.ssh}"`, which names the row for every verb keyed by
    /// a session. A create has no id yet — its key carries [`CREATE_SLOT`] — so without this the
    /// human would be told "create on devbox.invalid" while quitting.
    pub(crate) pending_detail: Option<String>,
    pub(crate) done: Option<WriteDone>,
}

/// What a dispatched write came back as.
///
/// `Unknown` IS NOT FAILURE AND NOT SUCCESS. ssh dying after dispatch leaves the far file in a state
/// only the far host can report, so this side says so and re-reads rather than guessing — and never
/// retries a verb that is not safe to repeat.
#[derive(Debug, Clone)]
pub(crate) enum WriteDone {
    /// The far host answered, and this is its own wording plus whether it applied the write.
    Answered { detail: String, applied: bool },
    /// ssh itself failed, so whether the write landed is not known here.
    Unknown { detail: String },
    /// A FAR CREATE answered. It needs its own variant because a create's ending is not one bit:
    /// the far side mints the id, so a success may or may not have NAMED the session it made, and
    /// only some refusals may be offered to the human again.
    ///
    /// `id` is `Some` only when the far document named one — the single thing that may arm
    /// `select_when_listed`. `form_returns` is false for every outcome that may already have made a
    /// session, because `create_core` reserves a fresh id per call and a second try would make a
    /// second one. → `docs/decisions.md`, "a create that may have happened is not a create that
    /// failed".
    Created {
        detail: String,
        id: Option<String>,
        form_returns: bool,
    },
}

impl ScheduleView {
    /// What `ssh` last said. An unasked host reads as the default: nothing listed, no trouble.
    pub(crate) fn far(&self, ssh: &str) -> FarSchedules {
        self.far
            .lock()
            .ok()
            .and_then(|map| map.get(ssh).cloned())
            .unwrap_or_default()
    }
}

/// Fold one host's answer into the shared map, and clear its in-flight mark.
///
/// THE ASK THREAD'S ONLY WAY BACK, and a free function over the map rather than a method so the
/// rule it keeps can be stated without ssh: `Listed` is the ONLY answer that touches the rows, and
/// the other three each say a different thing — none of them means "this host has no tasks".
/// → `docs/DESIGN.md`, "Silence is not death".
pub(crate) fn record_far(
    far: &Mutex<BTreeMap<String, FarSchedules>>,
    ssh: &str,
    host: &str,
    answer: RemoteSchedules,
) {
    let Ok(mut map) = far.lock() else {
        return;
    };
    let slot = map.entry(ssh.to_string()).or_default();
    slot.asking = false;
    slot.trouble = match answer {
        RemoteSchedules::Listed {
            registry,
            entries,
            tz_offset_secs,
            last_runs,
        } => {
            slot.listed = Some((registry, entries));
            slot.host_zone = tz_offset_secs;
            slot.last_runs = last_runs;
            None
        }
        RemoteSchedules::Unreachable(why) => Some(format!(
            "{host} could not be reached ({why}) — its tasks are unknown"
        )),
        RemoteSchedules::Unsupported => Some(format!(
            "{host} needs a pmtui update (Settings \u{2192} Host updates) — its tasks are unknown"
        )),
        RemoteSchedules::Refused(why) => Some(format!("{host} refused to list its tasks: {why}")),
    };
}

/// Read the schedules; an absent file is no entries.
pub(crate) fn load_schedules(registry: &Path) -> Result<Schedules> {
    agent_manager::state::read_json_or(&schedules_path(registry), Schedules::default())
}

/// The one read-modify-write of the schedules file, with [`Registry::update`]'s discipline: a held
/// lease refuses, an unlockable filesystem proceeds, and a corrupt file is never overwritten.
pub(crate) fn update_schedules(
    registry: &Path,
    f: impl FnOnce(&mut Schedules) -> bool,
) -> Result<()> {
    let path = schedules_path(registry);
    let _lease = match lease::acquire_with_retry(
        &lease::write_lock_path(&path),
        100,
        Duration::from_millis(20),
    ) {
        Ok(Some(held)) => held,
        Ok(None) => anyhow::bail!("another process is writing {}", path.display()),
        // FAILS CLOSED. This used to proceed with NO lock, which is the one outcome that loses
        // another dashboard's edit silently. An unopenable lock is not permission.
        Err(error) => anyhow::bail!("could not lock {}: {error}", path.display()),
    };
    let mut schedules = load_schedules(registry)?;
    // A REFUSED OPERATION LEAVES THE FILE'S BYTES ALONE. This used to serialize unconditionally, so
    // a refused `--edit` still rewrote the file in whatever shape THIS build serializes — which
    // migrated an `at_sod` file to `cron` and made the installed pre-cron CLI answer exit 1 on its
    // own registry, for a write it had just been told did not happen. Measured by `pmtui-codex`.
    // → `docs/decisions.md`, "a refused write leaves the file exactly as it found it".
    if !f(&mut schedules) {
        return Ok(());
    }
    agent_manager::state::write_json_atomic(&path, &schedules)
}

/// `~` and `~/…`, which `canonicalize` does not know.
///
/// SHARED WITH `pmtui schedule`, deliberately: a folder typed into `3` and the same folder sent to
/// the CLI must resolve alike, and two copies of this rule is how they would drift. A folder aimed
/// at ANOTHER host is not expanded here at all — `~` is that machine's own.
pub(crate) fn expand_home(raw: &str) -> PathBuf {
    let rest = match raw {
        "~" => Some(""),
        _ => raw.strip_prefix("~/"),
    };
    match (rest, std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(raw),
    }
}

/// One `pmtui schedule` command line for `host`.
///
/// BUILT FROM THE SHAPE `schedules_argv` ALREADY CARRIES: its last word is the remote command, so
/// every ssh option — the shared connection, `BatchMode`, the connect timeout — is reused rather
/// than restated here.
///
/// `--registry` IS THE ONE THE ROW WAS READ FROM, never whatever that host would resolve now, and
/// `--start-pmd` because pmd is the only thing that fires a task and this is a human's keypress.
fn schedule_argv(host: &RemoteHost, registry: &str, verb: &[&str]) -> Vec<String> {
    let mut words: Vec<&str> = vec![
        &host.bin,
        "schedule",
        "--registry",
        registry,
        "--socket",
        &host.socket,
    ];
    words.extend_from_slice(verb);
    words.extend_from_slice(&["--start-pmd", "--json"]);
    let mut argv = host.schedules_argv();
    if let Some(last) = argv.last_mut() {
        *last = agent_manager::remote::host::remote_command(&words);
    }
    argv
}

/// A far `schedule` document, as far as the dashboard reads it.
struct FarResult {
    detail: String,
    /// WHETHER A SUPERVISOR WILL FIRE IT, which is a different fact from the write landing: a task
    /// saved on a host with no pmd never runs.
    pmd_ready: bool,
}

/// The `schedule` document a far host answered with. `None` when the output is not one, which is
/// how a pmtui that predates this surface is recognised — told by the CONTRACT, never the wording,
/// because a new build's own usage error exits 2 as well.
fn parse_schedule_result(stdout: &str) -> Option<FarResult> {
    #[derive(serde::Deserialize)]
    struct Doc {
        command: String,
        detail: String,
        #[serde(default)]
        pmd_ready: bool,
    }
    let doc: Doc = serde_json::from_str(stdout.trim()).ok()?;
    (doc.command == "schedule").then_some(FarResult {
        detail: doc.detail,
        pmd_ready: doc.pmd_ready,
    })
}

impl App {
    pub(crate) fn open_schedule(&mut self) {
        self.board_detail_open = false;
        self.mode = UiMode::Schedule;
        self.schedule.form = None;
        self.schedule.confirm = None;
        self.reload_schedules();
        self.ask_far_schedules();
    }

    /// Ask every configured host for its scheduled tasks.
    pub(crate) fn ask_far_schedules(&self) {
        for host in self.remote.hosts() {
            self.ask_far_host(host);
        }
    }

    /// Ask ONE host, on its own thread.
    ///
    /// OFF THE RENDER PATH AND OFF THE KEYPRESS, because `fetch_schedules` runs ssh and waits up to
    /// `fleet::READ_DEADLINE` — the rule `remote::fleet` states for every poll. One ask per host at
    /// a time, so re-opening the tab cannot pile threads up against a host that is not answering.
    fn ask_far_host(&self, host: &RemoteHost) {
        let far = Arc::clone(&self.schedule.far);
        match far.lock() {
            Err(_) => return,
            Ok(mut map) => {
                let slot = map.entry(host.ssh.clone()).or_default();
                if slot.asking {
                    return;
                }
                slot.asking = true;
            }
        }
        let host = host.clone();
        std::thread::spawn(move || {
            let answer = agent_manager::remote::fetch_schedules(&host);
            record_far(&far, &host.ssh, host.display(), answer);
        });
    }

    fn reload_schedules(&mut self) {
        self.schedule.home =
            std::env::var_os("HOME").and_then(|home| std::fs::canonicalize(home).ok());
        match load_schedules(&self.registry_path) {
            Ok(mut schedules) => {
                schedules.entries.sort_by(|a, b| {
                    (scheduler::sort_key(a), &a.id).cmp(&(scheduler::sort_key(b), &b.id))
                });
                self.schedule.entries = schedules.entries;
                self.schedule.error = None;
            }
            Err(error) => {
                self.schedule.entries.clear();
                self.schedule.error = Some(format!("could not read schedules: {error:#}"));
            }
        }
        self.schedule.selected = self.schedule_selection().map(|row| row.owner);
    }

    /// Every scheduled task this dashboard knows, in one list: this machine first, then each
    /// configured host in the order `pmtui.json` names them.
    ///
    /// SORTED WITHIN A MACHINE, NOT ACROSS ONE. Each group is ordered by where in its own day the
    /// task first runs, which is the order that machine's day runs in. Ordering the fleet as one
    /// list would need every row's zone to be known, and an expression from a host that publishes
    /// none has no place in such an order — so the grouping stays, and the VIEWER'S zone is applied
    /// to the NEXT OCCURRENCE when one is drawn.
    pub(crate) fn schedule_rows(&self) -> Vec<ScheduleRow> {
        let mut rows: Vec<ScheduleRow> = Vec::new();
        let mut push = |ssh: Option<&str>,
                        host: Option<&str>,
                        registry: &str,
                        entries: &[ScheduleEntry],
                        host_zone: Option<i64>,
                        runs: &std::collections::BTreeMap<
            String,
            agent_manager::scheduler::LastRun,
        >| {
            let mut sorted: Vec<&ScheduleEntry> = entries.iter().collect();
            sorted.sort_by(|a, b| {
                (scheduler::sort_key(a), &a.id).cmp(&(scheduler::sort_key(b), &b.id))
            });
            rows.extend(sorted.into_iter().map(|entry| ScheduleRow {
                owner: Owner {
                    ssh: ssh.map(str::to_string),
                    registry: registry.to_string(),
                    id: entry.id.clone(),
                },
                host: host.map(str::to_string),
                // The entry's own zone wins; the owning machine's answers for an entry written
                // before the field existed.
                zone: entry.tz_offset_secs.or(host_zone),
                last_run: runs.get(&entry.id).cloned(),
                entry: entry.clone(),
            }));
        };
        let here = self.registry_path.display().to_string();
        // THIS MACHINE'S ROWS FALL BACK TO THIS MACHINE'S ZONE, which is what a bare time here has
        // always meant — and which is the system zone, not the viewer SETTING, when the two differ:
        // the entry fires by the machine's clock, so that is what an unstamped one means.
        let here_zone = Some(agent_manager::clock::local_utc_offset_secs());
        // THIS MACHINE'S RUNS ARE READ HERE, one receipt per task by computed name. A far host's
        // came with its listing, because the dashboard cannot read another machine's receipts.
        let here_runs: std::collections::BTreeMap<String, agent_manager::scheduler::LastRun> = self
            .schedule
            .entries
            .iter()
            .filter_map(|entry| {
                agent_manager::scheduler::last_run(&self.registry_path, &entry.id)
                    .map(|run| (entry.id.clone(), run))
            })
            .collect();
        push(
            None,
            None,
            &here,
            &self.schedule.entries,
            here_zone,
            &here_runs,
        );
        for host in self.remote.hosts() {
            let far = self.schedule.far(&host.ssh);
            if let Some((registry, entries)) = far.listed {
                push(
                    Some(&host.ssh),
                    Some(host.display()),
                    &registry,
                    &entries,
                    far.host_zone,
                    &far.last_runs,
                );
            }
        }
        rows
    }

    /// Where the selection is drawn. An owner that left the list reads as the first row.
    pub(crate) fn schedule_index(&self, rows: &[ScheduleRow]) -> usize {
        rows.iter()
            .position(|row| Some(&row.owner) == self.schedule.selected.as_ref())
            .unwrap_or(0)
    }

    /// The row every acting key works on.
    pub(crate) fn schedule_selection(&self) -> Option<ScheduleRow> {
        let rows = self.schedule_rows();
        rows.get(self.schedule_index(&rows)).cloned()
    }

    /// Write THIS machine's file, then show what it now holds. Returns whether the write happened.
    ///
    /// `f` reports whether it CHANGED anything; answering `false` leaves the bytes untouched.
    fn write_schedules(&mut self, f: impl FnOnce(&mut Schedules) -> bool) -> bool {
        let written = update_schedules(&self.registry_path, f);
        if let Err(error) = &written {
            self.status = format!("could not save schedules: {error:#}");
        }
        self.reload_schedules();
        // SAVING A TASK STARTS pmd, because pmd is the only thing that fires one. Without this the
        // first task a human writes waits for the NEXT dashboard, and a human who writes one and
        // walks away gets nothing at all today. Silent: `ensure_daemon` is idempotent, and the
        // header already reports `pmd UP` or `pmd DOWN`, so a status line here would only compete
        // with the caller's own. A far host does the same for itself, on `--start-pmd`.
        // → `docs/decisions.md`, "a scheduled task belongs to a folder, and firing one makes no
        // session".
        if written.is_ok() && self.schedule.entries.iter().any(|entry| entry.enabled) {
            let _ = self.ensure_daemon();
        }
        written.is_ok()
    }

    /// DISPATCH one `pmtui schedule` verb to the machine that owns `owner`, and return the tag that
    /// will carry its answer back. `None` means nothing was dispatched, and the status says why.
    ///
    /// OFF THE RENDER THREAD, under a key. It ran inline until now, and a far host measured what
    /// that costs: with ssh stalled 40 s, `Esc` took effect 40.2 s after `Enter`. A deadline is NOT
    /// the answer — a timeout does not undo the far write, and calling one "could not reach" invites
    /// the duplicate — so the KEYS stop waiting and the write runs to its own end.
    ///
    /// ONE WRITE PER RESOURCE, not per host: a stall on one row must not block a write to another
    /// row on the same machine. A second submit for the same key is REFUSED rather than queued,
    /// because the far lease orders ARRIVALS and not keypresses, so two writes from one read can
    /// commit the first intent and refuse the second as stale.
    /// → `docs/decisions.md`, "a delegated write runs off the render thread, under a key".
    ///
    /// WHATEVER IT ANSWERS, THE HOST IS ASKED TO LIST AGAIN — in the drain, not here. A lost reply
    /// leaves this side unable to say whether the write landed, and reading is the only answer that
    /// cannot double it; never a blind retry of a create or a toggle.
    fn dispatch_schedule(
        &mut self,
        owner: &Owner,
        verb: &[&str],
        select_on_success: Option<Owner>,
    ) -> Option<u64> {
        let ssh = owner.ssh.clone()?;
        // BY SSH TARGET, not by label: a label two hosts share would make this a guess, and a
        // delegated delete on the wrong machine is the mistake that cannot be taken back.
        let Some(host) = self
            .remote
            .hosts()
            .iter()
            .find(|host| host.ssh == ssh)
            .cloned()
        else {
            self.status = format!("{ssh} is no longer configured — nothing was changed there");
            return None;
        };
        let key = WriteKey {
            ssh: ssh.clone(),
            registry: owner.registry.clone(),
            kind: "schedule",
            id: owner.id.clone(),
        };
        let tag = self.schedule.next_tag.wrapping_add(1);
        let argv = schedule_argv(&host, &owner.registry, verb);
        let slot = Arc::clone(&self.sending_writes);
        {
            let Ok(mut map) = slot.lock() else {
                self.status = "could not reach the sending list — nothing was dispatched".into();
                return None;
            };
            // ALREADY OUT. Refused with the far side's own address, because "nothing happened" is
            // the one answer a key must never give.
            if map.contains_key(&key) {
                self.status = format!(
                    "{} is still sending a change to {} — wait for it, then read the list again",
                    owner.id,
                    host.display()
                );
                return None;
            }
            map.insert(
                key.clone(),
                WriteSlot {
                    clear_draft_on_success: None,
                    pending_detail: None,
                    tag,
                    select_on_success,
                    done: None,
                },
            );
        }
        self.schedule.next_tag = tag;
        self.status = format!("sending to {}\u{2026}", host.display());
        (self.spawn_write)(Box::new(move || {
            let answer = agent_manager::remote::fleet::run_delegated(&argv);
            let done = match answer {
                // ssh itself never answered, so the far file's state is not known HERE. The two
                // cases are worded as the inline version worded them: one could not START, the
                // other started and the link died.
                // NOTHING WAS SENT: ssh could not start, so the far file is untouched.
                Err(_) => WriteDone::Unknown {
                    detail: "could not be reached — read the list again before trying once more"
                        .into(),
                },
                // SENT, THEN THE LINK DIED, which is a different fact: the write may have landed.
                Ok(out) if out.ssh_itself_failed() => WriteDone::Unknown {
                    detail: "the connection failed, so the change may or may not have landed — \
                             read the list again before trying once more"
                        .into(),
                },
                Ok(out) => {
                    let applied = out.code == Some(0);
                    match parse_schedule_result(&String::from_utf8_lossy(&out.stdout)) {
                        Some(far) if applied && !far.pmd_ready => WriteDone::Answered {
                            detail: format!(
                                "{} — no pmd runs there, so nothing will fire it",
                                far.detail
                            ),
                            applied,
                        },
                        Some(far) => WriteDone::Answered {
                            detail: far.detail,
                            applied,
                        },
                        None => WriteDone::Answered {
                            detail: "needs a pmtui update (Settings \u{2192} Host updates)".into(),
                            applied: false,
                        },
                    }
                }
            };
            if let Ok(mut map) = slot.lock()
                && let Some(entry) = map.get_mut(&key)
                // ONLY THIS SUBMISSION'S SLOT. A key reused by a later submit carries a later tag,
                // and this answer is not about it.
                && entry.tag == tag
            {
                entry.done = Some(done);
            }
        }));
        Some(tag)
    }

    /// COLLECT every dispatched write that has answered, once per frame — of EVERY kind, told apart
    /// by [`WriteKey::kind`].
    ///
    /// The far host is asked to LIST again whichever way it answered, including `Unknown`: reading
    /// is the only thing that can say what the file now holds, and it cannot double a write.
    ///
    /// A COMPLETION IS TAGGED, so an answer about an earlier submission cannot close the form a
    /// human has since opened or clear the draft in it.
    pub(crate) fn drain_sent_writes(&mut self) {
        let Ok(mut map) = self.sending_writes.lock() else {
            return;
        };
        let finished: Vec<(WriteKey, WriteSlot)> = map
            .iter()
            .filter(|(_, slot)| slot.done.is_some())
            .map(|(key, slot)| (key.clone(), slot.clone()))
            .collect();
        for (key, _) in &finished {
            map.remove(key);
        }
        drop(map);
        for (key, slot) in finished {
            let Some(done) = slot.done else { continue };
            let host = self
                .remote
                .hosts()
                .iter()
                .find(|host| host.ssh == key.ssh)
                .cloned();
            // THE LABEL, as every other surface shows it. The KEY is the ssh target, because two
            // configured hosts can share a label; the SENTENCE is for a human, who reads labels. A
            // host dropped from the config since the dispatch has only its target left.
            let label = host
                .as_ref()
                .map_or_else(|| key.ssh.clone(), |host| host.display().to_string());
            let (detail, applied) = match done {
                WriteDone::Answered { detail, applied } => (detail, applied),
                WriteDone::Unknown { detail } => (detail, false),
                // A CREATE ENDS IN ITS OWN SURFACE, not in a row's status: the form it belongs to
                // may have been dismissed, superseded, or never have been this one, so none of the
                // row assembly below applies to it.
                WriteDone::Created {
                    detail,
                    id,
                    form_returns,
                } => {
                    self.finish_remote_create(slot.tag, &label, detail, id, form_returns);
                    continue;
                }
            };
            // A SCHEDULE'S ANSWER IS THE FAR FILE'S WORDS, which the host must be named for; a
            // SESSION verb's worker builds its whole sentence, naming the row and the host the way
            // every other session status does. One assembly per kind, because the two surfaces word
            // themselves differently and always did.
            self.status = if key.kind == "schedule" {
                format!("{label}: {detail}")
            } else {
                detail
            };
            // A REMOVAL THAT APPLIED RETIRES THE ROW'S DRAFT, and only then. The far host's own
            // answer is the authority: a refusal, a contended lease or a lost ssh all leave the
            // session alive, and the prose a human typed for it with them.
            // AND ONLY THE DRAFT IT WAS SENT WITH. `RowKey` is an ADDRESS, and a replacement
            // session takes the same one — so clearing by key alone deleted prose a human typed
            // for the row that arrived AFTER this removal went out. The text is what tells them
            // apart, as it does for the composer and the Scheduler form; a tag cannot, because the
            // slot's tag belongs to the removal either way.
            if applied
                && let Some((row, sent)) = &slot.clear_draft_on_success
                && self
                    .message_drafts
                    .get(row)
                    .is_some_and(|buf| &buf.text() == sent)
            {
                self.message_drafts.remove(row);
            }
            if key.kind != "schedule" {
                // THE ROW IS LEFT ALONE UNTIL THE NEXT POLL, exactly as the inline path leaves it.
                // Re-reading here to force a redraw was tried and REVERTED on that path: it made
                // every row from that host vanish for seconds, which reads as a session that ended.
                // A session verb's change is on the FAR host anyway, so a local read cannot show it;
                // the fleet poll is what does. → `docs/decisions.md`.
                self.record_status();
                continue;
            }
            if applied {
                if let Some(owner) = slot.select_on_success {
                    self.schedule.selected = Some(owner);
                }
                // THE FORM CLOSES ONLY FOR ITS OWN SUBMISSION, AND ONLY IF IT STILL HOLDS WHAT WAS
                // SENT. The tag rules out an answer about an earlier form, which a human reaches by
                // pressing Esc and opening a second one. The TEXT rules out an answer about THIS
                // form, typed into since the dispatch — closing on the tag alone discarded words
                // that had never been sent. Both halves are what the message composer requires.
                if self.schedule.form.as_ref().is_some_and(|form| {
                    form.sent == Some(slot.tag) && form.sent_text.as_ref() == Some(&form.typed())
                }) {
                    self.schedule.form = None;
                }
            }
            if let Some(host) = host {
                self.ask_far_host(&host);
            }
            // RECORDED PER ANSWER, not once per frame. Two writes to different rows or different
            // machines can answer in the same frame, and the status line holds one line — so the
            // frame's own `record_status` would log only the last of them, and a person could not
            // learn that one of their changes was refused.
            self.record_status();
        }
    }

    pub(crate) fn schedule_move(&mut self, delta: isize) {
        let rows = self.schedule_rows();
        let last = rows.len().saturating_sub(1);
        let next = self
            .schedule_index(&rows)
            .saturating_add_signed(delta)
            .min(last);
        self.schedule.selected = rows.get(next).map(|row| row.owner.clone());
    }

    /// The destinations `n` may aim a new task at, and the one it starts on: the selected row's
    /// machine, so `n` on a far row schedules there.
    ///
    /// EVERY CONFIGURED HOST IS OFFERED, including one with no task yet — the list of destinations
    /// is the fleet, not the set of machines that happen to have a row.
    fn schedule_destinations(&self) -> (Vec<String>, Option<String>) {
        let hosts: Vec<String> = self
            .remote
            .hosts()
            .iter()
            .map(|host| host.display().to_string())
            .collect();
        let here = self
            .schedule_selection()
            .and_then(|row| row.host)
            .filter(|host| hosts.contains(host));
        (hosts, here)
    }

    /// The zone this dashboard types and draws scheduled times in, east of UTC.
    ///
    /// ONE READER for the setting and the system fallback, so the form cannot stamp one zone while
    /// the tab draws another — which would show a person a time they did not type.
    /// → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
    pub(crate) fn viewer_utc_offset_secs(&self) -> i64 {
        self.settings
            .tz_offset_secs
            .unwrap_or_else(agent_manager::clock::local_utc_offset_secs)
    }

    pub(crate) fn begin_schedule_create(&mut self) {
        let (hosts, host) = self.schedule_destinations();
        // A FAR DESTINATION SEEDS A FAR PATH. `CreateForm::new` fills the folder with THIS
        // machine's working directory, which names nothing over there — and nothing here completes
        // a far path, so the human would have to clear it by hand. The selected row's own folder
        // is the one path this dashboard knows exists on that machine.
        let far_dir = host
            .is_some()
            .then(|| self.schedule_selection())
            .flatten()
            .map(|row| row.entry.folder.display().to_string());
        let mut open = ScheduleForm::new(None, hosts, host);
        if let Some(dir) = far_dir {
            open.form.dir = Field::from(dir);
            open.form.refresh_dir_completion();
        }
        self.schedule.form = Some(open);
    }

    /// `e` keeps the task where it is: a far task's fields are changed on its own machine, so the
    /// form offers no Host row and the overlay names the machine in its title instead.
    pub(crate) fn begin_schedule_edit(&mut self) {
        if let Some(row) = self.schedule_selection() {
            let host = row.host.clone();
            let mut open = ScheduleForm::new(Some(&row), Vec::new(), host);
            // THE CATALOG FOR THE ENGINE THIS TASK ALREADY NAMES, so the Model row can step the
            // moment the form opens — the create form does the same on its own Engine field, and
            // the renderer must do no discovery I/O.
            if let Some(agent) = open.agent {
                open.form.model_choices = self.models_for(agent).to_vec();
            }
            self.schedule.form = Some(open);
        }
    }

    /// `^E` on the Scheduler form's Task row: queue the same `$EDITOR` handoff the create form's
    /// Goal field uses, seeded with what has been typed.
    ///
    /// THE TASK ROW ONLY. The Folder row is a completer, whose candidates are the whole point of
    /// editing it here, and the Time row is five characters — an editor on either is a terminal
    /// handover for nothing. Mirrors [`App::request_brief_edit`]'s gate on `CreateForm::GOAL`.
    ///
    /// A FAR TASK IS EDITED HERE AND SENT AS TYPED, exactly as its folder and its time already
    /// are: `$EDITOR` is this machine's, and the text goes to the owning host as `--task`.
    pub(crate) fn request_schedule_task_edit(&mut self) {
        if let Some(open) = &self.schedule.form
            && open.form.field == ScheduleForm::TASK
        {
            self.pending_brief_edit = Some(BriefEdit {
                goal: open.form.goal.as_str().to_string(),
                target: BriefEditTarget::ScheduleForm,
            });
        }
    }

    /// Validate and save the open form. A refusal keeps the form up with what was typed.
    pub(crate) fn submit_schedule(&mut self) {
        let Some(open) = &self.schedule.form else {
            return;
        };
        let refuse = |why: String| format!("could not save: {why}");
        let raw = open.form.dir.trim().to_string();
        if raw.is_empty() {
            self.status = refuse("name a folder".into());
            return;
        }
        // PARSED HERE ONLY TO REFUSE "9am" AND TO SEE WHETHER THE RULE CHANGED. A far save sends the
        // text, because the rule is read in the OWNING machine's zone.
        let typed_time = open.form.name.trim().to_string();
        let cron = match scheduler::when_to_cron(&typed_time) {
            Ok(cron) => cron,
            Err(why) => {
                self.status = refuse(why);
                return;
            }
        };
        let task = open.form.goal.trim().to_string();
        if task.is_empty() {
            self.status = refuse("describe the task".into());
            return;
        }
        if let Some(why) = scheduler::task_refusal(&task) {
            self.status = refuse(why);
            return;
        }
        let base = open.opened_with.clone();
        let agent = open.agent;
        let model = open.form.worker_model.clone();
        let created = open.created_id();
        let op_id = open.op_id.clone();
        let owner = match open.editing.clone() {
            // AN EDIT ACTS WHERE THE PERSON SAW THE ROW, never on the current selection.
            Some(owner) => owner,
            None => match self.create_destination(&created) {
                Some(owner) => owner,
                None => return,
            },
        };
        if owner.ssh.is_some() {
            self.submit_far_schedule(
                owner,
                base,
                FarSave {
                    folder: &raw,
                    cron: &cron,
                    task: &task,
                    op_id: &op_id,
                    agent,
                    model: model.as_deref(),
                },
            );
            return;
        }
        // VALIDATED AND COMPLETED ON THE MACHINE THAT WILL RUN IT. For a far task that is the far
        // host's job (`pmtui schedule` canonicalizes there), so this runs on the local arm alone.
        let folder = match std::fs::canonicalize(expand_home(&raw)) {
            Ok(folder) if folder.is_dir() => folder,
            _ => {
                self.status = refuse(format!("{raw} is not a folder"));
                return;
            }
        };
        let editing = base.is_some();
        let id = owner.id.clone();
        // READ BEFORE THE CLOSURE, which borrows `self` mutably.
        let zone = self.viewer_utc_offset_secs();
        let mut gone = false;
        let written = self.write_schedules(|schedules| {
            match schedules.entries.iter_mut().find(|e| e.id == id) {
                // FIELD BY FIELD, against what the form was opened with. Assigning all three
                // would put a stale value back over another dashboard's change to a field this
                // human never touched.
                Some(e) => {
                    let mut touched = false;
                    if base.as_ref().is_none_or(|b| b.folder != folder) {
                        e.folder = folder;
                        touched = true;
                    }
                    // A PLAIN TEXT COMPARISON, because the form holds the rule in the entry's own
                    // zone rather than the viewer's. An untouched rule is therefore byte-identical
                    // and keeps both of its fields; the zone-space dance this used to need went
                    // away with the clock-face conversion.
                    if base.as_ref().map(|b| b.cron.as_str()) != Some(cron.as_str()) {
                        e.cron.clone_from(&cron);
                        // A TYPED RULE MEANS THE ZONE IT WAS TYPED IN, so changing it also records
                        // whose clock it is now on.
                        e.tz_offset_secs = Some(zone);
                        touched = true;
                    }
                    if base.as_ref().is_none_or(|b| b.task != task) {
                        e.task = task;
                        touched = true;
                    }
                    if base.as_ref().is_none_or(|b| b.agent != agent) {
                        e.agent = agent;
                        touched = true;
                    }
                    if base.as_ref().is_none_or(|b| b.model != model) {
                        e.model.clone_from(&model);
                        touched = true;
                    }
                    // A SAVE THAT CHANGED NO FIELD WRITES NOTHING, so re-saving an untouched form
                    // cannot rewrite the file in this build's shape behind an older one.
                    touched
                }
                None if !editing => {
                    schedules.entries.push(ScheduleEntry {
                        id: id.clone(),
                        folder,
                        cron: cron.clone(),
                        // THE ZONE THE PERSON TYPED IN, which is this dashboard's, not the destination
                        // machine's. A time typed here means a time here; the far machine fires it at
                        // that instant and the tab renders it back.
                        // → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
                        tz_offset_secs: Some(zone),
                        task,
                        agent,
                        model,
                        enabled: true,
                    });
                    true
                }
                None => {
                    gone = true;
                    false
                }
            }
        });
        if !written {
            return;
        }
        self.schedule.form = None;
        if gone {
            self.status = "could not save: that task was deleted".into();
            return;
        }
        self.schedule.selected = Some(owner);
        self.status = format!("scheduled {cron}");
    }

    /// Which machine a NEW task is for, and the file it will be written in. `None` refuses, with
    /// the form left open and the status saying why.
    fn create_destination(&mut self, created: &str) -> Option<Owner> {
        let Some(label) = self.schedule.form.as_ref()?.form.host.clone() else {
            return Some(Owner {
                ssh: None,
                registry: self.registry_path.display().to_string(),
                id: created.to_string(),
            });
        };
        // ONE LABEL, ONE MACHINE, OR NOTHING IS SENT — the rule every delegated verb keeps, told
        // apart in the status because the two need different fixes from the human.
        let Some(host) = self.remote.host_by_label(&label).cloned() else {
            self.status = match self.remote.hosts_labelled(&label) {
                0 => format!("could not save: {label} is no longer configured"),
                n => format!(
                    "could not save: {n} hosts are labelled {label:?} — give each a distinct \
                     label in pmtui.json"
                ),
            };
            return None;
        };
        // THE REGISTRY IS THE ONE THAT HOST NAMED. A host with no task yet still names it, which
        // is what makes an empty host offerable as a destination.
        let Some((registry, _)) = self.schedule.far(&host.ssh).listed else {
            self.status = format!("could not save: {label} has not answered yet — try again");
            return None;
        };
        Some(Owner {
            ssh: Some(host.ssh.clone()),
            registry,
            id: created.to_string(),
        })
    }

    /// Hand the open form to the machine that owns it. The form stays open on any refusal, as a
    /// local one does, so a far path is one edit from fixed.
    ///
    /// The fields arrive as one [`FarSave`] rather than six arguments.
    fn submit_far_schedule(
        &mut self,
        owner: Owner,
        base: Option<ScheduleEntry>,
        save: FarSave<'_>,
    ) {
        let FarSave {
            folder,
            cron,
            task,
            op_id,
            agent,
            model,
        } = save;
        // THE ZONE THE PERSON TYPED IN TRAVELS WITH THE RULE. Without it the far host stamps its
        // own, which is the whole bug: a rule typed here for a UTC box would mean 09:00 there.
        // → `docs/decisions.md`, "a scheduled time names the zone it is a time in".
        let zone = self.viewer_utc_offset_secs().to_string();
        let applied = match &base {
            // A CREATE CARRIES ITS OPERATION ID, so a retry after a lost reply finds its own first
            // attempt instead of minting a second task.
            None => {
                let mut verb: Vec<&str> = vec![
                    "--create",
                    "--folder",
                    folder,
                    "--cron",
                    cron,
                    "--tz-offset",
                    &zone,
                    "--task",
                    task,
                    "--op-id",
                    op_id,
                ];
                // NAMED ONLY WHEN THE FORM NAMES ONE, because an OLDER host refuses an unknown
                // flag outright: a create that always sent `--agent` would stop working against
                // every host that predates the field, for a row nobody set.
                if let Some(agent) = agent {
                    verb.extend_from_slice(&["--agent", agent.label()]);
                }
                if let Some(model) = model {
                    verb.extend_from_slice(&["--model", model]);
                }
                self.dispatch_schedule(&owner, &verb, Some(owner.clone()))
            }
            Some(base) => {
                // ONLY THE FIELDS THIS HUMAN TOUCHED, against what the form was opened with, and
                // `--expect` so the far host refuses the write if the entry moved under it.
                let mut verb: Vec<&str> = vec!["--edit", &owner.id];
                if base.folder.to_string_lossy() != folder {
                    verb.extend_from_slice(&["--folder", folder]);
                }
                // COMPARED AS TEXT, because the form holds the rule in the entry's own zone. The
                // far host is sent `--cron` with the zone it was typed in, exactly as a create is.
                if base.cron != cron {
                    verb.extend_from_slice(&["--cron", cron, "--tz-offset", &zone]);
                }
                if base.task != task {
                    verb.extend_from_slice(&["--task", task]);
                }
                // A FAR EDIT CANNOT CLEAR EITHER ONE. `--edit` applies a flag it was given and
                // changes nothing for one it was not, so the absent value IS "leave it alone" and
                // there is no spelling left for "go back to the default". Refused here rather than
                // sent, because sending nothing would report a save that did not happen.
                if (base.agent.is_some() && agent.is_none())
                    || (base.model.is_some() && model.is_none())
                {
                    self.status = "could not save: a task on another machine cannot go back to \
                                   the default agent or model — remove it and make it again"
                        .into();
                    return;
                }
                if base.agent != agent
                    && let Some(agent) = agent
                {
                    verb.extend_from_slice(&["--agent", agent.label()]);
                }
                if base.model.as_deref() != model
                    && let Some(model) = model
                {
                    verb.extend_from_slice(&["--model", model]);
                }
                if verb.len() == 2 {
                    self.schedule.form = None;
                    self.status = "nothing changed".into();
                    return;
                }
                let json = serde_json::to_string(base).expect("a ScheduleEntry always serialises");
                verb.extend_from_slice(&["--expect", &json]);
                self.dispatch_schedule(&owner, &verb, Some(owner.clone()))
            }
        };
        // THE FORM STAYS OPEN until its own answer arrives, holding the text the human typed. A
        // dispatch that was refused leaves `sent` alone, so the next Enter can try again.
        if let Some(tag) = applied
            && let Some(form) = self.schedule.form.as_mut()
        {
            form.sent = Some(tag);
            form.sent_text = Some(form.typed());
        }
    }

    pub(crate) fn begin_schedule_delete(&mut self) {
        self.schedule.confirm = self.schedule_selection().map(|row| (row.owner, row.entry));
    }

    pub(crate) fn confirm_schedule_delete(&mut self) {
        let Some((owner, expect)) = self.schedule.confirm.take() else {
            return;
        };
        // The neighbour the cursor lands on, chosen before the row leaves.
        let rows = self.schedule_rows();
        let next = rows
            .iter()
            .position(|row| row.owner == owner)
            .and_then(|at| {
                rows.get(at + 1)
                    .or_else(|| rows.get(at.checked_sub(1)?))
                    .map(|row| row.owner.clone())
            });
        let applied = if owner.ssh.is_some() {
            // WHAT THE PERSON SAW, as `--expect`: the far host compares it field by field under
            // its own lease, so deleting a task somebody else has changed is refused rather than
            // done.
            let json = serde_json::to_string(&expect).expect("a ScheduleEntry always serialises");
            // THE CURSOR MOVES WHEN THE ANSWER DOES, not now: the row is still listed until the far
            // host says it is gone, so moving off it here would leave the selection on a neighbour
            // while the row a human deleted is still drawn.
            self.dispatch_schedule(
                &owner,
                &["--delete", &owner.id, "--expect", &json],
                next.clone(),
            );
            // NOT `true`: the row is still listed until the far host says it is gone, so the cursor
            // moves in the drain rather than here.
            false
        } else {
            // A DELETE THAT FINDS NOTHING WRITES NOTHING, so a double `y` cannot rewrite the file.
            let written = self.write_schedules(|s| {
                let before = s.entries.len();
                s.entries.retain(|e| e.id != owner.id);
                s.entries.len() != before
            });
            if written {
                self.status = "scheduled task deleted".into();
            }
            written
        };
        if applied {
            self.schedule.selected = next;
        }
    }

    pub(crate) fn cancel_schedule_delete(&mut self) {
        self.schedule.confirm = None;
        self.status = "removal cancelled".into();
    }

    /// `Space` sends an ABSOLUTE enable or disable, never a toggle: a toggle is not safe to retry,
    /// and the state it writes is the one the person was looking at.
    pub(crate) fn toggle_schedule(&mut self) {
        let Some(row) = self.schedule_selection() else {
            return;
        };
        let on = !row.entry.enabled;
        if row.owner.ssh.is_some() {
            let verb = if on { "--enable" } else { "--disable" };
            self.dispatch_schedule(&row.owner, &[verb, &row.owner.id], None);
            return;
        }
        let id = row.owner.id.clone();
        if self.write_schedules(|s| {
            // ALREADY IN THAT STATE WRITES NOTHING: `Space` is absolute, and re-asserting a value
            // the file already holds must not rewrite it in this build's shape.
            match s.entries.iter_mut().find(|e| e.id == id) {
                Some(e) if e.enabled != on => {
                    e.enabled = on;
                    true
                }
                _ => false,
            }
        }) {
            self.status = format!("scheduled task {}", if on { "on" } else { "off" });
        }
    }
}
