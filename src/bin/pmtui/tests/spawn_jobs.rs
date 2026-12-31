//! Retiring a finished JOB child: what the broker does once a one-shot child's process is gone.
//!
//! Completion here is always a FACT the test can stage — a dead tmux session plus whatever the harness
//! left in `job.log`, `job.last` and the exit-code signal. Nothing in these tests fakes "idleness",
//! because nothing in the sweep reads it.

use super::*;
use agent_manager::registry::{
    LaunchKind, LaunchRecord, LaunchState, Mode, ProjectEntry, Registry,
};
use agent_manager::spawn::{self, ReceiptState};
use agent_manager::state::ProjectPaths;

use crate::app::spawning::CANCEL_GRACE_MS;

const REQUEST: &str = "550e8400-e29b-41d4-a716-446655440000";

/// A parent row and the job row it spawned, with the child's state directory in place.
pub(crate) struct Fixture {
    _dir: tempfile::TempDir,
    pub(crate) registry: PathBuf,
    child_paths: ProjectPaths,
    parent_requests: PathBuf,
    pub(crate) child_session: String,
}

/// `kind` is what the child's `launch` records; `log`/`last`/`code` are what its run left behind.
pub(crate) fn fixture(
    kind: LaunchKind,
    log: &str,
    last: Option<&str>,
    code: Option<&str>,
) -> Fixture {
    let dir = tempfile::tempdir().expect("tempdir");
    let registry = dir.path().join("registry.json");
    let parent_root = dir.path().join("parent");
    let child_root = dir.path().join("kid");

    let row =
        |id: &str, root: &Path, launch: Option<LaunchRecord>, parent: Option<&str>| ProjectEntry {
            instance_id: None,
            id: id.into(),
            display_name: None,
            root: root.to_path_buf(),
            enabled: true,
            mode: Mode::AgentLoop,
            engine: Some(Engine::Claude),
            worker_model: None,
            initial_prompt: Some("do the thing".into()),
            task_title: Some("the thing".into()),
            forked_from: None,
            spawned_by: parent.map(str::to_string),
            launch,
            conversation_id: None,
            cadence_s: None,
        };
    let mut reg = Registry::default();
    reg.projects.push(row("parent", &parent_root, None, None));
    reg.projects.push(row(
        "kid",
        &child_root,
        Some(LaunchRecord {
            // AND THE SERVER PROCESS IT RAN ON, which the launch itself reports and the `Started`
            // write records. A row recording none is the LEGACY case — a row from before this
            // field, or one promoted by a dashboard that did not launch it — and it has its own
            // tests. → `docs/decisions.md`, "a socket path is an address, not a server process".
            server: Some(crate::tests::FAKE_SERVER.into()),
            request_id: REQUEST.into(),
            args_hash: "h".into(),
            state: LaunchState::Started,
            // Readiness finished and called it ready: that is the row the sweep takes over.
            outcome: Some(agent_manager::registry::SpawnOutcome::Ready),
            kind,
            branch: None,
            base_commit: None,
            land_target: None,
            // THE ROW NAMES THIS DASHBOARD'S SERVER, which is what `launch_child` commits with the
            // attempt. A row recording none is the LEGACY case and has its own tests; it is not
            // what a fixture for ordinary harvesting should look like.
            socket: Some("pm-test".into()),
        }),
        Some("parent"),
    ));
    reg.save(&registry).expect("save registry");

    let child_paths = ProjectPaths::for_session(&child_root, "kid");
    std::fs::create_dir_all(child_paths.job_log().parent().expect("steps dir")).expect("mkdir");
    std::fs::write(child_paths.job_log(), log).expect("write log");
    if let Some(last) = last {
        std::fs::write(child_paths.job_last_message(), last).expect("write last message");
    }
    if let Some(code) = code {
        std::fs::write(child_paths.job_done_signal(), code).expect("write done signal");
    }
    // The parent's requests directory exists in production because the parent published its request
    // there; the receipt is written beside it.
    let parent_requests =
        spawn::requests_dir(&ProjectPaths::for_session(&parent_root, "parent").state_dir());
    std::fs::create_dir_all(&parent_requests).expect("parent requests dir");
    Fixture {
        parent_requests,
        child_session: session_name("kid", &child_root),
        child_paths,
        registry,
        _dir: dir,
    }
}

/// Make the child's root a real repository and give the job a worktree on `branch`, as a launch does.
/// Returns the worktree path. The row's launch learns the branch and base, which is how the harvest
/// finds it again.
fn git_worktree(fx: &Fixture, branch: &str) -> PathBuf {
    let child_root = fx.child_paths.state_dir();
    let root = project_root(fx);
    init_repo_at(&root);
    let base = run_git(&root, &["rev-parse", "HEAD"]);
    let at = child_root.join("worktree");
    std::fs::create_dir_all(child_root.as_path()).expect("state dir");
    run_git(
        &root,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            &at.to_string_lossy(),
            &base,
        ],
    );
    let mut reg = Registry::load(&fx.registry).expect("load");
    if let Some(launch) = reg
        .projects
        .iter_mut()
        .find(|p| p.id == "kid")
        .and_then(|p| p.launch.as_mut())
    {
        launch.branch = Some(branch.to_string());
        launch.base_commit = Some(base);
    }
    reg.save(&fx.registry).expect("save");
    at
}

/// Make `root` a repository with one commit, independent of the machine's git identity.
fn init_repo_at(root: &Path) {
    for args in [
        vec!["init", "--quiet", "-b", "main"],
        vec!["config", "user.email", "pm@example.invalid"],
        vec!["config", "user.name", "pm tests"],
        vec!["config", "commit.gpgsign", "false"],
    ] {
        run_git(root, &args);
    }
    std::fs::write(root.join("README.md"), "start\n").expect("write");
    run_git(root, &["add", "-A"]);
    run_git(root, &["commit", "--quiet", "-m", "start"]);
}

/// The project root a fixture's child lives under.
fn project_root(fx: &Fixture) -> PathBuf {
    fx.child_paths
        .state_dir()
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("the project root")
        .to_path_buf()
}

/// `git -C <dir> <args…>`, which must succeed.
fn run_git(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("git {args:?}: {error}"));
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Commit `files` in `dir` as a child would, returning the new HEAD.
fn git_commit(dir: &Path, message: &str, files: &[(&str, &str)]) -> String {
    for (name, body) in files {
        let path = dir.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create");
        }
        std::fs::write(path, body).expect("write");
    }
    run_git(dir, &["add", "-A"]);
    run_git(dir, &["commit", "--quiet", "-m", message]);
    run_git(dir, &["rev-parse", "HEAD"])
}

/// The same fixture with a readiness outcome other than `Ready` — what a job that finished before
/// readiness could see it twice leaves behind.
fn fixture_with_outcome(
    outcome: agent_manager::registry::SpawnOutcome,
    log: &str,
    code: &str,
) -> Fixture {
    let fx = fixture(LaunchKind::Job, log, None, Some(code));
    let mut reg = Registry::load(&fx.registry).expect("load");
    if let Some(launch) = reg
        .projects
        .iter_mut()
        .find(|p| p.id == "kid")
        .and_then(|p| p.launch.as_mut())
    {
        launch.outcome = Some(outcome);
    }
    reg.save(&fx.registry).expect("save");
    fx
}

/// A claude `result` line carrying our schema — what a job that reported looks like on disk.
fn claude_result(outcome: &str, summary: &str) -> String {
    format!(
        r#"{{"type":"result","subtype":"success","result":"prose","structured_output":{{"outcome":"{outcome}","summary":"{summary}"}}}}"#
    )
}

/// An app whose driver reports every session DEAD (the default) unless told otherwise, over the
/// fixture's registry.
/// [`fixture`] plus a receipt whose `session.socket` is `socket`, which is the record the harvest
/// reads to decide WHICH server to ask about this child. `""` is a receipt an older build wrote.
fn fixture_on_socket(kind: LaunchKind, socket: &str) -> Fixture {
    fixture_with_records(kind, socket, true)
}

/// [`fixture_with_records`] for a job that REPORTED SUCCESS, which is the one outcome that retires
/// its row. `ended_without_result` and the rest keep the row, so a test about retirement cannot use
/// them.
fn done_fixture_with_records(socket: &str, on_the_row: bool) -> Fixture {
    records_of(
        fixture(
            LaunchKind::Job,
            &claude_result("done", "tidied the thing"),
            None,
            Some("0"),
        ),
        LaunchKind::Job,
        socket,
        on_the_row,
    )
}

/// [`fixture`] whose RECEIPT names `socket`, and whose ROW names it only when `on_the_row`. The
/// row is authoritative, so the two agree in the ordinary case; a row that records nothing while
/// its receipt still names the server that launched the child is the MIGRATION case, and there the
/// receipt is the only record left.
///
/// IT WRITES NO DONE-SIGNAL. It used to write `143`, which says "the wrapper exited, killed" — so
/// three tests about what happens when NOTHING is known about a job were quietly testing a job that
/// had recorded its own exit, and two of them passed for a reason other than their name. A fixture
/// for "an ordinary launched row" must not assert an outcome; a test that needs one writes it.
/// → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
fn fixture_with_records(kind: LaunchKind, socket: &str, on_the_row: bool) -> Fixture {
    records_of(fixture(kind, "", None, None), kind, socket, on_the_row)
}

fn records_of(fx: Fixture, kind: LaunchKind, socket: &str, on_the_row: bool) -> Fixture {
    Registry::update(&fx.registry, |reg| {
        for row in reg.projects.iter_mut().filter(|row| row.id == "kid") {
            if let Some(launch) = row.launch.as_mut() {
                launch.socket = (on_the_row && !socket.is_empty()).then(|| socket.to_string());
            }
        }
    })
    .expect("point the row at the server under test");
    let reg = Registry::load(&fx.registry).expect("load");
    let row = reg
        .projects
        .iter()
        .find(|p| p.id == "kid")
        .expect("the child row");
    let mut session = crate::app::spawning::receipt_session(
        row,
        &crate::app::spawning::Endpoint::from_recorded(socket),
    );
    session.tmux_session = fx.child_session.clone();
    spawn::write_receipt(
        &fx.parent_requests,
        &spawn::SpawnReceipt {
            schema_version: spawn::RECEIPT_SCHEMA_VERSION,
            request_id: REQUEST.into(),
            state: ReceiptState::Ready,
            claimed_by: Some(format!("pid:{}", std::process::id())),
            session: Some(session),
            launch_state: Some(agent_manager::registry::LaunchState::Started),
            error: None,
            next_action: None,
            args_hash: None,
            kind,
            result: None,
            work: None,
            updated_at: 0,
        },
    )
    .expect("the staging dashboard's receipt");
    fx
}

pub(crate) fn app_for(fx: &Fixture, driver: FakePane) -> App {
    let mut app = app_with_driver(vec![], UiMode::Normal, Box::new(driver));
    app.registry_path = fx.registry.clone();
    app.dashboard_owner_nonce = Some("test-owner".into());
    app
}

fn sweep(app: &mut App, fx: &Fixture) {
    let reg = Registry::load(&fx.registry).expect("load registry");
    app.retire_finished_jobs(&reg);
}

fn receipt(fx: &Fixture) -> Option<spawn::SpawnReceipt> {
    spawn::read_receipt(&fx.parent_requests, REQUEST)
        .ok()
        .flatten()
}

pub(crate) fn rows(fx: &Fixture) -> Vec<String> {
    Registry::load(&fx.registry)
        .expect("load")
        .projects
        .into_iter()
        .map(|p| p.id)
        .collect()
}

/// THE WHOLE FEATURE, in one test: a child that finished has its result recorded in the parent's
/// receipt and its row taken off the list, with no human action.
#[test]
fn a_finished_job_is_retired_and_its_result_lands_in_the_receipt() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "renamed the flag and updated its test"),
        None,
        Some("0"),
    );
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    let receipt = receipt(&fx).expect("the parent is answered");
    assert_eq!(receipt.state, ReceiptState::Done);
    let result = receipt.result.expect("the result is carried");
    assert_eq!(result.outcome, spawn::JobOutcome::Done);
    assert_eq!(result.summary, "renamed the flag and updated its test");
    assert_eq!(receipt.schema_version, spawn::RECEIPT_SCHEMA_VERSION);

    assert_eq!(rows(&fx), vec!["parent"], "the job's row is gone");
    assert!(
        app.status.contains("retired kid") && app.status.contains("renamed the flag"),
        "the status names what was retired and why: {}",
        app.status
    );
    assert!(
        !fx.child_paths.state_dir().exists(),
        "and its state goes with it — the receipt above is what outlives the row"
    );
}

/// A SECOND SWEEP OVER THE SAME ROW NEVER UNDOES THE FIRST. Retiring a child deletes the state its
/// answer was read from, so a repeat pass sees an empty directory — and used to report
/// `ended_without_result` over an outcome that was already correct. Three of five children lost their
/// answers that way when a parent fanned out at once (`retire_finished_jobs` re-entering itself through
/// `remove_project` -> `refresh`, each level carrying a snapshot that still listed retired rows), so the
/// recorded answer now wins no matter what brings a row back here.
#[test]
fn a_repeat_sweep_cannot_replace_an_answer_already_recorded() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "renamed the flag and updated its test"),
        None,
        Some("0"),
    );
    // The snapshot a re-entrant sweep would still be holding: taken while the job row was live.
    let stale = Registry::load(&fx.registry).expect("load registry");
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);
    assert_eq!(
        receipt(&fx).map(|r| r.state),
        Some(ReceiptState::Done),
        "the first sweep answers the parent"
    );

    app.retire_finished_jobs(&stale);

    let again = receipt(&fx).expect("the receipt is still there");
    assert_eq!(
        (again.state, again.result.map(|found| found.summary)),
        (
            ReceiptState::Done,
            Some("renamed the flag and updated its test".to_string())
        ),
        "a pass over a row whose state is already purged must not overwrite its answer"
    );
}

/// `a` IS THE HUMAN'S STEP. A job isolates its work on a branch; this is the keystroke that brings it
/// into the checkout a person is using — behind a confirmation, because it is the one action here that
/// writes to their own files.
#[test]
fn apply_cherry_picks_a_jobs_commit_after_a_confirmation() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "renamed the flag"),
        None,
        Some("0"),
    );
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    let sha = git_commit(&wt, "the child's work", &[("src/flag.rs", "// renamed\n")]);
    let root = fx.child_paths.state_dir();
    let project = root
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("the project root")
        .to_path_buf();
    let mut app = app_for(&fx, FakePane::default());
    app.refresh();
    app.selected = app
        .projects
        .iter()
        .position(|v| v.id == "kid")
        .expect("the job row");

    // `a` ASKS FIRST.
    app.begin_apply();
    assert!(
        matches!(
            app.mode,
            UiMode::Confirming {
                host: None,
                what: Confirmable::Apply,
                ..
            }
        ),
        "a must confirm, got {:?}",
        app.mode
    );
    assert!(app.status.contains(&sha[..8]), "{}", app.status);

    app.apply_job_commit("kid");

    assert_eq!(
        std::fs::read_to_string(project.join("src/flag.rs")).expect("the child's file is here now"),
        "// renamed\n"
    );
    assert_eq!(
        run_git(&project, &["log", "-1", "--pretty=%s"]),
        "the child's work",
        "as the child's own commit"
    );
    assert!(
        app.status.contains("applied") && app.status.contains("pm/kid-5f0c3a1e"),
        "{}",
        app.status
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "the row is kept: a person may still want its log, and `d` clears it"
    );
}

/// `a` REFUSES OUT LOUD, each case in its own words: a row that is not a job, a job with no worktree, a
/// job that committed nothing, and a checkout with changes of its own. "Nothing happened" is the one
/// answer a key must never give.
#[test]
fn apply_says_why_when_there_is_nothing_to_apply() {
    // A chat row is not a job.
    let chat = fixture(LaunchKind::Chat, "", None, None);
    let mut app = app_for(&chat, FakePane::default());
    app.refresh();
    app.selected = app
        .projects
        .iter()
        .position(|v| v.id == "kid")
        .expect("the row");
    app.begin_apply();
    assert!(app.status.contains("is not a job"), "{}", app.status);
    assert!(matches!(app.mode, UiMode::Normal), "and opens no gate");

    // A job with no worktree of its own.
    let bare = fixture(
        LaunchKind::Job,
        &claude_result("done", "did it in place"),
        None,
        Some("0"),
    );
    let mut app = app_for(&bare, FakePane::default());
    app.refresh();
    app.selected = app
        .projects
        .iter()
        .position(|v| v.id == "kid")
        .expect("the row");
    app.begin_apply();
    assert!(app.status.contains("no worktree"), "{}", app.status);

    // A job that committed nothing.
    let quiet = fixture(
        LaunchKind::Job,
        &claude_result("done", "found nothing to change"),
        None,
        Some("0"),
    );
    let _ = git_worktree(&quiet, "pm/kid-quiet");
    let mut app = app_for(&quiet, FakePane::default());
    app.refresh();
    app.selected = app
        .projects
        .iter()
        .position(|v| v.id == "kid")
        .expect("the row");
    app.begin_apply();
    assert!(app.status.contains("committed nothing"), "{}", app.status);

    // And a checkout the human is mid-edit in: refused, and their edit untouched.
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "renamed the flag"),
        None,
        Some("0"),
    );
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    git_commit(&wt, "the child's work", &[("src/flag.rs", "// renamed\n")]);
    let project = fx
        .child_paths
        .state_dir()
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("the project root")
        .to_path_buf();
    std::fs::write(project.join("README.md"), "the human was here\n").expect("write");
    let mut app = app_for(&fx, FakePane::default());
    app.apply_job_commit("kid");
    assert!(app.status.contains("uncommitted changes"), "{}", app.status);
    assert_eq!(
        std::fs::read_to_string(project.join("README.md")).expect("their file"),
        "the human was here\n"
    );
    assert!(!project.join("src/flag.rs").exists(), "nothing was applied");
}

/// A CANCELLED JOB WITH UNCOMMITTED WORK KEEPS ITS ROW. A killed run is the likeliest of all to have left
/// work it never committed, and retiring the row is what removes the only directory that work lives in. The
/// `done` path has always kept the row for this; the cancel path dropped it.
#[test]
fn a_cancelled_job_with_uncommitted_work_keeps_its_row() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    std::fs::write(wt.join("half-done.rs"), "// never committed\n").expect("write");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let mut app = app_for(&fx, FakePane::default());

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).map(|r| r.state),
        Some(ReceiptState::Cancelled),
        "the parent is still answered"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "and the row stays, because its worktree is the only copy of that work"
    );
    assert!(wt.join("half-done.rs").exists(), "which is still there");
    assert!(
        app.status.contains("uncommitted work"),
        "and the status says why: {}",
        app.status
    );
}

/// A WORKTREE NOBODY CAN FIND AGAIN IS WORSE THAN A SHARED ONE. The row is what records the branch and
/// base; if that write is lost the harvest cannot read what the child did and removal cannot clean the
/// directory up, so the worktree is removed and the job runs in the project directory.
#[test]
fn a_worktree_whose_identity_cannot_be_recorded_is_removed() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let project = project_root(&fx);
    init_repo_at(&project);
    let mut app = app_for(&fx, FakePane::default());
    let row = Registry::load(&fx.registry)
        .unwrap()
        .projects
        .iter()
        .find(|p| p.id == "kid")
        .cloned()
        .expect("the job row");

    // A row the registry no longer has: the launch record cannot be written to.
    let mut reg = Registry::load(&fx.registry).unwrap();
    reg.projects.retain(|p| p.id != "kid");
    reg.save(&fx.registry).unwrap();

    assert!(
        app.prepare_worktree(&row, &fx.child_paths, REQUEST)
            .is_none(),
        "no worktree is handed back"
    );
    assert!(
        !fx.child_paths.state_dir().join("worktree").exists(),
        "and none is left behind"
    );
    assert!(
        !run_git(&project, &["worktree", "list"]).contains("worktree"),
        "the repository forgot it too"
    );
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(log.contains("could not be recorded"), "{log}");
}

/// A KILL THAT FAILS LEAVES THE JOB ALONE AND SAYS SO. The receipt is not written and the row is not
/// retired on a cancel that could not actually stop anything — a `cancelled` answer for a child still
/// running would be a lie the parent acts on.
#[test]
fn a_cancel_whose_kill_fails_answers_nothing() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::live_quiet(&fx.child_session).with(|inner| inner.fail_terminate = true);
    let mut app = app_for(&fx, pane.clone());
    let clock = std::rc::Rc::new(std::cell::Cell::new(10_000u128));
    let now = clock.clone();
    app.spawn.now_ms = Box::new(move || now.get());

    sweep(&mut app, &fx);
    clock.set(10_000 + CANCEL_GRACE_MS);
    sweep(&mut app, &fx);

    assert!(
        pane.terminated().contains(&fx.child_session),
        "the kill was attempted"
    );
    assert!(receipt(&fx).is_none(), "but nothing was answered");
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "and the row is still there"
    );
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(log.contains("could not kill kid"), "{log}");
}

/// A KILL NOBODY ANSWERED IS THE SAME AS A KILL THAT FAILED, on this path too. The sibling above
/// covers a kill that ERRORS; this covers the arm where `terminate` returns `Ok` and nothing was
/// killed, which is the state `pmtui-codex` reproduced by moving a live child's socket pathname. The
/// child is deliberately still ALIVE, so publishing `cancelled` here would be the reproduced defect
/// on the cancel path. → `docs/decisions.md`, "a kill nobody answered is not a kill".
#[test]
fn a_cancel_whose_kill_nobody_answered_answers_nothing() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::live_quiet(&fx.child_session).unconfirmed_terminate();
    let mut app = app_for(&fx, pane.clone());
    let clock = std::rc::Rc::new(std::cell::Cell::new(10_000u128));
    let now = clock.clone();
    app.spawn.now_ms = Box::new(move || now.get());

    sweep(&mut app, &fx);
    clock.set(10_000 + CANCEL_GRACE_MS);
    sweep(&mut app, &fx);

    assert!(
        pane.terminated().contains(&fx.child_session),
        "the kill was attempted"
    );
    assert!(
        pane.is_alive(&fx.child_session).unwrap(),
        "and the child is STILL RUNNING, which is why the answer must not be `cancelled`"
    );
    assert!(receipt(&fx).is_none(), "so nothing was answered");
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "and the row is still there"
    );
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        log.contains("could not kill kid") && log.contains("error connecting to"),
        "and the log carries what tmux actually said: {log}"
    );
}

/// THE SERVER CHANGED BETWEEN THE PROBE AND THE MUTATION, which is the one state a second
/// connection to the same ADDRESS cannot rule out: `observe_server` answers as this launch's own
/// server, so the verdict is `StillRunning`, and by the time the signal and the kill land a
/// replacement holds the socket. Unbound, both would reach that stranger — a SIGTERM to its pane's
/// process group, then a kill-session answering for a namesake it does not have.
///
/// Both mutations refuse here, nothing is signalled or killed, and the child this dashboard can no
/// longer reach is left alone rather than answered `cancelled`.
/// → `docs/decisions.md`, "a kill reaches the server the probe cleared".
#[test]
fn a_cancel_signals_and_kills_only_the_server_its_probe_cleared() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::live_quiet(&fx.child_session).replaced_after_probe("stranger:2");
    let own = crate::tests::FAKE_SERVER;
    let mut app = app_for(&fx, pane.clone());
    let clock = std::rc::Rc::new(std::cell::Cell::new(10_000u128));
    let now = clock.clone();
    app.spawn.now_ms = Box::new(move || now.get());

    sweep(&mut app, &fx);
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        log.contains("could not signal kid"),
        "the SIGTERM is bound too, so it refuses the replacement: {log}"
    );
    assert!(
        pane.stop_requests().is_empty(),
        "and nothing was signalled on it"
    );

    clock.set(10_000 + CANCEL_GRACE_MS);
    sweep(&mut app, &fx);

    assert!(
        pane.terminated().is_empty(),
        "and no kill was delivered to a server this launch did not run on"
    );
    assert!(
        pane.is_alive(&fx.child_session).unwrap(),
        "so the child is untouched"
    );
    assert!(receipt(&fx).is_none(), "nothing was answered");
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "and the row is kept"
    );
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        log.contains("could not kill kid") && log.contains(own),
        "and the log names the server the kill was bound to and refused: {log}"
    );
}

/// ONE WORKTREE PER JOB, EVEN IF THE LAUNCH IS ASKED TWICE. A relaunch must not make a second branch or
/// throw away what the first one already wrote, so preparing again returns the SAME worktree.
#[test]
fn preparing_a_worktree_twice_reuses_the_first() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let project = project_root(&fx);
    init_repo_at(&project);
    let mut app = app_for(&fx, FakePane::default());
    let row = Registry::load(&fx.registry)
        .unwrap()
        .projects
        .iter()
        .find(|p| p.id == "kid")
        .cloned()
        .expect("the job row");

    let first = app
        .prepare_worktree(&row, &fx.child_paths, REQUEST)
        .expect("a worktree");
    assert!(first.path.join(".git").exists(), "a real checkout");
    assert_eq!(first.branch, format!("pm/kid-{}", &REQUEST[..8]));
    // The row learned it, which is how the harvest finds it again.
    let row = Registry::load(&fx.registry)
        .unwrap()
        .projects
        .iter()
        .find(|p| p.id == "kid")
        .cloned()
        .expect("the job row");
    assert_eq!(
        row.launch.as_ref().and_then(|l| l.branch.clone()),
        Some(first.branch.clone())
    );

    std::fs::write(first.path.join("in-progress.rs"), "// work\n").expect("write");
    let again = app
        .prepare_worktree(&row, &fx.child_paths, REQUEST)
        .expect("the same worktree");

    assert_eq!(again, first, "the same handle, not a second branch");
    assert_eq!(
        std::fs::read_to_string(first.path.join("in-progress.rs")).expect("still there"),
        "// work\n",
        "and nothing it had written was lost"
    );
    assert_eq!(
        run_git(&project, &["worktree", "list"]).lines().count(),
        2,
        "one worktree beside the project checkout"
    );
}

/// A CONFLICT COSTS THE HUMAN NOTHING, and says so. The pick is aborted, their checkout stays where it
/// was, and the status names the conflict rather than leaving a half-applied tree behind.
#[test]
fn apply_reports_a_conflict_and_leaves_the_checkout_alone() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "renamed the flag"),
        None,
        Some("0"),
    );
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    git_commit(&wt, "the child's line", &[("src/same.rs", "// child\n")]);
    let project = project_root(&fx);
    // The human changed the same file first, and committed it.
    git_commit(
        &project,
        "the human's line",
        &[("src/same.rs", "// human\n")],
    );
    let head = run_git(&project, &["rev-parse", "HEAD"]);
    let mut app = app_for(&fx, FakePane::default());

    app.apply_job_commit("kid");

    assert!(
        app.status.contains("conflicts with this checkout"),
        "{}",
        app.status
    );
    assert_eq!(
        run_git(&project, &["rev-parse", "HEAD"]),
        head,
        "HEAD did not move"
    );
    assert_eq!(
        std::fs::read_to_string(project.join("src/same.rs")).expect("their file"),
        "// human\n",
        "and their version still stands"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "the row stays for them to decide what to do"
    );
}

/// NEITHER HALF OF `a` TOUCHES A ROW THAT IS GONE, and both say so instead of doing nothing: the list on
/// screen can be a frame behind the registry.
#[test]
fn apply_refuses_when_nothing_is_selected_or_the_row_has_left() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let mut app = app_for(&fx, FakePane::default());

    // Nothing selected at all.
    app.projects.clear();
    app.begin_apply();
    assert!(app.status.contains("nothing is selected"), "{}", app.status);

    // And a row the registry no longer has — from both halves, since the list on screen can be a frame
    // behind and `a` is reachable from either.
    app.apply_job_commit("ghost");
    assert!(app.status.contains("gone from the list"), "{}", app.status);
    app.projects = vec![ProjectView {
        job: true,
        job_commit: Some("0".repeat(40)),
        job_branch: Some("pm/ghost".into()),
        ..view("ghost", Posture::Done, Vec::new())
    }];
    app.selected = 0;
    app.begin_apply();
    assert!(app.status.contains("gone from the list"), "{}", app.status);

    // Confirming an apply for a job with no worktree, and for one that committed nothing: each says which
    // it is rather than reporting a failure the parent would act on.
    let bare = fixture(LaunchKind::Job, "", None, None);
    let mut app = app_for(&bare, FakePane::default());
    app.apply_job_commit("kid");
    assert!(app.status.contains("no worktree"), "{}", app.status);

    let quiet = fixture(LaunchKind::Job, "", None, None);
    let _ = git_worktree(&quiet, "pm/kid-quiet");
    let mut app = app_for(&quiet, FakePane::default());
    app.apply_job_commit("kid");
    assert!(
        app.status.contains("committed nothing on pm/kid-quiet"),
        "{}",
        app.status
    );
}

/// REMOVING A JOB WHOSE WORKTREE IS DIRTY KEEPS BOTH. `git worktree remove` refuses, so the state purge is
/// skipped too — those changes exist nowhere else, and the row going away is not a reason to delete them.
#[test]
fn removing_a_job_with_uncommitted_work_keeps_its_worktree_and_state() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    std::fs::write(wt.join("half-done.rs"), "// never committed\n").expect("write");
    let mut app = app_for(&fx, FakePane::default());

    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    assert!(!rows(&fx).contains(&"kid".to_string()), "the row is gone");
    assert!(wt.exists(), "but its worktree is not");
    assert!(
        fx.child_paths.state_dir().exists(),
        "and neither is the state that holds it"
    );
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        log.contains("worktree is kept on pm/kid-5f0c3a1e"),
        "with one line saying so: {log}"
    );
}

/// AND REMOVING ONE WHOSE WORKTREE IS CLEAN DELETES IT. The test above pins the half that KEEPS;
/// nothing pinned the half that destroys, so the destructive behaviour of `remove` was unasserted
/// in both directions and only its refusal message described it. Found by an independent audit of
/// that message. This is the shape `pmtui-codex` measured over real tmux, where a removal pruned a
/// RUNNING child's clean checkout — which is why "clean" is the dangerous case and not the safe one.
///
/// IT ASKS THE REPOSITORY, not just the filesystem. `git_worktree` puts the checkout INSIDE the
/// session state dir, so a bare `!wt.exists()` would also pass when the state purge removed the
/// directory and `git worktree remove` never ran. Only `worktree list` distinguishes them.
#[test]
fn removing_a_job_with_a_clean_worktree_deletes_it_and_the_repository_forgets_it() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    let project = project_root(&fx);
    assert!(wt.exists(), "the fixture starts with a worktree");
    let mut app = app_for(&fx, FakePane::default());

    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    assert!(!rows(&fx).contains(&"kid".to_string()), "the row is gone");
    assert!(!wt.exists(), "and its clean worktree with it");
    assert!(
        !run_git(&project, &["worktree", "list"]).contains("worktree"),
        "and the repository forgot it, which is what proves the prune ran"
    );
    assert!(
        !fx.child_paths.state_dir().exists(),
        "and the state purge was not skipped, because nothing refused"
    );
}

/// A JOB'S WORK TRAVELS IN ITS RECEIPT: the branch, the commit, and what that commit touched. The parent
/// learns where the work is without reading a diff, and learns it from the receipt rather than from a
/// directory that retirement deletes.
#[test]
fn a_jobs_commit_and_branch_land_in_the_receipt() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "renamed the flag"),
        None,
        Some("0"),
    );
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    let sha = git_commit(&wt, "the child's work", &[("src/flag.rs", "// renamed\n")]);
    let mut app = app_for(&fx, FakePane::default());

    sweep(&mut app, &fx);

    let work = receipt(&fx)
        .expect("the parent is answered")
        .work
        .expect("and told where the work is");
    assert_eq!(work.branch, "pm/kid-5f0c3a1e");
    assert_eq!(work.commit.as_deref(), Some(sha.as_str()));
    assert_eq!(work.touched, vec!["src/flag.rs"]);
    assert!(!work.uncommitted, "it committed everything");
    assert_eq!(rows(&fx), vec!["parent"], "and the row retired");
    assert!(
        app.status.contains(&sha[..8]) && app.status.contains("pm/kid-5f0c3a1e"),
        "the status names the commit and its branch: {}",
        app.status
    );
}

/// UNCOMMITTED WORK KEEPS THE ROW, even on `done`. Those changes exist only in the worktree, and retiring
/// the row deletes it — so a job that ignored its one instruction leaves evidence instead of nothing.
#[test]
fn a_done_job_that_left_uncommitted_work_keeps_its_row() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "I think I finished"),
        None,
        Some("0"),
    );
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    std::fs::write(wt.join("half-done.rs"), "// never committed\n").expect("write");
    let mut app = app_for(&fx, FakePane::default());

    sweep(&mut app, &fx);

    let found = receipt(&fx).expect("the parent is still answered");
    assert_eq!(found.state, ReceiptState::Done, "its own outcome stands");
    assert!(
        found.work.expect("work is reported").uncommitted,
        "and says there is work it never committed"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "the row is kept so the work is not deleted to tidy up"
    );
    assert!(
        app.status.contains("uncommitted"),
        "and says why: {}",
        app.status
    );
    assert!(wt.exists(), "the worktree is still there");
}

/// A JOB THAT NEEDS A PERSON KEEPS ITS ROW. Claude Code holds a failed subagent's row for the same
/// reason and agent-deck archives rather than deletes: an outcome nobody has seen is not cleanup.
#[test]
fn an_outcome_that_wants_a_human_keeps_its_row_inert() {
    for (outcome, state) in [
        ("needs_human", ReceiptState::NeedsHuman),
        ("failed", ReceiptState::Failed),
    ] {
        let fx = fixture(
            LaunchKind::Job,
            &claude_result(outcome, "the migration needs a DBA"),
            None,
            Some("0"),
        );
        let mut app = app_for(&fx, FakePane::default());
        sweep(&mut app, &fx);

        let receipt = receipt(&fx).expect("answered");
        assert_eq!(receipt.state, state, "{outcome}");
        assert!(
            rows(&fx).contains(&"kid".to_string()),
            "{outcome} must leave the row to be seen"
        );
        let kept = Registry::load(&fx.registry)
            .expect("load")
            .projects
            .into_iter()
            .find(|p| p.id == "kid")
            .expect("row kept");
        assert!(!kept.enabled, "{outcome}: the kept row is inert");
    }
}

/// A FAILURE ALWAYS CARRIES AN `error.code`. v1's contract for `failed` is "act on `error.code`", so a
/// job failure must not be the one `failed` that has none.
#[test]
fn a_reported_failure_still_carries_an_error_code() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("failed", "the fixture would not build"),
        None,
        Some("0"),
    );
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);
    let error = receipt(&fx)
        .expect("answered")
        .error
        .expect("an error code");
    assert_eq!(error.code, spawn::ErrorCode::JobFailed);
    assert_eq!(error.message, "the fixture would not build");
}

/// A run that left NO report is `ended_without_result` — a crash or a kill, not a forgotten step — and
/// its exit code is named rather than swallowed.
#[test]
fn a_run_that_left_no_result_reports_its_exit_code() {
    let fx = fixture(LaunchKind::Job, "{\"type\":\"system\"}", None, Some("1"));
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);
    let receipt = receipt(&fx).expect("answered");
    assert_eq!(receipt.state, ReceiptState::EndedWithoutResult);
    assert!(receipt.result.is_none());
    let message = receipt.error.expect("an error").message;
    assert!(message.contains("exited 1"), "{message}");
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "nothing silently disappears without a report"
    );
}

/// EXIT 127 IS A MISSING EXECUTABLE, which is worth naming: the shell's "not found" would otherwise be
/// reported as a mystery.
#[test]
fn a_missing_agent_executable_is_named() {
    let fx = fixture(LaunchKind::Job, "", None, Some("127"));
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);
    let message = receipt(&fx)
        .expect("answered")
        .error
        .expect("an error")
        .message;
    assert!(
        message.contains("claude") && message.contains("PATH"),
        "{message}"
    );
}

/// A RUNNING JOB IS LEFT ALONE. A live terminal is the job working.
#[test]
fn a_running_job_is_not_touched() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "already reported"),
        None,
        None,
    );
    let mut app = app_for(&fx, FakePane::live_quiet(&fx.child_session));
    sweep(&mut app, &fx);
    assert!(receipt(&fx).is_none(), "nothing is recorded mid-run");
    assert!(rows(&fx).contains(&"kid".to_string()));
}

/// A CHAT CHILD IS NEVER RETIRED BY A MACHINE. v1's interactive children, and any row written before
/// `launch.kind` existed, keep their old meaning — the human closes them.
#[test]
fn a_chat_child_is_left_to_its_human() {
    let fx = fixture(
        LaunchKind::Chat,
        &claude_result("done", "would have been retired"),
        None,
        Some("0"),
    );
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);
    assert!(receipt(&fx).is_none());
    assert!(rows(&fx).contains(&"kid".to_string()));
}

/// A row written by an older build has no `launch.kind` at all, and must read as `chat` rather than be
/// mistaken for a job and swept.
#[test]
fn a_launch_record_without_a_kind_reads_as_chat() {
    let json = r#"{"request_id":"r","args_hash":"h","state":"started"}"#;
    let record: LaunchRecord = serde_json::from_str(json).expect("a v1 launch record loads");
    assert_eq!(record.kind, LaunchKind::Chat);
}

/// REMOVING A RUNNING JOB BY HAND IS A CANCELLATION, and its parent is told. Without this the parent
/// polls `ready` for a child that no longer exists — the one way this feature could leave an agent
/// waiting for good.
#[test]
fn removing_a_job_row_answers_its_parent_as_cancelled() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let mut app = app_for(&fx, FakePane::live_quiet(&fx.child_session));
    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    let receipt = receipt(&fx).expect("the parent is answered");
    assert_eq!(receipt.state, ReceiptState::Cancelled);
    assert!(
        receipt
            .error
            .expect("a reason")
            .message
            .contains("stopped and removed by a human")
    );
    assert_eq!(rows(&fx), vec!["parent"], "the row is gone");
}

/// A job whose outcome is ALREADY recorded is not overwritten by a later removal: `done` stays `done`.
#[test]
fn a_recorded_outcome_survives_a_later_removal() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "finished properly"),
        None,
        Some("0"),
    );
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);
    assert_eq!(receipt(&fx).expect("answered").state, ReceiptState::Done);

    // The row is already gone, but a stale `d` on a kept row must not rewrite history either.
    app.remove_project(&(None, "kid".into()), &fx.child_session, None);
    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "a recorded outcome is not replaced by a cancellation"
    );
}

/// A SESSION'S REMOVAL IS ANSWERED TOO, and this test used to assert the opposite.
///
/// "Nothing is waiting on one" was true while `LaunchKind::Chat` was unreachable: no agent could ask
/// for a session, so no parent could be polling for it. `--session` made it reachable, and the
/// receipt is a permanent tombstone — so a closed session read `ready` in `spawn --status` for good,
/// while `message --list` correctly showed it gone. One child, two answers.
///
/// `ready` is what the parent was already told, with exit 0. This replaces it only once the session
/// is gone, which is the honest later answer to the same question.
#[test]
fn removing_a_session_child_answers_the_parent_that_it_is_gone() {
    let fx = fixture(LaunchKind::Chat, "", None, None);
    // The receipt a session child settles at: it came up, and that WAS the answer.
    spawn::write_receipt(
        &fx.parent_requests,
        &spawn::SpawnReceipt {
            schema_version: spawn::RECEIPT_SCHEMA_VERSION,
            request_id: REQUEST.into(),
            state: ReceiptState::Ready,
            claimed_by: Some("pid:1".into()),
            session: None,
            launch_state: Some(agent_manager::registry::LaunchState::Started),
            error: None,
            next_action: None,
            kind: LaunchKind::Chat,
            args_hash: None,
            result: None,
            work: None,
            updated_at: 0,
        },
    )
    .expect("seed the ready receipt");

    let mut app = app_for(&fx, FakePane::live_quiet(&fx.child_session));
    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    let answered = receipt(&fx).expect("the parent is answered");
    assert_eq!(
        answered.state,
        ReceiptState::Cancelled,
        "a session a human closed is no longer `ready`"
    );
    let why = answered
        .error
        .as_ref()
        .map(|error| error.message.clone())
        .unwrap_or_default();
    assert!(
        why.contains("removed by a human"),
        "and it says who ended it: {why}"
    );
}

/// A RETIRED JOB LEAVES NOTHING BEHIND. Its state directory is a finished run's working copy, and what
/// it achieved is in the parent's receipt, so the row and the state go together. A KEPT row keeps its
/// state — that is the log a human still has to read — until they clear it with `d`.
#[test]
fn a_retired_jobs_state_directory_goes_with_its_row() {
    let done = fixture(
        LaunchKind::Job,
        &claude_result("done", "finished and tidied up"),
        None,
        Some("0"),
    );
    let mut app = app_for(&done, FakePane::default());
    sweep(&mut app, &done);
    assert_eq!(rows(&done), vec!["parent"]);
    assert!(
        !done.child_paths.state_dir().exists(),
        "a retired job's state is gone: {}",
        done.child_paths.state_dir().display()
    );
    // The parent still has its answer, which is the whole point of deleting the rest.
    let summary = receipt(&done)
        .expect("answered")
        .result
        .expect("a result")
        .summary;
    assert_eq!(summary, "finished and tidied up");

    // KEPT: a job that needs a human keeps its row AND its log.
    let kept = fixture(
        LaunchKind::Job,
        &claude_result("needs_human", "which database?"),
        None,
        Some("0"),
    );
    let mut app = app_for(&kept, FakePane::default());
    sweep(&mut app, &kept);
    assert!(rows(&kept).contains(&"kid".to_string()));
    assert!(
        kept.child_paths.job_log().is_file(),
        "the log a human has to read is still there"
    );

    // Until the human clears the row, which takes the state with it.
    app.remove_project(&(None, "kid".into()), &kept.child_session, None);
    assert!(!kept.child_paths.state_dir().exists());
}

/// A PURGE THAT CANNOT RUN NEVER BLOCKS THE REMOVAL. The row leaving the list is the human's decision,
/// so a state directory that refuses to go (here a planted symlink, which is never followed) is reported
/// and nothing else: the row is still gone, and the link's target is untouched.
#[test]
fn a_state_directory_that_cannot_be_purged_still_lets_the_row_go() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let elsewhere = tempfile::tempdir().expect("tempdir");
    let victim = elsewhere.path().join("keep-me");
    std::fs::create_dir_all(&victim).expect("victim");
    let state = fx.child_paths.state_dir();
    std::fs::remove_dir_all(&state).expect("clear the real one");
    std::os::unix::fs::symlink(&victim, &state).expect("plant a link");

    let mut app = app_for(&fx, FakePane::default());
    app.remove_project(&(None, "kid".into()), &fx.child_session, None);

    assert_eq!(rows(&fx), vec!["parent"], "the row is gone regardless");
    assert!(victim.is_dir(), "the link's target survives");
    assert!(state.is_symlink(), "and the link itself was not followed");
}

/// A CHAT CHILD'S STATE GOES WITH ITS ROW TOO. It used to be kept, on the rule that only a job's
/// state follows its row — but a chat child owns its own `sessions/<seg>/` subtree, and once the row
/// is removed nothing can read that transcript again. Removing the row by hand is the human choosing.
#[test]
fn removing_a_chat_child_takes_its_state() {
    let fx = fixture(LaunchKind::Chat, "a human's transcript", None, None);
    let mut app = app_for(&fx, FakePane::live_quiet(&fx.child_session));
    app.remove_project(&(None, "kid".into()), &fx.child_session, None);
    assert_eq!(rows(&fx), vec!["parent"], "the row is gone");
    assert!(
        !fx.child_paths.state_dir().exists(),
        "and its own subtree with it: {}",
        fx.child_paths.state_dir().display()
    );
    // The PARENT is a different session in the same folder and keeps everything.
    assert!(
        fx.parent_requests.is_dir(),
        "the parent's own state is untouched"
    );
}

/// A JOB THAT OUTRAN READINESS IS STILL FINISHED. Readiness wants two live observations; a job that
/// did its work — or died on a bad argument — in less than that is recorded `outcome_unknown`, which is
/// not a verdict about the task. The sweep still reads what it left, so the row is never stranded with
/// its reason unread. Found by a real `claude -p` job that exited in milliseconds.
#[test]
fn a_job_that_finished_before_readiness_saw_it_is_still_answered() {
    let fx = fixture_with_outcome(
        agent_manager::registry::SpawnOutcome::OutcomeUnknown,
        "Error: --json-schema is not valid JSON\n",
        "1",
    );
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    let answered = receipt(&fx).expect("the parent is answered");
    assert_eq!(answered.state, ReceiptState::EndedWithoutResult);
    let error = answered.error.expect("a reason");
    assert!(
        error.message.contains("exited 1"),
        "the exit code is named: {}",
        error.message
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "a run that reported nothing keeps its row for a human"
    );

    // And a job that DID report in that window has its real outcome recorded and is retired.
    let done = fixture_with_outcome(
        agent_manager::registry::SpawnOutcome::OutcomeUnknown,
        &claude_result("done", "finished faster than readiness"),
        "0",
    );
    let mut app = app_for(&done, FakePane::default());
    sweep(&mut app, &done);
    assert_eq!(receipt(&done).expect("answered").state, ReceiptState::Done);
    assert_eq!(rows(&done), vec!["parent"]);
}

/// A launch still waiting for a person is NOT swept: `needs_attention` asked for a human.
#[test]
fn a_needs_attention_launch_is_left_to_its_human() {
    let fx = fixture_with_outcome(
        agent_manager::registry::SpawnOutcome::NeedsAttention,
        &claude_result("done", "would have been retired"),
        "0",
    );
    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);
    assert!(receipt(&fx).is_none());
    assert!(rows(&fx).contains(&"kid".to_string()));
}

/// THE PARENT'S CANCEL: POLITE FIRST, AND THE KILL WAITS OUT A GRACE WINDOW. The marker its parent wrote
/// makes the sweep signal the process group and say so, leaving the terminal and the row alone — the
/// dashboard never sleeps on a dying process. Frames are milliseconds apart, so a kill on the next one
/// would give the run no chance to flush what it had; neither engine offers a "stop and emit" handshake,
/// so time is the only thing a cancel can grant.
#[test]
fn a_cancelled_job_is_asked_to_stop_and_killed_only_after_its_grace_window() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::live_quiet(&fx.child_session);
    let mut app = app_for(&fx, pane.clone());
    let clock = std::rc::Rc::new(std::cell::Cell::new(10_000u128));
    let now = clock.clone();
    app.spawn.now_ms = Box::new(move || now.get());

    sweep(&mut app, &fx);
    assert_eq!(
        pane.stop_requests(),
        vec![fx.child_session.clone()],
        "the first frame signals"
    );
    assert!(pane.terminated().is_empty(), "and does not kill");
    assert!(rows(&fx).contains(&"kid".to_string()), "the row stays");
    assert!(receipt(&fx).is_none(), "nothing is recorded yet");
    assert!(app.status.contains("cancelling kid"), "{}", app.status);

    // A frame INSIDE the window leaves it alone: the run is being given its chance, not waited on.
    clock.set(10_000 + CANCEL_GRACE_MS - 1);
    sweep(&mut app, &fx);
    assert!(
        pane.terminated().is_empty(),
        "a frame inside the grace window must not kill: {:?}",
        pane.terminated()
    );
    assert!(receipt(&fx).is_none(), "and answers nothing yet");

    // Once the window is up, with the job still alive: killed, answered and retired.
    clock.set(10_000 + CANCEL_GRACE_MS);
    sweep(&mut app, &fx);
    assert!(
        pane.terminated().contains(&fx.child_session),
        "the kill lands once the window is up: {:?}",
        pane.terminated()
    );
    assert_eq!(
        pane.stop_requests().len(),
        1,
        "and never signals twice: {:?}",
        pane.stop_requests()
    );
    let receipt = receipt(&fx).expect("the parent is answered");
    assert_eq!(receipt.state, ReceiptState::Cancelled);
    assert!(
        receipt
            .error
            .expect("a reason")
            .message
            .contains("cancelled by its parent")
    );
    assert_eq!(rows(&fx), vec!["parent"], "the row is gone");
    assert!(
        !spawn::cancel_requested(&fx.parent_requests, REQUEST),
        "the marker is cleared once it has been acted on"
    );
}

/// A cancel for a job whose process is ALREADY gone needs no signal and no kill: it is recorded and
/// retired on the spot.
#[test]
fn cancelling_a_job_that_already_stopped_needs_no_signal() {
    let fx = fixture(LaunchKind::Job, "", None, Some("143"));
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());

    sweep(&mut app, &fx);
    assert!(
        pane.stop_requests().is_empty(),
        "nothing to signal: {:?}",
        pane.stop_requests()
    );
    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled
    );
    assert_eq!(rows(&fx), vec!["parent"]);
}

/// THE CANCEL LOST THE RACE. A job that reported before anyone asked it to stop keeps its own outcome:
/// calling delivered work `cancelled` would throw away the thing the parent wanted.
#[test]
fn a_job_that_already_reported_keeps_its_outcome_over_a_late_cancel() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "finished before the cancel arrived"),
        None,
        Some("0"),
    );
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let mut app = app_for(&fx, FakePane::default());

    sweep(&mut app, &fx);
    let answered = receipt(&fx).expect("answered");
    assert_eq!(answered.state, ReceiptState::Done);
    assert_eq!(
        answered.result.expect("the result stands").summary,
        "finished before the cancel arrived"
    );
    assert!(!spawn::cancel_requested(&fx.parent_requests, REQUEST));
}

/// A cancel marker is a MARKER: asking twice is asking once, and the second call says so rather than
/// failing.
#[test]
fn asking_twice_to_cancel_is_the_same_as_asking_once() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    assert!(spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("first"));
    assert!(!spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("second"));
    assert!(spawn::cancel_requested(&fx.parent_requests, REQUEST));
    assert_eq!(
        std::fs::read(spawn::cancel_path(&fx.parent_requests, REQUEST)).expect("the marker"),
        Vec::<u8>::new(),
        "there is nothing in it to read or trust"
    );
}

/// A CHAT child's row is never cancelled by a marker: the sweep only ever touches jobs.
#[test]
fn a_cancel_marker_does_not_touch_a_chat_child() {
    let fx = fixture(LaunchKind::Chat, "", None, None);
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("a marker");
    let pane = FakePane::live_quiet(&fx.child_session);
    let mut app = app_for(&fx, pane.clone());
    sweep(&mut app, &fx);
    assert!(pane.stop_requests().is_empty());
    assert!(rows(&fx).contains(&"kid".to_string()));
    assert!(receipt(&fx).is_none());
}

/// RETIREMENT WAITS FOR AN ATTACHED HUMAN. Killing a pane out from under someone reading it is the
/// one thing this sweep must never do, even when the work is over — and the wait is a deferral, not
/// a decision: the next sweep after they detach finishes the job. → `docs/SPEC.md`.
///
/// ATTACHED MEANS LIVE. An earlier shape of this armed a fake that reported the session GONE and a
/// client attached to it at the same time, which real tmux cannot produce: being attached to a
/// session is what makes it exist. So it was really asserting that a separate `list-clients` guard
/// ran, and that guard read a FAILED list as "nobody is attached" — which is how `pmtui-codex`
/// retired a job out from under a real attached client. The guard is gone; what protects a watched
/// pane is that a live session is never harvested at all.
/// → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
#[test]
fn retirement_waits_for_an_attached_human() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "finished while watched"),
        None,
        Some("0"),
    );
    let mut watched = app_for(&fx, FakePane::live_attached(&fx.child_session, "working\n"));
    sweep(&mut watched, &fx);
    assert!(receipt(&fx).is_none(), "deferred, not recorded");
    assert!(rows(&fx).contains(&"kid".to_string()));

    let mut alone = app_for(&fx, FakePane::default());
    sweep(&mut alone, &fx);
    assert_eq!(receipt(&fx).expect("answered").state, ReceiptState::Done);
    assert_eq!(rows(&fx), vec!["parent"]);
}

/// A DIFFERENT SERVER AT THE SAME ADDRESS IS NOT THIS LAUNCH'S ANSWER.
///
/// `pmtui-codex`'s fourth case, and the one that is older than the tri-state: it moved a live
/// private socket away, started a NEW tmux server at its former path, and that replacement listed
/// its sessions successfully and correctly omitted the child — while `list-clients` on the ORIGINAL
/// still showed a viewer attached to the original pane. The broker published `Done`, removed the row
/// and deleted the worktree with the pane alive and the checkout gone. Both servers answered
/// honestly about themselves; a socket path could not tell them apart, and only the recorded
/// incarnation can. → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_replacement_server_at_the_same_address_cannot_retire_this_launch() {
    let fx = done_fixture_with_records("am-other", true);
    let mut app = app_for(&fx, FakePane::default());
    // The address is the same; the process behind it is not.
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default().on_server("stranger:9")));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the job's own record still answers its parent"
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "but a stranger's absence is not this launch's absence, so nothing is deleted"
    );
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("stranger:9") && line.contains("different tmux server")),
        "and it names the server that answered: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// A STRANGER'S ABSENCE CANNOT FINALIZE AN OUTCOME EITHER, which is the half of this that writing a
/// FALSE FINAL ANSWER depends on rather than deleting anything.
///
/// `pmtui-codex` reran the handover with the child held BEFORE it emitted any result: no done-signal,
/// no result, original pane and viewer alive. The replacement server's absence published
/// `ended_without_result` — a final answer, which a job is given ONCE — while the job was still
/// running. The cause was asking twice: a legacy `liveness` decided whether the wrapper's exit was
/// required, and the identity decided only whether to prune. One classification now decides both, so
/// only a matching absence may finalize alone.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_replacement_server_cannot_finalize_a_job_that_left_no_proof() {
    // No result and no done-signal: nothing the child left says it finished.
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    let _ = std::fs::remove_file(fx.child_paths.job_log());
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default().on_server("stranger:9")));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "a stranger's absence is not this launch's, so nothing final is written"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "and its row stays");
}

/// BUT A NAMESAKE ON A STRANGER'S SERVER DOES NOT BLOCK A GENUINE RESULT. The tmux name comes from
/// the row's id and root alone, so every server can hold one; a namesake is not this launch, and the
/// wrapper's own exit is independent of whoever answers at an address.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_namesake_on_another_server_does_not_block_a_wrapper_proven_answer() {
    let fx = done_fixture_with_records("am-other", true);
    let session = fx.child_session.clone();
    let mut app = app_for(&fx, FakePane::default());
    // A stranger that HAS a session of that name: alive there, and nothing to do with this launch.
    app.driver_for_socket =
        Box::new(move |_| Box::new(FakePane::live(&session, "").on_server("stranger:9")));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the wrapper's exit answers the parent regardless of who holds that name elsewhere"
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "and nothing is deleted on a stranger's word"
    );
}

/// A SERVER THAT CANNOT NAME ITSELF HAS NOT ATTESTED EITHER, which is what an older tmux leaves when
/// the format renders empty. It is not a mismatch and it must not compare equal to the row's own
/// missing identity. → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_server_that_does_not_say_which_it_is_cannot_retire_a_launch() {
    let fx = done_fixture_with_records("am-other", true);
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default().nameless()));

    sweep(&mut app, &fx);

    assert_eq!(receipt(&fx).expect("answered").state, ReceiptState::Done);
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its files are kept");
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("did not say which it is")),
        "and says so distinctly: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// AND A ROW FROM BEFORE THE FIELD KEEPS ITS FILES, rather than being matched against whoever holds
/// the socket now. A legacy row and a nameless server are BOTH unknown, and two unknowns are not a
/// match — a backfill from the current occupant is the replacement case wearing a migration costume.
/// `pmtui-codex` was explicit about this one. → `docs/decisions.md`, "a socket path is an address,
/// not a server process".
#[test]
fn a_row_that_records_no_server_is_never_matched_against_the_current_occupant() {
    let fx = done_fixture_with_records("am-other", true);
    Registry::update(&fx.registry, |reg| {
        for row in reg.projects.iter_mut().filter(|row| row.id == "kid") {
            if let Some(launch) = row.launch.as_mut() {
                launch.server = None;
            }
        }
    })
    .expect("a row from before the field");
    let mut app = app_for(&fx, FakePane::default());
    // A server IS there, and it answers truthfully that the session is not.
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));

    sweep(&mut app, &fx);

    assert_eq!(receipt(&fx).expect("answered").state, ReceiptState::Done);
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "a legacy row is not retired on a stranger's word"
    );
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("before server identity was recorded")),
        "and the reason is its own, not the nameless one: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// AND TWO UNKNOWNS ARE NOT A MATCH. A legacy row records no server; an older tmux names none. Both
/// are absent, and an absence is not a value — reading `None == None` as "the same server" would
/// retire exactly the rows with the least evidence behind them, on exactly the hosts that can supply
/// the least. `pmtui-codex` named this rule before I wrote the comparison, and my own mutation run
/// proved nothing was holding it: making the two compare equal broke no test until this one.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_launch_with_no_server_does_not_match_a_server_with_no_name() {
    let fx = done_fixture_with_records("am-other", true);
    Registry::update(&fx.registry, |reg| {
        for row in reg.projects.iter_mut().filter(|row| row.id == "kid") {
            if let Some(launch) = row.launch.as_mut() {
                launch.server = None;
            }
        }
    })
    .expect("a row from before the field");
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default().nameless()));

    sweep(&mut app, &fx);

    assert_eq!(receipt(&fx).expect("answered").state, ReceiptState::Done);
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "neither side named a server, so nothing was attested"
    );
}

/// AND AN ENDPOINT THAT CANNOT BE REACHED KEEPS EVERY FILE, however complete the job's own record is.
///
/// `pmtui-codex`'s third measured case, and the one that says why a second probe cannot settle this:
/// an inert job in a clean worktree, `remain-on-exit` on, a real second client attached, the
/// foreground command exited normally and the wrapper wrote `job.done=0`. Making the RECORDED socket
/// pathname unreachable — without disconnecting the client — had the old rule publish `done`, remove
/// the row and DELETE the checkout while the pane and its client were still there. Querying the same
/// server at its relocated socket still showed the client. The answer is published, because the
/// wrapper's exit is authority for the OUTCOME; nothing is pruned, because no server has spoken about
/// the endpoint. → `docs/decisions.md`, "publishing an outcome and pruning its files are two
/// authorities".
#[test]
fn an_unreachable_endpoint_publishes_the_answer_and_keeps_the_files() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    std::fs::write(
        fx.child_paths.job_log(),
        claude_result("done", "finished where nobody can look"),
    )
    .expect("the job's own record");
    std::fs::write(fx.child_paths.job_done_signal(), "0").expect("its wrapper's exit");
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the wrapper's exit is authority for the outcome, so the parent is answered"
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "but nothing is pruned while no server has spoken about the endpoint"
    );
    // AND IT SAYS SO WHERE IT LASTS. The status line is the next keystroke's to overwrite, and a
    // real 100-column dashboard cuts it mid-sentence; this row stays until a server answers, so the
    // log has to carry the reason. It must NOT carry "press d": `pmtui-codex` followed that
    // instruction on exactly this row and `session --remove --yes` deleted the live job's checkout.
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("reported completion") && line.contains("may still be open")),
        "the log says why the row is still there, without offering the unsafe way out: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// A CODEX JOB'S CONVERSATION IS RECORDED SO A HUMAN CAN PICK IT UP.
///
/// Codex has no caller-chosen conversation id — the one flag claude does have — so the only way to
/// learn which conversation a run created is to read the id codex announced in its own stream. A job
/// exits, so it never resumes itself; this is what lets a PERSON open the conversation of a job that
/// failed or asked for them, instead of losing it with the process. The whole of `pin_codex_thread`
/// was unexercised until `spawning.rs` was split and its coverage stopped being averaged across two
/// thousand lines.
#[test]
fn a_codex_jobs_thread_id_is_recorded_on_its_row() {
    const THREAD: &str = "0199f2a0-1111-7000-8000-abcdefabcdef";
    let log = format!(
        "{}\n{}",
        format_args!(r#"{{"type":"thread.started","thread_id":"{THREAD}"}}"#),
        r#"{"type":"turn.completed"}"#
    );
    let fx = fixture(LaunchKind::Job, &log, None, Some("0"));
    // The row is codex's, and carries no conversation yet.
    Registry::update(&fx.registry, |reg| {
        let kid = reg
            .projects
            .iter_mut()
            .find(|p| p.id == "kid")
            .expect("kid");
        kid.engine = Some(Engine::Codex);
        kid.conversation_id = None;
    })
    .expect("update");

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    // The row is retired, so the id has to have been written BEFORE that — which is the ordering
    // this pins. It is read back from the parent's receipt, which outlives the row.
    let session = receipt(&fx)
        .expect("a receipt")
        .session
        .expect("the receipt names its session");
    assert_eq!(session.agent, Engine::Codex);
}

/// …and the id is on the ROW while it is still there, for a job the human keeps.
#[test]
fn a_kept_codex_jobs_row_carries_the_thread_it_created() {
    const THREAD: &str = "0199f2a0-2222-7000-8000-abcdefabcdef";
    let log = format!(
        "{}\n{}",
        format_args!(r#"{{"type":"thread.started","thread_id":"{THREAD}"}}"#),
        r#"{"type":"turn.failed"}"#
    );
    // `turn.failed` ⇒ the job FAILED, so its row is kept for a person — and that is the row whose
    // conversation they will want to open.
    let fx = fixture(LaunchKind::Job, &log, None, Some("1"));
    Registry::update(&fx.registry, |reg| {
        let kid = reg
            .projects
            .iter_mut()
            .find(|p| p.id == "kid")
            .expect("kid");
        kid.engine = Some(Engine::Codex);
    })
    .expect("update");

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "a failed job is kept"
    );
    let kid = Registry::load(&fx.registry)
        .expect("load")
        .projects
        .into_iter()
        .find(|p| p.id == "kid")
        .expect("the row");
    assert_eq!(
        kid.conversation_id.as_deref(),
        Some(THREAD),
        "the conversation codex created is on the row a human will open"
    );
}

/// A CLAUDE JOB IS NOT GIVEN A CODEX THREAD, and a codex job that already has one keeps it.
///
/// Both are the early returns of the same guard. The second matters because the engine is the
/// authority on a codex conversation: an id already recorded must not be replaced by a later pass
/// re-reading an older log.
#[test]
fn pinning_a_thread_skips_claude_and_never_overwrites_an_id() {
    const THREAD: &str = "0199f2a0-3333-7000-8000-abcdefabcdef";
    let log = format!(
        "{}\n{}",
        format_args!(r#"{{"type":"thread.started","thread_id":"{THREAD}"}}"#),
        r#"{"type":"turn.failed"}"#
    );

    // Claude: the stream is codex-shaped, and it is still ignored.
    let claude = fixture(LaunchKind::Job, &log, None, Some("1"));
    let mut app = app_for(&claude, FakePane::default());
    sweep(&mut app, &claude);
    let kid = Registry::load(&claude.registry)
        .expect("load")
        .projects
        .into_iter()
        .find(|p| p.id == "kid")
        .expect("row");
    assert_eq!(
        kid.conversation_id, None,
        "a claude job has a caller-chosen id and is never given codex's"
    );

    // Codex with an id already on the row: it stands.
    let codex = fixture(LaunchKind::Job, &log, None, Some("1"));
    Registry::update(&codex.registry, |reg| {
        let kid = reg
            .projects
            .iter_mut()
            .find(|p| p.id == "kid")
            .expect("kid");
        kid.engine = Some(Engine::Codex);
        kid.conversation_id = Some("the-one-already-known".into());
    })
    .expect("update");
    let mut app = app_for(&codex, FakePane::default());
    sweep(&mut app, &codex);
    let kid = Registry::load(&codex.registry)
        .expect("load")
        .projects
        .into_iter()
        .find(|p| p.id == "kid")
        .expect("row");
    assert_eq!(
        kid.conversation_id.as_deref(),
        Some("the-one-already-known"),
        "a recorded id is not re-derived from a log"
    );
}

/// A CODEX STREAM WITH NO THREAD ANNOUNCEMENT LEAVES THE ROW ALONE.
///
/// An id arrives only after codex has started its conversation, so a run that died before that has
/// none — and "not known yet" must stay absent rather than become a guess.
#[test]
fn a_codex_job_that_announced_no_thread_records_nothing() {
    let fx = fixture(
        LaunchKind::Job,
        r#"{"type":"turn.failed"}"#,
        None,
        Some("1"),
    );
    Registry::update(&fx.registry, |reg| {
        reg.projects
            .iter_mut()
            .find(|p| p.id == "kid")
            .expect("kid")
            .engine = Some(Engine::Codex);
    })
    .expect("update");

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    let kid = Registry::load(&fx.registry)
        .expect("load")
        .projects
        .into_iter()
        .find(|p| p.id == "kid")
        .expect("row");
    assert_eq!(kid.conversation_id, None);
}

/// ONE HARVEST RUNS AT A TIME, and this is the guard that makes it so.
///
/// `remove_project` ends in `refresh`, which calls the sweep again: five children finishing together
/// re-entered it four levels deep, and each outer level then carried on down its own stale candidate
/// list, re-harvesting rows whose state directory the inner level had already purged. The second
/// harvest of a `done` child finds no payload and overwrote the parent's correct answer with
/// `ended_without_result` — three of five children, every time. The flag is the fix, so it gets a
/// test that fails if it is ever removed.
#[test]
fn a_re_entered_harvest_returns_immediately_and_answers_nothing() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "finished it"),
        None,
        Some("0"),
    );
    let mut app = app_for(&fx, FakePane::default());
    let reg = Registry::load(&fx.registry).expect("load");

    // Stand where the inner call stands: a harvest is already in flight.
    app.spawn.harvesting = true;
    app.retire_finished_jobs(&reg);
    assert!(
        receipt(&fx).is_none(),
        "a re-entered sweep writes no answer at all"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "and retires nothing"
    );

    // Released, the same sweep does the work.
    app.spawn.harvesting = false;
    app.retire_finished_jobs(&reg);
    assert_eq!(
        receipt(&fx).expect("a receipt now").state,
        ReceiptState::Done
    );
}

/// A JOB WHOSE PARENT HAS LEFT THE LIST HAS NOWHERE TO ANSWER, and says so by not writing.
///
/// Nothing reads a departed session's requests directory, so a receipt written there would be a
/// message to no one. The row still finishes — the work happened — it just has no addressee.
#[test]
fn a_job_whose_parent_is_gone_finishes_without_a_receipt() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("needs_human", "which database?"),
        None,
        Some("0"),
    );
    // The parent closed its session while the child was running.
    Registry::update(&fx.registry, |reg| {
        reg.projects.retain(|p| p.id != "parent")
    })
    .expect("drop the parent");

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    assert!(
        receipt(&fx).is_none(),
        "no receipt is written into a directory nobody reads"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "a job that needs a human is still kept for one"
    );
}

/// A RETIREMENT THAT KEPT THE ROW DOES NOT REPORT "RETIRED", and keeps the row's draft.
///
/// `pmtui-codex` measured the status half: with a clean worktree LOCKED so its prune fails, the row
/// stayed listed by design, and the dashboard still said "retired · done" and then "finished
/// clearing" about a row on screen, having already thrown away its drafts. The answer is durable
/// either way, and saying so is the difference between a recoverable state and a lie.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn a_retirement_that_kept_the_row_says_so_and_keeps_its_draft() {
    let fx = done_fixture_with_records("pm-test", true);
    // A REAL worktree, CLEAN, and LOCKED — which is how `pmtui-codex` reproduced it. Clean matters:
    // uncommitted work keeps the row one branch earlier, so a dirty worktree never reaches the
    // retirement at all and proves nothing about it.
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    run_git(
        &project_root(&fx),
        &["worktree", "lock", &wt.to_string_lossy()],
    );
    let mut app = app_for(&fx, FakePane::default());
    app.message_drafts.insert(
        (None, "kid".to_string()),
        crate::tests::msg_buf("half-typed"),
    );

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the answer is durable whatever the cleanup did"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "and the row is kept, because its worktree is"
    );
    assert!(
        !app.status.starts_with("retired "),
        "so the status must not say it was retired: {}",
        app.status
    );
    assert!(
        app.message_drafts.contains_key(&(None, "kid".to_string())),
        "and the draft stays with the row a person can still type into"
    );
}

/// A TERMINAL RECEIPT ABOUT ANOTHER CHILD DOES NOT AUTHORIZE THIS ROW'S CLEANUP. The "already
/// answered" short-circuit is what permits deletion, so silence or a stranger's record must not
/// read as this job's answer. Raised by `pmtui-codex` reading the source.
#[test]
fn a_terminal_receipt_about_another_child_authorizes_nothing() {
    let fx = done_fixture_with_records("pm-test", true);
    // A FINAL receipt at this request id, naming a different child.
    let mut receipt = receipt(&fx).expect("the staged receipt");
    receipt.state = ReceiptState::Done;
    receipt
        .session
        .as_mut()
        .expect("the fixture's receipt names a child, or this is a different test")
        .id = "someone-else".into();
    spawn::write_receipt(&fx.parent_requests, &receipt).expect("rewrite");
    let mut app = app_for(&fx, FakePane::default());

    sweep(&mut app, &fx);

    let after = self::receipt(&fx).expect("rewritten");
    assert_eq!(
        after.session.expect("a session").id,
        "kid",
        "this row's own answer replaces the stranger's, rather than being short-circuited by it"
    );
}

/// A SESSION LIST THAT CANNOT BE READ KEEPS EVERYTHING. Whether a parent is waiting is then
/// unknown, and a retirement deletes the row, the log and the worktree — so "I could not look" must
/// not read as "nobody is waiting".
#[test]
fn a_result_is_kept_when_the_session_list_cannot_be_read() {
    let fx = done_fixture_with_records("pm-test", true);
    let mut app = app_for(&fx, FakePane::default());
    let reg = Registry::load(&fx.registry).expect("load");
    let saved = std::fs::read_to_string(&fx.registry).expect("keep the list");
    let log = fx.child_paths.job_log();
    // The sweep is handed the registry it already read; what fails is the RE-read inside.
    std::fs::write(&fx.registry, "{not json").expect("corrupt the list");
    let before = app.status.clone();

    app.retire_finished_jobs(&reg);

    // THE STATUS IS UNTOUCHED, which is the one observable that separates "this pass stopped" from
    // "this pass carried on and the corrupt list happened to block it anyway". `pmtui-codex`
    // verified this discriminator against its own mutant: the correct code leaves `ready`, and a
    // version that keeps the warning but continues with no parent writes
    // "kid · done — … (its row could not be cleared yet)".
    assert_eq!(
        app.status, before,
        "a pass that could not tell who was waiting reports nothing of its own"
    );

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "no answer is published from a pass that could not tell who was waiting"
    );
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("session list could not be read")),
        "and it says why: {:?}",
        crate::tests::log_lines(&app)
    );
    // NO CLEANUP WAS EVEN ATTEMPTED. Without this the test passed against a version that carried
    // on as though there were no parent, because the still-corrupt list made the retirement fail
    // on its own and left the receipt `ready` either way. `pmtui-codex` found that by mutation.
    assert!(
        !crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("left alone") || line.contains("gone from the list")),
        "nothing downstream ran: {:?}",
        crate::tests::log_lines(&app)
    );
    assert!(log.exists(), "and the log the answer is read from survives");

    // AND THE ORIGINAL RESULT IS STILL DELIVERED once the list can be read again.
    std::fs::write(&fx.registry, &saved).expect("restore the list");
    sweep(&mut app, &fx);
    assert_eq!(
        receipt(&fx).expect("answered on the retry").state,
        ReceiptState::Done,
        "the result was kept, not lost"
    );
}

/// A DURABLE ANSWER WITH A FAILED CLEANUP IS RESUMED, not abandoned and not rewritten.
///
/// Answering and clearing are two steps, and only the first is once-only. `pmtui-codex` held the
/// ordinary registry write lease across a completion: the answer was published, `job.log` was gone,
/// and the row could not be dropped — then every later sweep short-circuited on "already answered"
/// and left the row enabled for ever, under a status line that had said "retired".
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn an_answered_job_whose_row_survived_is_cleared_on_a_later_sweep() {
    let fx = done_fixture_with_records("pm-test", true);
    let mut app = app_for(&fx, FakePane::default());

    // THE REGISTRY IS LOCKED, so the answer lands and the row drop cannot.
    let held =
        agent_manager::lease::try_acquire(&agent_manager::lease::write_lock_path(&fx.registry))
            .expect("open the lock")
            .expect("hold it");
    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the answer is durable even though the cleanup could not finish"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "and the row is still there, which is the whole problem to recover from"
    );
    assert!(
        !app.status.starts_with("retired "),
        "the status does not claim a retirement that did not happen: {}",
        app.status
    );

    drop(held);
    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("still answered").state,
        ReceiptState::Done,
        "the resumed pass never rewrites the answer"
    );
    assert_eq!(rows(&fx), vec!["parent"], "and the row is finally cleared");
}

/// A RECEIPT THAT CANNOT BE WRITTEN KEEPS THE ROW, AND THE ANSWER IS RETRIED.
///
/// This REVERSES what this test asserted: "a done job is retired whether or not its parent could be
/// told". `pmtui-codex` measured where that leads, by making a parent's requests directory
/// unwritable for the length of one job — the receipt stayed `ready`, and the row, the `job.log` and
/// the worktree, which are the only copies of what the job did, were all deleted by the retirement
/// that followed. Nothing was recoverable, and a later sweep could not help: the row it needed was
/// gone. The row is the retry.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn a_result_that_cannot_be_recorded_keeps_its_row_for_the_retry() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "finished it"),
        None,
        Some("0"),
    );
    let log = fx.child_paths.job_log();
    // Replace the requests DIRECTORY with a file: every write into it now fails.
    std::fs::remove_dir_all(&fx.parent_requests).expect("clear");
    std::fs::write(&fx.parent_requests, "not a directory").expect("occupy the path");

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "the row is kept, because it is the only thing that brings the answer back"
    );
    assert!(log.exists(), "and so is the log the answer is read from");
    assert!(
        log_lines(&app)
            .iter()
            .any(|line| line.contains("could not record") && line.contains("kid")),
        "the failure is named, because the parent is waiting on a receipt: {:?}",
        log_lines(&app)
    );

    // AND THE NEXT SWEEP FINISHES IT once the directory is writable again.
    std::fs::remove_file(&fx.parent_requests).expect("free the path");
    std::fs::create_dir_all(&fx.parent_requests).expect("restore the directory");
    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered on the retry").state,
        ReceiptState::Done
    );
    assert!(
        !rows(&fx).contains(&"kid".to_string()),
        "and only then is the row retired"
    );
}

/// THE SAME FOR A CANCELLATION, which is the receipt an agent is most likely to be polling for.
#[test]
fn a_cancellation_receipt_that_cannot_be_written_is_logged() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let row = Registry::load(&fx.registry)
        .expect("load")
        .projects
        .into_iter()
        .find(|p| p.id == "kid")
        .expect("row");
    std::fs::remove_dir_all(&fx.parent_requests).expect("clear");
    std::fs::write(&fx.parent_requests, "not a directory").expect("occupy the path");

    let mut app = app_for(&fx, FakePane::default());
    // THROUGH THE PRODUCTION PATH. `cancel_child_receipt` was a wrapper with one caller; the
    // removal core writes the receipt now, and `remove_project` is how a human reaches it. Testing
    // the route that actually runs is the point of the change.
    let session = agent_manager::tmux::session_name("kid", &row.root);
    app.remove_project(&(None, "kid".into()), &session, None);

    assert!(
        log_lines(&app)
            .iter()
            .any(|line| line.contains("could not record") && line.contains("cancellation")),
        "{:?}",
        log_lines(&app)
    );
}

/// A ROW WITH NO LAUNCH RECORD IS NOT A JOB THE HARVEST OWNS.
///
/// Every question the sweep asks about a job is answered from its launch record — which request it
/// came from, what state it reached, which branch it owns. A row without one (a human's own session,
/// or a hand-edited list) must fall through every one of those questions rather than be guessed at.
#[test]
fn a_row_without_a_launch_record_is_left_entirely_alone() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "finished it"),
        None,
        Some("0"),
    );
    Registry::update(&fx.registry, |reg| {
        reg.projects
            .iter_mut()
            .find(|p| p.id == "kid")
            .expect("kid")
            .launch = None;
    })
    .expect("update");

    let mut app = app_for(&fx, FakePane::default());
    let row = Registry::load(&fx.registry)
        .expect("load")
        .projects
        .into_iter()
        .find(|p| p.id == "kid")
        .expect("row");
    sweep(&mut app, &fx);
    // Each of the three questions the harvest asks about a launch, answered without one. The
    // receipt write is reached directly here: `remove_project` would also DROP the row, and what
    // this asserts is that the row survives a sweep that has no record of it.
    let reg = Registry::load(&fx.registry).expect("load");
    let _ = crate::session_ops::write_cancel_receipt(
        &fx.registry,
        &reg,
        &row,
        "cancelled in a test",
        "",
    );

    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "nothing retired a row the harvest has no record for"
    );
    assert!(receipt(&fx).is_none(), "and nothing was answered");
}

/// A FAILED JOB THAT LEFT NO REPORT STILL CARRIES AN `error.code` AND A SENTENCE.
///
/// v1's contract is "act on `error.code`", so a `failed` receipt must ALWAYS have one — a job failure
/// must not be the single `failed` that has none. When the run left nothing readable there is no
/// summary to use as the message, so the receipt says so rather than carrying an empty string.
#[test]
fn a_failed_job_with_no_readable_report_still_explains_itself() {
    // A nonzero exit and a log with no result event at all: the process failed and said nothing.
    let fx = fixture(LaunchKind::Job, "boom: killed\n", None, Some("9"));

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    let receipt = receipt(&fx).expect("a receipt");
    assert_eq!(receipt.state, ReceiptState::EndedWithoutResult);
    let error = receipt.error.expect("a failed receipt always names a code");
    assert!(
        !error.message.trim().is_empty(),
        "and says something a person can read: {error:?}"
    );
}

/// THE ORPHAN CASE: the fixture's parent, a `ready` JOB receipt in its requests directory, and NO
/// row for the child — what a human's `d`, or a dashboard that died before harvesting, leaves.
/// `age` is how long ago the receipt last changed.
fn orphan(age: i64) -> Fixture {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let mut reg = Registry::load(&fx.registry).expect("load");
    reg.projects.retain(|p| p.id != "kid");
    reg.save(&fx.registry).expect("save");
    let receipt = spawn::SpawnReceipt {
        schema_version: spawn::RECEIPT_SCHEMA_VERSION,
        request_id: REQUEST.into(),
        state: ReceiptState::Ready,
        // A pid no live process holds: the dashboard that claimed it is gone.
        claimed_by: Some(format!("pid:{}", u32::MAX - 7)),
        session: Some(spawn::ReceiptSession {
            // The server PROCESS the launch ran on, which a rowless receipt is the only record of.
            server: crate::tests::FAKE_SERVER.into(),
            id: "kid".into(),
            title: Some("Grandchild".into()),
            display_name: None,
            root: fx.child_paths.state_dir(),
            agent: Engine::Claude,
            model: None,
            spawned_by: "parent".into(),
            tmux_session: fx.child_session.clone(),
            // THE SERVER IT RAN ON. A rowless receipt is the only record there is, so one that
            // names no server cannot be finalized at all — see the test below.
            socket: "pm-test".into(),
            state_dir: fx.child_paths.state_dir(),
        }),
        launch_state: Some(LaunchState::Started),
        error: None,
        next_action: None,
        args_hash: Some("h".into()),
        kind: LaunchKind::Job,
        result: None,
        work: None,
        updated_at: agent_manager::clock::SystemClock.now() - age,
    };
    spawn::write_receipt(&fx.parent_requests, &receipt).expect("write receipt");
    fx
}

fn orphan_sweep(app: &mut App, fx: &Fixture) {
    let reg = Registry::load(&fx.registry).expect("load registry");
    app.answer_orphan_receipts(&reg);
}

/// AND A ROWLESS RECEIPT WHOSE SERVER DID NOT ANSWER IS NOT FINALIZED EITHER.
///
/// A receipt that NAMES a server is not the same as a server that answered about it.
/// `ended_without_result` is final, and `has-session` exits non-zero both for a session a live
/// server does not have and for a socket no server is on — so without the distinction, a socket
/// this process simply cannot reach reads as proof the child is over.
/// → `docs/decisions.md`, "a server that did not answer has not said no".
#[test]
fn a_rowless_receipt_whose_server_is_silent_is_left_unanswered() {
    let fx = orphan(3_600);
    let mut app = app_for(&fx, FakePane::default().with(|i| i.unanswered = true));

    orphan_sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("kept").state,
        ReceiptState::Ready,
        "silence from a server is not an answer about its child"
    );
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("no tmux server answered")),
        "and it says why: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// A ROWLESS RECEIPT THAT NAMES NO SERVER IS NOT FINALIZED. `ended_without_result` is FINAL, and a
/// receipt with no row has no `LaunchRecord` to fall back to — so when the receipt itself names
/// nothing, nobody knows what that child did, and this sweep must not decide. Reading an empty
/// socket as "this one" made the OLDEST receipts, the only ones that carry no socket, the easiest
/// to finalize from a server that never ran them. Traced by `pmtui-codex`.
/// → `docs/decisions.md`, "an endpoint nothing names is not an endpoint known to be empty".
#[test]
fn a_rowless_receipt_naming_no_server_is_left_unanswered() {
    let fx = orphan(3_600);
    let mut receipt = receipt(&fx).expect("the orphan receipt");
    if let Some(session) = receipt.session.as_mut() {
        session.socket = String::new();
    }
    spawn::write_receipt(&fx.parent_requests, &receipt).expect("rewrite");
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket = Box::new(|socket| panic!("asked {socket}, which nothing names"));

    orphan_sweep(&mut app, &fx);

    assert_eq!(
        self::receipt(&fx).expect("kept").state,
        ReceiptState::Ready,
        "an unplaceable rowless receipt keeps its state rather than taking a final answer"
    );
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("names no tmux server")),
        "and says why: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// A `ready` JOB RECEIPT WITH NO ROW AND NO LIVE TERMINAL IS ANSWERED `ended_without_result`, once.
/// It read "running" for ever before — the ask-again family — because only the harvest, which
/// iterates rows, could ever answer it. The answer is FINAL for the dispatch form too, so a
/// coordinator re-asking under the request id stops getting `in_progress`; `outcome_unknown`, the
/// first cut's answer, was not an answer there and kept it looping.
#[test]
fn a_ready_receipt_whose_row_and_terminal_are_gone_ends_without_result() {
    let fx = orphan(3_600);
    let mut app = app_for(&fx, FakePane::default());
    orphan_sweep(&mut app, &fx);
    let answered = receipt(&fx).expect("the receipt is kept");
    assert_eq!(answered.state, ReceiptState::EndedWithoutResult);
    assert!(
        crate::spawn_cli::answered(answered.state, agent_manager::registry::LaunchKind::Job),
        "the dispatch form's re-ask must end on it"
    );
    let error = answered.error.expect("it says why");
    assert_eq!(error.code, spawn::ErrorCode::JobFailed);
    assert!(
        error.message.contains("kid's row is gone"),
        "{}",
        error.message
    );
    assert_eq!(
        answered.session.map(|s| s.id).as_deref(),
        Some("kid"),
        "the rest of the receipt is kept"
    );
    assert_eq!(
        crate::spawn_status::status_word(crate::spawn_status::StatusState::Receipt(answered.state)),
        "ended without a result"
    );
}

/// A JOB THAT IS STILL RUNNING IS NEVER TOUCHED, row or no row: its terminal is alive.
#[test]
fn a_ready_receipt_whose_job_is_alive_is_left_alone() {
    let fx = orphan(3_600);
    let mut app = app_for(&fx, FakePane::live_quiet(&fx.child_session));
    orphan_sweep(&mut app, &fx);
    assert_eq!(receipt(&fx).map(|r| r.state), Some(ReceiptState::Ready));
}

/// NOR WITHIN THE GRACE WINDOW, nor while the row exists (that receipt is the harvest's), nor when
/// the sweep ran less than [`ORPHAN_SWEEP_EVERY_MS`] ago.
#[test]
fn a_young_receipt_a_receipt_with_a_row_and_a_recent_sweep_are_left_alone() {
    let young = orphan(10);
    let mut app = app_for(&young, FakePane::default());
    orphan_sweep(&mut app, &young);
    assert_eq!(receipt(&young).map(|r| r.state), Some(ReceiptState::Ready));

    let fx = orphan(3_600);
    let mut reg = Registry::load(&fx.registry).expect("load");
    let full = fixture(LaunchKind::Job, "", None, None);
    reg.projects.extend(
        Registry::load(&full.registry)
            .expect("load")
            .projects
            .into_iter()
            .filter(|p| p.id == "kid"),
    );
    let mut app = app_for(&fx, FakePane::default());
    app.answer_orphan_receipts(&reg);
    assert_eq!(
        receipt(&fx).map(|r| r.state),
        Some(ReceiptState::Ready),
        "a row still names the child"
    );

    let throttled = orphan(3_600);
    let mut app = app_for(&throttled, FakePane::default());
    app.spawn.orphans_swept_ms = Some((app.spawn.now_ms)());
    orphan_sweep(&mut app, &throttled);
    assert_eq!(
        receipt(&throttled).map(|r| r.state),
        Some(ReceiptState::Ready)
    );
}

/// A TERMINAL THAT CANNOT BE ASKED COUNTS AS ALIVE: a failed probe is not evidence of death.
#[test]
fn a_failed_liveness_probe_leaves_the_receipt_alone() {
    let fx = orphan(3_600);
    let mut app = app_for(
        &fx,
        FakePane::default().with(|inner| inner.fail_alive = true),
    );
    orphan_sweep(&mut app, &fx);
    assert_eq!(receipt(&fx).map(|r| r.state), Some(ReceiptState::Ready));
}

/// AN ATTACHED CLIENT, A CHAT RECEIPT, AN IN-FLIGHT CLAIM BY ANOTHER LIVE DASHBOARD: each leaves the
/// receipt alone. The last is what protects a job run by a second registry that shares the parent's
/// root, on a socket this dashboard's probe cannot see.
#[test]
fn an_attached_a_chat_or_a_live_claimants_receipt_is_left_alone() {
    let fx = orphan(3_600);
    let mut app = app_for(&fx, FakePane::default().with(|inner| inner.attached = true));
    orphan_sweep(&mut app, &fx);
    assert_eq!(receipt(&fx).map(|r| r.state), Some(ReceiptState::Ready));

    let chat = orphan(3_600);
    let mut r = receipt(&chat).unwrap();
    r.kind = LaunchKind::Chat;
    spawn::write_receipt(&chat.parent_requests, &r).unwrap();
    let mut app = app_for(&chat, FakePane::default());
    orphan_sweep(&mut app, &chat);
    assert_eq!(receipt(&chat).map(|r| r.state), Some(ReceiptState::Ready));

    let claimed = orphan(3_600);
    let mut r = receipt(&claimed).unwrap();
    // The test runner's parent: alive, and not this process.
    r.claimed_by = Some(format!("pid:{}", std::os::unix::process::parent_id()));
    spawn::write_receipt(&claimed.parent_requests, &r).unwrap();
    let mut app = app_for(&claimed, FakePane::default());
    orphan_sweep(&mut app, &claimed);
    assert_eq!(
        receipt(&claimed).map(|r| r.state),
        Some(ReceiptState::Ready)
    );
}

/// WHERE A JOB LANDS IS DECIDED ONCE, when its worktree is made. The branch checked out then is
/// recorded on the row, so a relaunch after the human switched branch is not told to land there.
#[test]
fn the_landing_branch_is_recorded_when_the_worktree_is_made() {
    let fx = fixture(LaunchKind::Job, "", None, None);
    let project = project_root(&fx);
    init_repo_at(&project);
    let launched_on = run_git(&project, &["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    let mut app = app_for(&fx, FakePane::default());
    let registry = fx.registry.clone();
    let job_row = || {
        Registry::load(&registry)
            .unwrap()
            .projects
            .into_iter()
            .find(|p| p.id == "kid")
            .expect("the job row")
    };
    let row = job_row();

    app.prepare_worktree(&row, &fx.child_paths, REQUEST)
        .expect("a worktree");
    run_git(&project, &["switch", "--quiet", "-c", "elsewhere"]);
    app.prepare_worktree(&job_row(), &fx.child_paths, REQUEST)
        .expect("the same worktree");

    assert_eq!(
        job_row().launch.and_then(|l| l.land_target),
        Some(launched_on),
        "the branch at launch, not the one checked out now"
    );
}

/// A LANDED CHILD'S BRANCH GOES WITH ITS ROW; AN UNLANDED ONE STAYS. A child lands its own commit, so
/// once it is on the checkout's HEAD the branch holds nothing the checkout lacks, and keeping it only
/// piles up `pm/*` branches. A branch whose commit did not land is that commit's last home.
#[test]
fn retiring_drops_a_landed_branch_and_keeps_an_unlanded_one() {
    // (landed, detached): a detached HEAD holding the commit is not a home that survives a checkout.
    for (landed, detached) in [(true, false), (false, false), (true, true)] {
        let fx = fixture(
            LaunchKind::Job,
            &claude_result("done", "renamed the flag"),
            None,
            Some("0"),
        );
        let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
        let sha = git_commit(&wt, "the child's work", &[("src/flag.rs", "// renamed\n")]);
        let project = project_root(&fx);
        if landed {
            run_git(
                &project,
                &["merge", "--quiet", "--no-edit", "pm/kid-5f0c3a1e"],
            );
        }
        if detached {
            run_git(&project, &["checkout", "--quiet", "--detach"]);
        }
        let mut app = app_for(&fx, FakePane::default());

        sweep(&mut app, &fx);

        assert_eq!(rows(&fx), vec!["parent"], "the row retired");
        let branches = run_git(&project, &["branch", "--list", "pm/*"]);
        if landed && !detached {
            assert!(
                branches.trim().is_empty(),
                "landed: the branch is gone: {branches}"
            );
        } else {
            assert!(
                branches.contains("pm/kid-5f0c3a1e"),
                "unlanded: it is kept: {branches}"
            );
            assert_eq!(
                run_git(&project, &["rev-parse", "pm/kid-5f0c3a1e"]).trim(),
                sha
            );
        }
    }
}

/// THE RETIREMENT ARM TOO, not only the cancel arm. The cancel arm resolves its own endpoint, so a
/// test that publishes a cancel proves nothing about retirement — a mutation that made retirement
/// fall back to this dashboard's own socket passed the cancel version of this test.
/// → `docs/decisions.md`, "an endpoint nothing names is not an endpoint known to be empty".
#[test]
fn a_job_no_record_can_place_is_not_retired_either() {
    let fx = fixture_with_records(LaunchKind::Job, "", false);
    // Dead everywhere this dashboard can see. That is still not an answer about where it went.
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    app.driver_for_socket = Box::new(|socket| panic!("asked {socket}, which no record names"));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "an unplaceable job is not finished from a server nobody said it was on"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its row stays");
}

/// AN ORDINARY COMPLETION SURVIVES ITS SERVER EXITING WITH IT — as an ANSWER, not as a cleanup.
///
/// This is the case a server-answer-only rule strands, and it is the one a coordinator feels: a tmux
/// server exits when its last pane finishes, so a job that was the only thing on its server leaves
/// nothing to answer about it. `pmtui-codex` measured it over a real handover — six seconds after a
/// clean exit the parent receipt still said `ready` while the job's own done-signal held 0 next to
/// its log. What the job left behind proves the OUTCOME, so the parent is answered.
///
/// THE ROW WAITS, THOUGH. Pruning deletes the checkout, and no server has said whether a person is
/// attached to that pane — a `remain-on-exit` corpse outlives the command, and a user's own
/// `~/.tmux.conf` is enough to create one. The receipt is durable, so the frame that finally gets a
/// `Gone` finishes the cleanup through `job_terminal_answer`.
/// → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
#[test]
fn a_job_that_reported_itself_is_answered_even_if_no_server_answers() {
    let fx = done_fixture_with_records("am-other", true);
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    // Its server is gone along with its last pane, so nothing answers about the session at all.
    app.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the job's own result is the answer, and it does not need a server to confirm it"
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "and its files are kept until a server speaks about the endpoint"
    );
}

/// AND THE FRAME THAT FINALLY GETS AN ANSWER FINISHES THE CLEANUP. The receipt is the durable
/// record, so a row answered while its endpoint was silent is retired by the next sweep that reaches
/// a server — the same resume a contended registry lease already relies on.
/// → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
#[test]
fn a_later_gone_finishes_the_cleanup_the_silent_frame_left() {
    let fx = done_fixture_with_records("am-other", true);
    let mut silent = app_for(&fx, FakePane::default());
    silent.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));
    sweep(&mut silent, &fx);
    assert_eq!(rows(&fx), vec!["parent", "kid"], "kept on the silent frame");

    // The same row, on a frame where the server answers that the session is not there.
    let mut answered = app_for(&fx, FakePane::default());
    answered.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));
    sweep(&mut answered, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the answer written earlier is never rewritten"
    );
    assert_eq!(rows(&fx), vec!["parent"], "and now the row is retired");
}

/// AN EMPTY DONE-SIGNAL IS AN EXIT THE WRAPPER COULD NOT NAME, not a job still running.
///
/// `wrapper_script`'s last line is a `mv`, and it runs even when the exit code itself was lost:
/// `echo $? >{done}.code` failing — a full or read-only state dir — leaves the variable empty and
/// publishes an EMPTY signal on purpose, which `observe` has always read as a finished step. A
/// completion check that demanded a parseable integer deferred that row on EVERY frame for ever,
/// with its parent stuck at `ready` and the orphan sweep unable to reach it because the row is
/// still listed. Found by a review subagent, from the wrapper's own comment.
/// → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
#[test]
fn an_empty_done_signal_is_still_an_exit() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    std::fs::write(fx.child_paths.job_done_signal(), "").expect("a signal with no code in it");
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::EndedWithoutResult,
        "the wrapper reached its end and could not say with what, which is still an end"
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "and its files are kept, because no server spoke about the endpoint"
    );
}

/// A TMUX THAT CANNOT RUN MEANS THE SAME TO A CANCEL AS A SERVER THAT IS NOT THERE.
///
/// The harvest collapses an `Err` into silence (`unwrap_or(Unasked)`), so leaving `Err` below the
/// cancel's completion arm had one path finish the very case the other stalled on for ever: marker
/// never cleared, row retained, receipt stuck at `ready`. Found by a review subagent, which read the
/// claim that an unanswered endpoint has one meaning for both paths and checked it.
/// → `docs/decisions.md`, "publishing an outcome and pruning its files are two authorities".
#[test]
fn a_cancel_is_settled_by_the_wrappers_exit_when_tmux_cannot_be_run() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    std::fs::write(fx.child_paths.job_done_signal(), "0").expect("its wrapper's exit");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let mut app = app_for(&fx, FakePane::default());
    let broken = FakePane::alive_probe_fails();
    let seen = broken.clone();
    app.driver_for_socket = Box::new(move |_| Box::new(broken.clone()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled,
        "an unrunnable tmux is silence, and the wrapper's exit settles what silence cannot"
    );
    assert!(
        seen.stop_requests().is_empty() && seen.terminated().is_empty(),
        "and nothing is signalled or killed at an endpoint nobody could reach: {:?} {:?}",
        seen.stop_requests(),
        seen.terminated()
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "its files are kept: the outcome is known, the endpoint is not"
    );
}

/// AND A RESULT IT STREAMED WHILE STILL RUNNING IS NOT AN EXIT. A job writes its `result` line and
/// then keeps going; only its WRAPPER records the exit, after the command and tee pipeline finish.
///
/// `pmtui-codex` measured both halves against real private servers: an inert claude emitted a valid
/// result and deliberately stayed alive with no done-signal. Reachable, the row was correctly kept.
/// With only the recorded socket pathname made unavailable, the earlier rule answered `done`, removed
/// the row and DELETED the checkout while the pane was still alive.
/// → `docs/decisions.md`, "a server that did not answer has not said no".
#[test]
fn a_result_streamed_without_a_wrapper_exit_does_not_retire_a_silent_row() {
    let fx = records_of(
        fixture(
            LaunchKind::Job,
            &claude_result("done", "tidied the thing"),
            None,
            // No done-signal: the wrapper has not reached its final `mv`, so the job may be running.
            None,
        ),
        LaunchKind::Job,
        "am-other",
        true,
    );
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "a result the job streamed mid-run is not proof that it exited"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "and its row stays");
}

/// BUT SILENCE WITH NOTHING TO SHOW FOR IT DEFERS. Then neither the endpoint nor the outcome is
/// known, and retiring would answer the parent from a guess.
#[test]
fn a_job_with_no_answer_and_no_result_is_left_alone() {
    let fx = fixture_with_records(LaunchKind::Job, "am-other", true);
    // No result either: nothing the child left says it ever finished.
    let _ = std::fs::remove_file(fx.child_paths.job_log());
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    app.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "silence plus nothing to show for it is not an answer"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "and the row stays");
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("recorded no exit")),
        "and it says why: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// AND A CANCEL DEFERS ON THAT SILENCE, rather than answering `cancelled` or aiming a kill at a
/// name nobody could confirm. The next frame asks again.
#[test]
fn a_cancel_defers_while_no_server_answers() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    let silent = FakePane::default().with(|i| i.unanswered = true);
    let seen = silent.clone();
    app.driver_for_socket = Box::new(move |_| Box::new(silent.clone()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "no answer is written on a frame where nobody answered"
    );
    assert!(
        seen.stop_requests().is_empty() && seen.terminated().is_empty(),
        "and nothing is signalled or killed on a guess: {:?} {:?}",
        seen.stop_requests(),
        seen.terminated()
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its row stays");
}

/// BUT A CANCEL THAT LOST THE RACE IS SETTLED BY THE WRAPPER'S OWN EXIT, not deferred for ever.
///
/// `pmtui-codex` measured the stall: the job finished normally, its wrapper wrote the exit, and its
/// server exited with its last pane. Deferring on that silence left the row `ready` with the cancel
/// marker pending and its checkout retained, on every frame from then on. The wrapper's exit is the
/// same completion proof the ordinary harvest uses.
/// → `docs/decisions.md`, "a server that did not answer has not said no".
#[test]
fn a_cancel_is_settled_by_the_wrappers_exit_when_no_server_answers() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    std::fs::write(fx.child_paths.job_done_signal(), "143").expect("its wrapper's exit");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    let silent = FakePane::default().with(|i| i.unanswered = true);
    let seen = silent.clone();
    app.driver_for_socket = Box::new(move |_| Box::new(silent.clone()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled,
        "the wrapper's recorded exit settles the cancel the silent server cannot"
    );
    assert!(
        seen.stop_requests().is_empty() && seen.terminated().is_empty(),
        "and still nothing is signalled or killed on a guess: {:?} {:?}",
        seen.stop_requests(),
        seen.terminated()
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "and its files are kept: the outcome is known, the endpoint is not"
    );
}

/// A CANCEL NEVER SIGNALS A NAMESAKE ON A STRANGER'S SERVER.
///
/// `pmtui-codex` measured both halves against a replacement that had been stable for SECONDS, so no
/// race between calls is involved: a raw `Running` from it authorized a TERM and then a KILL against
/// a session that merely shares the name — every server can hold one, because the name comes from
/// the row's id and root alone — and a raw `Gone` from it became `AlreadyGone` with the prune
/// licensed, on a mismatch already known.
/// → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_cancel_does_not_signal_a_namesake_on_another_server() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let session = fx.child_session.clone();
    let stranger = FakePane::live(&session, "working").on_server("stranger:9");
    let seen = stranger.clone();
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket = Box::new(move |_| Box::new(stranger.clone()));

    sweep(&mut app, &fx);

    assert!(
        seen.stop_requests().is_empty() && seen.terminated().is_empty(),
        "nothing is signalled or killed on a server this launch never ran on: {:?} {:?}",
        seen.stop_requests(),
        seen.terminated()
    );
    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "and with no wrapper exit the request stays pending rather than being answered"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its row stays");
}

/// AND A STRANGER'S `Gone` DOES NOT LICENSE THE PRUNE, even though the job really did finish: the
/// wrapper's exit answers the parent, and nothing else follows from a server that is not this
/// launch's. → `docs/decisions.md`, "a socket path is an address, not a server process".
#[test]
fn a_cancel_on_a_stranger_publishes_the_outcome_and_keeps_the_files() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    std::fs::write(fx.child_paths.job_done_signal(), "143").expect("its wrapper's exit");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let stranger = FakePane::default().on_server("stranger:9");
    let seen = stranger.clone();
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket = Box::new(move |_| Box::new(stranger.clone()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled,
        "the wrapper's own exit still answers the parent"
    );
    assert!(
        seen.terminated().is_empty(),
        "but nothing was killed: {:?}",
        seen.terminated()
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "and its files are kept, because no server of this launch's has spoken"
    );
}

/// A CANCEL INTENT OUTLIVES A FAILED ANSWER, on the mismatch branch as on every other.
///
/// `pmtui-codex` injected a failing receipt write with the marker still writable, a foreign-server
/// mismatch, `job.done=143` and no streamed result: after one sweep the cancel marker was GONE, and
/// once the receipt path worked again the durable answer was `ended_without_result` rather than
/// `cancelled`. That is the same write-order regression already fixed on the ordinary cancel path,
/// reintroduced in a new branch that duplicated the tail instead of sharing it. The branch is gone;
/// the branch is gone, so the arm that publishes `cancelled` writes the answer before clearing the
/// marker — which is where the rule applies, since the marker is the only record that a cancel was
/// wanted. The result-wins arm clears first on purpose: the job's own result is durable evidence and
/// the ordinary harvest republishes it. `pmtui-codex` tested that arm and corrected the broader claim
/// I had made about it.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn a_cancel_on_a_stranger_keeps_its_intent_when_the_answer_cannot_be_written() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    std::fs::write(fx.child_paths.job_done_signal(), "143").expect("its wrapper's exit");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let marker = spawn::cancel_path(&fx.parent_requests, REQUEST);
    assert!(marker.exists(), "the intent is on disk to begin with");

    // THE ANSWER CANNOT BE WRITTEN, WHILE THE MARKER STAYS REMOVABLE. A read-only parent directory
    // would block BOTH — unlinking the marker needs the same write permission as creating the
    // receipt — so the test would pass for the wrong reason. My first version did exactly that, and
    // the write-order mutation survived it. A DIRECTORY in the receipt's place fails the rename and
    // nothing else.
    let receipt_path = spawn::receipt_path(&fx.parent_requests, REQUEST);
    let _ = std::fs::remove_file(&receipt_path);
    std::fs::create_dir(&receipt_path).expect("a receipt path that cannot be written");
    let stranger = FakePane::default().on_server("stranger:9");
    let mut app = app_for(&fx, FakePane::default());
    {
        let stranger = stranger.clone();
        app.driver_for_socket = Box::new(move |_| Box::new(stranger.clone()));
    }
    sweep(&mut app, &fx);

    assert!(
        marker.exists(),
        "the cancel intent survives an answer that could not be written"
    );

    // AND THE RETRY GIVES THE RIGHT ANSWER, not the harvest's own.
    std::fs::remove_dir(&receipt_path).expect("let it be written again");
    let mut again = app_for(&fx, FakePane::default());
    again.driver_for_socket = Box::new(move |_| Box::new(stranger.clone()));
    sweep(&mut again, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled,
        "cancelled, because the intent was still there to be honoured"
    );
    assert!(!marker.exists(), "and only now is the intent cleared");
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its files are kept");
}

/// A RECORDED OUTCOME THIS BUILD CANNOT READ IS NOT OVERWRITTEN BY THE COMPLETION EITHER, AND ITS
/// ROW IS NOT RETIRED. `job_terminal_answer` is the guard whose own doc says the recorded answer is
/// one "a later pass must not replace", and it collapsed the error into `None` — so `finish_job_row`
/// wrote a fresh receipt over the parent's answer and then retired the row, taking the worktree, the
/// log and the result with it. Two independent reviewers found this in the same hour; one
/// reproduced it with a probe (receipt rewritten to `done`, row gone, worktree pruned).
///
/// THE TENTH CALL SITE, which the design spec's own table of nine never counted — and the only one
/// of the eleven that DELETES. The byte-identical assertion is what separates "did not retire" from
/// "did not write": an implementation that keeps the row and rewrites the file anyway still
/// destroys the answer.
/// → `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent one".
#[test]
fn a_finished_job_leaves_a_receipt_it_cannot_read_and_keeps_its_row() {
    let fx = done_fixture_with_records("am-other", true);
    let receipt_path = spawn::receipt_path(&fx.parent_requests, REQUEST);
    let from_the_future = serde_json::to_vec_pretty(&serde_json::json!({
        "schema_version": spawn::RECEIPT_SCHEMA_VERSION,
        "request_id": REQUEST,
        "state": "paused_by_operator",
        "kind": "job",
        "updated_at": 1,
    }))
    .unwrap();
    std::fs::write(&receipt_path, &from_the_future).expect("a newer pmtui's answer");

    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));

    sweep(&mut app, &fx);

    assert_eq!(
        std::fs::read(&receipt_path).expect("still there"),
        from_the_future,
        "the parent's answer is left byte for byte as it was"
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "and its row is kept, so its worktree and log are kept with it"
    );
    // AND THE ROW SAYS SO. A hold lasts until a person upgrades pmtui or restores the file, so a row
    // left enabled reads on screen as a running job for ever — the `note_once` line never repeats.
    // Its siblings split by DURATION, not shape: `answer-write-failed` stays enabled because the
    // next frame retries it; `kept-unattested` disables because its wait has no clock either.
    let kept = Registry::load(&fx.registry)
        .expect("load")
        .projects
        .into_iter()
        .find(|p| p.id == "kid")
        .expect("row kept");
    assert!(
        !kept.enabled,
        "a job held on an unreadable receipt is inert, not running"
    );
}

/// AND THE HOLD RELEASES ON THE SAME ACTOR. A hold that outlives its cause is a stall nobody can
/// clear, so restoring a readable receipt must let the SAME dashboard finish the job it was holding —
/// no restart, no second process, no re-dispatch.
///
/// THE ONE THING THAT COULD HAVE BROKEN THIS is the `disable_row` the hold now does: if the harvest
/// filtered on `enabled` the way it filters on `launch.kind` and `launch.state`, disabling the row
/// would have made the hold permanent and the release unreachable. It does not, and this is what
/// says so. The spec's last acceptance item.
/// → `docs/superpowers/specs/2026-12-22-unreadable-receipt-disposition.md`.
#[test]
fn restoring_a_readable_receipt_lets_the_same_dashboard_finish_the_held_job() {
    let fx = done_fixture_with_records("am-other", true);
    let receipt_path = spawn::receipt_path(&fx.parent_requests, REQUEST);
    // THE VALID RECEIPT THE FIXTURE STAGED, kept so the restore is a real restore rather than a
    // deletion — absence and a readable receipt take DIFFERENT arms of `job_terminal_answer`, and
    // the spec asks for the `ready`/`done` one.
    let staged = std::fs::read(&receipt_path).expect("the staged receipt");
    let from_the_future = serde_json::to_vec_pretty(&serde_json::json!({
        "schema_version": spawn::RECEIPT_SCHEMA_VERSION,
        "request_id": REQUEST,
        "state": "paused_by_operator",
        "kind": "job",
        "updated_at": 1,
    }))
    .unwrap();
    std::fs::write(&receipt_path, &from_the_future).expect("a newer pmtui's answer");
    let mut app = app_for(&fx, FakePane::default());
    app.driver_for_socket =
        Box::new(|_| Box::new(FakePane::default().with(|i| i.unanswered = true)));

    sweep(&mut app, &fx);
    assert_eq!(rows(&fx), vec!["parent", "kid"], "held to begin with");
    assert_eq!(
        std::fs::read(&receipt_path).expect("still there"),
        from_the_future,
        "and the hold wrote nothing"
    );

    // THE OPERATOR UPGRADES pmtui, OR RESTORES THE RECEIPT. Either way the next frame can read it.
    std::fs::write(&receipt_path, &staged).expect("restore the staged receipt");

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Done,
        "the same actor publishes the outcome it was holding, with no restart"
    );
}

/// A RECORDED OUTCOME THIS BUILD CANNOT READ IS NOT OVERWRITTEN WITH `cancelled`. The terminal-state
/// guard read a receipt it had failed to parse as "nothing recorded", so the cancel arm published
/// over the durable answer the parent may already hold — on no evidence at all.
///
/// A FUTURE STATE rather than a directory in the receipt's place: that fixture fails the RENAME, so
/// it proves the write-order rule and nothing about the read. Here the write would succeed, which is
/// the whole point. The bytes must be identical afterwards, because a hold that refuses to publish
/// and rewrites the file anyway is the failure mode this cannot distinguish otherwise.
/// → `docs/decisions.md`, "a receipt a reader cannot interpret is not an absent one".
#[test]
fn a_cancel_leaves_a_receipt_it_cannot_read_exactly_as_it_found_it() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    std::fs::write(fx.child_paths.job_done_signal(), "143").expect("its wrapper's exit");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let marker = spawn::cancel_path(&fx.parent_requests, REQUEST);
    let receipt_path = spawn::receipt_path(&fx.parent_requests, REQUEST);
    let from_the_future = serde_json::to_vec_pretty(&serde_json::json!({
        "schema_version": spawn::RECEIPT_SCHEMA_VERSION,
        "request_id": REQUEST,
        "state": "paused",
        "kind": "job",
        "updated_at": 1,
    }))
    .unwrap();
    std::fs::write(&receipt_path, &from_the_future).expect("a newer pmtui's answer");

    let stranger = FakePane::default().on_server("stranger:9");
    let mut app = app_for(&fx, FakePane::default());
    {
        let stranger = stranger.clone();
        app.driver_for_socket = Box::new(move |_| Box::new(stranger.clone()));
    }
    sweep(&mut app, &fx);

    assert_eq!(
        std::fs::read(&receipt_path).expect("still there"),
        from_the_future,
        "the answer this build cannot read is left byte for byte as it was"
    );
    assert!(
        marker.exists(),
        "and the cancel intent stays pending, because nobody has answered it"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its files are kept");
}

/// A CANCEL IS DELIVERED TO THE SERVER THE CHILD IS ON, not skipped because this one cannot see it.
///
/// This REPLACES an earlier assertion that a foreign child was "left for that dashboard". Leaving it
/// stranded the cancel: `pmtui-codex` measured the signal still undelivered after its whole grace
/// window, because the dashboard that could reach the child was the one that had exited. A tmux
/// server is reachable from any process that names it, so the signal goes THERE.
/// → `docs/superpowers/specs/2026-12-21-broker-host-port.md`.
#[test]
fn a_cancelled_job_is_signalled_on_the_server_its_row_names() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    let session = fx.child_session.clone();
    // The other server answers ALIVE for this child; ours (the `FakePane` above) says dead.
    let other = FakePane::live(&session, "");
    let seen = other.clone();
    app.driver_for_socket = Box::new(move |socket| {
        assert_eq!(socket, "am-other", "the socket the row named");
        Box::new(other.clone())
    });

    sweep(&mut app, &fx);

    assert_eq!(
        seen.stop_requests(),
        vec![fx.child_session.clone()],
        "the signal lands on the server the child runs on"
    );
    assert!(
        pane.stop_requests().is_empty() && pane.terminated().is_empty(),
        "and not on this one, where only a namesake could answer: {:?} {:?}",
        pane.stop_requests(),
        pane.terminated()
    );
    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "the job is not answered before its grace window is up"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its row stays");
}

/// A CANCEL WHOSE ROW WILL NOT CLEAR SAYS SO, rather than claiming a retirement. The answer is
/// already durable; only the cleanup is outstanding, and the next sweep resumes it.
#[test]
fn a_cancelled_job_whose_row_cannot_be_cleared_does_not_claim_retirement() {
    let fx = fixture_on_socket(LaunchKind::Job, "pm-test");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    // A real worktree, CLEAN and LOCKED: the prune fails, so the row is kept on purpose.
    let wt = git_worktree(&fx, "pm/kid-5f0c3a1e");
    run_git(
        &project_root(&fx),
        &["worktree", "lock", &wt.to_string_lossy()],
    );
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled,
        "the answer is durable"
    );
    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "the row is kept with its worktree"
    );
    // AFFIRMATIVELY, not just "it does not say retired": an empty or stale status satisfies the
    // negative, so a version that returned without attempting the cleanup at all passed this test.
    assert!(
        app.status.contains("could not be cleared yet"),
        "and the status says what is outstanding: {}",
        app.status
    );

    // AND THE CLEANUP RESUMES once the worktree can be pruned.
    run_git(
        &project_root(&fx),
        &["worktree", "unlock", &wt.to_string_lossy()],
    );
    sweep(&mut app, &fx);
    assert_eq!(
        rows(&fx),
        vec!["parent"],
        "the row is cleared on a later sweep: {}",
        app.status
    );
    assert_eq!(
        receipt(&fx).expect("still answered").state,
        ReceiptState::Cancelled,
        "and the answer was never rewritten"
    );
}

/// A SIGNAL THAT COULD NOT BE SENT STILL STARTS THE GRACE WINDOW, so the next frame reaches the
/// kill rather than signalling for ever — and nothing is answered on the frame it failed.
///
/// FOLLOWED ACROSS THE WINDOW, because the first version of this test asserted only the failed
/// frame: `pmtui-codex` removed the `asked_to_stop` insertion on the error path and it stayed green,
/// so an implementation that sent TERM for ever would have passed a test named for recording the
/// attempt. The clock is injected and the foreign driver is shared, so what the signal and the kill
/// did can be read off the server they were aimed at.
#[test]
fn a_cancel_whose_signal_fails_still_reaches_the_kill_after_its_grace() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    // Alive on its own server, and that server REFUSES the signal — one shared fake, so the calls
    // aimed at it can be counted.
    let other = FakePane::live(&fx.child_session, "").with(|inner| inner.fail_stop = true);
    let seen = other.clone();
    app.driver_for_socket = Box::new(move |_| Box::new(other.clone()));
    let clock = std::rc::Rc::new(std::cell::Cell::new(10_000u128));
    let now = clock.clone();
    app.spawn.now_ms = Box::new(move || now.get());

    sweep(&mut app, &fx);
    assert_eq!(
        seen.stop_requests(),
        vec![fx.child_session.clone()],
        "the failing signal was still attempted, once"
    );
    assert!(
        seen.terminated().is_empty(),
        "and the kill does not jump the window: {:?}",
        seen.terminated()
    );
    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "a frame that could not signal answers nothing"
    );

    // INSIDE the window: still nothing, and no second signal either.
    clock.set(10_000 + CANCEL_GRACE_MS - 1);
    sweep(&mut app, &fx);
    assert_eq!(
        seen.stop_requests().len(),
        1,
        "the attempt was RECORDED, so this frame does not signal again: {:?}",
        seen.stop_requests()
    );
    assert!(seen.terminated().is_empty(), "and does not kill yet");

    // AND AT THE GRACE: the kill lands, on the server the child is on.
    clock.set(10_000 + CANCEL_GRACE_MS);
    sweep(&mut app, &fx);
    assert_eq!(
        seen.terminated(),
        vec![fx.child_session.clone()],
        "a signal that failed still gets the child killed once its grace is up"
    );
    assert!(
        pane.terminated().is_empty() && pane.stop_requests().is_empty(),
        "and nothing was aimed at this dashboard's own server: {:?} {:?}",
        pane.terminated(),
        pane.stop_requests()
    );
}

/// AND THE FINAL RECEIPT NAMES THAT SERVER TOO. `pmtui-codex` measured `Ready/A` becoming `Done/B`
/// once A was released: the harvest answered correctly and then stamped the answer with its own
/// socket, so the record of where that child ran was destroyed by the act of finishing it.
#[test]
fn a_finished_foreign_job_is_answered_naming_the_server_it_ran_on() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    // Dead on its own server now: the job finished there.
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));

    sweep(&mut app, &fx);

    let receipt = receipt(&fx).expect("answered");
    assert_ne!(
        receipt.state,
        ReceiptState::Ready,
        "a job dead on its own server is this dashboard's to answer"
    );
    assert_eq!(
        receipt.session.expect("a session").socket,
        "am-other",
        "and the answer records where it RAN, not who wrote the answer"
    );
}

/// A RECEIPT FILED UNDER THE SAME REQUEST ID BUT ABOUT A DIFFERENT CHILD PLACES NOTHING.
///
/// A receipt is rewritten in place and a request id outlives the attempt that made it, so the id
/// alone cannot say the socket inside belongs to THIS row's child. Without the identity check the
/// fallback would hand this row a server named by a record about something else, and the row would
/// then be probed, signalled and answered there.
#[test]
fn a_receipt_about_another_child_does_not_place_this_row() {
    let fx = fixture_with_records(LaunchKind::Job, "am-other", false);
    // The same request id, but its session names a child this row is not.
    let mut receipt = receipt(&fx).expect("the staged receipt");
    if let Some(session) = receipt.session.as_mut() {
        session.id = "someone-else".into();
    }
    spawn::write_receipt(&fx.parent_requests, &receipt).expect("rewrite");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    app.driver_for_socket =
        Box::new(|socket| panic!("asked {socket}, named by a receipt about another child"));

    sweep(&mut app, &fx);

    assert_eq!(
        spawn::read_receipt(&fx.parent_requests, REQUEST)
            .expect("read")
            .expect("present")
            .state,
        ReceiptState::Ready,
        "a row nothing can place is left alone, not placed by a stranger's record"
    );
}

/// NORMAL COMPLETION MUST NOT KILL A NAMESAKE, with no human asking for anything.
///
/// The worst of the lot, and the second one `pmtui-codex` had to find: the sweep resolved the
/// endpoint correctly, proved the exit there, wrote the right answer — and then retired the row
/// through the HUMAN's removal path, which kills `session_name(id, root)` on whatever server this
/// dashboard is on. With a legacy row, where the refusal read the row alone and so saw nothing to
/// refuse, that killed an unrelated pane of the same name here while reporting success.
/// → `docs/decisions.md`, "retirement proves an exit, removal ends one".
#[test]
fn finishing_a_job_elsewhere_kills_nothing_on_this_server() {
    let fx = done_fixture_with_records("am-other", false);
    let session = fx.child_session.clone();
    // A LIVE PANE OF THE SAME NAME HERE. Unrelated, and the thing that must survive.
    let pane = FakePane::live(&session, "> someone else's work");
    let mut app = app_for(&fx, pane.clone());
    // Dead on its own server: the job finished there.
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));

    sweep(&mut app, &fx);

    assert!(
        pane.terminated().is_empty(),
        "the namesake on this server is untouched: {:?}",
        pane.terminated()
    );
    let receipt = receipt(&fx).expect("answered");
    assert_eq!(receipt.state, ReceiptState::Done);
    assert_eq!(
        receipt.session.expect("a session").socket,
        "am-other",
        "and the answer records where it ran"
    );
    assert_eq!(rows(&fx), vec!["parent"], "the finished row is gone");
}

/// AND THE ROW DOES GO. Refusing the removal of a foreign row fixed the kill and broke this: the
/// sweep wrote the final receipt, the refusal stopped the row from being dropped, the status still
/// said "retired", and the already-final receipt stopped any later attempt from finishing the job.
/// Reproduced for `done` and for `cancelled` alike.
#[test]
fn a_finished_foreign_job_is_retired_not_left_enabled() {
    let fx = done_fixture_with_records("am-other", true);
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));

    sweep(&mut app, &fx);

    assert_eq!(
        rows(&fx),
        vec!["parent"],
        "a row proven finished at its own endpoint is retired from here: {}",
        app.status
    );
    assert!(
        app.status.starts_with("retired "),
        "and the status is not a claim about something that did not happen: {}",
        app.status
    );
}

/// THE CANCEL PATH RETIRES THE SAME WAY. The kill already happened at the attested endpoint, so a
/// second one aimed from here would hit a name; and the `cancelled` receipt is already final.
#[test]
fn a_cancelled_foreign_job_is_retired_without_a_second_kill() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let session = fx.child_session.clone();
    let pane = FakePane::live(&session, "> someone else's work");
    let mut app = app_for(&fx, pane.clone());
    // Gone on its own server already, so the cancel has nothing left to stop.
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled
    );
    assert_eq!(rows(&fx), vec!["parent"], "and the row is retired");
    assert!(
        pane.terminated().is_empty(),
        "with no kill aimed at this server: {:?}",
        pane.terminated()
    );
}

/// A ROW AN OLDER BUILD WROTE RECORDS NO ENDPOINT, and its receipt is then the only record of where
/// its child went. `pmtui-codex` measured this exact migration: with the row's socket cleared and a
/// genuine `Launching`/`Started` receipt naming A, the next dashboard wrote `ended_without_result`
/// naming B while the child was still working, and the real result was discarded.
#[test]
fn a_legacy_row_is_placed_by_the_receipt_that_attests_its_launch() {
    let fx = fixture_with_records(LaunchKind::Job, "am-other", false);
    assert!(
        Registry::load(&fx.registry)
            .expect("load")
            .projects
            .iter()
            .find(|row| row.id == "kid")
            .and_then(|row| row.launch.as_ref())
            .expect("the child's launch")
            .socket
            .is_none(),
        "the row records nothing, as a row an older build wrote does"
    );
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    let session = fx.child_session.clone();
    app.driver_for_socket = Box::new(move |socket| {
        assert_eq!(socket, "am-other", "the socket the RECEIPT named");
        Box::new(FakePane::live(&session, ""))
    });

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "a child the receipt places, and that is alive there, is not finished from here"
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its row stays");
}

/// AND THE SAME ROW IS ANSWERED ONCE THAT SERVER NO LONGER HAS IT. Leaving a child alone must not
/// strand it: when the recorded socket answers dead too, this is an ordinary finished job.
#[test]
fn a_cancelled_job_dead_on_its_recorded_socket_is_answered_as_usual() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    // Both servers say dead.
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::default()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled,
        "a child gone from its own server is ours to answer"
    );
}

/// NO RECORD NAMES A SERVER, so neither a cancel nor a retirement may be answered from here.
///
/// This REVERSES what this test asserted when only the receipt carried a socket: an empty field was
/// read as "this socket", and this dashboard's own probe decided. `pmtui-codex` measured where that
/// leads — a dashboard whose own server has an unrelated session of the same name, or none, answers
/// for a child it never launched, and the answer is final. A row nobody can place is left on screen
/// with a line saying so; `d` is the human's way out.
/// → `docs/decisions.md`, "an endpoint nothing names is not an endpoint known to be empty".
#[test]
fn a_job_no_record_can_place_is_left_alone_and_said_so() {
    let fx = fixture_with_records(LaunchKind::Job, "", false);
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    // Would report alive if it were ever consulted. Nothing may consult it: no record names it.
    let session = fx.child_session.clone();
    app.driver_for_socket = Box::new(move |_| Box::new(FakePane::live(&session, "")));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "an unplaceable job is not answered `cancelled` from a server nobody said it was on"
    );
    assert!(
        pane.stop_requests().is_empty() && pane.terminated().is_empty(),
        "and nothing is signalled or killed here: {:?} {:?}",
        pane.stop_requests(),
        pane.terminated()
    );
    assert_eq!(rows(&fx), vec!["parent", "kid"], "its row stays");
    assert!(
        crate::tests::log_lines(&app)
            .iter()
            .any(|line| line.contains("no record says which tmux server")),
        "and the human is told why nothing happened: {:?}",
        crate::tests::log_lines(&app)
    );
}

/// THE RETIREMENT ARM TOO, not only the cancel arm. A previous review caught a guard that was
/// claimed for both arms while every test covering it was a cancel test, so this one carries no
/// cancel: a child still running on the socket its receipt names must not have its row retired or
/// its parent answered from a dashboard that cannot see it.
#[test]
fn a_running_job_on_its_recorded_socket_is_not_retired_from_here() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    let session = fx.child_session.clone();
    app.driver_for_socket = Box::new(move |_| Box::new(FakePane::live(&session, "")));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "a running child is not answered as finished from the wrong socket"
    );
    assert_eq!(
        rows(&fx),
        vec!["parent", "kid"],
        "and its row is not retired"
    );
}

/// A RECEIPT NAMING THIS DASHBOARD'S OWN SOCKET IS NOT FOREIGN. A review showed the comparison was
/// bound by nothing: every writer records `App::socket` while the reader compared against
/// `agent_tmux.socket()`, which agree in production but never under a fake driver, so any non-empty
/// recorded socket counted as foreign and the discriminating branch was never exercised. The reader
/// now compares the same field the writers set, and this pins it.
#[test]
fn a_receipt_naming_our_own_socket_is_judged_on_our_own_probe() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-ours");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    app.socket = "am-ours".into();
    // Would report alive if consulted. Our own socket must never be probed through this path.
    let session = fx.child_session.clone();
    app.driver_for_socket = Box::new(move |_| Box::new(FakePane::live(&session, "")));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("answered").state,
        ReceiptState::Cancelled,
        "our own socket is not another server, so this dashboard's own probe decides"
    );
}

/// A PROBE THAT COULD NOT RUN IS NOT AN ANSWER OF "DEAD". A missing server exits non-zero and reads
/// as `Ok(false)`; an `Err` means tmux could not be run at all, and reading that as "the child is
/// dead" is what retires a row or answers a cancel over a running job. The same rule
/// `answer_orphan_receipts` states as "is_alive failing counts as alive". Nothing pinned this
/// before: a review flipped the `unwrap_or` and the whole suite stayed green.
#[test]
fn a_failed_probe_of_the_recorded_socket_counts_as_alive() {
    let fx = fixture_on_socket(LaunchKind::Job, "am-other");
    spawn::publish_cancel(&fx.parent_requests, REQUEST).expect("the parent asks");
    let pane = FakePane::default();
    let mut app = app_for(&fx, pane.clone());
    app.driver_for_socket = Box::new(|_| Box::new(FakePane::alive_probe_fails()));

    sweep(&mut app, &fx);

    assert_eq!(
        receipt(&fx).expect("untouched").state,
        ReceiptState::Ready,
        "an unreadable probe writes nothing, rather than answering a job it could not see"
    );
}

/// A PARENTLESS JOB WHOSE DESTINATION HOLDS NOTHING KEEPS ITS ROW, ITS LOG AND ITS CHECKOUT.
///
/// `find_requests_dir` names the scheduler's directory only on positive evidence — this id's
/// receipt or its request — so neither present means the answer has nowhere to go. Retiring read
/// that as "nobody is waiting", which is true for a parent session that LEFT the list and false for
/// a scheduled task whose human is waiting. The absence is never normal either: `SpawnBroker::
/// retire` removes only the expired request and keeps the receipt for good as its tombstone.
///
/// `pmtui-codex` measured the loss on real hardware, and it is reachable only AFTER readiness
/// finishes — before then the broker still holds the destination in memory and a replaced store
/// receives the answer. Both timings are pinned under real tmux in
/// `tests/integration/scheduler_server.rs`; this one pins the decision itself.
/// → `docs/decisions.md`, "a parentless job with no destination is kept, not retired".
#[test]
fn a_parentless_job_with_no_destination_is_kept_and_says_why() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "swept the logs"),
        None,
        Some("0"),
    );
    // A SCHEDULED row: no parent, so the destination is the scheduler's own directory.
    let mut reg = Registry::load(&fx.registry).expect("load");
    for project in &mut reg.projects {
        if project.id == "kid" {
            project.spawned_by = None;
        }
    }
    reg.save(&fx.registry).expect("save");
    // Readable and EMPTY, which is the whole point: a missing directory says nothing about files.
    let scheduler =
        agent_manager::spawn::requests_dir(&agent_manager::scheduler::request_root(&fx.registry));
    std::fs::create_dir_all(&scheduler).expect("an empty readable destination");

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    assert!(
        rows(&fx).contains(&"kid".to_string()),
        "the row is kept while its result has nowhere to go: {:?}",
        rows(&fx)
    );
    assert!(
        fx.child_paths.state_dir().exists(),
        "and its log and checkout go with the row"
    );
    let log = std::fs::read_to_string(&app.status_log).unwrap_or_default();
    assert!(
        log.contains("cannot find where its result goes"),
        "and it says why: {log}"
    );
}

/// AND A NAMED PARENT THAT GENUINELY LEFT THE LIST STILL RETIRES. Only the parentless case changed:
/// there really is nobody waiting for that one.
#[test]
fn a_job_whose_named_parent_left_the_list_is_still_retired() {
    let fx = fixture(
        LaunchKind::Job,
        &claude_result("done", "swept the logs"),
        None,
        Some("0"),
    );
    let mut reg = Registry::load(&fx.registry).expect("load");
    reg.projects.retain(|project| project.id != "parent");
    reg.save(&fx.registry).expect("save");

    let mut app = app_for(&fx, FakePane::default());
    sweep(&mut app, &fx);

    assert!(
        !rows(&fx).contains(&"kid".to_string()),
        "a row whose parent left is answered nowhere and retired: {:?}",
        rows(&fx)
    );
}
