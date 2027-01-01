//! Real-tmux acceptance for THE SERVER A SCHEDULED JOB RUNS ON.
//!
//! The defect these prove gone, measured on a second machine at `d96af24`: a finished scheduled
//! job's row NEVER LEFT when nothing else shared the agent tmux server. A spawned child has its
//! PARENT'S terminal on that server, so the server outlives the child and still answers "that
//! session is not here" — which is the only verdict cleanup may act on. A scheduled task has no
//! parent, so its pane was the only thing there, the server exited with it, nothing answered, and
//! the row, its log and its checkout were kept for ever. One unremovable row per day.
//!
//! The fix does not weaken that guard: it gives the jobs a tmux server pmtui OWNS
//! ([`scheduler::job_socket`]) and keeps it answering with `exit-empty off`. Real tmux is the only
//! witness for both halves — that an empty live server still names itself and still reports the
//! session absent, and that a server nothing can reach reports NOTHING, however clean the exit.
//! → `docs/decisions.md`, "a proven process exit does NOT authorise cleanup, and the done signal is
//! not evidence".
//!
//! `pmtui broker` is the whole product path under test: the real headless broker claims the real
//! request, launches it through the real `spawn_step`, and harvests it. Only the engine is a stub.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use agent_manager::registry::{LaunchKind, Registry};
use agent_manager::scheduler::{self, ScheduleEntry, Schedules};
use agent_manager::spawn::{self, ReceiptState, SpawnArgs, SpawnRequest};
use agent_manager::state::ProjectPaths;

use crate::probe::{TmuxSocket, kill_server_and_socket, tmux_available, wait_until};

const ENTRY: &str = "entry-1";
const REQUEST: &str = "7c2f1d04-9a6b-4e35-8d71-2b0f5a6c3e18";
/// What the stub prints and the receipt then carries, so a `done` here is this job's own word.
const SUMMARY: &str = "the scheduled stub swept the logs";

/// A scheduled fleet on its own registry: one authorised folder (a repository, so the job gets a
/// worktree to keep or prune), one published request, and a `claude` stub on `PATH`.
struct Fleet {
    _dir: tempfile::TempDir,
    registry: PathBuf,
    folder: PathBuf,
    /// The agent server `pmtui broker` is told about — deliberately NOT where a scheduled job goes.
    agent: TmuxSocket,
    /// `scheduler::job_socket(&registry)`, kept here because the teardown must reach it.
    jobs: String,
    path: String,
    broker: Option<std::process::Child>,
    /// Touched by the test to let a waiting stub finish.
    release: PathBuf,
}

impl Drop for Fleet {
    fn drop(&mut self) {
        if let Some(mut broker) = self.broker.take() {
            let _ = broker.kill();
            let _ = broker.wait();
        }
        // THE JOB SERVER OUTLIVES ITS LAST JOB BY DESIGN, so nothing self-exits here: this teardown
        // is the only thing that ends it. The relocated copy a negative control leaves behind is
        // addressed by PATH, which `-L` cannot name.
        kill_server_and_socket(&self.jobs);
        let moved = self.moved_socket();
        let _ = Command::new("tmux")
            .args(["-S", &moved.to_string_lossy(), "kill-server"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        // `kill-server` leaves the socket FILE behind, so runs do not accumulate one each.
        let _ = std::fs::remove_file(&moved);
    }
}

impl Fleet {
    /// `claude` prints one `result` event and exits 0; `waits` first blocks on [`Fleet::release`],
    /// which is how a test observes a job while its pane is still live.
    fn new(waits: bool) -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let base = std::fs::canonicalize(dir.path()).expect("canonical tempdir");
        let registry = base.join("registry.json");
        Registry::default().save(&registry).expect("empty registry");

        let folder = base.join("work");
        std::fs::create_dir_all(&folder).expect("folder");
        init_repo(&folder);

        // THE HUMAN'S FILE IS WHAT AUTHORISES THE FOLDER. A request cannot authorise its own: the
        // job runs as the same user and can write the request directory.
        agent_manager::state::write_json_atomic(
            &scheduler::schedules_path(&registry),
            &Schedules {
                entries: vec![ScheduleEntry {
                    tz_offset_secs: None,
                    id: ENTRY.into(),
                    folder: folder.clone(),
                    cron: "0 9 * * *".into(),
                    task: "sweep the logs".into(),
                    agent: None,
                    model: None,
                    enabled: true,
                }],
                ..Default::default()
            },
        )
        .expect("schedules");

        let release = base.join("release");
        let bin = base.join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        let wait = if waits {
            format!("while [ ! -f {} ]; do sleep 0.1; done\n", release.display())
        } else {
            String::new()
        };
        let stub = format!(
            "#!/bin/sh\n{wait}printf '%s\\n' \
             '{{\"type\":\"result\",\"subtype\":\"success\",\"result\":\"prose\",\
             \"structured_output\":{{\"outcome\":\"done\",\"summary\":\"{SUMMARY}\"}}}}'\n"
        );
        let claude = bin.join("claude");
        std::fs::write(&claude, stub).expect("stub");
        crate::test_support::make_executable(&claude);

        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        Self {
            jobs: scheduler::job_socket(&registry),
            agent: TmuxSocket::new("pm-sched-agent"),
            _dir: dir,
            registry,
            folder,
            path,
            broker: None,
            release,
        }
    }

    /// Publish what pmd's sweep publishes: a job request in the scheduler's own request root,
    /// naming the schedule ENTRY rather than any session.
    fn publish(&self) {
        let request = SpawnRequest {
            schema_version: spawn::SCHEMA_VERSION,
            request_id: REQUEST.into(),
            parent_session: ENTRY.into(),
            created_at: 1_000,
            args: SpawnArgs {
                message: "sweep the logs".into(),
                dir: Some(self.folder.clone()),
                kind: LaunchKind::Job,
                ..SpawnArgs::default()
            },
        };
        assert_eq!(
            spawn::publish_request(&self.requests(), &request).expect("publish"),
            spawn::Publish::Published
        );
    }

    fn requests(&self) -> PathBuf {
        spawn::requests_dir(&scheduler::request_root(&self.registry))
    }

    fn start_broker(&mut self) {
        let child = Command::new(env!("CARGO_BIN_EXE_pmtui"))
            .args(["broker", "--registry"])
            .arg(&self.registry)
            .args(["--socket", self.agent.name()])
            // THE PANE'S PATH IS THE CREATING CLIENT'S PATH, measured on a real server, so the stub
            // has to be on the broker's own `PATH` rather than set inside tmux.
            .env("PATH", &self.path)
            // A PANE'S PATH IS ITS SHELL'S: zsh rewrites it from `~/.zshenv`, which would put a
            // REAL engine in front of this fixture's stub and make the assertion a live
            // model's verdict. → `docs/decisions.md`, "a pane's PATH is its shell's, not the
            // server's".
            .env("SHELL", "/bin/sh")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("pmtui broker");
        self.broker = Some(child);
    }

    fn rows(&self) -> Vec<agent_manager::registry::ProjectEntry> {
        Registry::load(&self.registry)
            .map(|reg| reg.projects)
            .unwrap_or_default()
    }

    /// Whether the one row exists AND its launch has chosen a server, which is the moment
    /// `launch_child` commits the endpoint — before that the row is only a `pending` reservation.
    fn launched(&self) -> bool {
        self.rows().len() == 1
            && self.rows()[0]
                .launch
                .as_ref()
                .is_some_and(|launch| launch.socket.is_some())
    }

    /// Launched, readiness FINISHED, and the answer persisted — the state after which the harvest
    /// re-derives the destination from the row and the files alone.
    ///
    /// Waiting for the checkout is not enough and is the reason the first attempt at the test below
    /// measured the wrong thing: before readiness finishes, `SpawnJob.dir` is still live and
    /// `record_outcome` rewrites the receipt at that pathname.
    fn readiness_finished(&self) -> bool {
        let ready_row = self
            .rows()
            .first()
            .and_then(|row| row.launch.clone())
            .is_some_and(|l| {
                matches!(
                    l.outcome,
                    Some(agent_manager::registry::SpawnOutcome::Ready)
                )
            });
        ready_row
            && self
                .receipt()
                .is_some_and(|r| r.state == ReceiptState::Ready)
    }

    /// Launched AND its checkout recorded.
    ///
    /// `launched` is satisfied by the socket alone, which the staging pass writes BEFORE the
    /// branch. A test that waits on `launched` and then reads the branch is racing one registry
    /// write against the next: measured in CI, which answered
    /// `state: Attempted, socket: Some(…), branch: None` with an empty job log — so nothing had
    /// gone wrong, the row was simply read one write too early.
    fn has_checkout(&self) -> bool {
        self.rows().len() == 1
            && self.rows()[0]
                .launch
                .as_ref()
                .is_some_and(|launch| launch.branch.is_some())
    }

    /// The one scheduled row, once the broker has staged it.
    fn row(&self) -> agent_manager::registry::ProjectEntry {
        let mut rows = self.rows();
        assert_eq!(rows.len(), 1, "one scheduled row: {rows:?}");
        rows.remove(0)
    }

    fn receipt(&self) -> Option<spawn::SpawnReceipt> {
        spawn::read_receipt(&self.requests(), REQUEST)
            .ok()
            .flatten()
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.registry.parent().unwrap().join("pmtui.log"))
            .unwrap_or_default()
    }

    /// Where tmux put the job server's socket, which a negative control moves aside.
    fn moved_socket(&self) -> PathBuf {
        socket_dir().join(format!("{}.moved", self.jobs))
    }
}

fn socket_dir() -> PathBuf {
    let uid =
        String::from_utf8_lossy(&Command::new("id").arg("-u").output().expect("id -u").stdout)
            .trim()
            .to_string();
    PathBuf::from(std::env::var("TMUX_TMPDIR").unwrap_or_else(|_| "/tmp".into()))
        .join(format!("tmux-{uid}"))
}

fn init_repo(root: &Path) {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .unwrap_or_else(|error| panic!("git {args:?}: {error}"));
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "--quiet", "-b", "main"]);
    git(&["config", "user.email", "pm@example.invalid"]);
    git(&["config", "user.name", "pm tests"]);
    git(&["config", "commit.gpgsign", "false"]);
    std::fs::write(root.join("README.md"), "start\n").expect("write");
    git(&["add", "-A"]);
    git(&["commit", "--quiet", "-m", "start"]);
}

/// `tmux -L <socket> <args…>`, as stdout plus whether it exited 0.
fn tmux(socket: &str, args: &[&str]) -> (bool, String) {
    let out = Command::new("tmux")
        .args(["-L", socket])
        .args(args)
        .output()
        .expect("run tmux");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

/// THE MEASURED BUG, AND ITS FIX: a scheduled job with NOTHING else on its tmux server finishes and
/// its row leaves.
///
/// Measured with the fix reverted to `endpoint = self.socket.clone()`: the last wait below times
/// out, and the log reads exactly what the original report quoted — "reported completion, and no
/// tmux server has confirmed its terminal is gone … so its row and working copy are kept".
#[test]
#[ignore]
fn a_lone_scheduled_job_retires_its_row_once_its_own_server_says_it_is_gone() {
    if !tmux_available() {
        eprintln!("skipping scheduler-server test: tmux not available");
        return;
    }
    // THE STUB WAITS, so the alone case can be OBSERVED rather than inferred: released at once it
    // finishes in milliseconds and the listing below races its exit.
    let mut fleet = Fleet::new(true);
    fleet.publish();
    fleet.start_broker();

    assert!(
        wait_until(Duration::from_secs(60), || fleet.launched()),
        "the broker never launched the request; log: {}",
        fleet.log()
    );
    let row = fleet.row();
    assert_eq!(
        row.launch.as_ref().and_then(|l| l.socket.clone()),
        Some(fleet.jobs.clone()),
        "the row records the server pmtui owns for jobs, not the agent server"
    );
    assert_eq!(row.spawned_by, None, "a scheduled task has no parent");

    // THE ALONE CASE, ASSERTED RATHER THAN ASSUMED: this job's pane is the only thing on its server,
    // and nothing exists at all on the agent server the broker was told about.
    let session = agent_manager::tmux::session_name(&row.id, &row.root);
    assert!(
        wait_until(Duration::from_secs(60), || tmux(
            &fleet.jobs,
            &["has-session", "-t", &format!("={session}")]
        )
        .0),
        "the job's pane never came up"
    );
    let (ok, sessions) = tmux(&fleet.jobs, &["list-sessions", "-F", "#{session_name}"]);
    assert!(ok, "the job server answers");
    assert_eq!(
        sessions.lines().collect::<Vec<_>>(),
        [session.as_str()],
        "nothing else shares it"
    );
    assert!(
        !tmux(fleet.agent.name(), &["list-sessions"]).0,
        "and the agent server holds nothing — it is not even up"
    );

    std::fs::write(&fleet.release, "go").expect("release the stub");

    assert!(
        wait_until(Duration::from_secs(60), || fleet.rows().is_empty()),
        "the finished row never left; log: {}",
        fleet.log()
    );
    // READ ONCE ON PURPOSE, and safe where the summary read below the other test was not:
    // `finish_job_row` writes the answer BEFORE `resume_retirement` removes the row
    // (`app/spawn_harvest.rs`), so an empty row list already implies the receipt is on disk.
    let receipt = fleet.receipt().expect("the durable answer");
    assert_eq!(receipt.state, ReceiptState::Done, "{receipt:?}");
    assert!(
        receipt
            .result
            .is_some_and(|found| found.summary.contains(SUMMARY)),
        "the job's own word, not an inference"
    );

    // AND THE WITNESS IS WHY: the server is still up with no sessions on it, which is what answers
    // `observe_server` with its identity and `present: false`.
    let (ok, left) = tmux(&fleet.jobs, &["list-sessions", "-F", "#{session_name}"]);
    assert!(ok, "the empty server still answers");
    assert!(left.trim().is_empty(), "with nothing on it: {left}");
    assert_eq!(
        tmux(&fleet.jobs, &["show-options", "-s", "exit-empty"])
            .1
            .trim(),
        "exit-empty off",
        "which is the option that kept it"
    );
}

/// THE NEGATIVE CONTROL, which must NOT prune.
///
/// A genuine foreground exit 0, a clean checkout, `remain-on-exit`, a client STILL ATTACHED, and the
/// original socket moved aside and silent — the exact coexistence already measured, and the reason
/// the done signal is not evidence. Nothing answers at the address the row names, so the row, its
/// log and its checkout are all kept and the client is left alone.
#[test]
#[ignore]
fn a_finished_job_whose_server_cannot_be_reached_keeps_its_row_log_and_checkout() {
    if !tmux_available() {
        eprintln!("skipping scheduler-server negative control: tmux not available");
        return;
    }
    let keeper = TmuxSocket::new("pm-sched-keeper");
    let mut fleet = Fleet::new(true);
    fleet.publish();
    fleet.start_broker();

    // WAITS FOR THE CHECKOUT, not for the socket. The branch is a LATER registry write than the
    // socket, so waiting on `launched` and reading `branch` raced them — which CI lost twice on
    // `main` while the devbox passed 82 of 82. The panic below still prints the row and the job
    // log, because `prepare_worktree` records its reason for falling back to the project directory
    // and the first version of this assertion threw that away.
    assert!(
        wait_until(Duration::from_secs(60), || fleet.has_checkout()),
        "the broker never recorded a checkout for the request; rows {:?}; log: {}",
        fleet.rows(),
        fleet.log()
    );
    let row = fleet.row();
    let session = agent_manager::tmux::session_name(&row.id, &row.root);
    let paths = ProjectPaths::for_session(&row.root, &row.id);
    let worktree = row
        .launch
        .as_ref()
        .and_then(|l| l.branch.clone())
        .unwrap_or_else(|| {
            panic!(
                "a job in a repository gets its own checkout; row {:?}; log: {}",
                row.launch,
                fleet.log()
            )
        });
    let checkout = paths.state_dir().join("worktree");
    assert!(
        wait_until(Duration::from_secs(60), || tmux(
            &fleet.jobs,
            &["has-session", "-t", &format!("={session}")]
        )
        .0),
        "the job's pane never came up"
    );

    // THE PANE SURVIVES ITS COMMAND, so the client has something to stay attached to after a genuine
    // exit 0 — which is what `remain-on-exit` leaves behind in the measured case.
    assert!(
        tmux(
            &fleet.jobs,
            &[
                "set-option",
                "-w",
                "-t",
                &format!("={session}:"),
                "remain-on-exit",
                "on"
            ]
        )
        .0,
        "remain-on-exit is a window option"
    );
    // A SECOND CLIENT, from a pane on another server. Sent as a keystroke because `tmux attach` as a
    // detached session's own command returns at once without connecting (measured on 3.6a).
    assert!(
        tmux(
            keeper.name(),
            &[
                "new-session",
                "-d",
                "-x",
                "80",
                "-y",
                "24",
                "-s",
                "watch",
                "sh"
            ]
        )
        .0
    );
    let attach = format!("env -u TMUX tmux -L {} attach -t ={session}", fleet.jobs);
    tmux(
        keeper.name(),
        &["send-keys", "-t", "=watch:", "-l", &attach],
    );
    tmux(keeper.name(), &["send-keys", "-t", "=watch:", "Enter"]);
    assert!(
        wait_until(Duration::from_secs(20), || !tmux(
            &fleet.jobs,
            &["list-clients", "-F", "C:#{client_pid}"]
        )
        .1
        .trim()
        .is_empty()),
        "a human never got attached, so this would prove nothing"
    );

    // THE SOCKET PATH IS AN ADDRESS: move it, and the server behind it is unreachable by name while
    // still holding the pane and its viewer.
    let live = socket_dir().join(&fleet.jobs);
    std::fs::rename(&live, fleet.moved_socket()).expect("move the socket aside");

    std::fs::write(&fleet.release, "go").expect("release the stub");
    assert!(
        wait_until(Duration::from_secs(60), || std::fs::read_to_string(
            paths.job_done_signal()
        )
        .is_ok_and(|code| code.trim() == "0")),
        "the job never recorded its genuine exit 0"
    );

    // Several refresh intervals past the exit, which is what the original measurement polled for.
    std::thread::sleep(Duration::from_secs(5));

    assert_eq!(fleet.rows().len(), 1, "the row is KEPT: {}", fleet.log());
    assert!(paths.job_log().exists(), "and its log");
    assert!(checkout.exists(), "and its checkout ({worktree})");
    // The KEEP above is a non-event and a sleep is the only shape for it. This line is a positive
    // read, so it waits: nothing orders the log write against the sleep.
    assert!(
        wait_until(Duration::from_secs(30), || fleet
            .log()
            .contains("row and working copy are kept")),
        "and it says why: {}",
        fleet.log()
    );
    let moved = fleet.moved_socket();
    let clients = Command::new("tmux")
        .args(["-S", &moved.to_string_lossy(), "list-clients"])
        .args(["-F", "C:#{client_pid}"])
        .output()
        .expect("the relocated server still answers");
    assert!(
        String::from_utf8_lossy(&clients.stdout).contains("C:"),
        "and the client was never disturbed"
    );
}

/// Make the fleet's one entry DUE right now, so a real pmd sweep fires it.
///
/// The rule names the minute a minute ago in LOCAL time, which is inside the grace at every hour of
/// the day — a hard-coded `09:00` would pass only between 09:00 and 10:00. A single minute rather
/// than a daily time, so the midpoint rule cannot shorten the window under it.
fn make_due(registry: &Path, folder: &Path) {
    use agent_manager::clock::Clock as _;
    let now = agent_manager::clock::SystemClock.now();
    let offset = agent_manager::clock::local_utc_offset_secs();
    let sod = (now + offset).rem_euclid(86_400);
    let at_sod = u32::try_from((sod - 60).rem_euclid(86_400)).expect("seconds of day");
    agent_manager::state::write_json_atomic(
        &scheduler::schedules_path(registry),
        &Schedules {
            entries: vec![ScheduleEntry {
                tz_offset_secs: None,
                id: ENTRY.into(),
                folder: folder.to_path_buf(),
                cron: agent_manager::scheduler::daily_at(at_sod),
                task: "sweep the logs".into(),
                agent: None,
                model: None,
                enabled: true,
            }],
            ..Default::default()
        },
    )
    .expect("schedules");
}

/// THE WHOLE POINT OF THE FEATURE, end to end with no dashboard anywhere: a real `pmd` sweep finds
/// a due task, publishes it, and STARTS A REAL `pmtui broker --drain`, which claims the request,
/// runs the job and then exits on its own.
///
/// Nothing here is faked but the engine. The unit tests on both sides assert the launcher's argv
/// and the drain's stopping rule separately; only this one proves pmd and the broker it starts
/// agree — `pmtui_bin_for_current_process` resolving pmd's sibling included, which no unit test
/// can exercise because it reads the running executable's own path.
/// → `docs/decisions.md`, "a headless broker drains, and absence has to be proven".
#[test]
#[ignore]
fn a_due_task_runs_with_no_dashboard_because_pmd_starts_a_draining_broker() {
    if !tmux_available() {
        eprintln!("skipping drain test: tmux not available");
        return;
    }
    let fleet = Fleet::new(false);
    make_due(&fleet.registry, &fleet.folder);

    // `--once` fires the schedule and reconciles in the same pass, then returns. The drain it
    // starts is detached, so it OUTLIVES this call — which is the behaviour being tested.
    let out = Command::new(env!("CARGO_BIN_EXE_pmd"))
        .arg("--registry")
        .arg(&fleet.registry)
        .args(["--socket", fleet.agent.name(), "--once"])
        .env("PATH", &fleet.path)
        // See the note on the other `SHELL` here: without it a real engine answers.
        .env("SHELL", "/bin/sh")
        .env("ECC_GATEGUARD", "off")
        .output()
        .expect("run pmd --once");
    assert!(
        out.status.success(),
        "pmd --once failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // READ BY WHATEVER ID PMD CHOSE. The request id is derived from (entry, local day), so the
    // fixture's own constant names nothing here — looking it up found no receipt while the job had
    // in fact run, which is how this assertion first lied about a working feature.
    let answered = || {
        spawn::list_requests(&fleet.requests())
            .into_iter()
            .filter_map(|listed| match listed {
                spawn::Listed::Request(id) => spawn::read_receipt(&fleet.requests(), &id).ok()?,
                spawn::Listed::Skipped { .. } => None,
            })
            .find(|receipt| receipt.state.is_job_terminal())
    };
    assert!(
        wait_until(Duration::from_secs(90), || answered().is_some()),
        "no drain ever finished the task; pmd said {:?}; log: {}",
        String::from_utf8_lossy(&out.stderr),
        fleet.log()
    );
    let receipt = answered().expect("a terminal receipt");
    assert_eq!(receipt.state, ReceiptState::Done, "{receipt:?}");
    // WAITED FOR, not read once. The receipt goes terminal when the child's work ended; the
    // harvest writes what it achieved AFTERWARDS. Reading the log the moment the receipt turned
    // raced those two writes, and CI lost that race — the same mistake, in this same file, that
    // `has_checkout` was added to fix one pull request earlier.
    assert!(
        wait_until(Duration::from_secs(60), || fleet.log().contains(SUMMARY)),
        "the job's own word is what was recorded; log: {}",
        fleet.log()
    );

    // AND THE DRAIN LET GO. A broker that kept the lease would be the thing draining exists to
    // avoid, so this is asserted rather than assumed: the lock is free to take again.
    assert!(
        wait_until(Duration::from_secs(60), || {
            agent_manager::lease::try_acquire(&agent_manager::lease::spawn_broker_lock_path(
                &fleet.registry,
            ))
            .is_ok_and(|held| held.is_some())
        }),
        "the drain never released the broker lease"
    );
}

/// Move the receipt store aside and leave an empty READABLE directory at the same path.
/// Answers the pair `(moved-aside, replacement)`.
fn replace_the_store(fleet: &Fleet) -> (PathBuf, PathBuf) {
    let requests = fleet.requests();
    let aside = requests.with_file_name("requests.aside");
    std::fs::rename(&requests, &aside).expect("move the receipt store aside");
    std::fs::create_dir_all(&requests).expect("an empty readable replacement");
    (aside, requests)
}

/// Every name in `dir`, read RAW. `spawn::list_requests` lists only `*.request.json`, so it answers
/// `[]` for a directory holding a receipt — which is how the first reading of this defect went
/// wrong in both directions.
fn raw_names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// AFTER READINESS, A REPLACED STORE LOSES THE ROW, ITS LOG AND ITS CHECKOUT — or did.
///
/// Once the Done phase leaves `spawn.jobs`, the harvest re-derives the destination from the row and
/// the files alone, and `find_requests_dir` names the scheduler's directory only on positive
/// evidence. Neither file present used to read as "nobody is waiting", which retires an attested
/// clean row. `pmtui-codex` measured the loss twice: the replacement held nothing, the moved-aside
/// receipt still said `ready`, and the state directory and checkout were both gone.
/// → `docs/decisions.md`, "a parentless job with no destination is kept, not retired".
#[test]
#[ignore]
fn a_store_replaced_after_readiness_keeps_the_row_until_it_is_restored() {
    if !tmux_available() {
        eprintln!("skipping destination test: tmux not available");
        return;
    }
    let mut fleet = Fleet::new(true);
    fleet.publish();
    fleet.start_broker();

    // THE PRECONDITION IS READINESS, not the checkout: before it finishes the broker still holds
    // the destination in memory and a replaced store simply RECEIVES the answer.
    assert!(
        wait_until(Duration::from_secs(90), || fleet.readiness_finished()),
        "readiness never finished; log: {}",
        fleet.log()
    );
    let row = fleet.row();
    let paths = ProjectPaths::for_session(&row.root, &row.id);
    let checkout = paths.state_dir().join("worktree");
    let (aside, replacement) = replace_the_store(&fleet);
    std::fs::write(&fleet.release, "go").expect("release the stub");

    // Several refresh intervals past the exit, which is what the original loss needed to show.
    std::thread::sleep(Duration::from_secs(5));

    assert_eq!(
        fleet.rows().len(),
        1,
        "the row is KEPT when its destination cannot be found: {}",
        fleet.log()
    );
    assert!(paths.job_log().exists(), "and its log");
    assert!(checkout.exists(), "and its checkout");
    assert!(
        raw_names(&replacement).is_empty(),
        "and nothing was written into the replacement: {:?}",
        raw_names(&replacement)
    );
    assert!(
        wait_until(Duration::from_secs(30), || fleet
            .log()
            .contains("cannot find where its result goes")),
        "and it says why: {}",
        fleet.log()
    );

    // RESTORING THE STORE SUPPLIES THE EVIDENCE AGAIN, and the job is answered and then retired.
    std::fs::remove_dir_all(&replacement).expect("drop the replacement");
    std::fs::rename(&aside, &replacement).expect("restore the original store");

    assert!(
        wait_until(Duration::from_secs(60), || fleet.rows().is_empty()),
        "the restored store never let the row retire; log: {}",
        fleet.log()
    );
    let receipt = fleet.receipt().expect("the durable answer");
    assert_eq!(receipt.state, ReceiptState::Done, "{receipt:?}");
    assert!(
        receipt
            .result
            .is_some_and(|found| found.summary.contains(SUMMARY)),
        "with the job's own word, not an inference"
    );
}

/// AND BEFORE READINESS, A REPLACED STORE LOSES NOTHING. Pinned so the guard above is never
/// widened to cover a case that was already safe: `SpawnJob.dir` is live until the Done phase
/// leaves `spawn.jobs`, so `record_outcome` writes the answer at whatever now sits at that
/// pathname. Measured four times while the loss above would not reproduce — the discriminator is
/// `launch.outcome`, `None` here and `Ready` there.
#[test]
#[ignore]
fn a_store_replaced_before_readiness_receives_the_answer_anyway() {
    if !tmux_available() {
        eprintln!("skipping destination test: tmux not available");
        return;
    }
    let mut fleet = Fleet::new(true);
    fleet.publish();
    fleet.start_broker();

    assert!(
        wait_until(Duration::from_secs(60), || fleet.has_checkout()),
        "the broker never recorded a checkout; log: {}",
        fleet.log()
    );
    assert!(
        fleet.row().launch.is_some_and(|l| l.outcome.is_none()),
        "this test is only meaningful before readiness records an outcome"
    );
    let (_aside, replacement) = replace_the_store(&fleet);
    std::fs::write(&fleet.release, "go").expect("release the stub");

    assert!(
        wait_until(Duration::from_secs(90), || raw_names(&replacement)
            .iter()
            .any(|name| name.ends_with(".receipt.json"))),
        "the live destination took the answer: {:?}",
        raw_names(&replacement)
    );
    assert!(
        wait_until(Duration::from_secs(60), || fleet.rows().is_empty()),
        "and the row retired, because nothing was lost; log: {}",
        fleet.log()
    );
}
